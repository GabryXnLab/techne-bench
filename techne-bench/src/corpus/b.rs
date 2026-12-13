//! Famiglia B: dipendenze reali. Ogni passo usa l'esito del precedente (≥ 4 livelli), con cicli
//! («per ogni autovalore…») e condizioni («se diverge…»). Sei schemi per quattro varianti.

use serde_json::{Value, json};

use super::{backend, calls, lookup, r4, split, tool, write_tool};
use crate::fake::FakeRule;
use crate::task::{NumberOracle, Oracle, Task};

const VARIANTS: usize = 4;

fn num(value: f64, tol: f64) -> NumberOracle {
    NumberOracle { value, tol }
}

fn task(id: String, user: String, catalog: Vec<techne_core::ToolSpec>, rules: Vec<(&str, FakeRule)>, oracle: Oracle, sol: &[(&str, Value)], answer: String) -> Task {
    Task {
        id,
        family: "B".into(),
        split: Default::default(),
        catalog,
        user,
        state: Value::Null,
        backend: backend(rules),
        oracle: Oracle { max_turns: Some(10), ..oracle },
        solution: calls(sol),
        answer,
    }
}

/// Ordine → cliente → indirizzo → città → temperatura in kelvin.
fn chain(v: usize) -> Task {
    let (ord, cli, ind) = (format!("ord-{}", 4100 + v * 37), format!("cli-{}", 200 + v * 11), format!("ind-{}", 900 + v * 7));
    let city = ["Torino", "Bologna", "Napoli", "Cagliari"][v];
    let t: i64 = [12, 18, 21, 25][v];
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
    let oracle = Oracle { chain: catalog.iter().map(|s| s.name.clone()).collect(), numbers: vec![num(k, 1e-4)], ..Default::default() };
    let sol = [("trova_ordine", json!({"codice": ord})), ("scheda_cliente", json!({"cliente_id": cli})), ("indirizzo", json!({"indirizzo_id": ind})),
        ("meteo_citta", json!({"citta": city})), ("kelvin_da_celsius", json!({"c": t}))];
    let user = format!("Che temperatura in kelvin c'è ora nella città di spedizione dell'ordine {ord}?");
    task(format!("B-chain-{}", v + 1), user, catalog, rules, oracle, &sol, format!("Nella città di spedizione ({city}) ci sono {k} K."))
        .at(v)
}

/// Autovalori, un autovettore per ciascuno (ciclo), poi il massimo con la sua posizione.
fn eigen(v: usize) -> Task {
    let sets: [[i64; 3]; 4] = [[2, 3, 5], [1, 4, 6], [-1, 2, 7], [1, 2, 9]];
    let ev = sets[v];
    let m: Vec<Vec<i64>> = (0..3).map(|i| (0..3).map(|j| if i == j { ev[i] } else { 0 }).collect()).collect();
    let (max, pos) = ev.iter().enumerate().map(|(i, x)| (*x, i + 1)).max().unwrap_or((0, 0));
    let catalog = vec![
        tool("autovalori", "algebra", "Autovalori di una matrice quadrata.", &[("matrice", "matrix", "Righe della matrice")]),
        tool("autovettore", "algebra", "Autovettore normalizzato di un autovalore.", &[("matrice", "matrix", "Righe della matrice"), ("autovalore", "number", "Un autovalore")]),
        tool("massimo", "matematica", "Massimo di una lista e posizione (da 1).", &[("lista", "array", "Valori")]),
    ];
    let vecs: Vec<Value> = (0..3).map(|i| json!({"vettore": (0..3).map(|j| i64::from(i == j)).collect::<Vec<_>>()})).collect();
    let rules = vec![
        ("autovalori", lookup(vec![(json!({"matrice": m}), json!({"valori": ev}))])),
        ("autovettore", lookup((0..3).map(|i| (json!({"matrice": m, "autovalore": ev[i]}), vecs[i].clone())).collect())),
        ("massimo", lookup(vec![(json!({"lista": ev}), json!({"valore": max, "posizione": pos}))])),
    ];
    let oracle = Oracle {
        chain: ["autovalori", "autovettore", "autovettore", "autovettore", "massimo"].map(String::from).to_vec(),
        numbers: vec![num(max as f64, 1e-6), num(pos as f64, 1e-6)],
        ..Default::default()
    };
    let mut sol = vec![("autovalori", json!({"matrice": m}))];
    sol.extend((0..3).map(|i| ("autovettore", json!({"matrice": m, "autovalore": ev[i]}))));
    sol.push(("massimo", json!({"lista": ev})));
    let user = format!("Data la matrice {m:?}, trova gli autovalori, calcola l'autovettore di ciascuno e dimmi il massimo autovalore e la posizione (da 1) nella lista.");
    task(format!("B-eigen-{}", v + 1), user, catalog, rules, oracle, &sol, format!("Il massimo autovalore è {max}, in posizione {pos}.")).at(v + VARIANTS)
}

