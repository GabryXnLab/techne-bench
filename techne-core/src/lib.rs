//! techne (D48): Code Mode come libreria. Invece di vedere gli schemi di tutti gli strumenti, l'agente
//! legge un indice di una riga per strumento e le firme dei soli moduli che gli servono, scrive un
//! programma breve e lo esegue in sandbox; torna solo l'output filtrato.
//!
//! Il nucleo è puro: niente orologio (lo stop a tempo lo dà chi chiama con [`StopFn`]), niente fs (il
//! file system è [`Vfs`], effimero), niente registro (il ponte è [`ToolBackend`], che implementa il
//! cliente). Ogni lingua è un [`ScriptRuntime`]; [`run_program`] aggiunge ciò che vale per tutte:
//! tracce, proposte, provenienza dei numeri, stdout troncato, suggerimenti sugli errori. Niente qui
//! conosce il cliente: i suoi concetti (famiglie, scritture come proposte, numeri verificati) arrivano
//! come campi generici di [`ToolSpec`].

mod access;
mod catalog;
mod domain;
mod escalation;
mod gate;
#[cfg(test)]
mod guard_tests;
mod matcher;
mod proposal;
mod run;
mod schema;
mod shape;
mod spec;
#[cfg(any(test, feature = "testkit"))]
pub mod testkit;
#[cfg(test)]
mod tests;
mod unverified;
mod vfs;
mod workspace;
#[cfg(test)]
mod workspace_tests;
#[cfg(test)]
mod notes_tests;

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub use access::{Access, Meter, MeterState, NowFn, Usage};
pub use catalog::{coverage_gaps, description_gaps};
pub use domain::{ArgMatch, ArgRule, Decision, DenyRule, DomainPolicy, Level, RateLimits, Scope};
pub use escalation::{Escalation, EscalationState};
pub use gate::{BackendReply, CallTrace, Gate, Policy, Proposal, STATE_FN, TRACE_BRIEF, ToolBackend};
pub use matcher::Matcher;
pub use proposal::{NumberOrigin, NumberSource, SealedProposal};
pub use run::run_program;
pub use shape::{DEFAULT_MAX_RESULT_BYTES, Shaped, shape_for_model};
pub use spec::{Effect, EffectTrust, Example, ToolSpec, canonical_json};
pub use unverified::{SMALL_INT, Token, Unverified, collect_numbers, find_unverified, matches as token_matches, tokens};
pub use vfs::{MODULES_DIR, Vfs, VfsError, WORK_DIR};
pub use workspace::{Annotated, CARD_NOTE_TOKENS, CARD_NOTES, NOTE_MAX_CHARS, NewNote, Note, NoteError, NoteKind, NoteOrigin, NotePolicy, NoteState, NoteUsage, approx_tokens, kind_str, note_ref};
pub use workspace::{Dependency, Drafted, FnState, FnUsage, PairedEval, WorkFunction, Workspace, WorkspaceError, WorkspaceStore, fingerprint, spec_fingerprint};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    Rhai,
    Python,
    TypeScript,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::Rhai, Lang::Python, Lang::TypeScript];

    /// Nome della lingua come lo legge il modello.
    pub fn name(self) -> &'static str {
        match self {
            Lang::Rhai => "rhai",
            Lang::Python => "python",
            Lang::TypeScript => "typescript",
        }
    }

    /// Estensione dei moduli di firme nel [`Vfs`].
    pub fn extension(self) -> &'static str {
        match self {
            Lang::Rhai => "rhai",
            Lang::Python => "pyi",
            Lang::TypeScript => "d.ts",
        }
    }
}

/// Chi chiama decide quando fermare (scadenza, annulla dell'utente): il core non ha orologio.
pub type StopFn = Arc<dyn Fn() -> bool + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Chiamate a strumenti per esecuzione (FASE-CM: 30).
    pub max_calls: u32,
    /// Byte di argomenti ed esiti di tutte le chiamate di un'esecuzione, scritti in JSON: il numero di
    /// chiamate non limita ciò che si accumula in tracce, proposte e provenienza.
    pub max_call_bytes: usize,
    /// Byte di stdout restituiti al modello; il resto si tronca con un avviso.
    pub max_stdout: usize,
    /// Operazioni dell'interprete (istruzioni, passi): ogni runtime lo mappa sul suo contatore.
    pub max_operations: u64,
    pub max_memory: usize,
    pub max_call_depth: usize,
    /// Dimensione di un file in `/lavoro/` e numero di file.
    pub max_file_bytes: usize,
    pub max_files: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            max_calls: 30,
            max_call_bytes: 32 << 20,
            max_stdout: 4000,
            max_operations: 2_000_000,
            max_memory: 32 << 20,
            max_call_depth: 64,
            max_file_bytes: 64 << 10,
            max_files: 16,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    Syntax,
    Runtime,
    /// Uno strumento fuori dalla whitelist del ruolo o inesistente.
    ToolNotAllowed,
    /// Lo strumento esiste ma ha risposto con un errore che lo script non ha gestito.
    Tool,
    TooManyCalls,
    TimedOut,
    /// Operazioni, memoria, profondità, file.
    Limit,
    /// Costrutto della lingua che la sandbox non offre (import, I/O, eval).
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScriptError {
    pub kind: ErrorKind,
    pub message: String,
    /// 1-based, nel programma come scritto dal modello.
    pub line: Option<u32>,
    /// Come correggere: un modello debole lo segue meglio del solo messaggio.
    pub hint: Option<String>,
}

