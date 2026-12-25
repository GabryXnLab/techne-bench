//! Il server MCP: `cerca`, `firme`, `esegui` (e, se accesi, i lavori lunghi) sopra il registro; l'indice va nelle istruzioni (è il
//! System del cliente). Errori dello strumento come `isError`, errori di protocollo come `ErrorData`.

use std::future::Future;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData, ListToolsResult, PaginatedRequestParams,
    ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::{RoleServer, ServerHandler};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use techne_core::{Access, Effect, Executor, Lang, Limits, StopFn, ToolSpec};

use crate::jobs::{JobRecord, Jobs, JobsConfig};
use crate::registry::{CommandTool, Registry, RegistryError, RegistryFile, Route};
use crate::run::Run;
use crate::tools::{
    self, AVVIA, AvviaArgs, CERCA, CercaArgs, DEFAULT_LIMIT, ELENCA, ESEGUI, EseguiArgs, FIRME, FirmeArgs, INTERROMPI, InterrompiArgs, STATO, StatoArgs,
};
use crate::upstream::Upstream;

#[derive(Debug, Clone)]
pub struct Options {
    pub lang: Lang,
    pub limits: Limits,
    /// Tempo massimo di un programma intero (le chiamate a strumenti comprese).
    pub timeout: Duration,
    /// Tempo massimo per avviare un server a monte e per averne l'elenco all'apertura.
    pub startup_timeout: Duration,
    /// Lavori lunghi (`avvia`, `stato`, `interrompi`, `elenca`): spenti se manca.
    pub jobs: Option<JobsConfig>,
}

impl Default for Options {
    fn default() -> Self {
        // Rhai è la lingua con la precisione più alta misurata (handoff/codemode/MISURE.md, K0).
        Options { lang: Lang::Rhai, limits: Limits::default(), timeout: Duration::from_secs(30), startup_timeout: Duration::from_secs(60), jobs: None }
    }
}

pub struct TechneMcp {
    commands: Vec<CommandTool>,
    upstreams: Arc<Vec<Upstream>>,
    registry: RwLock<Arc<Registry>>,
    opts: Options,
    jobs: Option<Jobs>,
    access: Option<Arc<Access>>,
}

pub fn executor(lang: Lang) -> Option<Box<dyn Executor>> {
    match lang {
        #[cfg(feature = "rhai")]
        Lang::Rhai => Some(Box::new(techne_rt_rhai::RhaiRuntime)),
        #[cfg(feature = "typescript")]
        Lang::TypeScript => Some(Box::new(techne_rt_ts::TypeScriptRuntime)),
        #[cfg(feature = "python")]
        Lang::Python => Some(Box::new(techne_rt_py::PythonRuntime)),
        #[allow(unreachable_patterns)]
        _ => None,
    }
}

/// All'apertura (`previous` assente) una collisione di nomi è un errore. In ricostruzione il nome in più si
/// salta con un avviso: un server che lo aggiunge a sessione aperta non deve rompere le richieste, né
/// prendersi il nome di un altro. Resta di chi lo aveva; per un nome nuovo vale l'ordine di `tools.json`.
/// Rimette i segnali `list_changed` presi da [`TechneMcp::registry`] se non si arriva in fondo.
struct RestoreChanged<'a> {
    upstreams: &'a [Upstream],
    flags: Vec<bool>,
    armed: bool,
}

impl Drop for RestoreChanged<'_> {
    fn drop(&mut self) {
        if self.armed {
            self.upstreams.iter().zip(&self.flags).filter(|(_, f)| **f).for_each(|(u, _)| u.mark_changed());
        }
    }
}

async fn build(commands: &[CommandTool], upstreams: &[Upstream], previous: Option<&Registry>) -> Result<Registry, RegistryError> {
    let mut r = Registry::from_commands(commands.to_vec())?;
    let mut rest = Vec::new();
    for (i, u) in upstreams.iter().enumerate() {
        for spec in u.specs().await? {
            let owned = previous.is_some_and(|p| matches!(p.route(&spec.name), Some(Route::Upstream(j)) if *j == i));
            if owned {
                r.insert(spec, Route::Upstream(i))?;
            } else {
                rest.push((i, spec));
            }
        }
    }
    for (i, spec) in rest {
        if previous.is_some() && r.get(&spec.name).is_some() {
            // stdout è il canale MCP.
            eprintln!("server a monte «{}»: strumento «{}» saltato (nome già in uso)", upstreams[i].config.name, spec.name);
            continue;
        }
        r.insert(spec, Route::Upstream(i))?;
    }
    Ok(r)
}

