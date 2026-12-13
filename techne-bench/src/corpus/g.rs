//! Famiglia G: parafrasi (BFCL V4). Lo stesso compito semplice di D riformulato tre volte, con gli stessi oracoli:
//! un modo che dipende dalla formulazione esatta perde qui. Prova nascosta per compito base, così le parafrasi
//! dello stesso compito non finiscono una nello sviluppo e una nella prova.

use super::d::from_scenarios;
use super::pool::scenarios;
use super::split;
use crate::task::Task;

/// Tre riformulazioni per ciascuno dei dodici scenari del pool, nello stesso ordine.
const PARAPHRASES: [[&str; 3]; 12] = [
    ["Mi dici la somma di 17 e 25?", "Se aggiungo 25 a 17 che numero ottengo?", "Calcola 17 più 25, per favore."],
    ["Di quanto è la radice di 144?", "Mi serve la radice quadrata del numero 144.", "Quale numero moltiplicato per sé stesso dà 144?"],
    ["Calcola l'area del cerchio con raggio pari a 3.", "Ho un cerchio di raggio 3: quanto misura la sua superficie?", "Area di un disco di 3 di raggio?"],
    ["Converti 100 gradi centigradi in Fahrenheit.", "Quanti °F corrispondono a 100 °C?", "Se fuori ci sono 100 °C, in Fahrenheit quanto segna?"],
    ["Fra il 2026-01-01 e il 2026-03-01 quanti giorni ci sono?", "Contami i giorni dal 2026-01-01 fino al 2026-03-01.", "Qual è la distanza in giorni tra 2026-01-01 e 2026-03-01?"],
    ["Il 2026-11-06 in che giorno cade?", "Dimmi il giorno della settimana per la data 2026-11-06.", "Di che giorno è il 2026-11-06?"],
    ["Mi serve il fattoriale di 10.", "Quanto vale 10 fattoriale?", "Moltiplica tutti gli interi da 1 a 10: qual è il prodotto?"],
    ["Trova il massimo comun divisore tra 84 e 36.", "Qual è il più grande divisore comune di 84 e 36?", "MCD(84, 36)?"],
    ["Qual è il peso in byte del file /dati/rapporto.pdf?", "Dimmi la dimensione di /dati/rapporto.pdf in byte.", "Quanto occupa /dati/rapporto.pdf?"],
    ["Mi serve l'indirizzo email di Rossi.", "Dammi l'email dell'utente di cognome Rossi.", "A che email scrivo all'utente Rossi?"],
    ["Qual è lo stato HTTP di https://example.org/salute?", "Se apro https://example.org/salute che codice HTTP mi risponde?", "Controlla https://example.org/salute e dimmi il codice di stato."],
    ["La tabella ordini quante righe contiene?", "Dimmi il numero di righe di ordini.", "Conta le righe della tabella ordini."],
];

pub(super) fn tasks() -> Vec<Task> {
    let pool = scenarios();
    let catalog: Vec<_> = pool.iter().map(|s| s.tool.clone()).collect();
    let mut out = Vec::new();
    for (base, texts) in PARAPHRASES.iter().enumerate() {
        for (k, text) in texts.iter().enumerate() {
            let mut t = from_scenarios(format!("G-{:02}-{}", base + 1, k + 1), "G", base, &[&pool[base]], catalog.clone());
            t.user = (*text).into();
            t.split = split(base);
            out.push(t);
        }
    }
    out
}
