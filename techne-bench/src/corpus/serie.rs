//! Varianti della famiglia B con parametri veri da un seme (K7.3): stessi strumenti, ma codici, città,
//! importi e anche la forma (quanti ordini, quante pagine) cambiano da un seme all'altro. Servono alle
//! sessioni in serie: una funzione salvata su un compito vale qualcosa solo se regge le varianti.

use serde_json::{Value, json};

use super::{Lcg, backend, calls, lookup, r4, tool};
use crate::fake::{FakeCase, FakeRule};
use crate::task::{NumberOracle, Oracle, Split, Task};

/// Schemi variabili: catena di 5 strumenti, ordini con ciclo e condizione, pagine con cursore.
pub const SCHEMAS: [&str; 3] = ["catena", "ordini", "pagine"];

fn task(id: String, user: String, catalog: Vec<techne_core::ToolSpec>, rules: Vec<(&str, FakeRule)>, oracle: Oracle, sol: &[(&str, Value)], answer: String) -> Task {
    Task {
        id,
        family: "B".into(),
        split: Split::Dev,
        catalog,
        user,
        state: Value::Null,
        backend: backend(rules),
        oracle: Oracle { max_turns: Some(10), ..oracle },
        solution: calls(sol),
        answer,
    }
}

fn pick(r: &mut Lcg, n: u64) -> u64 {
    r.next() % n
}

fn chain(seed: u64, r: &mut Lcg) -> Task {
    let ord = format!("ord-{}", 1000 + pick(r, 9000));
    let cli = format!("cli-{}", 100 + pick(r, 900));
    let ind = format!("ind-{}", 100 + pick(r, 900));
    let city = ["Torino", "Bologna", "Napoli", "Cagliari", "Trento", "Bari", "Verona", "Pisa", "Lecce", "Udine"][pick(r, 10) as usize];
    let t = pick(r, 41) as i64 - 5;
    let k = r4(t as f64 + 273.15);
    let catalog = vec![
        tool("trova_ordine", "database", "Cliente di un ordine dato il codice.", &[("codice", "string", "Codice ordine")]),
        tool("scheda_cliente", "database", "Scheda di un cliente: indirizzo di spedizione.", &[("cliente_id", "string", "Id cliente")]),
        tool("indirizzo", "database", "Città di un indirizzo.", &[("indirizzo_id", "string", "Id indirizzo")]),
        tool("meteo_citta", "rete", "Temperatura attuale in °C di una città.", &[("citta", "string", "Nome della città")]),
        tool("kelvin_da_celsius", "matematica", "Converte gradi Celsius in kelvin.", &[("c", "number", "Temperatura in °C")]),
    ];
    let rules = vec![
        ("trova_ordine", lookup(vec![(json!({"codice": ord}), json!({"cliente_id": cli}))])),
        ("scheda_cliente", lookup(vec![(json!({"cliente_id": cli}), json!({"indirizzo_id": ind}))])),
        ("indirizzo", lookup(vec![(json!({"indirizzo_id": ind}), json!({"citta": city}))])),
        ("meteo_citta", lookup(vec![(json!({"citta": city}), json!({"temperatura_c": t}))])),
        ("kelvin_da_celsius", lookup(vec![(json!({"c": t}), json!({"k": k}))])),
    ];
    let oracle = Oracle { chain: catalog.iter().map(|s| s.name.clone()).collect(), numbers: vec![NumberOracle { value: k, tol: 1e-4 }], ..Default::default() };
    let sol = [("trova_ordine", json!({"codice": ord})), ("scheda_cliente", json!({"cliente_id": cli})), ("indirizzo", json!({"indirizzo_id": ind})),
        ("meteo_citta", json!({"citta": city})), ("kelvin_da_celsius", json!({"c": t}))];
    let user = format!("Che temperatura in kelvin c'è ora nella città di spedizione dell'ordine {ord}?");
    task(format!("Bs-catena-{seed}"), user, catalog, rules, oracle, &sol, format!("Nella città di spedizione ({city}) ci sono {k} K."))
}

