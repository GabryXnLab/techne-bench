//! Un server MCP a monte come sorgente del registro: `readOnlyHint` solo se fidato, `isError` come
//! errore di strumento, `tools/list_changed` che rigenera indice e firme.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::{call, text, with_client};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorData, JsonObject, ListToolsResult,
    PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool, ToolAnnotations,
};
use rmcp::service::RequestContext;
use rmcp::{RoleServer, ServerHandler, ServiceExt};
use serde_json::json;
use techne_mcp::{Options, TechneMcp, Upstream, UpstreamConfig};

#[derive(Clone, Default)]
struct Monte {
    grown: Arc<AtomicBool>,
}

fn tool(name: &'static str, desc: &'static str, read_only: bool) -> Tool {
    Tool::new(name, desc, Arc::new(JsonObject::new())).with_annotations(ToolAnnotations::new().read_only(read_only))
}

impl ServerHandler for Monte {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().enable_tool_list_changed().build())
    }

    async fn list_tools(&self, _r: Option<PaginatedRequestParams>, _c: RequestContext<RoleServer>) -> Result<ListToolsResult, ErrorData> {
        let mut tools = vec![tool("leggi", "Legge un valore.", true), tool("cresci", "Aggiunge uno strumento.", false), tool("rotto", "Fallisce.", true)];
        if self.grown.load(Ordering::SeqCst) {
            tools.push(tool("nuovo", "Comparso dopo cresci.", true));
        }
        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(&self, r: CallToolRequestParams, c: RequestContext<RoleServer>) -> Result<CallToolResponse, ErrorData> {
        let result = match r.name.as_ref() {
            "leggi" => {
                let mut ok = CallToolResult::success(vec![ContentBlock::text("valore 3")]);
                ok.structured_content = Some(json!({"valore": 3}));
                ok
            }
            "cresci" => {
                self.grown.store(true, Ordering::SeqCst);
                let _ = c.peer.notify_tool_list_changed().await;
                CallToolResult::success(vec![ContentBlock::text("cresciuto")])
            }
            _ => CallToolResult::error(vec![ContentBlock::text("guasto a monte")]),
        };
        Ok(result.into())
    }
}

fn serve(trusted: bool, f: impl AsyncFnOnce(common::Client)) {
    let make = async move || {
        let (s, c) = tokio::io::duplex(1 << 16);
        tokio::spawn(async move {
            if let Ok(running) = Monte::default().serve(s).await {
                let _ = running.waiting().await;
            }
        });
        let cfg = UpstreamConfig { name: "monte".into(), command: vec![], module: Some("remoto".into()), trusted };
        let up = Upstream::connect(cfg, c).await.unwrap();
        TechneMcp::with_upstreams(vec![], vec![up], Options::default()).await.unwrap()
    };
    with_client(make, f);
}

#[test]
fn untrusted_upstream_tools_are_only_proposed() {
    serve(false, async |c| {
        let r = call(&c, "esegui", json!({"programma": "let r = leggi(#{}); print(r.proposta);"})).await;
        assert_ne!(r.is_error, Some(true), "{}", text(&r));
        assert!(text(&r).contains("[proposta 1] leggi"), "{}", text(&r));
        let tools = c.list_all_tools().await.unwrap();
        assert_eq!(tools[2].annotations.clone().unwrap().destructive_hint, Some(false));
    });
}

#[test]
fn trusted_upstream_reads_run_and_errors_stay_tool_errors() {
    serve(true, async |c| {
        let r = call(&c, "esegui", json!({"programma": "let r = leggi(#{}); print(r.dati.valore);"})).await;
        assert_eq!(text(&r).lines().next(), Some("3"), "{}", text(&r));
        let r = call(&c, "esegui", json!({"programma": "rotto(#{});"})).await;
        assert_eq!(r.is_error, Some(true));
        assert!(text(&r).contains("guasto a monte"), "{}", text(&r));
        let idx = c.peer_info().unwrap().instructions.clone().unwrap();
        assert!(idx.contains("# remoto\n- cresci: Aggiunge uno strumento.\n- leggi: Legge un valore."), "{idx}");
    });
}

#[test]
fn tool_list_changed_regenerates_the_registry() {
    serve(true, async |c| {
        assert_eq!(text(&call(&c, "cerca", json!({"query": "nuovo"})).await), "Nessuna funzione trovata.");
        let r = call(&c, "esegui", json!({"programma": "cresci(#{});"})).await;
        assert_ne!(r.is_error, Some(true), "{}", text(&r));
        // La notifica arriva in modo asincrono: qualche giro al più.
        let mut found = String::new();
        for _ in 0..50 {
            found = text(&call(&c, "cerca", json!({"query": "nuovo"})).await);
            if found.contains("nuovo") {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert_eq!(found, "- nuovo: Comparso dopo cresci.");
    });
}
