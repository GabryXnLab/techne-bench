//! D14 per i programmi: un numero nell'output che non viene da un esito del motore (né dal programma
//! stesso, cioè dai dati del problema) l'ha calcolato lo script, e si mostra «non verificato».
//!
//! Il confronto tiene conto dell'arrotondamento: `0.333` stampato da `1/3` del motore è verificato, perché
//! dista meno di mezza unità dell'ultima cifra stampata (gli interi invece valgono per sé). Gli interi piccoli (|n| ≤ [`SMALL_INT`]) sono
//! esenti: nei programmi sono contatori, indici ed etichette, e marcarli coprirebbe di rumore i veri.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SMALL_INT: f64 = 10.0;

/// Tetto dei numeri elencati: l'elenco torna intero al modello, e il programma ne può stampare milioni.
const MAX_UNVERIFIED: usize = 200;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Unverified {
    /// Il numero come compare nell'output.
    pub text: String,
    pub value: f64,
}

/// Un numero stampato in un testo, con la tolleranza dell'arrotondamento.
pub struct Token<'a> {
    pub text: &'a str,
    pub value: f64,
    /// Mezza unità dell'ultima cifra stampata.
    pub half_ulp: f64,
}

pub fn tokens(s: &str) -> Vec<Token<'_>> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let prev_word = i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_' || b[i - 1] == b'.');
        let starts = b[i].is_ascii_digit() || (b[i] == b'-' && b.get(i + 1).is_some_and(u8::is_ascii_digit));
        if prev_word || !starts {
            i += 1;
            continue;
        }
        let start = i;
        if b[i] == b'-' {
            i += 1;
        }
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let mut decimals = 0i32;
        if i + 1 < b.len() && b[i] == b'.' && b[i + 1].is_ascii_digit() {
            i += 1;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
                decimals += 1;
            }
        }
        let mut exp = 0i32;
        if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
            let mut j = i + 1;
            if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
                j += 1;
            }
            let ds = j;
            while j < b.len() && b[j].is_ascii_digit() {
                j += 1;
            }
            if j > ds {
                exp = s[i + 1..j].parse().unwrap_or(0);
                i = j;
            }
        }
        // Un identificatore che comincia con cifre (`2x`) non è un numero stampato.
        if i < b.len() && (b[i].is_ascii_alphabetic() || b[i] == b'_') {
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            continue;
        }
        let text = &s[start..i];
        if let Ok(value) = text.parse::<f64>() {
            // Un intero stampato vale per sé: 13 non è l'arrotondamento di 12.5.
            let half_ulp = if decimals == 0 && exp == 0 { 0.0 } else { 0.5 * 10f64.powi(exp - decimals) };
            out.push(Token { text, value, half_ulp });
        }
    }
    out
}

/// Numeri di un valore JSON: i numeri e quelli scritti dentro le stringhe (i brief degli strumenti).
pub fn collect_numbers(v: &Value, out: &mut Vec<f64>) {
    match v {
        Value::Number(n) => out.extend(n.as_f64()),
        Value::String(s) => out.extend(tokens(s).iter().map(|t| t.value)),
        Value::Array(a) => a.iter().for_each(|x| collect_numbers(x, out)),
        Value::Object(o) => o.values().for_each(|x| collect_numbers(x, out)),
        Value::Bool(_) | Value::Null => {}
    }
}

pub fn matches(t: &Token<'_>, known: &[f64]) -> bool {
    known.iter().any(|&k| (t.value - k).abs() <= t.half_ulp + 1e-12 * k.abs().max(1.0))
}

/// Come [`matches`], con `known` ordinati: esiti e output sono grandi quanto il programma vuole, e qui si
/// è già fuori dalla sua scadenza.
fn matches_sorted(t: &Token<'_>, known: &[f64]) -> bool {
    // Poco più larga della tolleranza di `matches`, che decide.
    let w = t.half_ulp + 2e-12 * (t.value.abs() + t.half_ulp).max(1.0);
    if !w.is_finite() {
        return matches(t, known);
    }
    let from = known.partition_point(|&k| k < t.value - w);
    known[from..].iter().take_while(|&&k| k <= t.value + w).any(|&k| matches(t, &[k]))
}

/// Numeri di `output` (stdout e valore finale) che non vengono né da `provenance` (esiti degli strumenti)
/// né dai letterali del `program`, senza doppioni, nell'ordine in cui compaiono; al più i primi 200.
pub fn find_unverified(output: &str, program: &str, provenance: &[f64]) -> Vec<Unverified> {
    let mut known: Vec<f64> = tokens(program).iter().map(|t| t.value).chain(provenance.iter().copied()).collect();
    known.sort_unstable_by(f64::total_cmp);
    let mut seen = HashSet::new();
    let mut out: Vec<Unverified> = Vec::new();
    for t in tokens(output) {
        let small = t.value.fract() == 0.0 && t.value.abs() <= SMALL_INT;
        if small || matches_sorted(&t, &known) || !seen.insert(t.text) {
            continue;
        }
        out.push(Unverified { text: t.text.to_string(), value: t.value });
        if out.len() == MAX_UNVERIFIED {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn texts(v: &[Unverified]) -> Vec<&str> {
        v.iter().map(|u| u.text.as_str()).collect()
    }

    #[test]
    fn rounding_of_engine_value_is_verified() {
        let prov = [1.0 / 3.0, 2.5e-7];
        assert!(find_unverified("risultato 0.333 e 2.50e-7", "", &prov).is_empty());
        assert_eq!(texts(&find_unverified("risultato 0.334", "", &prov)), vec!["0.334"]);
    }

    #[test]
    fn script_arithmetic_is_unverified_inputs_and_counters_not() {
        let prov = [4.0, 9.0];
        let out = "passo 1: 4\npasso 2: 9\nsomma 13\nmassa 12.5";
        assert_eq!(texts(&find_unverified(out, "m = 12.5", &prov)), vec!["13"]);
    }

    #[test]
    fn identifiers_and_negatives() {
        assert_eq!(texts(&find_unverified("x2 = -42 e 3x vale 7.25", "", &[])), vec!["-42", "7.25"]);
        assert_eq!(texts(&find_unverified("-42 di nuovo -42", "", &[])), vec!["-42"]);
    }

    /// Il valore finale non ha tetto: l'elenco che torna al modello sì.
    #[test]
    fn a_huge_output_lists_a_bounded_number_of_unverified() {
        let out: Vec<String> = (100..5100).map(|n| n.to_string()).collect();
        let got = find_unverified(&out.join(" "), "", &[]);
        assert_eq!(got.len(), MAX_UNVERIFIED);
        assert_eq!(got[0].text, "100");
    }

    #[test]
    fn unordered_provenance_keeps_the_tolerance() {
        let prov = [900.0, -42.0, 1.0 / 3.0, 12345.678, 77.0];
        assert!(find_unverified("12345.68 0.33 -42 900 77", "", &prov).is_empty());
        assert_eq!(texts(&find_unverified("12345.69 0.34 -43", "", &prov)), vec!["12345.69", "0.34", "-43"]);
    }

    #[test]
    fn numbers_inside_briefs_count_as_provenance() {
        let mut prov = Vec::new();
        collect_numbers(&json!(["∫ = 0.6932 (ln 2)", {"n": [1.5, "17"]}]), &mut prov);
        assert_eq!(prov, vec![0.6932, 2.0, 1.5, 17.0]);
    }
}
