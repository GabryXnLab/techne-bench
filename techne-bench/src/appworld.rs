//! Adattatore AppWorld (K3.8, facoltativo): traduce le API documentate dal ponte (`scripts/appworld/ponte.py`)
//! in `ToolSpec` e le chiamate del banco in richieste al ponte. Nessuna I/O qui: il trasporto è il tratto
//! [`Bridge`], implementato via HTTP solo con la feature `appworld`. L'oracolo è il test di stato di AppWorld.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};
use techne_core::{BackendReply, Effect, EffectTrust, ToolBackend, ToolSpec};

use crate::task::{Oracle, Task};

/// Famiglia dei compiti AppWorld nelle tabelle.
pub const FAMILY: &str = "W";

/// Cosa serve dal ponte durante un compito.
pub trait Bridge: Send {
    /// Esegue `app.api(**args)` nella sessione; `Err` = l'API ha risposto con un errore.
    fn call(&mut self, session: &str, app: &str, api: &str, args: &Value) -> Result<Value, String>;
}

/// Strumento → (app, api).
pub type Routes = BTreeMap<String, (String, String)>;

/// Nome dello strumento: `<app>_<api>` (i nomi di AppWorld hanno underscore, quindi la rotta si tiene in una tabella).
pub fn tool_name(app: &str, api: &str) -> String {
    format!("{app}_{api}")
}

fn json_type(t: &str) -> Value {
    let one = |t: &str| match t.trim() {
        "integer" => json!({"type": "integer"}),
        "number" => json!({"type": "number"}),
        "boolean" => json!({"type": "boolean"}),
        "string" => json!({"type": "string"}),
        x if x.starts_with("array") => json!({"type": "array", "items": {}}),
        x if x.starts_with("object") => json!({"type": "object"}),
        _ => json!({}),
    };
    let parts: Vec<Value> = t.split('|').map(one).collect();
    if parts.len() == 1 { parts.into_iter().next().unwrap_or_else(|| json!({})) } else { json!({"anyOf": parts}) }
}

/// Una voce di `api_docs` di AppWorld come strumento; `None` se mancano app o nome.
pub fn tool_spec(doc: &Value) -> Option<(ToolSpec, (String, String))> {
    let app = doc["app_name"].as_str()?;
    let api = doc["api_name"].as_str()?;
    let mut props = Map::new();
    let mut required = Vec::new();
    for p in doc["parameters"].as_array().into_iter().flatten() {
        let name = p["name"].as_str()?;
        let mut schema = json_type(p["type"].as_str().unwrap_or("string"));
        let mut text = p["description"].as_str().unwrap_or("").to_string();
        for c in p["constraints"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            text.push_str(&format!(" ({c})"));
        }
        if !p["default"].is_null() {
            text.push_str(&format!(" [default {}]", p["default"]));
        }
        schema["description"] = Value::String(text);
        props.insert(name.to_string(), schema);
        if p["required"].as_bool().unwrap_or(false) {
            required.push(Value::String(name.to_string()));
        }
    }
    let input = json!({"type": "object", "properties": props, "required": required});
    let mut spec = ToolSpec::read(tool_name(app, api), app, doc["description"].as_str().unwrap_or(""), input);
    if doc["method"].as_str() != Some("GET") {
        spec = spec.with_effect(Effect::Write, EffectTrust::Verified);
    }
    spec.output_schema = doc["response_schemas"].get("success").filter(|v| !v.is_null()).map(techne_sigs::schema_of_sample);
    Some((spec, (app.to_string(), api.to_string())))
}

/// Compito dal JSON di `/apri` del ponte, più la tabella strumento → (app, api).
pub fn task_from_open(id: &str, open: &Value) -> Option<(Task, Routes)> {
    let mut catalog = Vec::new();
    let mut routes = BTreeMap::new();
    for doc in open["api"].as_array()? {
        let (spec, route) = tool_spec(doc)?;
        routes.insert(spec.name.clone(), route);
        catalog.push(spec);
    }
    let s = &open["supervisore"];
    let field = |k: &str| s[k].as_str().unwrap_or("");
    let user = format!(
        "Sei l'assistente di {} {} (email {}, telefono {}). Le password degli account delle app si leggono con `supervisor_show_account_passwords`; \
         per usare un'app serve prima il suo login (username = email) e poi `access_token` nelle chiamate. Le liste sono paginate: scorri le pagine. \
         Quando hai finito chiama `supervisor_complete_task`: se il compito è una domanda passa in `answer` solo il valore richiesto (numero, nome, \
         elenco separato da virgole, senza frasi); se è un'azione non passare `answer`.\n\nCompito: {}",
        field("nome"),
        field("cognome"),
        field("email"),
        field("telefono"),
        open["istruzione"].as_str()?
    );
    let task = Task {
        id: id.to_string(),
        family: FAMILY.into(),
        split: Default::default(),
        catalog,
        user,
        state: Value::Null,
        backend: BTreeMap::new(),
        oracle: Oracle::default(),
        solution: Vec::new(),
        answer: String::new(),
    };
    Some((task, routes))
}

