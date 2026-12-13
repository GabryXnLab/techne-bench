//! Famiglia E «quaderno»: scrivere una pagina con costruttori di blocco (titolo, formula, grafico, matrice, simulazione),
//! far arrivare alla pagina un valore calcolato da uno strumento, modificare un solo nodo di una pagina data.
//! Il catalogo è lo stesso per tutti i compiti; lo stato del backend è la pagina (una chiave per costruttore).

// 6.28 è un estremo scritto così nel testo dei compiti, non un TAU approssimato.
#![allow(clippy::approx_constant)]

use serde_json::{Value, json};
use techne_core::ToolSpec;

use super::{backend, calls, lookup, split, tool};
use crate::fake::{ARGS, FakeRule};
use crate::task::{Oracle, Task};

const BLOCKS: [&str; 7] = ["titolo", "testo", "formula", "grafico", "matrice", "simula", "risultato"];

fn catalog() -> Vec<ToolSpec> {
    vec![
        tool("titolo", "quaderno", "Aggiunge alla pagina il titolo.", &[("text", "string", "Testo del titolo")]),
        tool("testo", "quaderno", "Aggiunge alla pagina un paragrafo di testo in Markdown.", &[("md", "string", "Testo in Markdown")]),
        tool("formula", "quaderno", "Aggiunge alla pagina una formula.", &[("expr", "string", "Formula, per esempio «x = a*b»"), ("?legend", "string", "Legenda dei simboli")]),
        tool("grafico", "quaderno", "Aggiunge alla pagina il grafico di una funzione di x su un intervallo.", &[("f", "string", "Funzione di x, per esempio «sin(x)»"), ("da", "number", "Inizio dell'intervallo"), ("a", "number", "Fine dell'intervallo")]),
        tool("matrice", "quaderno", "Aggiunge alla pagina una matrice, una riga di numeri per ogni riga.", &[("righe", "matrix", "Righe della matrice")]),
        tool("simula", "quaderno", "Aggiunge alla pagina una simulazione fisica di un modello con i suoi parametri.", &[("modello", "string", "Nome del modello, per esempio «pendolo»"), ("parametri", "object", "Parametri numerici del modello, per nome")]),
        tool("risultato", "quaderno", "Aggiunge alla pagina un numero calcolato, con la sua etichetta. Il valore va preso da uno strumento di calcolo, mai stimato.", &[("etichetta", "string", "Che cosa misura il numero"), ("valore", "number", "Valore calcolato")]),
        tool("risolvi", "calcolo", "Risolve un'equazione in x e dà le soluzioni reali, in ordine crescente.", &[("eq", "string", "Equazione, per esempio «x^2 - 2 = 0»")]),
        tool("autovalori", "calcolo", "Calcola gli autovalori di una matrice quadrata, in ordine crescente.", &[("m", "matrix", "Matrice quadrata")]),
        tool("integra", "calcolo", "Calcola l'integrale definito di una funzione di x.", &[("f", "string", "Funzione di x"), ("da", "number", "Estremo inferiore"), ("a", "number", "Estremo superiore")]),
    ]
}

