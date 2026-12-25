//! Politica per dominio ed effetto: quanto può fare l'agente in ogni dominio ([`ToolSpec::module`]), con quali
//! argomenti e quante volte. Dati puri e serializzabili; chi li applica è [`crate::Access`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::matcher::{Hit, Matcher};
use crate::schema::declares;
use crate::{Effect, EffectTrust, ToolSpec};

/// Quanto è aperto un dominio; ogni livello comprende i precedenti.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Spento: gli strumenti non si vedono nemmeno.
    #[default]
    Off,
    Read,
    /// Le scritture diventano proposte da approvare.
    Propose,
    /// Una scrittura verificata si esegue se chiamata direttamente; dentro un programma resta una proposta.
    Write,
}

/// Tetti per cliente e dominio, su finestre mobili (60 secondi, 24 ore). `None` = senza tetto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RateLimits {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calls_per_minute: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub writes_per_day: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArgMatch {
    /// Nome di una proprietà di primo livello degli argomenti.
    pub arg: String,
    pub is: Matcher,
}

/// Vieta ciò che corrisponde a **tutti** i campi presenti; un campo assente vale «qualunque». Vince su ogni
/// livello e su ogni altra regola, da qualunque ambito venga.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DenyRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    /// L'effetto dichiarato dalla spec, prima di ogni declassamento.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect: Option<Effect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<ArgMatch>,
}

/// L'argomento deve corrispondere, altrimenti la chiamata è rifiutata. Le regole si sommano: ogni ambito può solo
/// restringere.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ArgRule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub domain: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(rename = "match")]
    pub matching: ArgMatch,
}

/// Un ambito (generale, cliente, sessione…).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Scope {
    /// Livello per dominio; `*` vale per i domini che questo ambito non nomina.
    pub levels: BTreeMap<String, Level>,
    pub deny: Vec<DenyRule>,
    pub require: Vec<ArgRule>,
    /// Tetti per dominio; `*` si aggiunge a quello del dominio.
    pub limits: BTreeMap<String, RateLimits>,
}

/// Ambiti dal più largo al più stretto. Il livello è quello dell'ambito più stretto che lo dice (nessuno = spento);
/// divieti e regole di tutti gli ambiti valgono insieme; di ogni tetto vale il minore.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DomainPolicy {
    pub scopes: Vec<Scope>,
}

/// Cosa fare di una chiamata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Run,
    /// Non eseguire: registrare una proposta.
    Propose,
    /// Rifiutata, col motivo per il modello.
    Deny(String),
}

const ANY: &str = "*";

fn covers(filter: &Option<String>, value: &str) -> bool {
    filter.as_deref().is_none_or(|f| f == value)
}

/// `None` se la regola non riguarda lo strumento: l'argomento non c'è, lo schema non lo dichiara e la regola non
/// nomina lo strumento. Un argomento dichiarato ma assente è incerto (il predefinito lo sa solo lo strumento).
fn arg_hit(m: &ArgMatch, named: bool, spec: &ToolSpec, args: &Value) -> Option<Hit> {
    match args.get(&m.arg) {
        Some(v) => Some(m.is.hit(v)),
        None if named || declares(&spec.input_schema, &m.arg) || !(args.is_object() || args.is_null()) => Some(Hit::Unclear),
        None => None,
    }
}

impl DenyRule {
    fn covers(&self, spec: &ToolSpec) -> bool {
        covers(&self.domain, &spec.module) && covers(&self.tool, &spec.name) && self.effect.is_none_or(|e| e == spec.effect)
    }
}

impl ArgRule {
    fn covers(&self, spec: &ToolSpec) -> bool {
        covers(&self.domain, &spec.module) && covers(&self.tool, &spec.name)
    }
}

impl DomainPolicy {
    pub fn level(&self, domain: &str) -> Level {
        self.scopes.iter().rev().find_map(|s| s.levels.get(domain).or_else(|| s.levels.get(ANY))).copied().unwrap_or_default()
    }

