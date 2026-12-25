//! Il registro letto da `tools.json`: strumenti come comandi esterni e server MCP a monte, tutti
//! ridotti a [`ToolSpec`] generici. Un nome compare una volta sola: indice e firme devono essere univoci.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use techne_core::{Effect, EffectTrust, Policy, ToolSpec};

#[derive(Debug, thiserror::Error)]
pub enum RegistryError {
    #[error("lettura di {path}: {source}")]
    Io { path: String, source: std::io::Error },
    #[error("tools.json non valido: {0}")]
    Json(#[from] serde_json::Error),
    #[error("strumento «{0}» definito due volte")]
    Duplicate(String),
    #[error("strumento «{0}» senza comando")]
    EmptyCommand(String),
    #[error("server a monte «{name}»: {message}")]
    Upstream { name: String, message: String },
    #[error(transparent)]
    Jobs(#[from] crate::jobs::JobsError),
}

/// Uno strumento eseguito come processo: gli argomenti arrivano su stdin come JSON, lo stdout è
/// l'esito (se è JSON anche `dati`), un codice d'uscita diverso da 0 è un errore dello strumento con lo stderr.
#[derive(Debug, Clone, Deserialize)]
pub struct CommandTool {
    #[serde(flatten)]
    pub spec: ToolSpec,
    pub command: Vec<String>,
    #[serde(default = "default_timeout_ms")]
    pub timeout_ms: u64,
}

fn default_timeout_ms() -> u64 {
    10_000
}

/// Un server MCP a monte (stdio) i cui strumenti entrano nel registro.
#[derive(Debug, Clone, Deserialize)]
pub struct UpstreamConfig {
    pub name: String,
    pub command: Vec<String>,
    /// Modulo delle sue funzioni nell'indice; se manca, `name`.
    #[serde(default)]
    pub module: Option<String>,
    /// Solo per un server fidato `readOnlyHint` vale come [`Effect::Read`] verificato; altrimenti ogni
    /// suo strumento è uno scrittore dichiarato, quindi una proposta (le annotazioni MCP sono suggerimenti).
    #[serde(default)]
    pub trusted: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct RegistryFile {
    #[serde(default)]
    pub tools: Vec<CommandTool>,
    #[serde(default)]
    pub upstream: Vec<UpstreamConfig>,
}

impl RegistryFile {
    pub fn load(path: &Path) -> Result<Self, RegistryError> {
        let text = std::fs::read_to_string(path).map_err(|source| RegistryError::Io { path: path.display().to_string(), source })?;
        Ok(serde_json::from_str(&text)?)
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Route {
    Command(Box<CommandTool>),
    /// Indice del server a monte in [`RegistryFile::upstream`].
    Upstream(usize),
}

/// Strumenti ordinati per nome con la via per eseguirli.
#[derive(Debug, Clone, Default)]
pub struct Registry {
    specs: Vec<ToolSpec>,
    routes: BTreeMap<String, Route>,
}

impl Registry {
    pub fn from_commands(tools: Vec<CommandTool>) -> Result<Self, RegistryError> {
        let mut r = Registry::default();
        for t in tools {
            if t.command.is_empty() {
                return Err(RegistryError::EmptyCommand(t.spec.name));
            }
            r.insert(t.spec.clone(), Route::Command(Box::new(t)))?;
        }
        Ok(r)
    }

    pub(crate) fn insert(&mut self, spec: ToolSpec, route: Route) -> Result<(), RegistryError> {
        if self.routes.contains_key(&spec.name) {
            return Err(RegistryError::Duplicate(spec.name));
        }
        self.routes.insert(spec.name.clone(), route);
        let at = self.specs.partition_point(|s| s.name < spec.name);
        self.specs.insert(at, spec);
        Ok(())
    }

    pub fn specs(&self) -> &[ToolSpec] {
        &self.specs
    }

    pub fn get(&self, name: &str) -> Option<&ToolSpec> {
        self.specs.binary_search_by(|s| s.name.as_str().cmp(name)).ok().map(|i| &self.specs[i])
    }

    pub(crate) fn route(&self, name: &str) -> Option<&Route> {
        self.routes.get(name)
    }

    pub fn policy(&self) -> Policy {
        Policy::from_specs(&self.specs)
    }

    /// Le spec con l'effetto che il gate applicherà davvero: le firme dicono «proposta» a uno
    /// scrittore solo dichiarato.
    pub fn effective_specs(&self) -> Vec<ToolSpec> {
        let policy = self.policy();
        self.specs
            .iter()
            .map(|s| {
                let mut s = s.clone();
                s.effect = policy.effect(&s.name).unwrap_or(s.effect);
                s
            })
            .collect()
    }

    /// Strumenti pertinenti a `query` per BM25 sui campi dello strumento (`techne_sigs::CatalogIndex`),
    /// dal più pertinente; a pari punteggio per nome. Query vuota = tutti, in ordine di nome.
    pub fn search(&self, query: &str, limit: usize) -> Vec<&ToolSpec> {
        if techne_sigs::tokenize(query).is_empty() {
            return self.specs.iter().take(limit).collect();
        }
        let hits = techne_sigs::CatalogIndex::new(&self.specs).search(query, limit);
        hits.iter().filter_map(|(name, _)| self.get(name)).collect()
    }
}

/// Da un'annotazione MCP all'effetto: `readOnlyHint` conta solo per un server fidato.
pub(crate) fn effect_from_hint(read_only_hint: Option<bool>, trusted: bool) -> (Effect, EffectTrust) {
    match (read_only_hint, trusted) {
        (Some(true), true) => (Effect::Read, EffectTrust::Verified),
        (_, true) => (Effect::Write, EffectTrust::Verified),
        (_, false) => (Effect::Write, EffectTrust::Declared),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn tool(name: &str, module: &str, desc: &str) -> CommandTool {
        CommandTool { spec: ToolSpec::read(name, module, desc, json!({"type": "object"})), command: vec!["cat".into()], timeout_ms: 1000 }
    }

    #[test]
    fn file_format_flattens_spec_and_defaults_timeout() {
        let f: RegistryFile = serde_json::from_value(json!({"tools": [
            {"name": "eco", "module": "prova", "description": "Ripete.", "input_schema": {}, "effect": "read", "command": ["cat"]}
        ]}))
        .unwrap();
        assert_eq!(f.tools[0].spec, ToolSpec::read("eco", "prova", "Ripete.", json!({})));
        assert_eq!(f.tools[0].timeout_ms, 10_000);
        assert!(f.upstream.is_empty());
    }

    #[test]
    fn duplicates_and_empty_commands_are_rejected() {
        let e = Registry::from_commands(vec![tool("a", "m", "x"), tool("a", "m", "y")]).unwrap_err();
        assert!(matches!(e, RegistryError::Duplicate(n) if n == "a"));
        let mut t = tool("b", "m", "x");
        t.command.clear();
        assert!(matches!(Registry::from_commands(vec![t]), Err(RegistryError::EmptyCommand(_))));
    }

    #[test]
    fn search_ranks_name_over_description_and_empty_lists_all() {
        let r = Registry::from_commands(vec![
            tool("somma", "conti", "Somma due numeri."),
            tool("eco", "prova", "Ripete la somma ricevuta."),
            tool("zero", "prova", "Niente."),
        ])
        .unwrap();
        let names: Vec<&str> = r.search("somma", 10).iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["somma", "eco"]);
        assert_eq!(r.search("", 2).len(), 2);
        assert_eq!(r.get("eco").unwrap().module, "prova");
    }

    #[test]
    fn hints_count_only_for_trusted_servers() {
        assert_eq!(effect_from_hint(Some(true), true), (Effect::Read, EffectTrust::Verified));
        assert_eq!(effect_from_hint(Some(true), false), (Effect::Write, EffectTrust::Declared));
        assert_eq!(effect_from_hint(None, true), (Effect::Write, EffectTrust::Verified));
    }
}
