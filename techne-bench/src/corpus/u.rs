//! Varianti `B-u` e `C-u`: stesse richieste di B e C, ma gli esiti hanno una forma annidata che nessuna
//! descrizione né schema dichiara. Gli `output_schema` di A-D sono già `None` (esito non tipizzato per costruzione),
//! quindi la differenza misurata qui è la forma: il modello deve scoprire dove stanno i dati nell'esito.

use serde_json::{Value, json};

use super::{b, c};
use crate::fake::FakeRule;
use crate::task::Task;

fn wrap(reply: Value) -> Value {
    json!({"esito": {"stato": "ok", "contenuto": reply}})
}

fn variant(mut t: Task, base: &str) -> Task {
    t.id = t.id.replacen(&format!("{base}-"), &format!("{base}-u-"), 1);
    t.family = format!("{base}-u");
    for rule in t.backend.values_mut() {
        let FakeRule { reply, cases, .. } = rule;
        *reply = wrap(std::mem::take(reply));
        for case in cases {
            case.reply = wrap(std::mem::take(&mut case.reply));
        }
    }
    t
}

pub(super) fn b_tasks() -> Vec<Task> {
    b::tasks().into_iter().map(|t| variant(t, "B")).collect()
}

pub(super) fn c_tasks() -> Vec<Task> {
    c::tasks().into_iter().map(|t| variant(t, "C")).collect()
}