    pub fn limits(&self, domain: &str) -> RateLimits {
        let min = |a: Option<u32>, b: Option<u32>| a.into_iter().chain(b).min();
        self.scopes.iter().flat_map(|s| [s.limits.get(domain), s.limits.get(ANY)]).flatten().fold(RateLimits::default(), |a, l| RateLimits {
            calls_per_minute: min(a.calls_per_minute, l.calls_per_minute),
            writes_per_day: min(a.writes_per_day, l.writes_per_day),
        })
    }

    /// Il verdetto senza guardare gli argomenti: divieti incondizionati, poi livello per effetto.
    pub(crate) fn verdict(&self, spec: &ToolSpec) -> Decision {
        if self.scopes.iter().flat_map(|s| &s.deny).any(|r| r.when.is_none() && r.covers(spec)) {
            return Decision::Deny("vietato dalla politica".into());
        }
        match (self.level(&spec.module), spec.effect, spec.effect_trust) {
            (Level::Off, ..) => Decision::Deny(format!("il dominio «{}» è spento", spec.module)),
            (_, Effect::Read, _) => Decision::Run,
            (Level::Read, ..) => Decision::Deny(format!("il dominio «{}» è in sola lettura", spec.module)),
            (Level::Write, Effect::Write, EffectTrust::Verified) => Decision::Run,
            // Una scrittura solo dichiarata resta una proposta, come in `Policy::from_specs`.
            (Level::Propose | Level::Write, ..) => Decision::Propose,
        }
    }

    /// Divieti condizionati e regole sugli argomenti: il motivo del rifiuto, se c'è.
    pub(crate) fn refusal(&self, spec: &ToolSpec, args: &Value) -> Option<String> {
        for r in self.scopes.iter().flat_map(|s| &s.deny).filter(|r| r.covers(spec)) {
            if let Some(m) = &r.when
                && arg_hit(m, r.tool.is_some(), spec, args).is_some_and(|h| h != Hit::No)
            {
                return Some(format!("argomento «{}» vietato dalla politica", m.arg));
            }
        }
        for r in self.scopes.iter().flat_map(|s| &s.require).filter(|r| r.covers(spec)) {
            let m = &r.matching;
            if arg_hit(m, r.tool.is_some(), spec, args).is_some_and(|h| h != Hit::Yes) {
                return Some(format!("argomento «{}» fuori da ciò che la politica ammette", m.arg));
            }
        }
        None
    }

    /// Regole che non toccano nessuna delle `specs`: di solito un nome scritto male, cioè un divieto che non vieta.
    /// Da chiamare in un test o al caricamento.
    pub fn dangling_rules(&self, specs: &[ToolSpec]) -> Vec<String> {
        let reaches = |spec: &ToolSpec, tool: &Option<String>, m: Option<&ArgMatch>| m.is_none_or(|m| tool.is_some() || declares(&spec.input_schema, &m.arg));
        let mut out = Vec::new();
        for (i, s) in self.scopes.iter().enumerate() {
            for domain in s.levels.keys().chain(s.limits.keys()).filter(|d| *d != ANY) {
                if !specs.iter().any(|x| x.module == *domain) {
                    out.push(format!("ambito {i}: nessuno strumento nel dominio «{domain}»"));
                }
            }
            for (j, r) in s.deny.iter().enumerate() {
                if !specs.iter().any(|x| r.covers(x) && reaches(x, &r.tool, r.when.as_ref())) {
                    out.push(format!("ambito {i}: deny[{j}] non riguarda nessuno strumento"));
                }
            }
            for (j, r) in s.require.iter().enumerate() {
                if !specs.iter().any(|x| r.covers(x) && reaches(x, &r.tool, Some(&r.matching))) {
                    out.push(format!("ambito {i}: require[{j}] non riguarda nessuno strumento"));
                }
            }
        }
        out
    }
}
