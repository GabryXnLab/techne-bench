//! Strumenti realistici di domini diversi: i dodici scenari semplici (D e base di A) e i distrattori.

use serde_json::{Value, json};
use techne_core::ToolSpec;

use super::{Lcg, lookup, tool};
use crate::fake::FakeRule;

/// Una chiamata con la sua risposta attesa: ciò che D chiede e A ripete in cataloghi sempre più grandi.
pub(super) struct Scenario {
    pub tool: ToolSpec,
    pub args: Value,
    pub reply: Value,
    pub user: &'static str,
    pub answer: &'static str,
    pub number: Option<(f64, f64)>,
    pub contains: Option<&'static str>,
}

impl Scenario {
    pub fn rule(&self) -> FakeRule {
        lookup(vec![(self.args.clone(), self.reply.clone())])
    }
}

type Num = &'static str;

fn s(t: ToolSpec, args: Value, reply: Value, user: &'static str, answer: &'static str, number: Option<(f64, f64)>, contains: Option<Num>) -> Scenario {
    Scenario { tool: t, args, reply, user, answer, number, contains }
}

pub(super) fn scenarios() -> Vec<Scenario> {
    let n = "number";
    let t = "string";
    vec![
        s(tool("somma", "matematica", "Somma due numeri.", &[("a", n, "Primo addendo"), ("b", n, "Secondo addendo")]),
            json!({"a": 17, "b": 25}), json!({"risultato": 42}), "Quanto fa 17 + 25?", "17 + 25 = 42.", Some((42.0, 1e-6)), None),
        s(tool("radice_quadrata", "matematica", "Radice quadrata di un numero non negativo.", &[("x", n, "Radicando")]),
            json!({"x": 144}), json!({"risultato": 12}), "Qual è la radice quadrata di 144?", "La radice quadrata di 144 è 12.", Some((12.0, 1e-6)), None),
        s(tool("area_cerchio", "matematica", "Area di un cerchio dato il raggio.", &[("raggio", n, "Raggio")]),
            json!({"raggio": 3}), json!({"area": 28.2743}), "Che area ha un cerchio di raggio 3?", "L'area è 28.2743.", Some((28.2743, 1e-4)), None),
        s(tool("celsius_a_fahrenheit", "matematica", "Converte gradi Celsius in Fahrenheit.", &[("c", n, "Temperatura in °C")]),
            json!({"c": 100}), json!({"f": 212}), "100 °C quanti gradi Fahrenheit sono?", "Sono 212 °F.", Some((212.0, 1e-6)), None),
        s(tool("giorni_tra_date", "calendario", "Giorni di calendario fra due date ISO.", &[("da", t, "Data iniziale AAAA-MM-GG"), ("a", t, "Data finale AAAA-MM-GG")]),
            json!({"da": "2026-01-01", "a": "2026-03-01"}), json!({"giorni": 59}), "Quanti giorni passano dal 2026-01-01 al 2026-03-01?", "Passano 59 giorni.", Some((59.0, 1e-6)), None),
        s(tool("giorno_settimana", "calendario", "Giorno della settimana di una data ISO.", &[("data", t, "Data AAAA-MM-GG")]),
            json!({"data": "2026-11-06"}), json!({"giorno": "venerdì"}), "Che giorno della settimana è il 2026-11-06?", "È un venerdì.", None, Some("venerdì")),
        s(tool("fattoriale", "matematica", "Fattoriale di un intero non negativo.", &[("n", "integer", "Intero")]),
            json!({"n": 10}), json!({"risultato": 3628800}), "Calcola 10!", "10! = 3628800.", Some((3628800.0, 1e-6)), None),
        s(tool("mcd", "matematica", "Massimo comun divisore di due interi.", &[("a", "integer", "Primo intero"), ("b", "integer", "Secondo intero")]),
            json!({"a": 84, "b": 36}), json!({"mcd": 12}), "Qual è il MCD di 84 e 36?", "Il MCD è 12.", Some((12.0, 1e-6)), None),
        s(tool("dimensione_file", "file", "Dimensione di un file in byte.", &[("percorso", t, "Percorso assoluto")]),
            json!({"percorso": "/dati/rapporto.pdf"}), json!({"byte": 20480}), "Quanti byte pesa /dati/rapporto.pdf?", "Pesa 20480 byte.", Some((20480.0, 1e-6)), None),
        s(tool("cerca_utente", "database", "Cerca un utente per cognome e ne restituisce l'email.", &[("cognome", t, "Cognome esatto")]),
            json!({"cognome": "Rossi"}), json!({"email": "rossi@example.org"}), "Qual è l'email dell'utente Rossi?", "L'email è rossi@example.org.", None, Some("rossi@example.org")),
        s(tool("stato_http", "rete", "Codice di stato HTTP di un indirizzo.", &[("url", t, "Indirizzo completo")]),
            json!({"url": "https://example.org/salute"}), json!({"stato": 200}), "Che codice HTTP risponde https://example.org/salute?", "Risponde 200.", Some((200.0, 1e-6)), None),
        s(tool("conta_righe", "database", "Numero di righe di una tabella.", &[("tabella", t, "Nome della tabella")]),
            json!({"tabella": "ordini"}), json!({"righe": 1318}), "Quante righe ha la tabella ordini?", "Ha 1318 righe.", Some((1318.0, 1e-6)), None),
    ]
}

