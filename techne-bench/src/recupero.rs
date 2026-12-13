//! Recupero offline (K4.4, senza LLM): la query è il testo dell'utente, l'oro sono gli strumenti della
//! soluzione di riferimento; `recall@k` e MRR di [`techne_sigs::CatalogIndex`] per famiglia e per
//! dimensione del catalogo. Separa la qualità del recupero dalla precisione finale del modello.

use std::collections::BTreeMap;

use techne_sigs::CatalogIndex;

use crate::task::Task;

#[derive(Debug, Clone, PartialEq)]
pub struct RecallRow {
    pub family: String,
    /// Strumenti nel catalogo del compito.
    pub catalog: usize,
    pub tasks: usize,
    /// Media sui compiti della quota di strumenti d'oro nei primi k, un valore per ogni k richiesto.
    pub recall: Vec<f64>,
    /// Media di 1 / rango del primo strumento d'oro (0 se non compare).
    pub mrr: f64,
}

/// Recall@k di un compito: oro trovato nei primi `k` / oro.
fn recall_at(ranked: &[String], gold: &[&str], k: usize) -> f64 {
    let found = gold.iter().filter(|g| ranked.iter().take(k).any(|r| r == *g)).count();
    found as f64 / gold.len() as f64
}

/// Una riga per (famiglia, dimensione del catalogo), ordinate; i compiti senza soluzione (irrilevanza) non contano.
pub fn recall_rows(tasks: &[Task], ks: &[usize]) -> Vec<RecallRow> {
    let mut groups: BTreeMap<(String, usize), (usize, Vec<f64>, f64)> = BTreeMap::new();
    for t in tasks.iter().filter(|t| !t.solution.is_empty()) {
        let mut gold: Vec<&str> = t.solution.iter().map(|c| c.tool.as_str()).collect();
        gold.sort_unstable();
        gold.dedup();
        let ranked: Vec<String> = CatalogIndex::new(&t.catalog).search(&t.user, t.catalog.len()).into_iter().map(|(n, _)| n).collect();
        let rr = ranked.iter().position(|r| gold.contains(&r.as_str())).map_or(0.0, |i| 1.0 / (i as f64 + 1.0));
        let g = groups.entry((t.family.clone(), t.catalog.len())).or_insert_with(|| (0, vec![0.0; ks.len()], 0.0));
        g.0 += 1;
        for (acc, &k) in g.1.iter_mut().zip(ks) {
            *acc += recall_at(&ranked, &gold, k);
        }
        g.2 += rr;
    }
    groups
        .into_iter()
        .map(|((family, catalog), (n, rec, rr))| RecallRow {
            family,
            catalog,
            tasks: n,
            recall: rec.into_iter().map(|r| r / n as f64).collect(),
            mrr: rr / n as f64,
        })
        .collect()
}

/// Tabella markdown delle righe.
pub fn recall_table(rows: &[RecallRow], ks: &[usize]) -> String {
    let head: Vec<String> = ks.iter().map(|k| format!("recall@{k}")).collect();
    let mut out = format!("| fam | strumenti | compiti | {} | MRR |\n|---|---|---|{}---|\n", head.join(" | "), "---|".repeat(ks.len()));
    for r in rows {
        let rec: Vec<String> = r.recall.iter().map(|x| format!("{:.1}%", x * 100.0)).collect();
        out.push_str(&format!("| {} | {} | {} | {} | {:.3} |\n", r.family, r.catalog, r.tasks, rec.join(" | "), r.mrr));
    }
    out
}
