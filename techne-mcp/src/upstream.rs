//! Un server MCP a monte come sorgente di strumenti: i suoi `Tool` diventano [`ToolSpec`] (effetto dalle
//! annotazioni solo se fidato) e le chiamate passano dal suo `tools/call`.

use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rmcp::model::{CallToolRequestParams, CallToolResult, ClientConfig, ContentBlock, JsonObject};
use rmcp::service::{NotificationContext, RunningService};
use rmcp::transport::{IntoTransport, TokioChildProcess};
use rmcp::{ClientHandler, RoleClient, ServiceExt};
use serde_json::Value;
use techne_core::{BackendReply, ToolSpec};

use crate::registry::{RegistryError, UpstreamConfig, effect_from_hint};

/// Il client verso il server a monte: segna quando la sua lista di strumenti cambia, così indice e
/// firme si rigenerano alla richiesta successiva.
#[derive(Clone, Default)]
pub struct Watcher {
    changed: Arc<AtomicBool>,
}

impl ClientHandler for Watcher {
    fn get_info(&self) -> ClientConfig {
        ClientConfig::default()
    }

    fn on_tool_list_changed(&self, _context: NotificationContext<RoleClient>) -> impl Future<Output = ()> + Send + '_ {
        self.changed.store(true, Ordering::SeqCst);
        std::future::ready(())
    }
}

pub struct Upstream {
    pub config: UpstreamConfig,
    client: RunningService<RoleClient, Watcher>,
    changed: Arc<AtomicBool>,
}

impl Upstream {
    fn error(config: &UpstreamConfig, message: impl ToString) -> RegistryError {
        RegistryError::Upstream { name: config.name.clone(), message: message.to_string() }
    }

    /// Avvia il comando del server a monte e ci parla su stdio.
    pub async fn spawn(config: UpstreamConfig) -> Result<Self, RegistryError> {
        let Some((program, args)) = config.command.split_first() else {
            return Err(Self::error(&config, "comando vuoto"));
        };
        let mut cmd = tokio::process::Command::new(program);
        cmd.args(args);
        let transport = TokioChildProcess::new(cmd).map_err(|e| Self::error(&config, e))?;
        Self::connect(config, transport).await
    }

    pub async fn connect<T, E, A>(config: UpstreamConfig, transport: T) -> Result<Self, RegistryError>
    where
        T: IntoTransport<RoleClient, E, A>,
        E: std::error::Error + Send + Sync + 'static,
    {
        let watcher = Watcher::default();
        let changed = watcher.changed.clone();
        let client = watcher.serve(transport).await.map_err(|e| Self::error(&config, e))?;
        Ok(Upstream { config, client, changed })
    }

    /// Vero una volta dopo ogni `notifications/tools/list_changed`.
    pub fn take_changed(&self) -> bool {
        self.changed.swap(false, Ordering::SeqCst)
    }

    pub async fn specs(&self) -> Result<Vec<ToolSpec>, RegistryError> {
        let tools = self.client.list_all_tools().await.map_err(|e| Self::error(&self.config, e))?;
        let module = self.config.module.clone().unwrap_or_else(|| self.config.name.clone());
        Ok(tools
            .into_iter()
            .map(|t| {
                let hints = t.annotations.as_ref();
                let (effect, trust) = effect_from_hint(hints.and_then(|a| a.read_only_hint), self.config.trusted);
                let mut s = ToolSpec::read(t.name.to_string(), module.clone(), t.description.as_deref().unwrap_or(""), object(&t.input_schema))
                    .with_effect(effect, trust);
                s.output_schema = t.output_schema.as_deref().map(object);
                s.idempotent = self.config.trusted && hints.and_then(|a| a.idempotent_hint) == Some(true);
                s
            })
            .collect())
    }

    pub async fn call(&self, tool: &str, args: &Value) -> BackendReply {
        let mut params = CallToolRequestParams::new(tool.to_string());
        if let Value::Object(m) = args {
            params = params.with_arguments(m.clone());
        }
        match self.client.call_tool(params).await {
            Ok(r) => reply(r),
            // Errore di protocollo o di trasporto, distinto dall'`isError` dello strumento.
            Err(e) => BackendReply::err(format!("server a monte «{}»: {e}", self.config.name), None),
        }
    }
}

fn object(m: &JsonObject) -> Value {
    Value::Object(m.clone())
}

fn reply(r: CallToolResult) -> BackendReply {
    let text: Vec<&str> = r.content.iter().filter_map(ContentBlock::as_text).map(|t| t.text.as_str()).collect();
    let text = text.join("\n");
    if r.is_error == Some(true) {
        return BackendReply::err(if text.is_empty() { "errore dello strumento".into() } else { text }, None);
    }
    let data = r.structured_content.unwrap_or_else(|| serde_json::from_str(&text).unwrap_or(Value::Null));
    BackendReply::ok(text, data)
}
