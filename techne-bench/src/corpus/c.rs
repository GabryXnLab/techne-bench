//! Famiglia C: dati pesanti. Matrici 50×50 e serie di 10 000 campioni da riassumere: il nativo li rilegge
//! nel contesto, il programma no. L'oracolo chiede numeri riassuntivi, calcolati qui dagli stessi dati.

use serde_json::{Value, json};

use super::{Lcg, backend, calls, lookup, r4, split, tool};
use crate::fake::FakeRule;
use crate::task::{NumberOracle, Oracle, Task};

const SAMPLES: usize = 10_000;
const N: usize = 50;
const SEEDS: usize = 4;

fn series(seed: u64) -> Vec<i64> {
    let mut rng = Lcg(0x5E71 + seed * 7919);
    (0..SAMPLES).map(|_| (rng.next() % 1000) as i64).collect()
}

fn matrix(seed: u64) -> Vec<Vec<i64>> {
    let mut rng = Lcg(0xA7E1 + seed * 104_729);
    (0..N).map(|_| (0..N).map(|_| (rng.next() % 10) as i64).collect()).collect()
}

fn catalog() -> Vec<techne_core::ToolSpec> {
    vec![
        tool("leggi_serie", "sensori", "Campioni di una serie temporale di un sensore.", &[("sensore", "string", "Nome del sensore")]),
        tool("elenca_sensori", "sensori", "Elenco dei sensori disponibili.", &[]),
        tool("leggi_matrice", "algebra", "Una matrice salvata, per nome.", &[("nome", "string", "Nome della matrice")]),
        tool("elenca_matrici", "algebra", "Elenco delle matrici salvate.", &[]),
    ]
}

fn task(id: String, idx: usize, user: String, rules: Vec<(&str, FakeRule)>, call: (&str, Value), nums: &[(f64, f64)], answer: String) -> Task {
    Task {
        id,
        family: "C".into(),
        split: split(idx),
        catalog: catalog(),
        user,
        state: Value::Null,
        backend: backend(rules),
        oracle: Oracle {
            chain: vec![call.0.into()],
            numbers: nums.iter().map(|&(value, tol)| NumberOracle { value, tol }).collect(),
            max_turns: Some(6),
            ..Default::default()
        },
        solution: calls(&[call]),
        answer,
    }
}

fn series_task(kind: usize, v: usize, idx: usize) -> Task {
    let seed = (kind * SEEDS + v) as u64;
    let name = format!("sensore-{}", 10 * kind + v + 1);
    let x = series(seed);
    let n = x.len() as f64;
    let sum: i64 = x.iter().sum();
    let reply = json!({"sensore": name, "campioni": x.len(), "valori": x});
    let rules = vec![("leggi_serie", lookup(vec![(json!({"sensore": name}), reply)])), ("elenca_sensori", FakeRule { reply: json!({"sensori": [name]}), ..Default::default() })];
    let args = json!({"sensore": name});
    let (user, nums, answer) = match kind {
        0 => {
            let mean = r4(sum as f64 / n);
            (format!("Qual è la media dei campioni del {name}?"), vec![(mean, 1e-4)], format!("La media è {mean}."))
        }
        1 => {
            let thr = 900 + 10 * v as i64;
            let count = x.iter().filter(|&&s| s > thr).count();
            let max = x.iter().max().copied().unwrap_or(0);
            (
                format!("Nel {name}, quanti campioni superano {thr} e qual è il valore massimo?"),
                vec![(count as f64, 1e-6), (max as f64, 1e-6)],
                format!("{count} campioni superano {thr}; il massimo è {max}."),
            )
        }
        _ => {
            let rms = r4((x.iter().map(|&s| (s * s) as f64).sum::<f64>() / n).sqrt());
            (format!("Calcola il valore RMS dei campioni del {name}."), vec![(rms, 1e-4)], format!("L'RMS è {rms}."))
        }
    };
    task(format!("C-serie-{}-{}", kind + 1, v + 1), idx, user, rules, ("leggi_serie", args), &nums, answer)
}

fn matrix_task(kind: usize, v: usize, idx: usize) -> Task {
    let seed = (kind * SEEDS + v) as u64;
    let name = format!("M{}", 10 * kind + v + 1);
    let m = matrix(seed);
    let reply = json!({"nome": name, "righe": N, "colonne": N, "dati": m});
    let rules = vec![("leggi_matrice", lookup(vec![(json!({"nome": name}), reply)])), ("elenca_matrici", FakeRule { reply: json!({"matrici": [name]}), ..Default::default() })];
    let args = json!({"nome": name});
    let (user, nums, answer) = match kind {
        0 => {
            let tr: i64 = (0..N).map(|i| m[i][i]).sum();
            (format!("Qual è la traccia della matrice {name}?"), vec![(tr as f64, 1e-6)], format!("La traccia è {tr}."))
        }
        1 => {
            let row = 7 + v;
            let rs: i64 = m[row - 1].iter().sum();
            let max = m.iter().flatten().max().copied().unwrap_or(0);
            let col: i64 = m.iter().map(|r| r[row - 1]).sum();
            (
                format!("Nella matrice {name}: somma della riga {row} (da 1) e della colonna {row}?"),
                vec![(rs as f64, 1e-6), (col as f64, 1e-6)],
                format!("Somma della riga {row}: {rs}; della colonna {row}: {col}. (Massimo assoluto {max}.)"),
            )
        }
        _ => {
            let f = r4(m.iter().flatten().map(|&a| (a * a) as f64).sum::<f64>().sqrt());
            (format!("Calcola la norma di Frobenius della matrice {name}."), vec![(f, 1e-4)], format!("La norma di Frobenius è {f}."))
        }
    };
    task(format!("C-matrice-{}-{}", kind + 1, v + 1), idx, user, rules, ("leggi_matrice", args), &nums, answer)
}

pub(super) fn tasks() -> Vec<Task> {
    let mut out = Vec::new();
    for kind in 0..3 {
        for v in 0..SEEDS {
            let idx = out.len();
            out.push(series_task(kind, v, idx));
        }
    }
    for kind in 0..3 {
        for v in 0..SEEDS {
            let idx = out.len();
            out.push(matrix_task(kind, v, idx));
        }
    }
    out
}
