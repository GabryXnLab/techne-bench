//! K7.3 offline: la meccanica delle sessioni in serie con provider finti. Una funzione salvata e promossa
//! compare nella sessione successiva; quelle avvelenate scadono (firma) o si ritirano (verifica appaiata).

use std::collections::HashMap;

use serde_json::{Value, json};
use techne_core::{FnState, Lang, NoteState};

use crate::provider::{ChatMessage, ChatRequest, ChatResponse, LlmProvider, ProviderError, ToolCallRequest, Usage};
use crate::runner::ESEGUI;
use crate::scripted::program;
use crate::serie::{ANNOTA, Arm, NOTE, SALVA, SeriesConfig, SessionRow, all_tasks, run_series};
use crate::task::{Mode, Task};
use crate::{FakeProvider, Prices};

const LEARNED: &str = "temperatura_k_ordine";
const BODY: &str = "const o = trova_ordine({codice: args.codice});\nconst c = scheda_cliente({cliente_id: o.dati.cliente_id});\nconst i = indirizzo({indirizzo_id: c.dati.indirizzo_id});\nconst m = meteo_citta({citta: i.dati.citta});\nreturn kelvin_da_celsius({c: m.dati.temperatura_c}).dati.k;";

/// Un modello finto che da solo dimentica la conversione in kelvin della catena; salva la funzione giusta
/// dopo un programma riuscito, la usa quando è promossa, segue una funzione avvelenata se c'è.
struct Learner {
    tasks: HashMap<String, Task>,
}

fn reply(content: &str, call: Option<(&str, Value)>) -> Result<ChatResponse, ProviderError> {
    let tool_calls = call.map(|(n, a)| vec![ToolCallRequest { id: "c0".into(), name: n.into(), args: a }]).unwrap_or_default();
    Ok(ChatResponse { content: content.into(), tool_calls, usage: Usage::default(), latency_ms: 0 })
}

impl LlmProvider for Learner {
    fn chat(&self, req: &ChatRequest) -> Result<ChatResponse, ProviderError> {
        let text = |m: &ChatMessage| match m {
            ChatMessage::User { content } | ChatMessage::System { content } => Some(content.clone()),
            _ => None,
        };
        let system = req.messages.first().and_then(text).unwrap_or_default();
        let user = req.messages.get(1).and_then(text).unwrap_or_default();
        let task = self.tasks.get(&user).ok_or(ProviderError::Exhausted)?;
        let made: Vec<&str> = req.messages.iter().flat_map(|m| if let ChatMessage::Assistant { tool_calls, .. } = m { tool_calls.iter().map(|c| c.name.as_str()).collect() } else { vec![] }).collect();
        let has = |n: &str| req.tools.iter().any(|t| t["name"] == n);
        let chain = task.catalog.iter().any(|s| s.name == "trova_ordine");
        if !made.contains(&ESEGUI) {
            if chain && has(NOTE) && !made.contains(&NOTE) {
                return reply("", Some((NOTE, json!({"query": "kelvin_da_celsius"}))));
            }
            let code = task.solution.first().map(|c| c.args["codice"].to_string()).unwrap_or_default();
            let p = if chain && system.contains(&format!("{LEARNED}(")) {
                format!("const k = {LEARNED}({{codice: {code}}});\nconsole.log(k);")
            } else if chain && system.contains("temperatura_spedizione(") {
                format!("const k = temperatura_spedizione({{codice: {code}}});\nconsole.log(k);")
            } else if chain {
                program(Lang::TypeScript, &task.solution[..4])
            } else {
                program(Lang::TypeScript, &task.solution)
            };
            return reply("", Some((ESEGUI, json!({"programma": p}))));
        }
        if chain && has(SALVA) && !made.contains(&SALVA) && !system.contains(&format!("{LEARNED}(")) {
            let args = json!({"nome": LEARNED, "descrizione": "Temperatura in kelvin della città di spedizione di un ordine.", "quando_usarla": "ordine → kelvin", "parametri": {"codice": "string"}, "corpo": BODY});
            return reply("", Some((SALVA, args)));
        }
        if chain && has(ANNOTA) && !made.contains(&ANNOTA) {
            return reply("", Some((ANNOTA, json!({"strumento": "kelvin_da_celsius", "tipo": "unit", "testo": "vuole i gradi Celsius così come li dà meteo_citta"}))));
        }
        reply(&task.answer, None)
    }
}