impl ScriptError {
    pub fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        ScriptError { kind, message: message.into(), line: None, hint: None }
    }

    pub fn at(mut self, line: u32) -> Self {
        self.line = Some(line);
        self
    }
}

/// Errore che il ponte restituisce allo script: il runtime lo solleva come eccezione della sua lingua
/// (catturabile), salvo i casi che [`HostError::is_fatal`] dice di propagare comunque.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum HostError {
    #[error("strumento «{0}» non disponibile in questo ruolo")]
    NotAllowed(String),
    #[error("superato il tetto di {0} chiamate a strumenti")]
    TooManyCalls(u32),
    #[error("superato il tetto di {0} byte fra argomenti ed esiti delle chiamate")]
    TooManyBytes(usize),
    #[error("{0}")]
    Tool(String),
    #[error("file: {0}")]
    File(String),
    #[error("esecuzione interrotta")]
    Stopped,
}

impl HostError {
    /// Un permesso violato, il tetto e lo stop chiudono l'esecuzione anche se lo script li cattura.
    pub fn is_fatal(&self) -> bool {
        matches!(
            self,
            HostError::NotAllowed(_) | HostError::TooManyCalls(_) | HostError::TooManyBytes(_) | HostError::Stopped
        )
    }

    pub fn kind(&self) -> ErrorKind {
        match self {
            HostError::NotAllowed(_) => ErrorKind::ToolNotAllowed,
            HostError::TooManyCalls(_) => ErrorKind::TooManyCalls,
            HostError::Tool(_) => ErrorKind::Tool,
            HostError::File(_) | HostError::TooManyBytes(_) => ErrorKind::Limit,
            HostError::Stopped => ErrorKind::TimedOut,
        }
    }
}

/// Ciò che un runtime vede del mondo. Le funzioni globali di ogni lingua (una per strumento, più
/// `leggi_file`/`scrivi_file`) passano tutte da qui. `&self` e `Send + Sync`: gli interpreti (Rhai)
/// vogliono chiusure `'static` condivise.
pub trait HostApi: Send + Sync {
    /// Esito come `{"risultato": <brief>, "dati": <payload o null>}`, o per una proposta
    /// `{"proposta": <n>, "risultato": <brief>}`.
    fn call(&self, tool: &str, args: &Value) -> Result<Value, HostError>;
    /// Nomi degli strumenti chiamabili, ordinati: il runtime li lega come funzioni globali.
    fn tools(&self) -> Vec<String>;
    fn read_file(&self, path: &str) -> Result<String, HostError>;
    fn write_file(&self, path: &str, text: &str) -> Result<(), HostError>;
    /// Da interrogare ogni qualche centinaio di operazioni.
    fn should_stop(&self) -> bool;
    /// Un errore fatale del ponte già avvenuto (anche se lo script l'ha catturato): prevale
    /// sull'errore del runtime.
    fn fatal(&self) -> Option<HostError>;
}

/// Esito grezzo di un runtime, prima di [`run_program`].
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawRun {
    /// Tutto ciò che lo script ha stampato (`print`, `console.log`), non troncato.
    pub stdout: String,
    /// Valore dell'ultima espressione o di `return`, se la lingua ne ha uno e non è nullo.
    pub value: Option<Value>,
    pub error: Option<ScriptError>,
}

pub trait ScriptRuntime: Send + Sync {
    fn lang(&self) -> Lang;
    fn run(&self, program: &str, host: Arc<dyn HostApi>, limits: &Limits) -> RawRun;
}

/// Ciò che torna al modello e alla UI del cliente (tracce, proposte, numeri senza provenienza).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunOutcome {
    pub lang: Lang,
    pub stdout: String,
    /// Byte di stdout tolti dal troncamento (0 = completo).
    pub truncated: usize,
    pub value: Option<Value>,
    pub calls: Vec<CallTrace>,
    pub proposals: Vec<Proposal>,
    /// Numeri nell'output che nessun esito di uno strumento ha prodotto: il cliente li mostra come non verificati.
    pub unverified: Vec<Unverified>,
    /// Correzioni sicure applicate al programma prima di eseguirlo (K4.2): il modello le vede con l'output.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fixes: Vec<String>,
    pub error: Option<ScriptError>,
}

impl RunOutcome {
    pub fn ok(&self) -> bool {
        self.error.is_none()
    }
}

/// Ciò che il cliente vede di un esecutore: un programma e un gate in, un [`RunOutcome`] out. Ogni
/// [`ScriptRuntime`] lo è già attraverso [`run_program`]; un esecutore dell'IR (K2.5) lo implementa
/// direttamente e passa la stessa suite di conformità ([`testkit::conformance`]).
pub trait Executor: Send + Sync {
    fn lang(&self) -> Lang;
    fn execute(&self, program: &str, gate: &Arc<Gate>, limits: &Limits) -> RunOutcome;
}

impl<T: ScriptRuntime> Executor for T {
    fn lang(&self) -> Lang {
        ScriptRuntime::lang(self)
    }

    fn execute(&self, program: &str, gate: &Arc<Gate>, limits: &Limits) -> RunOutcome {
        run_program(self, program, gate, limits)
    }
}
