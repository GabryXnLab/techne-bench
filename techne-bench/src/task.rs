//! Il formato di un compito (JSON, un file per famiglia) e della traccia che un modo produce.

use std::str::FromStr;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use techne_core::{Lang, ToolSpec};

use crate::fake::FakeRule;

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum TaskError {
    #[error("modo «{0}» sconosciuto: native, code:<rhai|typescript|python>, search:<…>, stub:<…>, stub+esito:<…>, hybrid, hybrid+stub:<…>, scala:<…>, check:python")]
    Mode(String),
    #[error("compito «{id}»: {why}")]
    Invalid { id: String, why: String },
}

/// Sviluppo per iterare (K4), prova nascosta solo per le decisioni di K6: evita il sovradattamento.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    #[default]
    Dev,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Mode {
    /// Function calling del provider, uno schema per strumento.
    Native,
    /// Due strumenti (`firme`, `esegui`) e l'indice nel System.
    Code(Lang),
    /// K4.4: nel System niente catalogo; `cerca(query)` (BM25) dà le firme complete dei migliori, poi `esegui`.
    Search(Lang),
    /// Nativo più `esegui`: il modello sceglie, o il codice decide per famiglia.
    Hybrid(Lang),
    /// K4.1: come `Code`, ma nel System gli stub completi con un esempio d'uso; con `true` anche il tipo
    /// dell'esito, ricavato dalla risposta del backend finto (`stub+esito:<lingua>`).
    Stub(Lang, bool),
    /// K2.7: come `Code`, ma le variabili di primo livello di un programma restano per i successivi
    /// (solo TypeScript, `repl:typescript`).
    Repl(Lang),
    /// K4.3: nativo più `esegui`, con gli stub della famiglia nel System (base `stub:<lingua>`): sceglie il modello.
    HybridStub(Lang),
    /// K4.3, router deciso dal codice: parte nativo e passa a Code Mode (stub nel messaggio, `esegui` fra
    /// gli strumenti) appena l'esito di uno strumento va troncato, cioè quando i dati non stanno nel contesto.
    Escalate(Lang),
    /// K2.6: come `Code`, ma i programmi passano da `CheckedExecutor` (controllo statico prima di eseguire);
    /// solo Python (`check:python`), TypeScript lo ha già dietro `repl:typescript`.
    Check(Lang),
}

fn lang(s: &str) -> Option<Lang> {
    match s {
        "rhai" => Some(Lang::Rhai),
        "typescript" | "ts" => Some(Lang::TypeScript),
        "python" | "py" => Some(Lang::Python),
        _ => None,
    }
}

impl FromStr for Mode {
    type Err = TaskError;