type Words = [(&'static str, &'static str)];

/// Dominio, azioni e oggetti: `(nome ASCII, forma italiana)`.
struct Domain {
    module: &'static str,
    verbs: &'static Words,
    objects: &'static Words,
}

const DOMAINS: [Domain; 6] = [
    Domain {
        module: "matematica",
        verbs: &[("calcola", "Calcola"), ("risolvi", "Risolve"), ("stima", "Stima"), ("approssima", "Approssima"), ("verifica", "Verifica"), ("semplifica", "Semplifica"), ("normalizza", "Normalizza"), ("ordina", "Ordina"), ("confronta", "Confronta"), ("scomponi", "Scompone")],
        objects: &[("polinomio", "un polinomio"), ("matrice", "una matrice"), ("equazione", "un'equazione"), ("serie", "una serie"), ("integrale", "un integrale"), ("vettore", "un vettore"), ("frazione", "una frazione"), ("sistema", "un sistema lineare"), ("limite", "un limite"), ("funzione", "una funzione")],
    },
    Domain {
        module: "file",
        verbs: &[("leggi", "Legge"), ("scrivi", "Scrive"), ("copia", "Copia"), ("sposta", "Sposta"), ("elimina", "Elimina"), ("elenca", "Elenca"), ("comprimi", "Comprime"), ("verifica", "Verifica"), ("firma", "Firma"), ("archivia", "Archivia")],
        objects: &[("file", "un file"), ("cartella", "una cartella"), ("archivio", "un archivio"), ("permessi", "i permessi"), ("checksum", "il checksum"), ("metadati", "i metadati"), ("anteprima", "l'anteprima"), ("cestino", "il cestino"), ("collegamento", "un collegamento"), ("versione", "una versione")],
    },
    Domain {
        module: "calendario",
        verbs: &[("crea", "Crea"), ("cerca", "Cerca"), ("sposta", "Sposta"), ("annulla", "Annulla"), ("elenca", "Elenca"), ("conferma", "Conferma"), ("rinvia", "Rinvia"), ("duplica", "Duplica"), ("esporta", "Esporta"), ("sincronizza", "Sincronizza")],
        objects: &[("evento", "un evento"), ("promemoria", "un promemoria"), ("invito", "un invito"), ("riunione", "una riunione"), ("sala", "una sala"), ("turno", "un turno"), ("festivo", "un giorno festivo"), ("fuso", "un fuso orario"), ("ricorrenza", "una ricorrenza"), ("agenda", "un'agenda")],
    },
    Domain {
        module: "rete",
        verbs: &[("richiedi", "Richiede"), ("scarica", "Scarica"), ("controlla", "Controlla"), ("risolvi", "Risolve"), ("traccia", "Traccia"), ("misura", "Misura"), ("apri", "Apre"), ("chiudi", "Chiude"), ("elenca", "Elenca"), ("filtra", "Filtra")],
        objects: &[("indirizzo", "un indirizzo"), ("dominio", "un dominio"), ("porta", "una porta"), ("certificato", "un certificato"), ("intestazioni", "le intestazioni"), ("latenza", "la latenza"), ("percorso", "il percorso di rete"), ("socket", "un socket"), ("proxy", "un proxy"), ("sessione", "una sessione")],
    },
    Domain {
        module: "database",
        verbs: &[("inserisci", "Inserisce"), ("aggiorna", "Aggiorna"), ("cancella", "Cancella"), ("conta", "Conta"), ("unisci", "Unisce"), ("raggruppa", "Raggruppa"), ("indicizza", "Indicizza"), ("esporta", "Esporta"), ("descrivi", "Descrive"), ("ripristina", "Ripristina")],
        objects: &[("record", "un record"), ("tabella", "una tabella"), ("colonna", "una colonna"), ("indice", "un indice"), ("vista", "una vista"), ("transazione", "una transazione"), ("schema", "uno schema"), ("backup", "un backup"), ("utente", "un utente"), ("chiave", "una chiave")],
    },
    Domain {
        module: "testo",
        verbs: &[("analizza", "Analizza"), ("riassumi", "Riassume"), ("traduci", "Traduce"), ("correggi", "Corregge"), ("estrai", "Estrae"), ("conta", "Conta"), ("formatta", "Formatta"), ("cerca", "Cerca"), ("sostituisci", "Sostituisce"), ("dividi", "Divide")],
        objects: &[("paragrafo", "un paragrafo"), ("parole", "le parole"), ("frasi", "le frasi"), ("citazioni", "le citazioni"), ("titoli", "i titoli"), ("indirizzi", "gli indirizzi"), ("numeri", "i numeri"), ("lingua", "la lingua"), ("sillabe", "le sillabe"), ("elenco", "un elenco")],
    },
];

