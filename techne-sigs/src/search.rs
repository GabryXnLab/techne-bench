//! Ricerca nel catalogo (K4.4): BM25 in memoria sui campi di un [`ToolSpec`], senza dipendenze né
//! embedding. Deterministica: strutture ordinate, nessun `HashMap`, a pari punteggio vince il nome.
//! Il testo restituito al modello è la firma completa degli strumenti trovati ([`CatalogIndex::signatures`]).

use std::collections::BTreeMap;

use serde_json::Value;
use techne_core::{Lang, ToolSpec};

const K1: f64 = 1.2;
const B: f64 = 0.75;

/// Articoli e preposizioni: senza, «di», «un», «il» pesano in query lunghe anche con IDF basso.
const STOP: &[&str] = &[
    "il", "lo", "la", "i", "gli", "le", "un", "uno", "una", "di", "a", "da", "in", "con", "su", "per", "tra", "fra", "del",
    "dello", "della", "dei", "degli", "delle", "al", "allo", "alla", "ai", "agli", "alle", "dal", "dalla", "nel", "nella", "e",
    "ed", "o", "che", "quanto", "quanti", "quanta", "quante", "qual", "quale", "quali", "cosa", "come", "sono", "inoltre",
];

fn fold(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ä' => 'a',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ò' | 'ó' | 'ô' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        c => c,
    }
}

/// Minuscole, accenti piegati, parole alfanumeriche (anche `_` separa), senza stopword e con la vocale
/// finale tolta dalle parole di più di tre lettere («integrale»/«integrali» → «integral»).
pub fn tokenize(text: &str) -> Vec<String> {
    text.to_lowercase()
        .chars()
        .map(fold)
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .filter(|w| !STOP.contains(w))
        .map(|w| {
            let mut s = w.to_string();
            if s.chars().count() > 3 && s.ends_with(['a', 'e', 'i', 'o', 'u']) {
                s.pop();
            }
            s
        })
        .collect()
}

/// Nome e modulo pesano doppio: il nome di uno strumento è il suo innesco più preciso.
fn document(s: &ToolSpec) -> Vec<String> {
    let mut t = tokenize(&s.name);
    t.extend(tokenize(&s.name));
    t.extend(tokenize(&s.module));
    t.extend(tokenize(&s.description));
    t.extend(tokenize(s.when_to_use.as_deref().unwrap_or("")));
    if let Some(props) = s.input_schema.get("properties").and_then(Value::as_object) {
        for (name, schema) in props {
            t.extend(tokenize(name));
            t.extend(tokenize(schema.get("description").and_then(Value::as_str).unwrap_or("")));
        }
    }
    t
}

#[derive(Debug, Clone)]
pub struct CatalogIndex {
    names: Vec<String>,
    lens: Vec<f64>,
    avg_len: f64,
    /// Termine → (documento, frequenza nel documento), documenti in ordine crescente.
    postings: BTreeMap<String, Vec<(usize, u32)>>,
}

impl CatalogIndex {
    pub fn new(specs: &[ToolSpec]) -> Self {
        let mut postings: BTreeMap<String, Vec<(usize, u32)>> = BTreeMap::new();
        let mut lens = Vec::with_capacity(specs.len());
        for (i, s) in specs.iter().enumerate() {
            let toks = document(s);
            lens.push(toks.len() as f64);
            let mut tf: BTreeMap<String, u32> = BTreeMap::new();
            for t in toks {
                *tf.entry(t).or_default() += 1;
            }
            for (t, n) in tf {
                postings.entry(t).or_default().push((i, n));
            }
        }
        let avg_len = if lens.is_empty() { 0.0 } else { lens.iter().sum::<f64>() / lens.len() as f64 };
        CatalogIndex { names: specs.iter().map(|s| s.name.clone()).collect(), lens, avg_len, postings }
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    /// Indici in `specs` dei migliori `k`, con punteggio BM25; solo punteggi > 0, a pari punteggio per nome.
    fn ranked(&self, query: &str, k: usize) -> Vec<(usize, f64)> {
        let mut terms = tokenize(query);
        terms.sort();
        terms.dedup();
        let n = self.names.len() as f64;
        let mut score = vec![0.0f64; self.names.len()];
        for t in &terms {
            let Some(list) = self.postings.get(t) else { continue };
            let df = list.len() as f64;
            let idf = (1.0 + (n - df + 0.5) / (df + 0.5)).ln();
            for &(d, tf) in list {
                let tf = f64::from(tf);
                score[d] += idf * tf * (K1 + 1.0) / (tf + K1 * (1.0 - B + B * self.lens[d] / self.avg_len));
            }
        }
        let mut hits: Vec<(usize, f64)> = score.into_iter().enumerate().filter(|&(_, s)| s > 0.0).collect();
        hits.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| self.names[a.0].cmp(&self.names[b.0])));
        hits.truncate(k);
        hits
    }

    /// I migliori `k` strumenti per `query`: `(nome, punteggio)`, dal più pertinente.
    pub fn search(&self, query: &str, k: usize) -> Vec<(String, f64)> {
        self.ranked(query, k).into_iter().map(|(i, s)| (self.names[i].clone(), s)).collect()
    }

    /// Le firme complete dei migliori `k` in `lang`, separate da una riga vuota; `specs` è lo stesso
    /// slice da cui l'indice è stato costruito. Vuoto se non c'è nessun risultato.
    pub fn signatures(&self, specs: &[ToolSpec], lang: Lang, query: &str, k: usize) -> String {
        debug_assert_eq!(specs.len(), self.names.len());
        let sigs: Vec<String> = self.ranked(query, k).into_iter().map(|(i, _)| super::signature(lang, &specs[i])).collect();
        sigs.join("\n")
    }
}

#[cfg(test)]
mod tests;