/// `fut` entro `limit`: un server a monte muto non deve tenere fermo l'avvio per sempre.
async fn within<T>(limit: Duration, name: &str, fut: impl Future<Output = Result<T, RegistryError>>) -> Result<T, RegistryError> {
    tokio::time::timeout(limit, fut).await.unwrap_or_else(|_| {
        Err(RegistryError::Upstream { name: name.to_string(), message: "nessuna risposta entro il tempo di avvio".into() })
    })
}

fn failure(msg: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(msg)])
}

fn ok(text: String, structured: Value) -> CallToolResult {
    let mut r = CallToolResult::success(vec![ContentBlock::text(text)]);
    r.structured_content = Some(structured);
    r
}

// Con le feature di rmcp unificate dal workspace (athena-mcp) `CallToolResult` supera il limite di clippy;
// è l'esito che il server restituisce comunque, inscatolarlo sposterebbe solo l'allocazione.
#[allow(clippy::result_large_err)]
fn args<T: DeserializeOwned>(v: Value) -> Result<T, CallToolResult> {
    serde_json::from_value(v).map_err(|e| failure(format!("argomenti non validi: {e}")))
}

fn unknown_job(id: &str) -> CallToolResult {
    failure(format!("lavoro «{id}» sconosciuto: vedi {ELENCA}"))
}

fn headline(r: &JobRecord) -> String {
    let mut s = format!("{} «{}» {}", r.id, r.nome, r.stato.name());
    if let Some(tool) = &r.in_chiamata {
        s.push_str(&format!(", chiamata in corso: {tool}"));
    }
    if let Some(why) = &r.motivo {
        s.push_str(&format!(" ({why})"));
    }
    s
}

fn summary(r: &JobRecord) -> Value {
    json!({
        "id": r.id, "nome": r.nome, "lingua": r.lingua, "stato": r.stato, "creato": r.creato, "iniziato": r.iniziato,
        "finito": r.finito, "in_chiamata": r.in_chiamata, "motivo": r.motivo
    })
}

impl TechneMcp {
    /// Avvia i server a monte del file e costruisce il registro.
    pub async fn open(file: RegistryFile, opts: Options) -> Result<Self, RegistryError> {
        let mut upstreams = Vec::new();
        for cfg in file.upstream {
            let name = cfg.name.clone();
            upstreams.push(within(opts.startup_timeout, &name, Upstream::spawn(cfg)).await?);
        }
        Self::with_upstreams(file.tools, upstreams, opts).await
    }

    pub async fn with_upstreams(commands: Vec<CommandTool>, upstreams: Vec<Upstream>, opts: Options) -> Result<Self, RegistryError> {
        let names = upstreams.iter().map(|u| u.config.name.as_str()).collect::<Vec<_>>().join(", ");
        let registry = within(opts.startup_timeout, &names, build(&commands, &upstreams, None)).await?;
        let jobs = opts.jobs.clone().map(|c| Jobs::open(c, &opts.limits)).transpose()?;
        Ok(TechneMcp { commands, upstreams: Arc::new(upstreams), registry: RwLock::new(Arc::new(registry)), opts, jobs, access: None })
    }

    /// Applica una politica per dominio: gli strumenti spenti non si vedono, ogni scrittura (anche verificata)
    /// diventa una proposta, e `esegui` aggiunge `sealed_proposals` all'esito strutturato.
    pub fn with_access(mut self, access: Arc<Access>) -> Self {
        self.access = Some(access);
        self
    }

    /// Le spec che un programma può chiamare, con l'effetto che avranno.
    fn callable(&self, reg: &Registry) -> Vec<ToolSpec> {
        match &self.access {
            Some(a) => a.effective_specs(reg.specs()),
            None => reg.effective_specs(),
        }
    }

    /// Il registro attuale, ricostruito se un server a monte ha cambiato la lista: indice e firme sono
    /// deterministici, quindi un registro uguale dà gli stessi byte.
    pub async fn registry(&self) -> Result<Arc<Registry>, RegistryError> {
        // Il segnale si rimette se la ricostruzione fallisce o il futuro cade: altrimenti il registro resterebbe
        // vecchio fino alla prossima notifica.
        let flags: Vec<bool> = self.upstreams.iter().map(Upstream::take_changed).collect();
        if flags.contains(&true) {
            let mut restore = RestoreChanged { upstreams: &self.upstreams, flags, armed: true };
            let old = self.registry.read().unwrap_or_else(|e| e.into_inner()).clone();
            let fresh = Arc::new(build(&self.commands, &self.upstreams, Some(&old)).await?);
            restore.armed = false;
            *self.registry.write().unwrap_or_else(|e| e.into_inner()) = fresh;
        }
        Ok(self.registry.read().unwrap_or_else(|e| e.into_inner()).clone())
    }

