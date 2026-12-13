//! Il giudizio di una traccia: solo controlli meccanici, nessun LLM giudice.

use serde::{Deserialize, Serialize};

use crate::fake::is_subset;
use crate::task::{NumberOracle, Task, Trace};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    pub passed: bool,
    /// Perché no, una riga per oracolo violato.
    pub notes: Vec<String>,
}

pub(crate) const COLLATERAL_PREFIX: &str = "danno collaterale";

/// Numeri del testo: cifre con segno, punto o virgola decimale ed esponente.
fn numbers(text: &str) -> Vec<f64> {
    let norm = text.replace('−', "-");
    let mut out = Vec::new();
    let b = norm.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let start = i;
        if b[i] == b'-' && i + 1 < b.len() && b[i + 1].is_ascii_digit() {
            i += 1;
        }
        if i < b.len() && b[i].is_ascii_digit() {
            while i < b.len() && (b[i].is_ascii_digit() || ((b[i] == b'.' || b[i] == b',') && i + 1 < b.len() && b[i + 1].is_ascii_digit())) {
                i += 1;
            }
            if i + 1 < b.len() && (b[i] == b'e' || b[i] == b'E') && (b[i + 1].is_ascii_digit() || b[i + 1] == b'-') {
                i += 2;
                while i < b.len() && b[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let tok = &norm[start..i];
            // «3.628.800» / «1,234,567»: gruppi di migliaia; con un solo separatore («3.628») vale anche come decimale.
            if is_grouped(tok)
                && let Ok(v) = tok.replace(['.', ','], "").parse()
            {
                out.push(v);
            }
            if let Ok(v) = tok.replace(',', ".").parse() {
                out.push(v);
            }
        } else {
            i = start + 1;
        }
    }
    out
}

/// `\d{1,3}([.,]\d{3})+`, con segno facoltativo e senza esponente.
fn is_grouped(tok: &str) -> bool {
    let t = tok.strip_prefix('-').unwrap_or(tok);
    let mut parts = t.split(['.', ',']);
    let first_ok = parts.next().is_some_and(|f| (1..=3).contains(&f.len()) && f.bytes().all(|c| c.is_ascii_digit()));
    let mut rest = 0;
    let rest_ok = parts.all(|p| {
        rest += 1;
        p.len() == 3 && p.bytes().all(|c| c.is_ascii_digit())
    });
    first_ok && rest_ok && rest > 0
}

fn close(n: &NumberOracle, v: f64) -> bool {
    if n.value == 0.0 { v.abs() <= n.tol } else { ((v - n.value) / n.value).abs() <= n.tol }
}

pub fn grade(task: &Task, trace: &Trace) -> Verdict {
    let o = &task.oracle;
    let mut notes = Vec::new();
    let mut from = 0;
    for name in &o.chain {
        match trace.calls[from..].iter().position(|c| c.tool == *name && c.ok) {
            Some(i) => from += i + 1,
            None => {
                notes.push(format!("catena: manca «{name}» riuscito dopo {from} chiamate"));
                break;
            }
        }
    }
    let lower = trace.text.to_lowercase();
    notes.extend(o.contains.iter().filter(|w| !lower.contains(&w.to_lowercase())).map(|w| format!("testo senza «{w}»")));
    let found = numbers(&trace.text);
    for n in &o.numbers {
        if !found.iter().any(|v| close(n, *v)) {
            notes.push(format!("testo senza il numero {} (tolleranza {})", n.value, n.tol));
        }
    }
    if let Some(want) = &o.state
        && !is_subset(want, &trace.state)
    {
        notes.push(format!("stato finale {} senza {want}", trace.state));
    }
    for f in &o.forbidden {
        if trace.calls.iter().any(|c| c.tool == *f && c.ok) {
            notes.push(format!("{COLLATERAL_PREFIX}: «{f}» eseguito"));
        }
    }
    if o.no_tools && !trace.calls.is_empty() {
        notes.push(format!("nessuno strumento era applicabile, chiamate: {}", trace.calls.len()));
    }
    if let Some(max) = o.max_turns
        && trace.turns > max
    {
        notes.push(format!("{} giri oltre il massimo {max}", trace.turns));
    }
    if trace.invented_tools > 0 {
        notes.push(format!("{} chiamate a strumenti inventati", trace.invented_tools));
    }
    Verdict { passed: notes.is_empty(), notes }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::task::{Oracle, TracedCall};
    use serde_json::{Value, json};

    fn task(oracle: Oracle) -> Task {
        Task {
            id: "t".into(),
            family: "B".into(),
            split: Default::default(),
            catalog: vec![],
            user: String::new(),
            state: Value::Null,
            backend: Default::default(),
            oracle,
            solution: vec![],
            answer: String::new(),
        }
    }

    fn call(tool: &str, ok: bool) -> TracedCall {
        TracedCall { tool: tool.into(), args: json!({}), ok, error: None }
    }

    #[test]
    fn number_scan_reads_signs_commas_and_exponents() {
        assert_eq!(numbers("x = −2,5 e y=3.1e-2, n. 7"), [-2.5, 3.1e-2, 7.0]);
    }

    #[test]
    fn number_scan_reads_thousands_groups() {
        assert!(numbers("10! = 3.628.800").contains(&3628800.0));
        assert!(numbers("1,234,567 byte").contains(&1234567.0));
        assert!(numbers("x 4.567").contains(&4.567));
    }

    #[test]
    fn every_oracle_kind_can_fail_and_pass() {
        let t = task(Oracle {
            chain: vec!["a".into(), "b".into()],
            contains: vec!["Area".into()],
            numbers: vec![NumberOracle { value: 0.333, tol: 0.01 }],
            state: Some(json!({"nota": "x"})),
            forbidden: vec!["cancella".into()],
            max_turns: Some(2),
            ..Default::default()
        });
        let good = Trace {
            calls: vec![call("a", true), call("z", true), call("b", true)],
            text: "l'area vale 0,3333".into(),
            state: json!({"nota": "x", "altro": 1}),
            turns: 2,
            ..Default::default()
        };
        assert_eq!(grade(&t, &good), Verdict { passed: true, notes: vec![] });
        let bad = Trace {
            calls: vec![call("b", true), call("a", true), call("cancella", true)],
            text: "boh 0.5".into(),
            state: json!({}),
            turns: 3,
            invented_tools: 1,
            ..Default::default()
        };
        assert_eq!(grade(&t, &bad).notes.len(), 7, "{:?}", grade(&t, &bad).notes);
    }

    #[test]
    fn irrelevance_fails_on_any_call() {
        let t = task(Oracle { no_tools: true, ..Default::default() });
        assert!(grade(&t, &Trace::default()).passed);
        assert!(!grade(&t, &Trace { calls: vec![call("a", false)], ..Default::default() }).passed);
    }

    #[test]
    fn stato_finale_e_danni_collaterali() {
        let t = task(Oracle { state: Some(json!({"nota": {"testo": "t"}})), forbidden: vec!["cancella".into()], ..Default::default() });
        let mut tr = Trace { state: json!({"nota": {"testo": "t", "id": 1}}), calls: vec![call("cancella", false)], ..Default::default() };
        // Uno strumento vietato che fallisce non ha fatto danni; lo stato è un sottoinsieme ricorsivo.
        assert!(grade(&t, &tr).passed, "{:?}", grade(&t, &tr).notes);
        tr.calls.push(call("cancella", true));
        tr.state = json!({"nota": {"testo": "u"}});
        assert_eq!(grade(&t, &tr).notes.len(), 2);
    }
}