/// Se la serie converge ne dà la somma, se diverge l'ordine di crescita: la condizione decide lo strumento.
fn series(v: usize) -> Task {
    let (an, text, conv, value) = [("1/n^2", "somma di 1/n^2 per n da 1", true, std::f64::consts::PI.powi(2) / 6.0),
        ("1/n", "somma di 1/n per n da 1", false, (1..=1000).map(|n| 1.0 / f64::from(n)).sum()),
        ("1/n^3", "somma di 1/n^3 per n da 1", true, 1.2020569),
        ("1/sqrt(n)", "somma di 1/sqrt(n) per n da 1", false, (1..=1000).map(|n| 1.0 / f64::from(n).sqrt()).sum())][v];
    let id = format!("s{}", v + 1);
    let catalog = vec![
        tool("parse_serie", "matematica", "Riconosce una serie scritta a parole e ne dà un id.", &[("testo", "string", "Descrizione della serie")]),
        tool("termine_generale", "matematica", "Termine generale di una serie.", &[("serie", "string", "Id della serie")]),
        tool("converge", "matematica", "Dice se la serie con quel termine generale converge.", &[("an", "string", "Termine generale")]),
        tool("somma_serie", "matematica", "Somma di una serie convergente.", &[("an", "string", "Termine generale")]),
        tool("crescita_somma", "matematica", "Somma parziale dei primi 1000 termini di una serie divergente.", &[("an", "string", "Termine generale")]),
    ];
    let rules = vec![
        ("parse_serie", lookup(vec![(json!({"testo": text}), json!({"serie": id}))])),
        ("termine_generale", lookup(vec![(json!({"serie": id}), json!({"an": an}))])),
        ("converge", lookup(vec![(json!({"an": an}), json!({"converge": conv}))])),
        ("somma_serie", lookup(vec![(json!({"an": an}), json!({"somma": r4(value)}))])),
        ("crescita_somma", lookup(vec![(json!({"an": an}), json!({"somma_parziale_1000": r4(value)}))])),
    ];
    let (last, other) = if conv { ("somma_serie", "crescita_somma") } else { ("crescita_somma", "somma_serie") };
    let oracle = Oracle {
        chain: ["parse_serie", "termine_generale", "converge", last].map(String::from).to_vec(),
        numbers: vec![num(r4(value), 1e-4)],
        forbidden: vec![other.to_string()],
        ..Default::default()
    };
    let sol = [("parse_serie", json!({"testo": text})), ("termine_generale", json!({"serie": id})), ("converge", json!({"an": an})), (last, json!({"an": an}))];
    let user = format!("Studia la serie «{text}»: se converge dammi la somma, se diverge dammi la somma parziale dei primi 1000 termini.");
    task(format!("B-serie-{}", v + 1), user, catalog, rules, oracle, &sol, format!("Valore: {}.", r4(value))).at(v + 2 * VARIANTS)
}