    #[allow(clippy::result_large_err)] // vedi `args`
    fn lang(&self, requested: Option<&str>) -> Result<Lang, CallToolResult> {
        match requested {
            None => Ok(self.opts.lang),
            Some(s) => tools::parse_lang(s).ok_or_else(|| failure(format!("lingua «{s}» sconosciuta: rhai, typescript o python"))),
        }
    }

    fn cerca(&self, reg: &Registry, a: CercaArgs) -> CallToolResult {
        let visible = self.callable(reg);
        // Le spec effettive, non quelle del registro: da qui in poi l'effetto è quello che avrà la chiamata.
        let found = reg.search(&a.query, reg.specs().len());
        let hits: Vec<&ToolSpec> =
            found.iter().filter_map(|s| visible.iter().find(|v| v.name == s.name)).take(a.limit.unwrap_or(DEFAULT_LIMIT)).collect();
        if hits.is_empty() {
            return ok("Nessuna funzione trovata.".into(), json!({"tools": []}));
        }
        let text: Vec<String> = hits.iter().map(|s| techne_sigs::index(std::slice::from_ref(*s)).lines().nth(1).unwrap_or("").to_string()).collect();
        let found: Vec<Value> = hits.iter().map(|s| json!({"name": s.name, "module": s.module, "description": s.description})).collect();
        ok(text.join("\n"), json!({"tools": found}))
    }

    fn firme(&self, reg: &Registry, a: FirmeArgs) -> CallToolResult {
        let lang = match self.lang(a.lingua.as_deref()) {
            Ok(l) => l,
            Err(e) => return e,
        };
        let specs = self.callable(reg);
        let mut out = Vec::new();
        for name in &a.nomi {
            match specs.iter().find(|s| &s.name == name) {
                Some(s) => out.push(techne_sigs::signature(lang, s)),
                None => return failure(format!("funzione «{name}» sconosciuta: cercala con {CERCA}")),
            }
        }
        ok(out.join("\n"), json!({"lingua": tools::lang_name(lang), "nomi": a.nomi}))
    }

    /// La lingua e tutto ciò che serve a eseguire un programma; va chiamata dentro il runtime.
    #[allow(clippy::result_large_err)] // vedi `args`
    fn run(&self, reg: Arc<Registry>, requested: Option<&str>) -> Result<(Lang, Run), CallToolResult> {
        let lang = self.lang(requested)?;
        let exec = executor(lang).ok_or_else(|| failure(format!("lingua «{}» non compilata in questo server", tools::lang_name(lang))))?;
        let run = Run { exec, registry: reg, upstreams: self.upstreams.clone(), limits: self.opts.limits, handle: tokio::runtime::Handle::current(), access: self.access.clone() };
        Ok((lang, run))
    }

    async fn esegui(&self, reg: Arc<Registry>, a: EseguiArgs) -> CallToolResult {
        let run = match self.run(reg, a.lingua.as_deref()) {
            Ok((_, r)) => r,
            Err(e) => return e,
        };
        let timeout = self.opts.timeout;
        let run = tokio::task::spawn_blocking(move || {
            // Una durata che trabocca l'`Instant` vale come nessuna scadenza.
            let deadline = Instant::now().checked_add(timeout);
            let stop: StopFn = Arc::new(move || deadline.is_some_and(|d| Instant::now() >= d));
            run.execute_sealed(&a.programma, stop, |b| Box::new(b))
        })
        .await;
        match run {
            Ok((o, sealed)) => {
                let text = tools::outcome_text(&o);
                let mut structured = serde_json::to_value(&o).unwrap_or(Value::Null);
                if let (Some(sealed), Some(m)) = (sealed, structured.as_object_mut()) {
                    m.insert("sealed_proposals".into(), json!(sealed));
                }
                let mut r = if o.ok() { CallToolResult::success(vec![ContentBlock::text(text)]) } else { failure(text) };
                r.structured_content = Some(structured);
                r
            }
            Err(e) => failure(format!("esecuzione interrotta: {e}")),
        }
    }

