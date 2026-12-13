//! I tre strumenti esposti al cliente MCP e il testo dei loro esiti.

use std::sync::Arc;

use rmcp::model::{JsonObject, Tool, ToolAnnotations};
use serde::Deserialize;
use serde_json::{Value, json};
use techne_core::{Effect, Lang, RunOutcome};

pub const CERCA: &str = "cerca";
pub const FIRME: &str = "firme";
pub const ESEGUI: &str = "esegui";

pub const DEFAULT_LIMIT: usize = 20;

#[derive(Deserialize)]
pub struct CercaArgs {
    #[serde(default)]
    pub query: String,
    pub limit: Option<usize>,
}

#[derive(Deserialize)]
pub struct FirmeArgs {
    pub nomi: Vec<String>,
    pub lingua: Option<String>,
}

#[derive(Deserialize)]
pub struct EseguiArgs {
    pub programma: String,
    pub lingua: Option<String>,
}

pub fn parse_lang(s: &str) -> Option<Lang> {
    match s.to_ascii_lowercase().as_str() {
        "rhai" => Some(Lang::Rhai),
        "typescript" | "ts" => Some(Lang::TypeScript),
        "python" | "py" => Some(Lang::Python),
        _ => None,
    }
}

pub fn lang_name(l: Lang) -> &'static str {
    match l {
        Lang::Rhai => "rhai",
        Lang::TypeScript => "typescript",
        Lang::Python => "python",
    }
}

fn object(v: Value) -> Arc<JsonObject> {
    match v {
        Value::Object(m) => Arc::new(m),
        _ => Arc::new(JsonObject::new()),
    }
}

fn lang_schema(default: Lang) -> Value {
    json!({"type": "string", "enum": ["rhai", "typescript", "python"], "description": format!("Lingua (default {})", lang_name(default))})
}

pub fn cerca() -> Tool {
    Tool::new(
        CERCA,
        "Cerca fra le funzioni chiamabili da un programma: nome, modulo e prima frase della descrizione, dal più pertinente. Query vuota = l'indice intero.",
        object(json!({
            "type": "object",
            "properties": {
                "query": {"type": "string", "description": "Parole da cercare in nome, modulo e descrizione"},
                "limit": {"type": "integer", "minimum": 1, "description": format!("Numero massimo di risultati (default {DEFAULT_LIMIT})")}
            }
        })),
    )
    .with_annotations(ToolAnnotations::new().read_only(true).idempotent(true).open_world(false))
}

pub fn firme(default: Lang) -> Tool {
    Tool::new(
        FIRME,
        "Firme complete delle funzioni nominate nella lingua del programma: argomenti con tipi e descrizioni, cosa restituiscono. Da leggere prima di scrivere il programma.",
        object(json!({
            "type": "object",
            "properties": {
                "nomi": {"type": "array", "items": {"type": "string"}, "description": "Nomi delle funzioni (da cerca)"},
                "lingua": lang_schema(default)
            },
            "required": ["nomi"]
        })),
    )
    .with_annotations(ToolAnnotations::new().read_only(true).idempotent(true).open_world(false))
}

/// `effects` = effetti che il gate applicherà: l'annotazione dice al cliente se un programma può scrivere.
pub fn esegui(default: Lang, effects: &[Effect]) -> Tool {
    let writes = effects.contains(&Effect::Write);
    let read_only = effects.iter().all(|e| *e == Effect::Read);
    Tool::new(
        ESEGUI,
        "Esegue un programma breve che chiama le funzioni dell'indice (una funzione globale per strumento, argomenti in un oggetto, esito {risultato, dati}) in una sandbox senza rete né file veri. Restituisce ciò che stampa, il valore finale, le chiamate fatte e le proposte da approvare.",
        object(json!({
            "type": "object",
            "properties": {
                "programma": {"type": "string", "description": "Il codice del programma"},
                "lingua": lang_schema(default)
            },
            "required": ["programma"]
        })),
    )
    .with_annotations(ToolAnnotations::new().read_only(read_only).destructive(writes).idempotent(false).open_world(true))
}

/// L'esito come lo legge il modello: stampa, valore, errore con suggerimento, proposte, non verificati.
pub fn outcome_text(o: &RunOutcome) -> String {
    let mut out = o.stdout.clone();
    let mut line = |s: String| {
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&s);
    };
    if o.truncated > 0 {
        line(format!("[uscita troncata: {} byte in meno]", o.truncated));
    }
    if let Some(v) = &o.value {
        line(format!("[valore] {v}"));
    }
    if let Some(e) = &o.error {
        let at = e.line.map(|l| format!(" alla riga {l}")).unwrap_or_default();
        let hint = e.hint.as_deref().map(|h| format!(" — {h}")).unwrap_or_default();
        line(format!("[errore {:?}{at}] {}{hint}", e.kind, e.message));
    }
    for (i, p) in o.proposals.iter().enumerate() {
        line(format!("[proposta {}] {} {} — da approvare", i + 1, p.tool, p.args));
    }
    if !o.unverified.is_empty() {
        let nums: Vec<&str> = o.unverified.iter().map(|u| u.text.as_str()).collect();
        line(format!("[non verificati: calcolati dal programma, non da uno strumento] {}", nums.join(", ")));
    }
    if out.is_empty() {
        out.push_str("(nessuna uscita)");
    }
    out
}
