//! Il ponte fra lo script e il registro: whitelist del ruolo, tetto di chiamate, scritture solo come
//! proposte, tracce per la UI e numeri di provenienza per i «non verificati».

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::proposal::{NumberOrigin, mark_literals, number_origins};
use crate::unverified::collect_numbers;
use crate::{Access, Decision, Effect, EffectTrust, HostApi, HostError, Limits, SealedProposal, StopFn, ToolSpec, Vfs};

/// Esito di uno strumento come lo dà il registro del cliente.
#[derive(Debug, Clone, PartialEq)]
pub struct BackendReply {
    pub ok: bool,
    pub brief: String,
    /// Payload per la UI (scena, tabella, serie), `Null` se assente: lo script lo vede in `dati`.
    pub data: Value,
    pub error: Option<String>,
    pub hint: Option<String>,
}

impl BackendReply {
    pub fn ok(brief: impl Into<String>, data: Value) -> Self {
        BackendReply { ok: true, brief: brief.into(), data, error: None, hint: None }
    }

    pub fn err(error: impl Into<String>, hint: Option<String>) -> Self {
        BackendReply { ok: false, brief: String::new(), data: Value::Null, error: Some(error.into()), hint }
    }
}

/// Il registro visto dal Code Mode, implementato dal cliente: per uno strumento con effetto
/// [`Effect::Propose`] deve calcolare la proposta senza applicarla.
pub trait ToolBackend: Send {
    fn call(&mut self, tool: &str, args: &Value) -> BackendReply;

    /// Descrive una scrittura che [`Gate::guarded`] ha trasformato in proposta, **senza eseguirla**: il gate non
    /// passa mai una scrittura a [`ToolBackend::call`]. Un cliente può sostituirlo per mostrare un'anteprima.
    fn propose(&mut self, tool: &str, _args: &Value) -> BackendReply {
        BackendReply::ok(format!("proposta registrata: {tool}, da approvare"), Value::Null)
    }
}

/// Whitelist per esecuzione: nome dello strumento e suo [`Effect`]. Il gate controlla ogni chiamata
/// interna al programma, non il programma intero: uno strumento fuori lista fallisce da solo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Policy {
    allowed: BTreeMap<String, Effect>,
}

impl Policy {
    pub fn new(entries: impl IntoIterator<Item = (String, Effect)>) -> Self {
        Policy { allowed: entries.into_iter().collect() }
    }

    /// Tutti in lettura: comodo per i ruoli senza scritture.
    pub fn read_only(names: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self::new(names.into_iter().map(|n| (n.into(), Effect::Read)))
    }

    /// Ogni spec con il suo effetto; uno `Write` solo dichiarato entra come proposta, perché nessuno ha
    /// verificato che lo strumento scriva solo ciò che dice.
    pub fn from_specs<'a>(specs: impl IntoIterator<Item = &'a ToolSpec>) -> Self {
        Self::new(specs.into_iter().map(|s| {
            let effect = match (s.effect, s.effect_trust) {
                (Effect::Write, EffectTrust::Declared) => Effect::Propose,
                (e, _) => e,
            };
            (s.name.clone(), effect)
        }))
    }

    pub fn effect(&self, tool: &str) -> Option<Effect> {
        self.allowed.get(tool).copied()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.allowed.keys().map(String::as_str)
    }
}

/// Una chiamata come la vede il pannello Programma.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CallTrace {
    pub tool: String,
    pub args: Value,
    pub ok: bool,
    /// Brief dello strumento accorciato a [`TRACE_BRIEF`] caratteri.
    pub brief: String,
    pub error: Option<String>,
}

pub const TRACE_BRIEF: usize = 300;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Proposal {
    pub tool: String,
    pub args: Value,
    pub brief: String,
    pub data: Value,
}

/// Funzione riservata con cui un esecutore che conserva lo stato fra programmi (K2.7) consegna al gate
/// le variabili di primo livello; esiste solo dopo [`Gate::enable_state`].
pub const STATE_FN: &str = "__techne_stato";

struct State {
    snapshot: Option<Value>,
    backend: Box<dyn ToolBackend>,
    calls: Vec<CallTrace>,
    proposals: Vec<Proposal>,
    provenance: Vec<f64>,
    /// Per chiamata riuscita (indice, strumento, numeri dell'esito); le proposte no, ripetono i loro argomenti.
    sources: Vec<(usize, String, Vec<f64>)>,
    sealed: Vec<(Proposal, Vec<NumberOrigin>)>,
    vfs: Vfs,
    fatal: Option<HostError>,
    /// Byte consumati di [`Limits::max_call_bytes`].
    bytes: usize,
}

/// Il [`HostApi`] concreto di un'esecuzione. Si crea per ogni programma e si consuma con
/// [`Gate::finish`].
pub struct Gate {
    policy: Policy,
    guard: Option<(Arc<Access>, BTreeMap<String, ToolSpec>)>,
    limits: Limits,
    stop: StopFn,
    state_enabled: AtomicBool,
    state: Mutex<State>,
}