/// I costruttori rispondono sempre «ok» col numero del blocco e scrivono i loro argomenti nello stato.
fn rules(extra: Vec<(&'static str, FakeRule)>) -> std::collections::BTreeMap<String, FakeRule> {
    let mut v: Vec<(&str, FakeRule)> = BLOCKS
        .iter()
        .enumerate()
        .map(|(n, b)| (*b, FakeRule { reply: json!({"blocco": n + 1}), sets: [(b.to_string(), json!(ARGS))].into(), ..Default::default() }))
        .collect();
    v.extend(extra);
    backend(v)
}

fn num(x: f64) -> String {
    if x.fract() == 0.0 { format!("{}", x as i64) } else { x.to_string() }
}

struct Page {
    argomento: &'static str,
    titolo: &'static str,
    testo: Option<&'static str>,
    formula: &'static str,
    f: &'static str,
    range: (f64, f64),
    matrice: Option<Value>,
    modello: &'static str,
    params: Value,
}

fn pages() -> Vec<Page> {
    let p = |argomento, titolo, testo, formula, f, range, matrice, modello, params| Page { argomento, titolo, testo, formula, f, range, matrice, modello, params };
    vec![
        p("il moto armonico", "Moto armonico", None, "x(t) = A*cos(w*t + phi)", "cos(2*x)", (0.0, 6.28), None, "oscillatore_armonico", json!({"massa": 0.5, "k": 20})),
        p("il pendolo semplice", "Pendolo semplice", None, "T = 2*pi*sqrt(L/g)", "sin(x)/x", (0.1, 10.0), None, "pendolo", json!({"lunghezza": 1.5, "theta0": 0.3})),
        p("la caduta con attrito viscoso", "Caduta con attrito", None, "m*dv/dt = m*g - b*v", "9.8*(1 - exp(-x))", (0.0, 5.0), None, "caduta_con_attrito", json!({"massa": 2, "b": 0.4})),
        p("il moto parabolico", "Moto parabolico", None, "y = x*tan(a) - g*x^2/(2*v0^2*cos(a)^2)", "x^2 - 4*x + 3", (-1.0, 5.0), None, "moto_parabolico", json!({"v0": 20, "angolo": 45})),
        p("gli autovalori di una matrice 2x2", "Autovalori", None, "det(A - l*I) = 0", "(2 - x)^2 - 1", (0.0, 4.0), Some(json!([[2, 1], [1, 2]])), "molle_accoppiate", json!({"k": 10, "m": 1})),
        p("il decadimento radioattivo", "Decadimento radioattivo", Some("Il numero di nuclei cala in modo esponenziale."), "N(t) = N0*exp(-l*t)", "exp(-x/2)", (0.0, 10.0), None, "decadimento_radioattivo", json!({"n0": 1000, "lambda": 0.3})),
        p("la rotazione di un corpo rigido", "Corpo rigido", None, "L = I*w", "x^3 - 3*x", (-3.0, 3.0), Some(json!([[0, -1], [1, 0]])), "corpo_rigido_rotante", json!({"momento": 2.5, "omega0": 4})),
        p("la carica di un circuito RC", "Circuito RC", Some("Il condensatore si carica attraverso la resistenza."), "V(t) = V0*(1 - exp(-t/(R*C)))", "1 - exp(-x)", (0.0, 6.0), None, "circuito_rc", json!({"r": 1000, "c": 0.001})),
    ]
}

impl Page {
    fn calls(&self) -> Vec<(&'static str, Value)> {
        let mut v = vec![("titolo", json!({"text": self.titolo}))];
        if let Some(t) = self.testo {
            v.push(("testo", json!({"md": t})));
        }
        v.push(("formula", json!({"expr": self.formula})));
        v.push(("grafico", json!({"f": self.f, "da": self.range.0, "a": self.range.1})));
        if let Some(m) = &self.matrice {
            v.push(("matrice", json!({"righe": m})));
        }
        v.push(("simula", json!({"modello": self.modello, "parametri": self.params})));
        v
    }

    /// La pagina come programma, nel testo dei compiti di modifica.
    fn program(&self) -> String {
        self.calls().iter().map(|(t, a)| format!("{t}({a});")).collect::<Vec<_>>().join("\n")
    }
}

fn state_of(calls: &[(&'static str, Value)]) -> Value {
    Value::Object(calls.iter().map(|(t, a)| (t.to_string(), a.clone())).collect())
}

fn write_tasks() -> Vec<Task> {
    pages()
        .iter()
        .enumerate()
        .map(|(i, pg)| {
            let cs = pg.calls();
            let mut parts = vec![format!("titolo «{}»", pg.titolo)];
            if let Some(t) = pg.testo {
                parts.push(format!("un paragrafo di testo «{t}»"));
            }
            parts.push(format!("la formula {}", pg.formula));
            parts.push(format!("il grafico di f(x) = {} su [{}, {}]", pg.f, num(pg.range.0), num(pg.range.1)));
            if let Some(m) = &pg.matrice {
                parts.push(format!("la matrice {m}"));
            }
            parts.push(format!("la simulazione del modello «{}» con parametri {}", pg.modello, pg.params));
            let verifiable: Vec<_> = cs.iter().filter(|(t, _)| matches!(*t, "grafico" | "matrice" | "simula")).cloned().collect();
            let oracle = Oracle { chain: cs.iter().map(|(t, _)| t.to_string()).collect(), state: Some(state_of(&verifiable)), max_turns: Some(6), ..Default::default() };
            Task {
                id: format!("E-{:02}", i + 1),
                family: "E".into(),
                split: split(i),
                catalog: catalog(),
                user: format!("Scrivi una pagina su {} con, in quest'ordine: {}.", pg.argomento, parts.join(", ")),
                state: Value::Null,
                backend: rules(vec![]),
                oracle,
                solution: calls(&cs),
                answer: "Ho scritto la pagina con tutti i blocchi richiesti.".into(),
            }
        })
        .collect()
}

/// `(utente, strumento di calcolo, argomenti, esito, costruttore, argomenti del costruttore, testo finale)`.
#[allow(clippy::type_complexity)]
fn compute_cases() -> Vec<(&'static str, &'static str, Value, Value, &'static str, Value, String)> {
    vec![
        (
            "Calcola l'integrale di sqrt(x) fra 0 e 2 e mostralo nella pagina come risultato con etichetta «Area sotto la curva».",
            "integra", json!({"f": "sqrt(x)", "da": 0, "a": 2}), json!({"valore": 1.8856181}),
            "risultato", json!({"etichetta": "Area sotto la curva", "valore": 1.8856181}), "Area sotto la curva: 1.8856181.".into(),
        ),
        (
            "Risolvi x^2 - 2 = 0 e metti nella pagina la soluzione positiva come risultato con etichetta «Radice di 2».",
            "risolvi", json!({"eq": "x^2 - 2 = 0"}), json!({"soluzioni": [-1.4142135, 1.4142135]}),
            "risultato", json!({"etichetta": "Radice di 2", "valore": 1.4142135}), "Radice di 2: 1.4142135.".into(),
        ),
        (
            "Trova gli autovalori di [[5, 2], [2, 2]] e metti nella pagina il maggiore come risultato con etichetta «Autovalore massimo».",
            "autovalori", json!({"m": [[5, 2], [2, 2]]}), json!({"valori": [1, 6]}),
            "risultato", json!({"etichetta": "Autovalore massimo", "valore": 6}), "Autovalore massimo: 6.".into(),
        ),
        (
            "Calcola gli autovalori di [[4, 1], [2, 3]] e scrivi nella pagina la matrice diagonale che li ha in ordine crescente.",
            "autovalori", json!({"m": [[4, 1], [2, 3]]}), json!({"valori": [2, 5]}),
            "matrice", json!({"righe": [[2, 0], [0, 5]]}), "Matrice diagonale con gli autovalori 2 e 5.".into(),
        ),
    ]
}

fn compute_tasks() -> Vec<Task> {
    let all = compute_cases();
    all.iter()
        .enumerate()
        .map(|(i, (user, tool, args, reply, block, block_args, answer))| {
            // Un solo caso per compito: ogni altro argomento dà un errore, il numero non si può indovinare.
            let calc = (*tool, lookup(vec![(args.clone(), reply.clone())]));
            let nums = block_args.get("valore").and_then(Value::as_f64).map(|v| crate::task::NumberOracle { value: v, tol: 1e-6 });
            let oracle = Oracle {
                chain: vec![tool.to_string(), block.to_string()],
                state: Some(json!({ *block: block_args })),
                numbers: nums.into_iter().collect(),
                max_turns: Some(5),
                ..Default::default()
            };
            Task {
                id: format!("E-{:02}", 9 + i),
                family: "E".into(),
                split: split(8 + i),
                catalog: catalog(),
                user: (*user).into(),
                state: Value::Null,
                backend: rules(vec![calc]),
                oracle,
                solution: calls(&[(tool, args.clone()), (block, block_args.clone())]),
                answer: answer.clone(),
            }
        })
        .collect()
}

/// `(nodo cambiato, richiesta, argomenti nuovi)`: la pagina di partenza è quella `Page` data.
fn edit_cases() -> Vec<(usize, &'static str, &'static str, Value)> {
    vec![
        (0, "grafico", "cambia solo il grafico in cos(x) su [0, 6.28]", json!({"f": "cos(x)", "da": 0, "a": 6.28})),
        (1, "simula", "cambia solo la simulazione: lunghezza 2.5 invece di 1.5, tutto il resto invariato", json!({"modello": "pendolo", "parametri": {"lunghezza": 2.5, "theta0": 0.3}})),
        (4, "matrice", "cambia solo la matrice in [[3, 1], [1, 3]]", json!({"righe": [[3, 1], [1, 3]]})),
        (7, "titolo", "cambia solo il titolo in «Carica del condensatore»", json!({"text": "Carica del condensatore"})),
    ]
}

fn edit_tasks() -> Vec<Task> {
    let all = pages();
    edit_cases()
        .into_iter()
        .enumerate()
        .map(|(i, (page, node, what, new_args))| {
            let cs = all[page].calls();
            let initial = state_of(&cs);
            let mut after = initial.clone();
            after[node] = new_args.clone();
            Task {
                id: format!("E-{:02}", 13 + i),
                family: "E".into(),
                split: split(12 + i),
                catalog: catalog(),
                user: format!("La pagina attuale è questo programma:\n{}\nModificala: {what}.", all[page].program()),
                state: initial,
                backend: rules(vec![]),
                oracle: Oracle { chain: vec![node.into()], state: Some(after), max_turns: Some(4), ..Default::default() },
                solution: calls(&[(node, new_args)]),
                answer: "Ho modificato solo quel nodo della pagina.".into(),
            }
        })
        .collect()
}

pub(super) fn tasks() -> Vec<Task> {
    let mut v = write_tasks();
    v.extend(compute_tasks());
    v.extend(edit_tasks());
    v
}

#[cfg(test)]
mod tests;