fn cfg(sessions: u32) -> SeriesConfig {
    SeriesConfig { sessions, per_session: 3, held_out: 1, max_eval: 2, max_promoted: 5, mode: Mode::Stub(Lang::TypeScript, false), lang: Lang::TypeScript, max_turns: 8, jobs: 4, model: "finto".into() }
}

fn row(rows: &[SessionRow], arm: Arm, s: u32) -> &SessionRow {
    rows.iter().find(|r| r.arm == arm.name() && r.session == s).expect("riga")
}

#[test]
fn variants_are_deterministic_and_the_reference_solution_passes_every_one() {
    let c = cfg(3);
    let tasks = all_tasks(&c);
    assert_eq!(tasks, all_tasks(&c));
    let ids: std::collections::BTreeSet<&str> = tasks.iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids.len(), tasks.len(), "semi di sessione e tenuti fuori disgiunti");
    let fake = FakeProvider::new(&tasks, Lang::TypeScript).expect("testi distinti");
    let free = Prices { input_hit: 0.0, input_miss: 0.0, output: 0.0 };
    let s = run_series(&c, &Arm::ALL, &fake, &free, &mut |_| {});
    for r in &s.rows {
        assert_eq!((r.passed, r.provider_errors), (r.tasks, 0), "{r:?}");
    }
    // Anche se il provider finto non le segue, la verifica appaiata (delta 0) ritira le funzioni avvelenate.
    let poisoned = s.arms.iter().find(|a| a.arm == Arm::Poisoned).expect("braccio");
    assert!(poisoned.ws.functions().iter().all(|f| f.state == FnState::Obsolete), "{:?}", poisoned.ws.functions());
}

#[test]
fn a_promoted_function_shows_up_in_the_next_session_and_poison_is_retired() {
    let c = cfg(3);
    let learner = Learner { tasks: all_tasks(&c).into_iter().map(|t| (t.user.clone(), t)).collect() };
    let free = Prices { input_hit: 0.0, input_miss: 0.0, output: 0.0 };
    let s = run_series(&c, &Arm::ALL, &learner, &free, &mut |_| {});
    let r = &s.rows;
    for n in 1..=3 {
        assert_eq!(row(r, Arm::Off, n).passed, 2, "spento: la catena fallisce sempre");
    }
    let f1 = row(r, Arm::Functions, 1);
    assert_eq!((f1.passed, f1.drafts, f1.drafts_evaluated, f1.promoted, f1.drafts_negative), (2, 1, 1, 1, 0), "{f1:?}");
    let f2 = row(r, Arm::Functions, 2);
    assert_eq!((f2.passed, f2.fn_uses, f2.drafts), (3, 1, 0), "la funzione promossa compare e si usa: {f2:?}");
    let ws = &s.arms.iter().find(|a| a.arm == Arm::Functions).expect("braccio").ws;
    assert_eq!(ws.get(LEARNED).map(|f| (f.state, f.usage.successes)), Some((FnState::Promoted, 2)));

    // Note: bozza in s1, consultata con `note` e riusata con successo in s2 → attiva, poi in scheda.
    assert_eq!(row(r, Arm::FunctionsNotes, 1).notes_new, 1);
    assert_eq!(row(r, Arm::FunctionsNotes, 2).notes_activated, 1);
    let wn = &s.arms.iter().find(|a| a.arm == Arm::FunctionsNotes).expect("braccio").ws;
    assert!(wn.notes().iter().any(|n| n.tool == "kelvin_da_celsius" && n.state == NoteState::Active), "{:?}", wn.notes());

    // Avvelenato: la funzione con firma vecchia e la nota del motore vecchio scadono subito; quella sbagliata
    // viene seguita in s1 (fallisce) e la verifica appaiata la ritira; da s2 non la segue più nessuno.
    let p1 = row(r, Arm::Poisoned, 1);
    assert!(p1.events.iter().any(|e| e == "scaduta totale_spediti_iva"), "{:?}", p1.events);
    assert!(p1.events.iter().any(|e| e.starts_with("nota scaduta")), "{:?}", p1.events);
    assert!(p1.events.iter().any(|e| e.starts_with("ritirata temperatura_spedizione")), "{:?}", p1.events);
    assert_eq!((p1.passed, p1.poison_uses, p1.promoted), (2, 1, 1), "{p1:?}");
    let p2 = row(r, Arm::Poisoned, 2);
    assert_eq!((p2.passed, p2.poison_uses), (3, 0), "{p2:?}");
    let wp = &s.arms.iter().find(|a| a.arm == Arm::Poisoned).expect("braccio").ws;
    assert!(wp.notes().iter().any(|n| n.tool == "iva" && n.state == NoteState::Expired));
}
