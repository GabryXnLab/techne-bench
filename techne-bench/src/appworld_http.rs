//! Trasporto HTTP verso il ponte AppWorld (feature `appworld`).

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

use crate::appworld::Bridge;

pub struct HttpBridge {
    base: String,
    client: reqwest::blocking::Client,
}

impl HttpBridge {
    pub fn new(base: &str) -> Result<Self> {
        let client = reqwest::blocking::Client::builder().timeout(std::time::Duration::from_secs(120)).build()?;
        Ok(HttpBridge { base: base.trim_end_matches('/').to_string(), client })
    }

    fn post(&self, path: &str, body: &Value) -> Result<Value> {
        let r = self.client.post(format!("{}{path}", self.base)).json(body).send().with_context(|| format!("ponte {path}"))?;
        let status = r.status();
        let v: Value = r.json().with_context(|| format!("ponte {path}: risposta non JSON"))?;
        if !status.is_success() {
            bail!("ponte {path}: {}", v["errore"]);
        }
        Ok(v)
    }

    pub fn task_ids(&self, split: &str) -> Result<Vec<String>> {
        let v: Value = self.client.get(format!("{}/compiti?split={split}", self.base)).send()?.json()?;
        Ok(v["ids"].as_array().context("ids mancanti")?.iter().filter_map(|i| i.as_str().map(String::from)).collect())
    }

    pub fn open(&self, id: &str, all_apps: bool) -> Result<Value> {
        self.post("/apri", &json!({"id": id, "tutte": all_apps}))
    }

    /// Oracolo di AppWorld: `(successo, requisiti falliti)`; chiude la sessione.
    pub fn evaluate(&self, session: &str) -> Result<(bool, Vec<String>)> {
        let v = self.post("/valuta", &json!({"sessione": session}))?;
        let failed = v["falliti"].as_array().into_iter().flatten().filter_map(|f| f.as_str().map(String::from)).collect();
        Ok((v["successo"].as_bool().unwrap_or(false), failed))
    }
}

impl Bridge for HttpBridge {
    fn call(&mut self, session: &str, app: &str, api: &str, args: &Value) -> Result<Value, String> {
        let r = self.post("/chiama", &json!({"sessione": session, "app": app, "api": api, "args": args})).map_err(|e| e.to_string())?;
        if r["ok"].as_bool() == Some(true) { Ok(r["dati"].clone()) } else { Err(r["errore"].as_str().unwrap_or("errore").to_string()) }
    }
}