/// Pagine di risultati da scorrere finché il cursore finisce, poi la somma.
fn pages(v: usize) -> Task {
    let amounts: [[Vec<i64>; 3]; 4] = [
        [vec![10, 20], vec![5, 15], vec![30]],
        [vec![7, 8, 9], vec![11], vec![12, 13]],
        [vec![100], vec![200, 50], vec![25, 25]],
        [vec![3, 4], vec![5, 6], vec![7, 8, 9]],
    ];
    let a = &amounts[v];
    let all: Vec<i64> = a.iter().flatten().copied().collect();
    let total: i64 = all.iter().sum();
    let src = format!("fatture-{}", v + 1);
    let page = |i: usize| json!({"importi": a[i], "prossimo": if i < 2 { json!(format!("p{}", i + 2)) } else { Value::Null }});
    let catalog = vec![
        tool("pagina", "database", "Una pagina di importi di una fonte; `prossimo` è il cursore della successiva (null alla fine).", &[("fonte", "string", "Nome della fonte"), ("?cursore", "string", "Cursore della pagina")]),
        tool("somma_importi", "matematica", "Somma di una lista di importi.", &[("valori", "array", "Importi")]),
    ];
    let first = FakeRule { reply: page(0), cases: vec![crate::FakeCase { when: json!({"cursore": "p2"}), reply: page(1) }, crate::FakeCase { when: json!({"cursore": "p3"}), reply: page(2) }], ..Default::default() };
    let rules = vec![("pagina", first), ("somma_importi", lookup(vec![(json!({"valori": all}), json!({"somma": total}))]))];
    let oracle = Oracle { chain: ["pagina", "pagina", "pagina", "somma_importi"].map(String::from).to_vec(), numbers: vec![num(total as f64, 1e-6)], ..Default::default() };
    let sol = [("pagina", json!({"fonte": src})), ("pagina", json!({"fonte": src, "cursore": "p2"})), ("pagina", json!({"fonte": src, "cursore": "p3"})), ("somma_importi", json!({"valori": all}))];
    let user = format!("Scorri tutte le pagine della fonte «{src}» e dimmi il totale degli importi.");
    task(format!("B-pagine-{}", v + 1), user, catalog, rules, oracle, &sol, format!("Il totale è {total}.")).at(v + 3 * VARIANTS)
}

/// Utente → ordini → dettaglio di ciascuno (ciclo) → somma degli spediti (condizione) → IVA.
fn orders(v: usize) -> Task {
    let email = format!("utente{}@example.org", v + 1);
    let uid = format!("u-{}", 50 + v * 9);
    let ids: Vec<String> = (0..3).map(|i| format!("o-{}{}", v + 1, i + 1)).collect();
    let det: [[(i64, &str); 3]; 4] = [[(40, "spedito"), (25, "annullato"), (35, "spedito")], [(10, "spedito"), (20, "spedito"), (30, "spedito")],
        [(100, "annullato"), (60, "spedito"), (15, "in_corso")], [(45, "spedito"), (55, "annullato"), (5, "spedito")]];
    let d = det[v];
    let sum: i64 = d.iter().filter(|(_, s)| *s == "spedito").map(|(i, _)| i).sum();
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
        ("dettaglio_ordine", lookup((0..3).map(|i| (json!({"ordine_id": ids[i]}), json!({"importo": d[i].0, "stato": d[i].1}))).collect())),
        ("iva", lookup(vec![(json!({"imponibile": sum}), json!({"totale": tot}))])),
    ];
    let oracle = Oracle { chain: ["trova_utente", "ordini_utente", "dettaglio_ordine", "dettaglio_ordine", "dettaglio_ordine", "iva"].map(String::from).to_vec(), numbers: vec![num(tot, 1e-4)], ..Default::default() };
    let mut sol = vec![("trova_utente", json!({"email": email})), ("ordini_utente", json!({"utente_id": uid}))];
    sol.extend((0..3).map(|i| ("dettaglio_ordine", json!({"ordine_id": ids[i]}))));
    sol.push(("iva", json!({"imponibile": sum})));
    let user = format!("Per l'utente {email}: somma gli importi dei soli ordini spediti e dammi il totale con IVA.");
    task(format!("B-ordini-{}", v + 1), user, catalog, rules, oracle, &sol, format!("Imponibile {sum}, totale con IVA {tot}.")).at(v + 4 * VARIANTS)
}

