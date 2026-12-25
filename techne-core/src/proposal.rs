//! La proposta da mostrare, salvare e approvare: argomenti, origine di ogni numero e un hash di tutto.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::unverified::{Token, tokens};
use crate::{Proposal, canonical_json};

/// Una chiamata il cui esito contiene il numero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NumberSource {
    /// Indice in [`crate::RunOutcome::calls`].
    pub call: usize,
    pub tool: String,
}

/// Un numero negli argomenti di una proposta e tutto ciò da cui può venire. Le regole di confronto sono quelle di
/// [`crate::find_unverified`], ma qui compaiono anche gli interi piccoli e un intero deve coincidere.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NumberOrigin {
    /// JSON Pointer dentro gli argomenti.
    pub path: String,
    pub text: String,
    pub sources: Vec<NumberSource>,
    /// Compare nel testo del programma.
    pub literal: bool,
}

impl NumberOrigin {
    /// Né da uno strumento né scritto nel programma: l'ha calcolato lo script.
    pub fn computed(&self) -> bool {
        self.sources.is_empty() && !self.literal
    }
}

/// Una [`Proposal`] pronta per uscire dal processo. L'hash (SHA-256 del JSON canonico) la identifica e rivela le
/// modifiche; non ha chiave, quindi non prova chi l'ha scritta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SealedProposal {
    #[serde(flatten)]
    pub proposal: Proposal,
    pub numbers: Vec<NumberOrigin>,
    pub hash: String,
}

impl SealedProposal {
    pub(crate) fn seal(proposal: Proposal, numbers: Vec<NumberOrigin>) -> Self {
        let hash = digest(&proposal, &numbers);
        SealedProposal { proposal, numbers, hash }
    }

    pub fn intact(&self) -> bool {
        self.hash == digest(&self.proposal, &self.numbers)
    }
}

fn digest(proposal: &Proposal, numbers: &[NumberOrigin]) -> String {
    let text = canonical_json(serde_json::json!([proposal, numbers])).to_string();
    Sha256::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect()
}

/// Oltre questi numeri per proposta non si cercano più fonti: restano senza e quindi calcolati, mai «verificati».
pub(crate) const MAX_ATTRIBUTED: usize = 4096;

/// I numeri di `args` con le chiamate (indice, strumento, numeri dell'esito **ordinati**) che li contengono.
pub(crate) fn number_origins(args: &Value, calls: &[(usize, String, Vec<f64>)]) -> Vec<NumberOrigin> {
    let mut out = Vec::new();
    walk(args, String::new(), calls, &mut out, &mut 0);
    out
}

/// 2^53: da qui in su un `f64` non distingue due interi vicini.
const EXACT: f64 = (1_u64 << 53) as f64;

/// Come [`crate::token_matches`], ma vale solo l'arrotondamento delle cifre scritte: la tolleranza relativa
/// confonderebbe due codici lunghi vicini. Un intero vale solo sé stesso; da [`EXACT`] in su non si attribuisce.
/// `numbers` è ordinato: ricerca binaria, non una scansione per ogni numero.
fn known(t: &Token<'_>, numbers: &[f64]) -> bool {
    if t.value.abs() >= EXACT {
        return false;
    }
    if !t.half_ulp.is_finite() {
        return numbers.iter().any(|k| (t.value - k).abs() <= t.half_ulp);
    }
    // Il margine assorbe l'arrotondamento dei due estremi; decide il confronto esatto.
    let w = t.half_ulp + t.value.abs() * 1e-15;
    let from = numbers.partition_point(|&k| k < t.value - w);
    numbers[from..].iter().take_while(|&&k| k <= t.value + w).any(|k| (t.value - k).abs() <= t.half_ulp)
}

fn walk(v: &Value, path: String, calls: &[(usize, String, Vec<f64>)], out: &mut Vec<NumberOrigin>, attributed: &mut usize) {
    let text = match v {
        // Un intero arrivato come float (`42.0`) è quell'intero, non un decimale arrotondato.
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() == 0.0 && f.abs() < EXACT => format!("{f:.0}"),
            _ => n.to_string(),
        },
        Value::String(s) => s.clone(),
        Value::Array(a) => return a.iter().enumerate().for_each(|(i, x)| walk(x, format!("{path}/{i}"), calls, out, attributed)),
        Value::Object(o) => {
            return o.iter().for_each(|(k, x)| walk(x, format!("{path}/{}", k.replace('~', "~0").replace('/', "~1")), calls, out, attributed));
        }
        Value::Bool(_) | Value::Null => return,
    };
    for t in tokens(&text) {
        *attributed += 1;
        let sources = if *attributed > MAX_ATTRIBUTED {
            Vec::new()
        } else {
            calls.iter().filter(|(_, _, ns)| known(&t, ns)).map(|(i, tool, _)| NumberSource { call: *i, tool: tool.clone() }).collect()
        };
        out.push(NumberOrigin { path: path.clone(), text: t.text.to_string(), sources, literal: false });
    }
}

/// Segna i numeri scritti nel `program`.
pub(crate) fn mark_literals(numbers: &mut [NumberOrigin], program: &str) {
    let mut literals: Vec<f64> = tokens(program).iter().map(|t| t.value).collect();
    literals.sort_unstable_by(f64::total_cmp);
    for n in numbers {
        n.literal |= tokens(&n.text).iter().any(|t| known(t, &literals));
    }
}
