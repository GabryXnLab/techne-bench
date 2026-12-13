use rmcp::ServiceExt;
use rmcp::model::{CallToolRequestParams, CallToolResult, ClientConfig};
use rmcp::service::RunningService;
use serde_json::Value;
use techne_mcp::TechneMcp;

pub type Client = RunningService<rmcp::RoleClient, ClientConfig>;

/// Server e client su un duplex, nel runtime multi-thread che il binario usa.
pub fn with_client(make: impl AsyncFnOnce() -> TechneMcp, f: impl AsyncFnOnce(Client)) {
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
    rt.block_on(async {
        let server = make().await;
        let (s, c) = tokio::io::duplex(1 << 16);
        tokio::spawn(async move {
            if let Ok(running) = server.serve(s).await {
                let _ = running.waiting().await;
            }
        });
        let client = ClientConfig::default().serve(c).await.unwrap();
        f(client).await;
    });
}

pub async fn call(client: &Client, tool: &str, args: Value) -> CallToolResult {
    let Value::Object(m) = args else { panic!("argomenti non oggetto") };
    client.call_tool(CallToolRequestParams::new(tool.to_string()).with_arguments(m)).await.unwrap()
}

pub fn text(r: &CallToolResult) -> String {
    r.content.iter().filter_map(|c| c.as_text()).map(|t| t.text.clone()).collect::<Vec<_>>().join("\n")
}
