use serde_json::json;

use super::*;

fn t(name: &str, module: &str, desc: &str, param: &str) -> ToolSpec {
    ToolSpec::read(
        name,
        module,
        desc,
        json!({"type": "object", "properties": {param: {"type": "string", "description": "valore"}}, "required": [param]}),
    )
}

fn catalog() -> Vec<ToolSpec> {
    vec![
        t("giorni_tra_date", "calendario", "Giorni di calendario fra due date ISO.", "da"),
        t("giorno_settimana", "calendario", "Giorno della settimana di una data ISO.", "data"),
        t("area_cerchio", "matematica", "Area di un cerchio dato il raggio.", "raggio"),
        t("leggi_file", "file", "Legge un file e ne restituisce il contenuto.", "percorso"),
        t("stato_http", "rete", "Codice di stato HTTP di un indirizzo.", "url"),
    ]
}

#[test]
fn tokens_fold_accents_stem_and_drop_stopwords() {
    assert_eq!(tokenize("Qual è l'Area dei Cerchi? città_x"), ["l", "are", "cerch", "citt", "x"]);
    assert_eq!(tokenize("integrale integrali"), ["integral", "integral"]);
}

#[test]
fn ranks_the_obvious_tool_first() {
    let idx = CatalogIndex::new(&catalog());
    let top = |q: &str| idx.search(q, 3).into_iter().map(|(n, _)| n).collect::<Vec<_>>();
    assert_eq!(top("area del cerchio di raggio 3")[0], "area_cerchio");
    assert_eq!(top("che giorno della settimana è il 2026-11-06")[0], "giorno_settimana");
    assert_eq!(top("codice http dell'indirizzo")[0], "stato_http");
    assert_eq!(top("giorni fra due date")[0], "giorni_tra_date");
    assert!(top("zzz inesistente").is_empty());
    assert!(top("").is_empty());
}

#[test]
fn is_deterministic_byte_for_byte_and_ties_go_by_name() {
    let c = catalog();
    let (a, b) = (CatalogIndex::new(&c), CatalogIndex::new(&c));
    for q in ["data iso", "file", "calendario giorni", "cerchio"] {
        assert_eq!(format!("{:?}", a.search(q, 5)), format!("{:?}", b.search(q, 5)));
    }
    let tie = vec![t("beta", "m", "Uguale.", "x"), t("alfa", "m", "Uguale.", "x")];
    let names: Vec<String> = CatalogIndex::new(&tie).search("uguale", 2).into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["alfa", "beta"]);
}

#[test]
fn signatures_are_complete_and_k_limits() {
    let c = catalog();
    let idx = CatalogIndex::new(&c);
    let s = idx.signatures(&c, Lang::TypeScript, "area cerchio", 1);
    assert_eq!(s, crate::signature(Lang::TypeScript, &c[2]));
    assert_eq!(idx.search("data", 1).len(), 1);
    assert_eq!(idx.signatures(&c, Lang::Python, "zzz", 3), "");
}