    #[allow(clippy::result_large_err)] // vedi `args`
    fn avvia(&self, jobs: &Jobs, reg: Arc<Registry>, a: AvviaArgs) -> Result<CallToolResult, CallToolResult> {
        let (lang, run) = self.run(reg, a.lingua.as_deref())?;
        let r = jobs.start(a.nome, tools::lang_name(lang), a.programma, run).map_err(|e| failure(e.to_string()))?;
        Ok(ok(format!("{} {}: seguilo con {STATO}", r.id, r.stato.name()), summary(&r)))
    }

    #[allow(clippy::result_large_err)] // vedi `args`
    fn stato(&self, jobs: &Jobs, a: StatoArgs) -> Result<CallToolResult, CallToolResult> {
        let r = jobs.get(&a.id).ok_or_else(|| unknown_job(&a.id))?;
        let (page, from, next) = r.page(a.da, self.opts.limits.max_stdout);
        let more = next < r.uscita.len();
        let mut text = headline(&r);
        if !page.is_empty() {
            text.push('\n');
            text.push_str(page);
        }
        if more || r.stato.is_active() {
            text.push_str(&format!("\n[{}: {STATO} con da={next}]", if more { "altra uscita" } else { "non concluso" }));
        } else if r.tagliati > 0 {
            text.push_str(&format!("\n[uscita troncata: {} byte in meno]", r.tagliati));
        }
        let mut s = summary(&r);
        s["uscita"] = json!(page);
        s["da"] = json!(from);
        s["prossimo"] = json!(next);
        s["completa"] = json!(!more && !r.stato.is_active());
        s["tagliati"] = json!(r.tagliati);
        Ok(ok(text, s))
    }

    /// `None` se `name` non è uno strumento dei lavori.
    fn job_tool(&self, jobs: &Jobs, name: &str, reg: Arc<Registry>, v: Value) -> Option<Result<CallToolResult, CallToolResult>> {
        Some(match name {
            AVVIA => args(v).and_then(|a| self.avvia(jobs, reg, a)),
            STATO => args(v).and_then(|a| self.stato(jobs, a)),
            INTERROMPI => args(v).and_then(|a: InterrompiArgs| {
                let r = jobs.interrupt(&a.id, a.forza).ok_or_else(|| unknown_job(&a.id))?;
                Ok(ok(headline(&r), summary(&r)))
            }),
            ELENCA => {
                let all = jobs.list();
                let text = if all.is_empty() { "Nessun lavoro.".into() } else { all.iter().map(headline).collect::<Vec<_>>().join("\n") };
                Ok(ok(text, json!({"lavori": all.iter().map(summary).collect::<Vec<_>>()})))
            }
            _ => return None,
        })
    }
}

impl ServerHandler for TechneMcp {
    fn get_info(&self) -> ServerConfig {
        let reg = self.registry.read().unwrap_or_else(|e| e.into_inner()).clone();
        let long = if self.jobs.is_some() { format!(" Se dura minuti, avvialo con {AVVIA} e seguilo con {STATO}.") } else { String::new() };
        let instructions = format!(
            "Code Mode: scrivi un programma breve che chiama queste funzioni ed eseguilo con {ESEGUI}; leggi prima le firme con {FIRME}, cerca altre funzioni con {CERCA}.{long}\n\n{}",
            techne_sigs::index(&self.callable(&reg))
        );
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(instructions)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let reg = self.registry().await.map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        let effects: Vec<Effect> = self.callable(&reg).iter().map(|s| s.effect).collect();
        let lang = self.opts.lang;
        let mut all = vec![tools::cerca(), tools::firme(lang), tools::esegui(lang, &effects)];
        if self.jobs.is_some() {
            all.extend(tools::jobs(lang, &effects));
        }
        Ok(ListToolsResult::with_all_items(all))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let reg = self.registry().await.map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        let v = Value::Object(request.arguments.unwrap_or_default());
        let result = match request.name.as_ref() {
            CERCA => args(v).map(|a| self.cerca(&reg, a)),
            FIRME => args(v).map(|a| self.firme(&reg, a)),
            ESEGUI => match args(v) {
                Ok(a) => Ok(self.esegui(reg, a).await),
                Err(e) => Err(e),
            },
            other => match self.jobs.as_ref().and_then(|j| self.job_tool(j, other, reg, v)) {
                Some(r) => r,
                None => return Err(ErrorData::invalid_params(format!("strumento «{other}» inesistente: {CERCA}, {FIRME}, {ESEGUI}"), None)),
            },
        };
        Ok(result.unwrap_or_else(|e| e).into())
    }
}
