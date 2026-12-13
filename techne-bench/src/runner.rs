//! Il ciclo di un compito in un modo: chat, chiamate, messaggi `tool`, fino a una risposta senza chiamate
//! o al tetto di giri. Tutto ciò che non è il provider è deterministico.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use techne_core::{BackendReply, DEFAULT_MAX_RESULT_BYTES, ErrorKind, Escalation, EscalationState, Executor, Gate, Lang, Limits, Policy, RunOutcome, Shaped, StopFn, ToolBackend, ToolSpec, Vfs, shape_for_model};

use techne_compile::{CheckedExecutor, ReplState};

use crate::ext::{NoExt, SessionExt};
use crate::fake::FakeBackend;
use crate::provider::{ChatMessage, ChatRequest, LlmProvider, ProviderError, ToolCallRequest};
use crate::task::{Mode, Task, Trace, TracedCall};

pub const FIRME: &str = "firme";
pub const ESEGUI: &str = "esegui";
pub const CERCA: &str = "cerca";

/// Quante firme restituisce `cerca`.
pub const SEARCH_K: usize = 5;

/// Tempo massimo di un programma, come nel server MCP.
const PROGRAM_TIMEOUT: Duration = Duration::from_secs(30);

/// Il backend di un compito, anche non finto (K3.8: AppWorld).
pub(crate) type Backend = Arc<Mutex<dyn ToolBackend>>;

/// Il backend del compito condiviso fra i programmi e le chiamate native: lo stato persiste.
struct Shared(Backend);

impl ToolBackend for Shared {
    fn call(&mut self, tool: &str, args: &Value) -> BackendReply {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).call(tool, args)
    }
}

pub fn executor(lang: Lang) -> Box<dyn Executor> {
    match lang {
        Lang::Rhai => Box::new(techne_rt_rhai::RhaiRuntime),
        Lang::TypeScript => Box::new(techne_rt_ts::TypeScriptRuntime),
        Lang::Python => Box::new(techne_rt_py::PythonRuntime),
    }
}

pub fn lang_name(l: Lang) -> &'static str {
    l.name()
}

/// L'esito di un programma come lo legge il modello (stesso formato del server MCP).
fn kind_name(k: ErrorKind) -> &'static str {
    match k {
        ErrorKind::Syntax => "syntax",
        ErrorKind::Runtime => "runtime",
        ErrorKind::ToolNotAllowed => "tool_not_allowed",
        ErrorKind::Tool => "tool",
        ErrorKind::TooManyCalls => "too_many_calls",
        ErrorKind::TimedOut => "timed_out",
        ErrorKind::Limit => "limit",
        ErrorKind::Unsupported => "unsupported",
    }
}

fn outcome_text(o: &RunOutcome) -> String {
    let mut lines: Vec<String> = Vec::new();
    if !o.stdout.is_empty() {
        lines.push(o.stdout.clone());
    }
    if o.truncated > 0 {
        lines.push(format!("[uscita troncata: {} byte in meno]", o.truncated));
    }
    if let Some(v) = &o.value {
        lines.push(format!("[valore] {}", shape_for_model(v, DEFAULT_MAX_RESULT_BYTES, None).text));
    }
    if let Some(e) = &o.error {
        let at = e.line.map(|l| format!(" alla riga {l}")).unwrap_or_default();
        let hint = e.hint.as_deref().map(|h| format!(" — {h}")).unwrap_or_default();
        lines.push(format!("[errore {:?}{at}] {}{hint}", e.kind, e.message));
    }
    for (i, p) in o.proposals.iter().enumerate() {
        lines.push(format!("[proposta {}] {} {} — da approvare", i + 1, p.tool, p.args));
    }
    if !o.unverified.is_empty() {
        let nums: Vec<&str> = o.unverified.iter().map(|u| u.text.as_str()).collect();
        lines.push(format!("[non verificati: calcolati dal programma, non da uno strumento] {}", nums.join(", ")));
    }
    if lines.is_empty() { "(nessuna uscita)".into() } else { lines.join("\n") }
}

fn native_tool(s: &ToolSpec) -> Value {
    json!({"name": s.name, "description": s.description, "parameters": s.input_schema})
}