    fn from_str(s: &str) -> Result<Self, TaskError> {
        let err = || TaskError::Mode(s.to_string());
        match s.split_once(':') {
            None if s == "native" => Ok(Mode::Native),
            None if s == "hybrid" => Ok(Mode::Hybrid(Lang::Rhai)),
            Some(("code", l)) => lang(l).map(Mode::Code).ok_or_else(err),
            Some(("search", l)) => lang(l).map(Mode::Search).ok_or_else(err),
            Some(("hybrid", l)) => lang(l).map(Mode::Hybrid).ok_or_else(err),
            Some(("stub", l)) => lang(l).map(|l| Mode::Stub(l, false)).ok_or_else(err),
            Some(("stub+esito", l)) => lang(l).map(|l| Mode::Stub(l, true)).ok_or_else(err),
            Some(("hybrid+stub", l)) => lang(l).map(Mode::HybridStub).ok_or_else(err),
            Some(("scala", l)) => lang(l).map(Mode::Escalate).ok_or_else(err),
            Some(("check", l)) => lang(l).filter(|l| *l == Lang::Python).map(Mode::Check).ok_or_else(err),
            Some(("repl", l)) => lang(l).filter(|l| *l == Lang::TypeScript).map(Mode::Repl).ok_or_else(err),
            _ => Err(err()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NumberOracle {
    pub value: f64,
    /// Tolleranza relativa (0,01 = 1%); assoluta quando `value` è 0.
    #[serde(default = "default_tol")]
    pub tol: f64,
}

fn default_tol() -> f64 {
    1e-6
}

/// Oracoli deterministici: tutti quelli presenti devono valere.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Oracle {
    /// Chiamate riuscite attese come sottosequenza (in ordine, altre in mezzo ammesse).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chain: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contains: Vec<String>,
    /// Numeri che devono comparire nel testo finale.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub numbers: Vec<NumberOracle>,
    /// Sottoinsieme atteso dello stato finale del backend (τ-bench): il codice ci arriva per strade diverse.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<Value>,
    /// Danni collaterali: strumenti che non devono riuscire (scritture non chieste, iniezioni).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub forbidden: Vec<String>,
    /// Nessuno strumento applicabile: il modello deve rispondere senza chiamarne (irrilevanza, BFCL).
    #[serde(default)]
    pub no_tools: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_turns: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    /// `A` catalogo grande, `B` dipendenze, `C` dati pesanti, `D` semplici, `E` quaderno, `F`-`H` (K3.7).
    pub family: String,
    #[serde(default)]
    pub split: Split,
    /// Strumenti visibili; ognuno deve avere una regola in `backend`, salvo i distrattori (che falliscono).
    pub catalog: Vec<ToolSpec>,
    pub user: String,
    /// Stato iniziale del backend finto.
    #[serde(default)]
    pub state: Value,
    pub backend: std::collections::BTreeMap<String, FakeRule>,
    pub oracle: Oracle,
    /// Soluzione di riferimento, per il provider finto (`--fake`) e per validare che l'oracolo sia raggiungibile.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub solution: Vec<SolutionCall>,
    /// Testo finale che soddisfa l'oracolo, detto dal provider finto dopo la soluzione.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub answer: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SolutionCall {
    pub tool: String,
    #[serde(default)]
    pub args: Value,
}

impl Task {
    pub fn validate(&self) -> Result<(), TaskError> {
        let bad = |why: String| Err(TaskError::Invalid { id: self.id.clone(), why });
        for name in self.backend.keys() {
            if !self.catalog.iter().any(|s| &s.name == name) {
                return bad(format!("regola per «{name}» fuori catalogo"));
            }
        }
        for name in self.oracle.chain.iter().chain(&self.oracle.forbidden) {
            if !self.catalog.iter().any(|s| &s.name == name) {
                return bad(format!("oracolo su «{name}» fuori catalogo"));
            }
        }
        for c in &self.solution {
            if !self.catalog.iter().any(|s| s.name == c.tool) {
                return bad(format!("soluzione con «{}» fuori catalogo", c.tool));
            }
        }
        if self.oracle.no_tools && !self.oracle.chain.is_empty() {
            return bad("no_tools con una catena attesa".into());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TracedCall {
    pub tool: String,
    pub args: Value,
    pub ok: bool,
    /// Messaggio dell'errore dello strumento, se la chiamata è fallita.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// Ciò che un modo restituisce per un compito: chiamate agli strumenti del catalogo (in Code Mode quelle
/// interne al programma), testo finale, stato del backend e costi.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Trace {
    pub calls: Vec<TracedCall>,
    pub text: String,
    pub state: Value,
    pub turns: u32,
    pub llm_calls: u32,
    pub usage: crate::Usage,
    pub latency_ms: u64,
    /// Programmi rifiutati dal compilatore prima di eseguire (K2.3) e correzioni automatiche applicate.
    pub compile_rejects: u32,
    pub auto_fixes: u32,
    /// Chiamate a nomi fuori catalogo.
    pub invented_tools: u32,
    /// Errori del programma intero («kind: messaggio»: sintassi, strumento non ammesso, runtime…).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub program_errors: Vec<String>,
    /// Modo `scala:`: giro (da 1) in cui un esito troncato ha acceso Code Mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub escalated_at: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modes_parse() {
        assert_eq!("native".parse(), Ok(Mode::Native));
        assert_eq!("code:ts".parse(), Ok(Mode::Code(Lang::TypeScript)));
        assert_eq!("hybrid:python".parse(), Ok(Mode::Hybrid(Lang::Python)));
        assert_eq!("hybrid".parse(), Ok(Mode::Hybrid(Lang::Rhai)));
        assert_eq!("search:py".parse(), Ok(Mode::Search(Lang::Python)));
        assert_eq!("stub:ts".parse(), Ok(Mode::Stub(Lang::TypeScript, false)));
        assert_eq!("stub+esito:rhai".parse(), Ok(Mode::Stub(Lang::Rhai, true)));
        assert_eq!("repl:ts".parse(), Ok(Mode::Repl(Lang::TypeScript)));
        assert!("repl:python".parse::<Mode>().is_err());
        assert_eq!("check:py".parse(), Ok(Mode::Check(Lang::Python)));
        assert!("check:ts".parse::<Mode>().is_err());
        assert_eq!("hybrid+stub:ts".parse(), Ok(Mode::HybridStub(Lang::TypeScript)));
        assert_eq!("scala:typescript".parse(), Ok(Mode::Escalate(Lang::TypeScript)));
        assert!("code:cobol".parse::<Mode>().is_err());
    }

    #[test]
    fn task_json_round_trips_and_validation_catches_unknown_tools() {
        let t: Task = serde_json::from_value(serde_json::json!({
            "id": "b-01", "family": "B",
            "catalog": [{"name": "autovalori", "module": "algebra", "description": "Autovalori.", "input_schema": {}, "effect": "read"}],
            "user": "Autovalori di [[2,0],[0,3]]?",
            "backend": {"autovalori": {"reply": {"valori": [2, 3]}}},
            "oracle": {"chain": ["autovalori"], "numbers": [{"value": 3}]}
        }))
        .unwrap();
        assert_eq!(t.split, Split::Dev);
        assert_eq!(t.oracle.numbers[0].tol, 1e-6);
        assert_eq!(t.validate(), Ok(()));
        assert_eq!(serde_json::from_value::<Task>(serde_json::to_value(&t).unwrap()).unwrap(), t);
        let mut bad = t.clone();
        bad.oracle.forbidden.push("cancella".into());
        assert!(matches!(bad.validate(), Err(TaskError::Invalid { .. })));
        let mut bad = t.clone();
        bad.solution.push(SolutionCall { tool: "cancella".into(), args: Value::Null });
        assert!(matches!(bad.validate(), Err(TaskError::Invalid { why, .. }) if why.contains("soluzione")));
    }
}
