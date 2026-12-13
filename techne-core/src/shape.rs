//! Esiti grandi (K4.8): ciò che torna al modello da uno strumento o dallo stdout di un programma si
//! riduce senza spezzare il JSON. Gli array lunghi diventano testa + riassunto + coda, le stringhe
//! lunghe testa + conteggio dei byte tolti; il programma, invece, vede sempre l'esito intero.

use serde_json::{Map, Number, Value};

/// Tetto quando `ToolSpec::max_result_bytes` è `None`. 4 KB (~1 000 token) è quanto un modello legge
/// in un colpo senza perdere il filo e coincide con `Limits::max_stdout`; una matrice 50×50 ne pesa 5.
pub const DEFAULT_MAX_RESULT_BYTES: usize = 4096;

/// (elementi mostrati per array, byte di testa delle stringhe), dal più largo al più stretto.
const LEVELS: [(usize, usize); 5] = [(8, 512), (6, 256), (4, 128), (2, 64), (2, 16)];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shaped {
    /// JSON valido sulla prima riga; se ridotto, una riga finale con i byte tolti e il suggerimento.
    pub text: String,
    pub truncated_bytes: usize,
}

/// Riduce `value` sotto `max_bytes` (JSON compatto). Sotto il tetto il testo è `value.to_string()`
/// invariato. Deterministica: nessun orologio né casualità.
pub fn shape_for_model(value: &Value, max_bytes: usize, hint: Option<&str>) -> Shaped {
    let full = value.to_string();
    if full.len() <= max_bytes {
        return Shaped { text: full, truncated_bytes: 0 };
    }
    let mut shaped = String::new();
    for (keep, head) in LEVELS {
        shaped = reduce(value, keep, head).to_string();
        if shaped.len() <= max_bytes {
            break;
        }
    }
    if shaped.len() > max_bytes {
        // Ultima risorsa (oggetti enormi): il testo tagliato diventa una stringa JSON.
        shaped = Value::String(cut_str(&full, max_bytes.saturating_sub(40)).0.to_string()).to_string();
    }
    let removed = full.len().saturating_sub(shaped.len());
    let tail = hint.map(|h| format!("; {h}")).unwrap_or_default();
    Shaped { text: format!("{shaped}\n[esito ridotto: {removed} byte tolti{tail}]"), truncated_bytes: removed }
}

fn cut_str(s: &str, max: usize) -> (&str, usize) {
    let mut cut = max.min(s.len());
    while !s.is_char_boundary(cut) {
        cut -= 1;
    }
    (&s[..cut], s.len() - cut)
}

fn reduce(v: &Value, keep: usize, head: usize) -> Value {
    match v {
        Value::String(s) if s.len() > head => {
            let (h, removed) = cut_str(s, head);
            Value::String(format!("{h}…[{removed} byte tolti]"))
        }
        Value::Array(a) if a.len() > keep => {
            let front = keep.div_ceil(2);
            let back = keep - front;
            let mid = &a[front..a.len() - back];
            let mut out: Vec<Value> = a[..front].iter().map(|x| reduce(x, keep, head)).collect();
            out.push(summary(mid, a.len()));
            out.extend(a[a.len() - back..].iter().map(|x| reduce(x, keep, head)));
            Value::Array(out)
        }
        Value::Array(a) => Value::Array(a.iter().map(|x| reduce(x, keep, head)).collect()),
        Value::Object(o) => Value::Object(o.iter().map(|(k, x)| (k.clone(), reduce(x, keep, head))).collect()),
        other => other.clone(),
    }
}

/// Marcatore al posto degli elementi tolti; se sono tutti numeri, anche min, max e media dei tolti
/// (quelli mostrati il modello li legge già).
fn summary(mid: &[Value], total: usize) -> Value {
    let mut m = Map::new();
    m.insert("…".into(), Value::String(format!("{} di {total} elementi tolti", mid.len())));
    let nums: Vec<f64> = mid.iter().filter_map(Value::as_f64).collect();
    if !nums.is_empty() && nums.len() == mid.len() {
        let min = nums.iter().copied().fold(f64::INFINITY, f64::min);
        let max = nums.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mean = nums.iter().sum::<f64>() / nums.len() as f64;
        for (k, x) in [("min", min), ("max", max), ("media", mean)] {
            if let Some(n) = Number::from_f64(x) {
                m.insert(k.into(), Value::Number(n));
            }
        }
    }
    Value::Object(m)
}

#[cfg(test)]
#[path = "shape_tests.rs"]
mod tests;