/// Il backend di un compito: ogni chiamata passa dal ponte nella sua sessione.
pub struct AppWorldBackend<B: Bridge> {
    bridge: Arc<Mutex<B>>,
    session: String,
    routes: Routes,
}

impl<B: Bridge> AppWorldBackend<B> {
    pub fn new(bridge: Arc<Mutex<B>>, session: String, routes: Routes) -> Self {
        AppWorldBackend { bridge, session, routes }
    }
}

impl<B: Bridge> ToolBackend for AppWorldBackend<B> {
    fn call(&mut self, tool: &str, args: &Value) -> BackendReply {
        let Some((app, api)) = self.routes.get(tool) else {
            return BackendReply::err(format!("«{tool}» non esiste"), None);
        };
        match self.bridge.lock().unwrap_or_else(|e| e.into_inner()).call(&self.session, app, api, args) {
            Ok(data) => BackendReply::ok(data.to_string(), data),
            Err(e) => BackendReply::err(e, None),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Value {
        json!({
            "istruzione": "How many songs are in my queue?",
            "supervisore": {"nome": "Glenn", "cognome": "Burton", "email": "g@x.com", "telefono": "1"},
            "api": [
                {"app_name": "spotify", "api_name": "show_song", "method": "GET", "description": "Get details of a song.",
                 "parameters": [{"name": "song_id", "type": "integer", "required": true, "description": "The id.", "default": null, "constraints": []}],
                 "response_schemas": {"success": {"song_id": 1, "title": "string"}, "failure": {"message": "string"}}},
                {"app_name": "supervisor", "api_name": "complete_task", "method": "POST", "description": "Mark the task complete.",
                 "parameters": [
                    {"name": "answer", "type": "number | integer | string", "required": false, "description": "The answer.", "default": null, "constraints": []},
                    {"name": "status", "type": "string", "required": false, "description": "Status.", "default": "success", "constraints": ["value in ['success', 'fail']"]}],
                 "response_schemas": {"success": {"message": "string"}}}
            ]
        })
    }

    #[test]
    fn maps_apis_to_tool_specs() {
        let (task, routes) = task_from_open("t_1", &fixture()).unwrap();
        assert_eq!(task.validate(), Ok(()));
        assert_eq!(routes["spotify_show_song"], ("spotify".to_string(), "show_song".to_string()));
        let s = &task.catalog[0];
        assert_eq!((s.name.as_str(), s.module.as_str(), s.effect), ("spotify_show_song", "spotify", Effect::Read));
        assert_eq!(s.input_schema["required"], json!(["song_id"]));
        assert_eq!(s.input_schema["properties"]["song_id"]["type"], "integer");
        assert!(s.output_schema.is_some());
        let c = &task.catalog[1];
        assert_eq!(c.effect, Effect::Write);
        assert_eq!(c.input_schema["required"], json!([]));
        assert_eq!(c.input_schema["properties"]["answer"]["anyOf"].as_array().unwrap().len(), 3);
        let status = c.input_schema["properties"]["status"]["description"].as_str().unwrap();
        assert!(status.contains("value in ['success', 'fail']") && status.contains("default"));
        assert!(task.user.contains("Glenn Burton") && task.user.ends_with("How many songs are in my queue?"));
    }

    struct Fake(Vec<(String, String, Value)>);
    impl Bridge for Fake {
        fn call(&mut self, session: &str, app: &str, api: &str, args: &Value) -> Result<Value, String> {
            self.0.push((format!("{session}/{app}.{api}"), String::new(), args.clone()));
            if args["song_id"] == 1 { Ok(json!({"title": "x"})) } else { Err("Exception: no such song".into()) }
        }
    }

    #[test]
    fn backend_routes_calls_and_errors() {
        let (_, routes) = task_from_open("t_1", &fixture()).unwrap();
        let bridge = Arc::new(Mutex::new(Fake(Vec::new())));
        let mut b = AppWorldBackend::new(bridge.clone(), "s9".into(), routes);
        let ok = b.call("spotify_show_song", &json!({"song_id": 1}));
        assert!(ok.ok && ok.data["title"] == "x");
        let err = b.call("spotify_show_song", &json!({"song_id": 2}));
        assert_eq!(err.error.as_deref(), Some("Exception: no such song"));
        assert!(!b.call("nope", &json!({})).ok);
        assert_eq!(bridge.lock().unwrap().0[0].0, "s9/spotify.show_song");
    }
}