/// I primi `n` distrattori in un ordine fisso e mescolato, esclusi i nomi di `taken`: insiemi nidificati,
/// quindi il catalogo da 50 contiene quello da 10 (cambia solo la dimensione, non il contenuto).
pub(super) fn distractors(n: usize, taken: &[ToolSpec]) -> Vec<ToolSpec> {
    let mut all: Vec<(usize, usize, usize)> = Vec::new();
    for (d, dom) in DOMAINS.iter().enumerate() {
        for v in 0..dom.verbs.len() {
            for o in 0..dom.objects.len() {
                all.push((d, v, o));
            }
        }
    }
    let mut rng = Lcg(0x7EC4_4E00);
    for i in (1..all.len()).rev() {
        all.swap(i, (rng.next() % (i as u64 + 1)) as usize);
    }
    all.into_iter()
        .map(|(d, v, o)| {
            let dom = &DOMAINS[d];
            let (verb, verb_it) = dom.verbs[v];
            let (obj, obj_it) = dom.objects[o];
            let name = format!("{verb}_{obj}");
            let desc = format!("{verb_it} {obj_it}. Restituisce l'esito dell'operazione e i dettagli.");
            let id = format!("Identificativo di {obj_it}");
            let limit = ("?limite", "integer", "Numero massimo di elementi");
            let params: Vec<(&str, &str, &str)> = if v % 2 == 0 { vec![("id", "string", &id), limit] } else { vec![("id", "string", &id)] };
            tool(&name, dom.module, &desc, &params)
        })
        .filter(|t| !taken.iter().any(|x| x.name == t.name))
        .take(n)
        .collect()
}