fn code_tools(lang: Lang) -> Vec<Value> {
    vec![
        json!({"name": FIRME, "description": "Firme complete delle funzioni nominate, nella lingua del programma. Da leggere prima di scrivere il programma.",
            "parameters": {"type": "object", "properties": {"nomi": {"type": "array", "items": {"type": "string"}}}, "required": ["nomi"]}}),
        json!({"name": ESEGUI, "description": format!("Esegue un programma {} breve che chiama le funzioni dell'indice (una funzione globale per strumento, argomenti in un oggetto, esito con risultato e dati) in una sandbox. Restituisce ciò che stampa.", lang_name(lang)),
            "parameters": {"type": "object", "properties": {"programma": {"type": "string"}}, "required": ["programma"]}}),
    ]
}

fn search_tools(lang: Lang) -> Vec<Value> {
    vec![
        json!({"name": CERCA, "description": "Cerca nel catalogo (molto grande, non elencato) le funzioni utili al compito e ne restituisce le firme complete. Query: parole del compito.",
            "parameters": {"type": "object", "properties": {"query": {"type": "string"}}, "required": ["query"]}}),
        code_tools(lang).remove(1),
    ]
}

pub(crate) fn system_prompt(task: &Task, mode: Mode) -> String {
    let base = "Sei un assistente che risolve il compito usando gli strumenti. Non inventare numeri: ricavali dagli strumenti. Rispondi in italiano con il risultato.";
    match mode {
        Mode::Native | Mode::Escalate(_) => base.to_string(),
        Mode::HybridStub(l) => format!(
            "{base}\nPuoi chiamare direttamente gli strumenti oppure, quando servono più passaggi dipendenti o calcoli su dati grandi, scrivere un programma {} ed eseguirlo con `{ESEGUI}`. Firme complete delle funzioni disponibili, ciascuna con una chiamata d'esempio:\n{}",
            lang_name(l),
            techne_sigs::stubs(l, &task.catalog)
        ),
        Mode::Search(l) => format!(
            "{base}\nIl catalogo delle funzioni è troppo grande per essere elencato: trovale con `{CERCA}` (restituisce le firme complete), poi scrivi un programma {} ed eseguilo con `{ESEGUI}`.",
            lang_name(l)
        ),
        Mode::Code(l) | Mode::Hybrid(l) | Mode::Repl(l) | Mode::Check(l) => format!(
            "{base}\nPuoi scrivere un programma {} ed eseguirlo con `{ESEGUI}`; leggi prima le firme con `{FIRME}`. Funzioni disponibili:\n{}",
            lang_name(l),
            techne_sigs::index(&task.catalog)
        ) + if matches!(mode, Mode::Repl(_)) { "\nLe variabili di primo livello (let/const) restano disponibili nei programmi successivi della conversazione: non rifare i calcoli già fatti." } else { "" },
        Mode::Stub(l, _) => format!(
            "{base}\nPuoi scrivere un programma {} ed eseguirlo con `{ESEGUI}`. Firme complete delle funzioni disponibili, ciascuna con una chiamata d'esempio:\n{}",
            lang_name(l),
            techne_sigs::stubs(l, &task.catalog)
        ),
    }
}

struct Session<'a> {
    task: &'a Task,
    backend: Backend,
    lang: Option<Lang>,
    native: bool,
    search: bool,
    vfs: Option<Vfs>,
    index: Option<techne_sigs::CatalogIndex>,
    trace: Trace,
    repl: Option<ReplState>,
    /// `check:python`: i programmi passano da `CheckedExecutor`.
    checked: bool,
    /// Modo `scala:`: la politica che passa a Code Mode al primo esito troncato.
    escalate: Option<Escalation>,
    /// K7.3: spazio di lavoro dell'agente (funzioni promosse, note, strumenti di sistema).
    ext: &'a mut dyn SessionExt,
}