/// Ciò che il gate ha registrato durante un'esecuzione.
pub(crate) struct Record {
    pub calls: Vec<CallTrace>,
    pub proposals: Vec<Proposal>,
    pub provenance: Vec<f64>,
    pub fatal: Option<HostError>,
}

fn shorten(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
}

/// Byte di `v` scritto in JSON, senza allocarlo.
fn json_len(v: &Value) -> usize {
    struct Count(usize);
    impl std::io::Write for Count {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0 += buf.len();
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut count = Count(0);
    // Un `Value` si serializza sempre e il contatore non fallisce.
    let _ = serde_json::to_writer(&mut count, v);
    count.0
}

impl Gate {
    pub fn new(backend: Box<dyn ToolBackend>, policy: Policy, vfs: Vfs, limits: Limits, stop: StopFn) -> Arc<Self> {
        Self::build(backend, policy, None, vfs, limits, stop)
    }

    /// Un gate con politica per dominio: `specs` sono quelle originali del registro. A differenza di [`Gate::new`],
    /// qui una scrittura non arriva mai al backend, nemmeno verificata e a livello [`crate::Level::Write`]: diventa
    /// una proposta ([`Gate::take_sealed`]) che il cliente applica dopo [`Access::authorize`].
    pub fn guarded(backend: Box<dyn ToolBackend>, specs: &[ToolSpec], access: Arc<Access>, vfs: Vfs, limits: Limits, stop: StopFn) -> Arc<Self> {
        let specs: BTreeMap<String, ToolSpec> = specs.iter().map(|s| (s.name.clone(), s.clone())).collect();
        let policy = Policy::new(specs.values().filter_map(|s| access.program_effect(s).map(|e| (s.name.clone(), e))));
        Self::build(backend, policy, Some((access, specs)), vfs, limits, stop)
    }

    fn build(
        backend: Box<dyn ToolBackend>,
        policy: Policy,
        guard: Option<(Arc<Access>, BTreeMap<String, ToolSpec>)>,
        vfs: Vfs,
        limits: Limits,
        stop: StopFn,
    ) -> Arc<Self> {
        Arc::new(Gate {
            policy,
            guard,
            limits,
            stop,
            state_enabled: AtomicBool::new(false),
            state: Mutex::new(State {
                snapshot: None,
                backend,
                calls: Vec::new(),
                proposals: Vec::new(),
                provenance: Vec::new(),
                sources: Vec::new(),
                sealed: Vec::new(),
                vfs,
                fatal: None,
                bytes: 0,
            }),
        })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // Un panic dentro uno strumento non deve rendere illeggibili le tracce raccolte fin lì.
        self.state.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Il [`Vfs`] dopo l'esecuzione (i file di `/lavoro/` scritti dallo script).
    pub fn vfs(&self) -> Vfs {
        self.lock().vfs.clone()
    }

    /// Abilita [`STATE_FN`]: compare in `tools()` e la sua chiamata salva gli argomenti senza traccia né policy.
    pub fn enable_state(&self) {
        self.state_enabled.store(true, Ordering::Relaxed);
    }

    /// Le variabili consegnate dal programma tramite [`STATE_FN`], se l'ha chiamata.
    pub fn take_state(&self) -> Option<Value> {
        self.lock().snapshot.take()
    }

    /// Le proposte dell'esecuzione, nello stesso ordine di [`crate::RunOutcome::proposals`], con l'origine dei numeri
    /// e l'hash. Da chiamare dopo l'esecuzione; le toglie dal gate.
    pub fn take_sealed(&self) -> Vec<SealedProposal> {
        std::mem::take(&mut self.lock().sealed).into_iter().map(|(p, n)| SealedProposal::seal(p, n)).collect()
    }

    pub(crate) fn mark_literals(&self, program: &str) {
        self.lock().sealed.iter_mut().for_each(|(_, n)| mark_literals(n, program));
    }

    pub(crate) fn take_record(&self) -> Record {
        let mut s = self.lock();
        Record {
            calls: std::mem::take(&mut s.calls),
            proposals: std::mem::take(&mut s.proposals),
            provenance: std::mem::take(&mut s.provenance),
            fatal: s.fatal.take(),
        }
    }

    fn fail(s: &mut State, tool: &str, args: &Value, e: HostError) -> HostError {
        s.calls.push(CallTrace {
            tool: tool.to_string(),
            args: args.clone(),
            ok: false,
            brief: String::new(),
            error: Some(e.to_string()),
        });
        if e.is_fatal() && s.fatal.is_none() {
            s.fatal = Some(e.clone());
        }
        e
    }
}

impl HostApi for Gate {
    fn call(&self, tool: &str, args: &Value) -> Result<Value, HostError> {
        let mut s = self.lock();
        if tool == STATE_FN && self.state_enabled.load(Ordering::Relaxed) {
            s.snapshot = Some(args.clone());
            return Ok(Value::Null);
        }
        if let Some(e) = &s.fatal {
            return Err(e.clone());
        }
        if (self.stop)() {
            return Err(Self::fail(&mut s, tool, args, HostError::Stopped));
        }
        let Some(effect) = self.policy.effect(tool) else {
            return Err(Self::fail(&mut s, tool, args, HostError::NotAllowed(tool.to_string())));
        };
        if s.calls.len() >= self.limits.max_calls as usize {
            return Err(Self::fail(&mut s, tool, args, HostError::TooManyCalls(self.limits.max_calls)));
        }
        let max = self.limits.max_call_bytes;
        let sent = s.bytes.saturating_add(json_len(args));
        if sent > max {
            // Gli argomenti non entrano nella traccia: sono loro a sforare.
            return Err(Self::fail(&mut s, tool, &Value::Null, HostError::TooManyBytes(max)));
        }
        // Anche una chiamata negata dalla politica consuma il tetto di byte.
        s.bytes = sent;
        // Con una politica per dominio lo strumento si esegue solo se legge, o se calcola una proposta ed è verificato.
        let mut run = true;
        if let Some((access, specs)) = &self.guard {
            let decision = match specs.get(tool) {
                Some(spec) => access.decide_in_program(spec, args),
                None => return Err(Self::fail(&mut s, tool, args, HostError::NotAllowed(tool.to_string()))),
            };
            run = match decision {
                Decision::Run => true,
                Decision::Propose => specs.get(tool).is_some_and(|x| x.effect == Effect::Propose && x.effect_trust == EffectTrust::Verified),
                Decision::Deny(why) => return Err(Self::fail(&mut s, tool, args, HostError::Tool(format!("«{tool}» negato: {why}")))),
            };
        }
        let reply = if run { s.backend.call(tool, args) } else { s.backend.propose(tool, args) };
        let text = |t: &Option<String>| t.as_ref().map_or(0, String::len);
        s.bytes = sent
            .saturating_add(reply.brief.len())
            .saturating_add(json_len(&reply.data))
            .saturating_add(text(&reply.error))
            .saturating_add(text(&reply.hint));
        if s.bytes > max {
            // Lo strumento ha girato: la traccia lo dice (`ok`), ma il suo esito non arriva al programma.
            let e = HostError::TooManyBytes(max);
            s.calls.push(CallTrace {
                tool: tool.to_string(),
                args: args.clone(),
                ok: reply.ok,
                brief: String::new(),
                error: Some(e.to_string()),
            });
            s.fatal = Some(e.clone());
            return Err(e);
        }
        if !reply.ok {
            let e = reply.error.unwrap_or_else(|| "errore dello strumento".into());
            let msg = match reply.hint {
                Some(h) => format!("{e} (suggerimento: {h})"),
                None => e,
            };
            return Err(Self::fail(&mut s, tool, args, HostError::Tool(msg)));
        }
        let state = &mut *s;
        let mut numbers = Vec::new();
        collect_numbers(&Value::String(reply.brief.clone()), &mut numbers);
        collect_numbers(&reply.data, &mut numbers);
        state.provenance.extend_from_slice(&numbers);
        if effect != Effect::Propose {
            let mut sorted = numbers;
            sorted.sort_unstable_by(f64::total_cmp);
            state.sources.push((state.calls.len(), tool.to_string(), sorted));
        }
        state.calls.push(CallTrace {
            tool: tool.to_string(),
            args: args.clone(),
            ok: true,
            brief: shorten(&reply.brief, TRACE_BRIEF),
            error: None,
        });
        Ok(match effect {
            Effect::Read | Effect::Write => json!({"risultato": reply.brief, "dati": reply.data}),
            Effect::Propose => {
                let n = state.proposals.len() + 1;
                let out = json!({"proposta": n, "risultato": reply.brief});
                let p = Proposal { tool: tool.to_string(), args: args.clone(), brief: reply.brief, data: reply.data };
                state.sealed.push((p.clone(), number_origins(args, &state.sources)));
                state.proposals.push(p);
                out
            }
        })
    }

    fn tools(&self) -> Vec<String> {
        let mut names: Vec<String> = self.policy.names().map(str::to_string).collect();
        if self.state_enabled.load(Ordering::Relaxed) {
            names.push(STATE_FN.to_string());
            names.sort();
        }
        names
    }

    fn read_file(&self, path: &str) -> Result<String, HostError> {
        self.lock().vfs.read(path).map(str::to_string).map_err(|e| HostError::File(e.to_string()))
    }

    fn write_file(&self, path: &str, text: &str) -> Result<(), HostError> {
        let limits = self.limits;
        self.lock().vfs.write(path, text, &limits).map_err(|e| HostError::File(e.to_string()))
    }

    fn should_stop(&self) -> bool {
        (self.stop)()
    }

    fn fatal(&self) -> Option<HostError> {
        self.lock().fatal.clone()
    }
}