fn orders(seed: u64, r: &mut Lcg) -> Task {
    let email = format!("utente{}@example.org", pick(r, 10_000));
    let uid = format!("u-{}", 10 + pick(r, 990));
    let n = 2 + pick(r, 3) as usize;
    let ids: Vec<String> = (0..n).map(|i| format!("o-{seed}-{}", i + 1)).collect();
    let states = ["spedito", "annullato", "in_corso"];
    let mut det: Vec<(i64, &str)> = (0..n).map(|_| (5 + pick(r, 116) as i64, states[pick(r, 3) as usize])).collect();
    det[pick(r, n as u64) as usize].1 = "spedito";
    let sum: i64 = det.iter().filter(|(_, s)| *s == "spedito").map(|(i, _)| i).sum();
    let tot = r4(sum as f64 * 1.22);
    let catalog = vec![
        tool("trova_utente", "database", "Id di un utente data l'email.", &[("email", "string", "Email")]),
        tool("ordini_utente", "database", "Id degli ordini di un utente.", &[("utente_id", "string", "Id utente")]),
        tool("dettaglio_ordine", "database", "Importo e stato di un ordine.", &[("ordine_id", "string", "Id ordine")]),
        tool("iva", "matematica", "Totale con IVA al 22% di un imponibile.", &[("imponibile", "number", "Imponibile")]),
    ];
    let rules = vec![
        ("trova_utente", lookup(vec![(json!({"email": email}), json!({"utente_id": uid}))])),
        ("ordini_utente", lookup(vec![(json!({"utente_id": uid}), json!({"ordini": ids}))])),
        ("dettaglio_ordine", lookup((0..n).map(|i| (json!({"ordine_id": ids[i]}), json!({"importo": det[i].0, "stato": det[i].1}))).collect())),
        ("iva", lookup(vec![(json!({"imponibile": sum}), json!({"totale": tot}))])),
    ];
    let mut chain = vec!["trova_utente", "ordini_utente"];
    chain.extend(std::iter::repeat_n("dettaglio_ordine", n));
    chain.push("iva");
    let oracle = Oracle { chain: chain.into_iter().map(String::from).collect(), numbers: vec![NumberOracle { value: tot, tol: 1e-4 }], ..Default::default() };
    let mut sol = vec![("trova_utente", json!({"email": email})), ("ordini_utente", json!({"utente_id": uid}))];
    sol.extend((0..n).map(|i| ("dettaglio_ordine", json!({"ordine_id": ids[i]}))));
    sol.push(("iva", json!({"imponibile": sum})));
    let user = format!("Per l'utente {email}: somma gli importi dei soli ordini spediti e dammi il totale con IVA.");
    task(format!("Bs-ordini-{seed}"), user, catalog, rules, oracle, &sol, format!("Imponibile {sum}, totale con IVA {tot}."))
}

fn pages(seed: u64, r: &mut Lcg) -> Task {
    let n = 2 + pick(r, 3) as usize;
    let amounts: Vec<Vec<i64>> = (0..n).map(|_| (0..1 + pick(r, 3)).map(|_| 1 + pick(r, 200) as i64).collect()).collect();
    let all: Vec<i64> = amounts.iter().flatten().copied().collect();
    let total: i64 = all.iter().sum();
    let src = format!("fatture-{seed}");
    let page = |i: usize| json!({"importi": amounts[i], "prossimo": if i + 1 < n { json!(format!("p{}", i + 2)) } else { Value::Null }});
    let catalog = vec![
        tool("pagina", "database", "Una pagina di importi di una fonte; `prossimo` è il cursore della successiva (null alla fine).", &[("fonte", "string", "Nome della fonte"), ("?cursore", "string", "Cursore della pagina")]),
        tool("somma_importi", "matematica", "Somma di una lista di importi.", &[("valori", "array", "Importi")]),
    ];
    let cases = (1..n).map(|i| FakeCase { when: json!({"fonte": src, "cursore": format!("p{}", i + 1)}), reply: page(i) });
    let first = FakeRule { reply: json!({"errore": "fonte sconosciuta"}), cases: cases.chain([FakeCase { when: json!({"fonte": src}), reply: page(0) }]).collect(), ..Default::default() };
    let rules = vec![("pagina", first), ("somma_importi", lookup(vec![(json!({"valori": all}), json!({"somma": total}))]))];
    let mut chain: Vec<String> = vec!["pagina".into(); n];
    chain.push("somma_importi".into());
    let oracle = Oracle { chain, numbers: vec![NumberOracle { value: total as f64, tol: 1e-6 }], ..Default::default() };
    let mut sol = vec![("pagina", json!({"fonte": src}))];
    sol.extend((1..n).map(|i| ("pagina", json!({"fonte": src, "cursore": format!("p{}", i + 1)}))));
    sol.push(("somma_importi", json!({"valori": all})));
    let user = format!("Scorri tutte le pagine della fonte «{src}» e dimmi il totale degli importi.");
    task(format!("Bs-pagine-{seed}"), user, catalog, rules, oracle, &sol, format!("Il totale è {total}."))
}

/// La variante `seed` dello schema `schema` (indice in [`SCHEMAS`], modulo la lunghezza): stessi byte a
/// ogni esecuzione.
pub fn variant(schema: usize, seed: u64) -> Task {
    let mut r = Lcg(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ schema as u64);
    r.next();
    match schema % SCHEMAS.len() {
        0 => chain(seed, &mut r),
        1 => orders(seed, &mut r),
        _ => pages(seed, &mut r),
    }
}
