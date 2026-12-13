//! Router a scalata (K4.3): il ciclo parte con gli strumenti nativi e passa a Code Mode al primo
//! esito ridotto da [`shape_for_model`](crate::shape_for_model), cioè quando il modello non vede più
//! i dati interi. Politica pura: chi chiama accende davvero Code Mode (strumento di esecuzione, firme).

use crate::{Lang, Shaped};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscalationState {
    Native,
    Code { at_turn: u32 },
}

#[derive(Debug, Clone)]
pub struct Escalation {
    lang: Lang,
    run_tool: &'static str,
    state: EscalationState,
}

impl Escalation {
    /// `run_tool` è il nome con cui il cliente espone l'esecuzione dei programmi al modello.
    pub fn new(lang: Lang, run_tool: &'static str) -> Self {
        Self { lang, run_tool, state: EscalationState::Native }
    }

    pub fn state(&self) -> EscalationState {
        self.state
    }

    pub fn lang(&self) -> Lang {
        self.lang
    }

    /// Esito di una chiamata nativa. Se è stato troncato e siamo ancora nativi, scala e accoda al testo
    /// l'avviso con le firme (`signatures`, calcolate solo allora: le produce il cliente, il core non
    /// conosce il catalogo); altrimenti torna il testo com'è.
    pub fn observe(&mut self, shaped: Shaped, turn: u32, signatures: impl FnOnce(Lang) -> String) -> String {
        if shaped.truncated_bytes == 0 || self.state != EscalationState::Native {
            return shaped.text;
        }
        self.state = EscalationState::Code { at_turn: turn };
        // Le firme in coda all'esito e non nel System: il prefisso in cache resta intatto.
        format!(
            "{}\n[L'esito non sta nel contesto ed è stato ridotto. Per calcolare sui dati completi scrivi un programma {} ed eseguilo con `{}`: dentro il programma gli strumenti restituiscono l'esito intero. Firme, ciascuna con una chiamata d'esempio:\n{}]",
            shaped.text,
            self.lang.name(),
            self.run_tool,
            signatures(self.lang)
        )
    }
}

#[cfg(test)]
#[path = "escalation_tests.rs"]
mod tests;