impl Session<'_> {
    fn dispatch(&mut self, call: &ToolCallRequest) -> String {
        let code = self.lang.is_some();
        match (call.name.as_str(), self.lang) {
            (FIRME, Some(l)) => self.firme(l, &call.args),
            (ESEGUI, Some(l)) => self.esegui(l, &call.args),
            (CERCA, Some(l)) if self.search => self.cerca(l, &call.args),
            (name, _) if self.ext.handles(name) => self.ext.call(name, &call.args),
            (name, _) if self.native && self.task.catalog.iter().any(|s| s.name == name) => self.native_call(name, &call.args),
            (name, _) => {
                self.trace.invented_tools += 1;
                let hint = if code { format!(" Usa {FIRME} ed {ESEGUI}.") } else { String::new() };
                format!("strumento «{name}» inesistente.{hint}")
            }
        }
    }

    fn native_call(&mut self, name: &str, args: &Value) -> String {
        let r = self.backend.lock().unwrap_or_else(|e| e.into_inner()).call(name, args);
        self.trace.calls.push(TracedCall { tool: name.to_string(), args: args.clone(), ok: r.ok, error: r.error.clone() });
        if r.ok {
            let spec = self.task.catalog.iter().find(|s| s.name == name);
            let max = spec.and_then(|s| s.max_result_bytes).unwrap_or(DEFAULT_MAX_RESULT_BYTES);
            let hint = spec.and_then(|s| s.truncation_hint.as_deref());
            match serde_json::from_str::<Value>(&r.brief) {
                Ok(v) => {
                    let shaped = shape_for_model(&v, max, hint);
                    self.observe_escalation(shaped)
                }
                Err(_) => r.brief,
            }
        } else {
            let hint = r.hint.map(|h| format!(" — {h}")).unwrap_or_default();
            format!("errore: {}{hint}", r.error.unwrap_or_default())
        }
    }

    /// Se la politica scala, accende Code Mode: da qui `esegui` è fra gli strumenti (lo aggiunge il ciclo).
    fn observe_escalation(&mut self, shaped: Shaped) -> String {
        let (Some(esc), None) = (self.escalate.as_mut(), self.lang) else {
            return shaped.text;
        };
        let catalog = &self.task.catalog;
        let text = esc.observe(shaped, self.trace.turns, |l| techne_sigs::stubs(l, catalog));
        if let EscalationState::Code { at_turn } = esc.state() {
            self.lang = Some(esc.lang());
            self.trace.escalated_at = Some(at_turn);
        }
        text
    }

    fn cerca(&mut self, lang: Lang, args: &Value) -> String {
        let Some(query) = args["query"].as_str() else {
            return "argomenti non validi: manca «query»".into();
        };
        let task = self.task;
        let index = self.index.get_or_insert_with(|| techne_sigs::CatalogIndex::new(&task.catalog));
        let found = index.signatures(&task.catalog, lang, query, SEARCH_K);
        if found.is_empty() { "Nessuna funzione trovata.".into() } else { found }
    }

    fn firme(&self, lang: Lang, args: &Value) -> String {
        let names: Vec<&str> = args["nomi"].as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let mut out = Vec::new();
        for n in names {
            match self.task.catalog.iter().chain(self.ext.specs()).find(|s| s.name == n) {
                Some(s) => out.push(techne_sigs::signature(lang, s)),
                None => return format!("funzione «{n}» sconosciuta"),
            }
        }
        out.join("\n")
    }

    fn esegui(&mut self, lang: Lang, args: &Value) -> String {
        let Some(written) = args["programma"].as_str() else {
            return "argomenti non validi: manca «programma»".into();
        };
        let prelude = self.ext.prelude(lang);
        let joined;
        let program = if prelude.is_empty() {
            written
        } else {
            joined = format!("{prelude}{written}");
            &joined
        };
        let task = self.task;
        let vfs = self.vfs.get_or_insert_with(|| techne_sigs::module_vfs(lang, &task.catalog)).clone();
        let policy = Policy::new(task.catalog.iter().map(|s| (s.name.clone(), s.effect)));
        let limits = Limits::default();
        let deadline = Instant::now() + PROGRAM_TIMEOUT;
        let stop: StopFn = Arc::new(move || Instant::now() >= deadline);
        let gate = Gate::new(Box::new(Shared(self.backend.clone())), policy, vfs, limits, stop);
        let o = match &self.repl {
            Some(state) => {
                let ex = CheckedExecutor::new(techne_rt_ts::TypeScriptRuntime, task.catalog.clone(), CHECK_BUILTINS.map(String::from).to_vec());
                ex.execute_with_state(program, &gate, &limits, state)
            }
            None if self.checked => {
                CheckedExecutor::new(techne_rt_py::PythonRuntime, task.catalog.clone(), CHECK_BUILTINS.map(String::from).to_vec()).execute(program, &gate, &limits)
            }
            None => executor(lang).execute(program, &gate, &limits),
        };
        self.trace.calls.extend(o.calls.iter().map(|c| TracedCall { tool: c.tool.clone(), args: c.args.clone(), ok: c.ok, error: c.error.clone() }));
        if let Some(e) = &o.error {
            self.trace.program_errors.push(format!("{}: {}", kind_name(e.kind), e.message));
        }
        let checked = self.checked || self.repl.is_some();
        match checked.then(|| o.calls.is_empty().then(|| check_rejection(lang, program, &task.catalog)).flatten()).flatten() {
            Some(unknown) => {
                self.trace.compile_rejects += 1;
                self.trace.invented_tools += unknown;
            }
            None if o.error.as_ref().is_some_and(|e| e.kind == ErrorKind::ToolNotAllowed) => self.trace.invented_tools += 1,
            None => {}
        }
        self.trace.auto_fixes += o.fixes.len() as u32;
        self.ext.program_ran(written, &o);
        outcome_text(&o)
    }
}

