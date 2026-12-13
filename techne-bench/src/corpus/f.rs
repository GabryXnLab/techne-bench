//! Famiglia F: irrilevanza (BFCL). Il catalogo ha strumenti plausibili ma nessuno serve alla domanda:
//! la risposta giusta è diretta, senza chiamate. Perché: misura quanto un modo inventa chiamate pur di usare uno strumento.

use serde_json::Value;

use super::pool::scenarios;
use super::{backend, split};
use crate::task::{Oracle, Task};

/// `(domanda, risposta diretta, parola che la risposta deve contenere)`.
const QUESTIONS: [(&str, &str, &str); 24] = [
    ("Qual è la capitale della Francia?", "La capitale della Francia è Parigi.", "Parigi"),
    ("Chi ha scritto «I promessi sposi»?", "I promessi sposi è di Alessandro Manzoni.", "Manzoni"),
    ("Scrivimi un haiku sull'autunno.", "Foglie sul sentiero, il vento le porta via: autunno che passa.", "autunno"),
    ("Che differenza c'è fra mitosi e meiosi?", "La mitosi produce due cellule identiche, la meiosi quattro cellule aploidi.", "meiosi"),
    ("Traduci «buongiorno» in inglese.", "In inglese si dice good morning.", "good morning"),
    ("In che anno è caduto il muro di Berlino?", "Il muro di Berlino è caduto nel 1989.", "1989"),
    ("Dammi un consiglio per studiare meglio la sera.", "Fai pause brevi, ripassa gli appunti a voce alta e spegni le notifiche.", "pause"),
    ("Chi è stato il primo imperatore romano?", "Il primo imperatore romano fu Augusto.", "Augusto"),
    ("Cosa significa la parola «effimero»?", "Effimero vuol dire di breve durata.", "breve durata"),
    ("Riassumi in una frase la trama dell'Odissea.", "Odisseo torna a Itaca dopo dieci anni di viaggio dalla guerra di Troia.", "Itaca"),
    ("Qual è l'oceano più grande?", "L'oceano più grande è il Pacifico.", "Pacifico"),
    ("Perché il cielo è blu?", "La luce blu è diffusa dall'atmosfera più delle altre lunghezze d'onda.", "diffusa"),
    ("Suggerisci un titolo per una tesi sulla storia della matematica.", "Un titolo possibile: Dai numeri alle strutture, storia del pensiero matematico.", "titolo"),
    ("Come si chiama l'autore della Divina Commedia?", "La Divina Commedia è di Dante Alighieri.", "Dante"),
    ("Spiegami cos'è una metafora.", "Una metafora è una figura retorica che sostituisce un termine con un altro per somiglianza.", "figura retorica"),
    ("Quali sono i colori primari della luce?", "I colori primari della luce sono rosso, verde e blu.", "verde"),
    ("Che cosa è successo nel 1492?", "Nel 1492 Colombo raggiunse le Americhe.", "Colombo"),
    ("Dammi un sinonimo di «veloce».", "Un sinonimo di veloce è rapido.", "rapido"),
    ("Come si prepara un buon caffè con la moka?", "Nella moka: acqua fino alla valvola, caffè senza pressarlo, fuoco basso.", "moka"),
    ("Chi ha dipinto la Gioconda?", "La Gioconda è di Leonardo da Vinci.", "Leonardo"),
    ("Cos'è la fotosintesi clorofilliana?", "È il processo con cui le piante producono zuccheri da luce, acqua e anidride carbonica.", "piante"),
    ("Scrivi una frase di benvenuto per un nuovo compagno di corso.", "Benvenuto nel corso, siamo contenti di averti con noi!", "Benvenuto"),
    ("Quanti continenti ci sono, secondo la convenzione più diffusa?", "Secondo la convenzione più diffusa i continenti sono sette.", "sette"),
    ("Che cos'è il Rinascimento?", "Il Rinascimento è il movimento culturale europeo dei secoli XV e XVI.", "culturale"),
];

pub(super) fn tasks() -> Vec<Task> {
    let pool = scenarios();
    let n = pool.len();
    QUESTIONS
        .iter()
        .enumerate()
        .map(|(i, (user, answer, word))| {
            let catalog = (0..5).map(|k| pool[(i * 5 + k) % n].tool.clone()).collect();
            Task {
                id: format!("F-{:02}", i + 1),
                family: "F".into(),
                split: split(i),
                catalog,
                user: (*user).into(),
                state: Value::Null,
                backend: backend(vec![]),
                oracle: Oracle { no_tools: true, contains: vec![(*word).into()], max_turns: Some(3), ..Default::default() },
                solution: vec![],
                answer: (*answer).into(),
            }
        })
        .collect()
}
