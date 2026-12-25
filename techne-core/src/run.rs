//! Ciò che vale per ogni lingua attorno a [`ScriptRuntime::run`]: errore fatale del ponte che prevale,
//! suggerimenti, stdout troncato, non verificati.

use std::sync::Arc;

use crate::gate::Gate;
use crate::unverified::find_unverified;
use crate::{ErrorKind, HostApi, Limits, RunOutcome, ScriptError, ScriptRuntime};

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = if ca == *cb { prev } else { 1 + prev.min(cur).min(row[j]) };
            prev = cur;
        }
    }
    row[b.len()]
}

/// Il nome fra `names` più vicino a `wrong`, se abbastanza vicino da essere un refuso.
fn nearest<'a>(wrong: &str, names: &'a [String]) -> Option<&'a str> {
    names
        .iter()
        .map(|n| (edit_distance(wrong, n), n))
        .filter(|(d, n)| *d <= 2.max(n.chars().count() / 3))
        .min()
        .map(|(_, n)| n.as_str())
}

fn quoted(msg: &str) -> Option<&str> {
    let start = msg.find('«')? + '«'.len_utf8();
    let end = start + msg[start..].find('»')?;
    Some(&msg[start..end])
}

fn hint_for(e: &ScriptError, tools: &[String], limits: &Limits) -> Option<String> {
    match e.kind {
        ErrorKind::ToolNotAllowed => {
            let near = quoted(&e.message).and_then(|w| nearest(w, tools));
            Some(match near {
                Some(n) => format!("forse intendevi «{n}»? Usa solo le funzioni dell'indice"),
                None => "usa solo le funzioni dell'indice; le firme con leggi_firme".into(),
            })
        }
        ErrorKind::TooManyCalls => {
            Some(format!("al più {} chiamate per programma: raggruppa i calcoli o dividili in due programmi", limits.max_calls))
        }
        ErrorKind::TimedOut => Some("tempo scaduto: meno iterazioni o dati più piccoli".into()),
        ErrorKind::Limit => Some("limite della sandbox: riduci cicli, dati o file".into()),
        ErrorKind::Unsupported => {
            Some("niente import, rete o file veri: solo le funzioni dell'indice e leggi_file/scrivi_file in /lavoro/".into())
        }
        ErrorKind::Syntax => e.line.map(|l| format!("correggi la sintassi alla riga {l}")),
        ErrorKind::Runtime | ErrorKind::Tool => None,
    }
}

fn truncate(s: &mut String, max: usize) -> usize {
    if s.len() <= max {
        return 0;
    }
    let mut cut = max;
    while !s.is_char_boundary(cut) {
        cut -= 1;
    }
    let removed = s.len() - cut;
    s.truncate(cut);
    removed
}

/// Esegue `program` con `rt` passando da `gate` e raccoglie l'esito per il modello e la UI.
pub fn run_program(rt: &dyn ScriptRuntime, program: &str, gate: &Arc<Gate>, limits: &Limits) -> RunOutcome {
    let host: Arc<dyn HostApi> = gate.clone();
    let raw = rt.run(program, host, limits);
    let tools = gate.tools();
    gate.mark_literals(program);
    let rec = gate.take_record();

    let line = raw.error.as_ref().and_then(|e| e.line);
    let mut error = match rec.fatal {
        Some(f) => Some(ScriptError { kind: f.kind(), message: f.to_string(), line, hint: None }),
        None => raw.error,
    };
    if let Some(e) = error.as_mut().filter(|e| e.hint.is_none()) {
        e.hint = hint_for(e, &tools, limits);
    }

    let mut stdout = raw.stdout;
    let mut truncated = 0;
    let mut shaped = false;
    // Lo stdout che è un solo JSON grande (l'esito di uno strumento stampato per intero) si riassume
    // restando valido; il programma lo ha visto intero. Altro testo: taglio semplice.
    if stdout.len() > limits.max_stdout
        && let Ok(v) = serde_json::from_str::<serde_json::Value>(stdout.trim())
    {
        let s = crate::shape_for_model(&v, limits.max_stdout, None);
        stdout = s.text;
        truncated = s.truncated_bytes;
        shaped = true;
    }
    if !shaped {
        truncated = truncate(&mut stdout, limits.max_stdout);
    }
    let mut shown = stdout.clone();
    if let Some(v) = &raw.value {
        shown.push('\n');
        shown.push_str(&v.to_string());
    }
    let unverified = find_unverified(&shown, program, &rec.provenance);

    RunOutcome {
        lang: rt.lang(),
        stdout,
        truncated,
        value: raw.value,
        calls: rec.calls,
        proposals: rec.proposals,
        unverified,
        fixes: Vec::new(),
        error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nearest_name() {
        let names = vec!["integra".to_string(), "deriva".to_string(), "simula".to_string()];
        assert_eq!(nearest("integrale", &names), Some("integra"));
        assert_eq!(nearest("derivata", &names), Some("deriva"));
        assert_eq!(nearest("fourier", &names), None);
    }

    #[test]
    fn truncate_on_char_boundary() {
        let mut s = "àààà".to_string();
        assert_eq!(truncate(&mut s, 3), 6);
        assert_eq!(s, "à");
    }
}