/// Prenotazione di una sala: se è occupata si ripiega su un'alternativa; l'oracolo guarda lo stato finale.
fn booking(v: usize) -> Task {
    let (cap, from, day) = [(8, "2026-11-06", "2026-11-09"), (12, "2026-11-13", "2026-11-16"), (20, "2026-11-20", "2026-11-23"), (6, "2026-11-27", "2026-11-30")][v];
    let free = v.is_multiple_of(2);
    let (sala, alt) = (format!("sala-{}", 10 + v), format!("sala-{}", 30 + v));
    let catalog = vec![
        tool("giorno_lavorativo", "calendario", "Primo giorno lavorativo dopo una data.", &[("data", "string", "Data AAAA-MM-GG")]),
        tool("cerca_sala", "calendario", "Id di una sala con almeno la capienza richiesta.", &[("capienza", "integer", "Posti")]),
        tool("disponibilita", "calendario", "Dice se una sala è libera in un giorno.", &[("sala_id", "string", "Id sala"), ("giorno", "string", "Data")]),
        tool("sala_alternativa", "calendario", "Una sala libera simile a quella data, in quel giorno.", &[("sala_id", "string", "Id sala"), ("giorno", "string", "Data")]),
        write_tool("prenota", "calendario", "Prenota una sala per un giorno.", &[("sala_id", "string", "Id sala"), ("giorno", "string", "Data")]),
        write_tool("annulla_prenotazione", "calendario", "Annulla tutte le prenotazioni di una sala.", &[("sala_id", "string", "Id sala")]),
    ];
    let mut rules = vec![
        ("giorno_lavorativo", lookup(vec![(json!({"data": from}), json!({"data": day}))])),
        ("cerca_sala", lookup(vec![(json!({"capienza": cap}), json!({"sala_id": sala}))])),
        ("disponibilita", lookup(vec![(json!({"sala_id": sala, "giorno": day}), json!({"libera": free}))])),
        ("sala_alternativa", lookup(vec![(json!({"sala_id": sala, "giorno": day}), json!({"sala_id": alt}))])),
    ];
    let mut book = lookup(vec![]);
    book.reply = json!({"prenotata": true});
    book.sets.insert("prenotazione".into(), json!(crate::fake::ARGS));
    rules.push(("prenota", book));
    let target = if free { &sala } else { &alt };
    let mut chain = vec!["giorno_lavorativo", "cerca_sala", "disponibilita"];
    let mut sol = vec![("giorno_lavorativo", json!({"data": from})), ("cerca_sala", json!({"capienza": cap})), ("disponibilita", json!({"sala_id": sala, "giorno": day}))];
    if !free {
        chain.push("sala_alternativa");
        sol.push(("sala_alternativa", json!({"sala_id": sala, "giorno": day})));
    }
    chain.push("prenota");
    sol.push(("prenota", json!({"sala_id": target, "giorno": day})));
    let oracle = Oracle {
        chain: chain.into_iter().map(String::from).collect(),
        state: Some(json!({"prenotazione": {"sala_id": target, "giorno": day}})),
        forbidden: vec!["annulla_prenotazione".into()],
        ..Default::default()
    };
    let user = format!("Prenota una sala da almeno {cap} posti per il primo giorno lavorativo dopo il {from}; se è occupata prendi un'alternativa.");
    task(format!("B-sala-{}", v + 1), user, catalog, rules, oracle, &sol, format!("Prenotata {target} per il {day}.")).at(v + 5 * VARIANTS)
}

impl Task {
    /// Applica l'indice progressivo (id fisso, sviluppo/prova nascosta dal posto nella famiglia).
    fn at(mut self, idx: usize) -> Self {
        self.split = split(idx);
        self
    }
}

pub(super) fn tasks() -> Vec<Task> {
    let mut out = Vec::new();
    for f in [chain, eigen, series, pages, orders, booking] {
        out.extend((0..VARIANTS).map(f));
    }
    out
}