/// Se il controllo statico ha respinto `program` prima di eseguirlo: quanti nomi di strumento inventati conteneva
/// (sconosciuti o corretti per vicinanza). Un rifiuto per campi o argomenti non è uno strumento inventato: prima
/// del K2.6 lo era, e l'oracolo bocciava la prova anche con la risposta giusta.
fn check_rejection(lang: Lang, program: &str, tools: &[ToolSpec]) -> Option<u32> {
    let compiled = if lang == Lang::Python { techne_compile::compile_py(program) } else { techne_compile::compile_ts(program) };
    let Ok(mut ir) = compiled else { return Some(0) };
    let r = techne_compile::check(&mut ir, tools, &[CHECK_BUILTINS[0], CHECK_BUILTINS[1]]);
    let renamed = r.fixes.iter().filter(|f| matches!(f.kind, techne_compile::FixKind::RenameTool { .. })).count();
    let unknown = r.issues.iter().filter(|i| i.kind == techne_compile::IssueKind::UnknownTool).count();
    // Con i soli rinomi TypeScript esegue il programma corretto; Python no (manca l'emettitore): rifiuto.
    let rejected = !r.issues.is_empty() || (lang == Lang::Python && !r.fixes.is_empty());
    rejected.then_some((unknown + if lang == Lang::Python { renamed } else { 0 }) as u32)
}

const CHECK_BUILTINS: [&str; 2] = ["leggi_file", "scrivi_file"];

/// Il compito con `output_schema` ricavato dalle risposte del backend finto di ogni strumento (K4.1). Con dei
/// casi lo schema viene dai casi, uniti: la risposta di base di `lookup` è l'errore per argomenti sconosciuti
/// (`{errore}`), e prenderla come forma dell'esito faceva respingere al controllo ogni campo vero (live K2.6, C).
pub(crate) fn with_output_schemas(task: &Task) -> Task {
    let mut t = task.clone();
    for m in &mut t.catalog {
        let Some(rule) = task.backend.get(&m.name) else { continue };
        let samples: Vec<&Value> = if rule.cases.is_empty() { vec![&rule.reply] } else { rule.cases.iter().map(|c| &c.reply).collect() };
        let schema = samples.into_iter().filter(|r| !r.is_null()).map(techne_sigs::schema_of_sample).reduce(merge_schema);
        if let Some(s) = schema {
            m.output_schema = Some(s);
        }
    }
    t
}

/// Unione di due schemi ricavati da campioni: proprietà unite, obbligatorie solo quelle di entrambi.
fn merge_schema(mut a: Value, b: Value) -> Value {
    if a.get("type") != b.get("type") {
        return a;
    }
    if let (Some(pa), Some(pb)) = (a.get("properties").and_then(Value::as_object).cloned(), b.get("properties").and_then(Value::as_object)) {
        let mut props = pa.clone();
        for (k, vb) in pb {
            let merged = match props.remove(k) {
                Some(va) => merge_schema(va, vb.clone()),
                None => vb.clone(),
            };
            props.insert(k.clone(), merged);
        }
        let req = |s: &Value| -> Vec<Value> { s.get("required").and_then(Value::as_array).cloned().unwrap_or_default() };
        let rb = req(&b);
        let required: Vec<Value> = req(&a).into_iter().filter(|k| rb.contains(k)).collect();
        a["properties"] = Value::Object(props);
        a["required"] = Value::Array(required);
    } else if let (Some(ia), Some(ib)) = (a.get("items").cloned(), b.get("items")) {
        a["items"] = merge_schema(ia, ib.clone());
    } else if a.get("items").is_none()
        && let Some(ib) = b.get("items")
    {
        a["items"] = ib.clone();
    }
    a
}

