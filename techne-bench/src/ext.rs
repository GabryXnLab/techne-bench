//! Punto d'aggancio dello spazio di lavoro dell'agente nel ciclo di un compito (K7.3): testo in più nel
//! System, strumenti di sistema propri, preludio anteposto a ogni programma e osservazione dei programmi
//! eseguiti. Il runner non sa cosa ci sia dietro; senza spazio di lavoro vale [`NoExt`].

use serde_json::Value;
use techne_core::{Lang, RunOutcome, ToolSpec};

pub trait SessionExt {
    /// Testo da aggiungere al System (indice delle funzioni promosse, scheda delle note); `lang` è la
    /// lingua dei programmi, se il modo ne ha una.
    fn system(&self, lang: Option<Lang>) -> String;
    /// Schemi degli strumenti di sistema in più (formato del runner: `name`, `description`, `parameters`).
    fn tools(&self) -> Vec<Value>;
    fn handles(&self, name: &str) -> bool;
    fn call(&mut self, name: &str, args: &Value) -> String;
    /// Strumenti in più leggibili con `firme` (le funzioni promosse).
    fn specs(&self) -> &[ToolSpec];
    /// Definizioni da anteporre al programma del modello.
    fn prelude(&self, lang: Lang) -> String;
    /// Il programma scritto dal modello (senza preludio) e il suo esito.
    fn program_ran(&mut self, program: &str, outcome: &RunOutcome);
}

pub struct NoExt;

impl SessionExt for NoExt {
    fn system(&self, _: Option<Lang>) -> String {
        String::new()
    }
    fn tools(&self) -> Vec<Value> {
        Vec::new()
    }
    fn handles(&self, _: &str) -> bool {
        false
    }
    fn call(&mut self, _: &str, _: &Value) -> String {
        String::new()
    }
    fn specs(&self) -> &[ToolSpec] {
        &[]
    }
    fn prelude(&self, _: Lang) -> String {
        String::new()
    }
    fn program_ran(&mut self, _: &str, _: &RunOutcome) {}
}
