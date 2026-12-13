//! Il server MCP: `cerca`, `firme`, `esegui` sopra il registro; l'indice va nelle istruzioni (è il
//! System del cliente). Errori dello strumento come `isError`, errori di protocollo come `ErrorData`.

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
use techne_core::{Effect, Executor, Gate, Lang, Limits, StopFn};

use crate::backend::RegistryBackend;
use crate::registry::{CommandTool, Registry, RegistryError, RegistryFile, Route};
use crate::tools::{self, CERCA, CercaArgs, DEFAULT_LIMIT, ESEGUI, EseguiArgs, FIRME, FirmeArgs};
use crate::upstream::Upstream;

#[derive(Debug, Clone)]
pub struct Options {
    pub lang: Lang,
    pub limits: Limits,
    /// Tempo massimo di un programma intero (le chiamate a strumenti comprese).
    pub timeout: Duration,
}

impl Default for Options {
    fn default() -> Self {
        // Rhai è la lingua con la precisione più alta misurata (handoff/codemode/MISURE.md, K0).
        Options { lang: Lang::Rhai, limits: Limits::default(), timeout: Duration::from_secs(30) }
    }
}

pub struct TechneMcp {
    commands: Vec<CommandTool>,
    upstreams: Arc<Vec<Upstream>>,
    registry: RwLock<Arc<Registry>>,
    opts: Options,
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

async fn build(commands: &[CommandTool], upstreams: &[Upstream]) -> Result<Registry, RegistryError> {
    let mut r = Registry::from_commands(commands.to_vec())?;
    for (i, u) in upstreams.iter().enumerate() {
        for spec in u.specs().await? {
            r.insert(spec, Route::Upstream(i))?;
        }
    }
    Ok(r)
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

impl TechneMcp {
    /// Avvia i server a monte del file e costruisce il registro.
    pub async fn open(file: RegistryFile, opts: Options) -> Result<Self, RegistryError> {
        let mut upstreams = Vec::new();
        for cfg in file.upstream {
            upstreams.push(Upstream::spawn(cfg).await?);
        }
        Self::with_upstreams(file.tools, upstreams, opts).await
    }

    pub async fn with_upstreams(commands: Vec<CommandTool>, upstreams: Vec<Upstream>, opts: Options) -> Result<Self, RegistryError> {
        let registry = build(&commands, &upstreams).await?;
        Ok(TechneMcp { commands, upstreams: Arc::new(upstreams), registry: RwLock::new(Arc::new(registry)), opts })
    }

    /// Il registro attuale, ricostruito se un server a monte ha cambiato la lista: indice e firme sono
    /// deterministici, quindi un registro uguale dà gli stessi byte.
    pub async fn registry(&self) -> Result<Arc<Registry>, RegistryError> {
        let changed = self.upstreams.iter().fold(false, |acc, u| u.take_changed() | acc);
        if changed {
            let fresh = Arc::new(build(&self.commands, &self.upstreams).await?);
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
        let hits = reg.search(&a.query, a.limit.unwrap_or(DEFAULT_LIMIT));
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
        let specs = reg.effective_specs();
        let mut out = Vec::new();
        for name in &a.nomi {
            match specs.iter().find(|s| &s.name == name) {
                Some(s) => out.push(techne_sigs::signature(lang, s)),
                None => return failure(format!("funzione «{name}» sconosciuta: cercala con {CERCA}")),
            }
        }
        ok(out.join("\n"), json!({"lingua": tools::lang_name(lang), "nomi": a.nomi}))
    }

    async fn esegui(&self, reg: Arc<Registry>, a: EseguiArgs) -> CallToolResult {
        let lang = match self.lang(a.lingua.as_deref()) {
            Ok(l) => l,
            Err(e) => return e,
        };
        let Some(exec) = executor(lang) else {
            return failure(format!("lingua «{}» non compilata in questo server", tools::lang_name(lang)));
        };
        let (upstreams, limits, timeout) = (self.upstreams.clone(), self.opts.limits, self.opts.timeout);
        let handle = tokio::runtime::Handle::current();
        let run = tokio::task::spawn_blocking(move || {
            let vfs = techne_sigs::module_vfs(lang, &reg.effective_specs());
            let policy = reg.policy();
            let deadline = Instant::now() + timeout;
            let stop: StopFn = Arc::new(move || Instant::now() >= deadline);
            let gate = Gate::new(Box::new(RegistryBackend::new(reg, upstreams, handle)), policy, vfs, limits, stop);
            exec.execute(&a.programma, &gate, &limits)
        })
        .await;
        match run {
            Ok(o) => {
                let text = tools::outcome_text(&o);
                let structured = serde_json::to_value(&o).unwrap_or(Value::Null);
                let mut r = if o.ok() { CallToolResult::success(vec![ContentBlock::text(text)]) } else { failure(text) };
                r.structured_content = Some(structured);
                r
            }
            Err(e) => failure(format!("esecuzione interrotta: {e}")),
        }
    }
}

impl ServerHandler for TechneMcp {
    fn get_info(&self) -> ServerConfig {
        let reg = self.registry.read().unwrap_or_else(|e| e.into_inner()).clone();
        let instructions = format!(
            "Code Mode: scrivi un programma breve che chiama queste funzioni ed eseguilo con {ESEGUI}; leggi prima le firme con {FIRME}, cerca altre funzioni con {CERCA}.\n\n{}",
            techne_sigs::index(reg.specs())
        );
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_instructions(instructions)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let reg = self.registry().await.map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        let effects: Vec<Effect> = reg.effective_specs().iter().map(|s| s.effect).collect();
        let lang = self.opts.lang;
        Ok(ListToolsResult::with_all_items(vec![tools::cerca(), tools::firme(lang), tools::esegui(lang, &effects)]))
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
            other => return Err(ErrorData::invalid_params(format!("strumento «{other}» inesistente: {CERCA}, {FIRME}, {ESEGUI}"), None)),
        };
        Ok(result.unwrap_or_else(|e| e).into())
    }
}