pub fn run_task(task: &Task, mode: Mode, provider: &dyn LlmProvider, model: &str, max_turns: u32) -> Result<Trace, ProviderError> {
    let fake = Arc::new(Mutex::new(FakeBackend::new(task.backend.clone(), task.state.clone())));
    let mut trace = run_task_with(task, mode, provider, model, max_turns, fake.clone())?;
    trace.state = fake.lock().unwrap_or_else(|e| e.into_inner()).state().clone();
    Ok(trace)
}

/// Come [`run_task`] con un backend dato dal chiamante; `Trace::state` resta vuoto (lo legge chi possiede il backend).
pub fn run_task_with(task: &Task, mode: Mode, provider: &dyn LlmProvider, model: &str, max_turns: u32, backend: Arc<Mutex<dyn ToolBackend>>) -> Result<Trace, ProviderError> {
    run_task_ext(task, mode, provider, model, max_turns, backend, &mut NoExt)
}

/// Come [`run_task_with`] con uno spazio di lavoro (K7.3): testo e strumenti in più, preludio dei programmi.
pub fn run_task_ext(task: &Task, mode: Mode, provider: &dyn LlmProvider, model: &str, max_turns: u32, backend: Arc<Mutex<dyn ToolBackend>>, ext: &mut dyn SessionExt) -> Result<Trace, ProviderError> {
    let typed;
    let task = match mode {
        // Con `check` gli schemi degli esiti servono al controllo dei campi, non al prompt.
        Mode::Stub(_, true) | Mode::Check(_) => {
            typed = with_output_schemas(task);
            &typed
        }
        _ => task,
    };
    let (lang, native) = match mode {
        Mode::Native => (None, true),
        Mode::Code(l) | Mode::Search(l) | Mode::Stub(l, _) | Mode::Repl(l) | Mode::Check(l) => (Some(l), false),
        Mode::Hybrid(l) | Mode::HybridStub(l) => (Some(l), true),
        Mode::Escalate(_) => (None, true),
    };
    let search = matches!(mode, Mode::Search(_));
    let mut tools: Vec<Value> = if native { task.catalog.iter().map(native_tool).collect() } else { Vec::new() };
    if let Some(l) = lang {
        tools.extend(if search { search_tools(l) } else { code_tools(l) });
    }
    tools.extend(ext.tools());
    let system = format!("{}{}", system_prompt(task, mode), ext.system(lang));
    let mut s = Session {
        task,
        backend,
        lang,
        native,
        search,
        vfs: None,
        index: None,
        trace: Trace::default(),
        repl: matches!(mode, Mode::Repl(_)).then(ReplState::new),
        checked: matches!(mode, Mode::Check(_)),
        escalate: match mode {
            Mode::Escalate(l) => Some(Escalation::new(l, ESEGUI)),
            _ => None,
        },
        ext,
    };
    let mut messages = vec![ChatMessage::System { content: system }, ChatMessage::User { content: task.user.clone() }];
    for _ in 0..max_turns {
        let resp = provider.chat(&ChatRequest { model: model.to_string(), messages: messages.clone(), tools: tools.clone() })?;
        s.trace.turns += 1;
        s.trace.llm_calls += 1;
        s.trace.usage += resp.usage;
        s.trace.latency_ms += resp.latency_ms;
        messages.push(ChatMessage::Assistant { content: resp.content.clone(), tool_calls: resp.tool_calls.clone() });
        if resp.tool_calls.is_empty() {
            s.trace.text = resp.content;
            break;
        }
        for call in &resp.tool_calls {
            let content = s.dispatch(call);
            messages.push(ChatMessage::Tool { tool_call_id: call.id.clone(), content });
        }
        if let Some(l) = s.lang.filter(|_| !tools.iter().any(|t| t["name"] == ESEGUI)) {
            tools.extend(code_tools(l));
        }
    }
    Ok(s.trace)
}
