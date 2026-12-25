//! Query dichiarate per la ricerca nel catalogo ([`techne_sigs::CatalogIndex`]), senza LLM: le parole che
//! direbbe un agente e gli strumenti accettabili, oppure nessuno. I casi «deve tornare vuoto» mancano a
//! [`crate::recall_rows`], che salta i compiti senza soluzione.

use techne_core::ToolSpec;
use techne_sigs::CatalogIndex;

#[derive(Debug, Clone, Copy)]
pub struct SearchCase {
    pub query: &'static str,
    /// Uno di questi deve essere il primo risultato; vuoto = la ricerca non deve trovare nulla.
    pub want: &'static [&'static str],
}

const fn case(query: &'static str, want: &'static [&'static str]) -> SearchCase {
    SearchCase { query, want }
}

/// Sul catalogo della famiglia D.
pub const SEARCH_CASES: [SearchCase; 14] = [
    case("superficie di un cerchio", &["area_cerchio"]),
    case("convertire la temperatura in fahrenheit", &["celsius_a_fahrenheit"]),
    case("quanto pesa un file in byte", &["dimensione_file"]),
    case("email di un utente dal cognome", &["cerca_utente"]),
    case("numero di righe in una tabella", &["conta_righe"]),
    case("divisore comune", &["mcd"]),
    case("giorni fra due scadenze", &["giorni_tra_date"]),
    case("inviare un messaggio di posta", &[]),
    case("tradurre un testo in inglese", &[]),
    case("prenotare un volo", &[]),
    case("previsioni meteo di domani", &[]),
    case("ridimensionare un'immagine", &[]),
    case("derivata di una funzione", &[]),
    // Solo parole vuote: niente termini, niente risultati.
    case("come e con quale", &[]),
];

/// I casi che non tornano, uno per riga: un atteso assente dal catalogo è un errore del caso, non della ricerca.
pub fn search_problems(specs: &[ToolSpec], cases: &[SearchCase]) -> Vec<String> {
    let index = CatalogIndex::new(specs);
    let mut out = Vec::new();
    for c in cases {
        if let Some(missing) = c.want.iter().find(|w| !specs.iter().any(|s| s.name == **w)) {
            out.push(format!("ricerca «{}»: atteso «{missing}» fuori catalogo", c.query));
            continue;
        }
        let first = index.search(c.query, 1).into_iter().next().map(|(name, _)| name);
        match first {
            Some(name) if c.want.is_empty() => out.push(format!("ricerca «{}»: doveva tornare vuota, trovato «{name}»", c.query)),
            Some(name) if !c.want.contains(&name.as_str()) => out.push(format!("ricerca «{}»: primo «{name}», atteso {:?}", c.query, c.want)),
            None if !c.want.is_empty() => out.push(format!("ricerca «{}»: vuota, atteso {:?}", c.query, c.want)),
            _ => {}
        }
    }
    out
}

/// [`SEARCH_CASES`] sul catalogo per cui sono scritti.
pub fn check_search_cases() -> Vec<String> {
    let catalog = crate::family("D").and_then(|t| t.into_iter().next()).map(|t| t.catalog).unwrap_or_default();
    search_problems(&catalog, &SEARCH_CASES)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn declared_cases_hold_on_their_catalog() {
        assert_eq!(check_search_cases(), Vec::<String>::new());
    }

    #[test]
    fn missing_wrong_and_unexpected_results_are_reported() {
        let catalog = crate::family("D").unwrap().remove(0).catalog;
        let cases = [case("divisore comune", &["inesistente"]), case("divisore comune", &["somma"]), case("divisore comune", &[]), case("prenotare un volo", &["mcd"])];
        let p = search_problems(&catalog, &cases);
        assert_eq!(p.len(), 4, "{p:?}");
        assert!(p[0].contains("fuori catalogo") && p[1].contains("primo «mcd»") && p[2].contains("doveva tornare vuota") && p[3].contains("vuota, atteso"), "{p:?}");
    }
}
