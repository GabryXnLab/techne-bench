//! Note operative dell'agente (K7.2, D52): testo breve legato a uno strumento e all'impronta del suo
//! contratto («vuole radianti», «prima `limite`, poi `serie`»). Le note libere auto-scritte peggiorano
//! gli esiti e sono un vettore di avvelenamento (SkillsBench, experience-following, AgentPoison), quindi:
//! origine e contaminazione le scrive il codice, una nota diventa attiva solo dopo un riuso con esito
//! verificato dal motore in un'altra sessione, scade per firma, motore, data e inutilizzo, e nella
//! scheda di turno ne entrano al più [`CARD_NOTES`] entro [`CARD_NOTE_TOKENS`]. Mai fatti sull'utente:
//! il nucleo non sa nulla dell'utente e il cliente non le scrive nei suoi modelli. Le date sono numeri
//! del chiamante (secondi): il nucleo non ha orologio.

use serde::{Deserialize, Serialize};

use super::{Workspace, fingerprint, spec_fingerprint};
use crate::ToolSpec;

pub const NOTE_MAX_CHARS: usize = 200;
pub const CARD_NOTES: usize = 3;
pub const CARD_NOTE_TOKENS: usize = 400;
/// Sessioni contaminate ricordate: bastano quelle che possono ancora annotare.
const CONTAMINATED_KEEP: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteKind {
    Unit,
    Order,
    Limit,
    Expected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteState {
    Pending,
    Active,
    Expired,
}

/// Da dove viene la nota: tutto scritto dal codice del cliente, mai dagli argomenti del modello.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct NoteOrigin {
    pub session: String,
    /// Impronta del programma in corso (Code Mode), se la nota nasce dentro un programma.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub program: Option<u64>,
    /// Esito dell'ultima chiamata allo strumento nella sessione, se c'è stata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<bool>,
    /// Nella sessione è entrato testo di terzi (fonti dell'utente, web): la nota non diventa mai attiva.
    #[serde(default)]
    pub contaminated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct NoteUsage {
    pub verified: u32,
    pub failed: u32,
    pub duplicates: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: u64,
    pub tool: String,
    /// Impronta del contratto dello strumento quando la nota è stata scritta.
    pub spec: u64,
    pub kind: NoteKind,
    pub text: String,
    pub origin: NoteOrigin,
    pub engine: String,
    pub created: u64,
    pub last_used: u64,
    pub idle_sessions: u32,
    #[serde(default)]
    pub usage: NoteUsage,
    pub state: NoteState,
    /// Ultima sessione in cui la nota è stata davanti al modello (scheda o `note`): solo lì un esito
    /// dello strumento conta come riuso.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consulted_in: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expired_because: Option<String>,
}

impl Note {
    /// Puntatore per `note(query)`: id, strumento, tipo e stato, senza il testo.
    pub fn pointer(&self) -> String {
        let state = match self.state {
            NoteState::Pending => "bozza",
            NoteState::Active => "attiva",
            NoteState::Expired => "scaduta",
        };
        format!("{} · {} · {} · {state}", note_ref(self.id), self.tool, kind_str(self.kind))
    }

    pub fn card_line(&self) -> String {
        format!("[{}] {} ({}): {}", note_ref(self.id), self.tool, kind_str(self.kind), self.text)
    }
}

pub fn kind_str(k: NoteKind) -> &'static str {
    match k {
        NoteKind::Unit => "unit",
        NoteKind::Order => "order",
        NoteKind::Limit => "limit",
        NoteKind::Expected => "expected",
    }
}

/// Riferimento breve e stabile di una nota (`n` + 8 cifre esadecimali).
pub fn note_ref(id: u64) -> String {
    format!("n{:08x}", id as u32)
}

/// Stima dei token senza tokenizer (il nucleo non ne ha): un token ogni 4 byte, per eccesso.
pub fn approx_tokens(s: &str) -> usize {
    s.len().div_ceil(4)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewNote {
    pub tool: String,
    pub kind: NoteKind,
    pub text: String,
    pub origin: NoteOrigin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotePolicy {
    /// Note non scadute per ambito.
    pub max_notes: usize,
    /// Età massima in secondi dalla scrittura.
    pub max_age: u64,
    /// Sessioni chiuse di fila senza che la nota sia stata consultata.
    pub max_idle_sessions: u32,
}

impl Default for NotePolicy {
    fn default() -> Self {
        NotePolicy { max_notes: 30, max_age: 120 * 86_400, max_idle_sessions: 20 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Annotated {
    New(u64),
    /// Stesso strumento e stesso testo di una nota viva: si conta la domanda su quella.
    SameAs(u64),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NoteError {
    #[error("nota vuota")]
    Empty,
    #[error("nota oltre {NOTE_MAX_CHARS} caratteri ({0})")]
    TooLong(usize),
    #[error("lo strumento «{0}» non c'è: una nota si lega a uno strumento del catalogo")]
    UnknownTool(String),
    #[error("già {0} note in questo ambito: aspetta che qualcuna scada")]
    Full(usize),
    #[error("nota {} inesistente", note_ref(*.0))]
    NotFound(u64),
}

/// Una riga sola, senza controlli: il testo non può aprire blocchi né righe nuove nella scheda.
fn clean(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().filter(|c| !c.is_control()).collect()
}

impl Workspace {
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    pub fn note(&self, id: u64) -> Option<&Note> {
        self.notes.iter().find(|n| n.id == id)
    }

    /// Il codice segna la sessione in cui è entrato testo di terzi: le note che vi nascono restano bozze.
    pub fn mark_contaminated(&mut self, session: &str) {
        if !self.contaminated.iter().any(|s| s == session) {
            self.contaminated.push(session.into());
            let extra = self.contaminated.len().saturating_sub(CONTAMINATED_KEEP);
            self.contaminated.drain(..extra);
        }
    }

    pub fn is_contaminated(&self, session: &str) -> bool {
        self.contaminated.iter().any(|s| s == session)
    }

    pub fn annotate(&mut self, new: NewNote, catalog: &[ToolSpec], engine: &str, now: u64, policy: &NotePolicy) -> Result<Annotated, NoteError> {
        let text = clean(&new.text);
        let chars = text.chars().count();
        if chars == 0 {
            return Err(NoteError::Empty);
        }
        if chars > NOTE_MAX_CHARS {
            return Err(NoteError::TooLong(chars));
        }
        let spec = catalog.iter().find(|s| s.name == new.tool).map(spec_fingerprint).ok_or_else(|| NoteError::UnknownTool(new.tool.clone()))?;
        let id = fingerprint(format!("{}\0{}", new.tool, text.to_lowercase()).as_bytes());
        if let Some(same) = self.notes.iter_mut().find(|n| n.id == id && n.state != NoteState::Expired) {
            same.usage.duplicates += 1;
            return Ok(Annotated::SameAs(id));
        }
        let live = self.notes.iter().filter(|n| n.state != NoteState::Expired).count();
        if live >= policy.max_notes {
            return Err(NoteError::Full(policy.max_notes));
        }
        self.notes.retain(|n| n.id != id);
        let mut origin = new.origin;
        origin.contaminated |= self.is_contaminated(&origin.session);
        self.notes.push(Note {
            id,
            tool: new.tool,
            spec,
            kind: new.kind,
            text,
            origin,
            engine: engine.into(),
            created: now,
            last_used: now,
            idle_sessions: 0,
            usage: NoteUsage::default(),
            state: NoteState::Pending,
            consulted_in: None,
            expired_because: None,
        });
        Ok(Annotated::New(id))
    }

    /// La nota è stata davanti al modello in `session` (scheda di turno o testo chiesto con `note`).
    pub fn consulted(&mut self, id: u64, session: &str) -> Result<(), NoteError> {
        let n = self.notes.iter_mut().find(|n| n.id == id).ok_or(NoteError::NotFound(id))?;
        n.consulted_in = Some(session.into());
        Ok(())
    }

    /// Esito verificato dal motore di una chiamata a `tool`. Conta come riuso per le note consultate in
    /// questa sessione e nate in un'altra: un successo attiva una bozza non contaminata, i fallimenti che
    /// superano i successi la ritirano. Restituisce le note diventate attive.
    pub fn record_tool_use(&mut self, tool: &str, ok: bool, session: &str, now: u64) -> Vec<u64> {
        let mut activated = Vec::new();
        let reused = |n: &Note| n.tool == tool && n.state != NoteState::Expired && n.origin.session != session && n.consulted_in.as_deref() == Some(session);
        for n in self.notes.iter_mut().filter(|n| reused(n)) {
            n.last_used = now;
            n.idle_sessions = 0;
            if ok {
                n.usage.verified += 1;
                if n.state == NoteState::Pending && !n.origin.contaminated {
                    n.state = NoteState::Active;
                    activated.push(n.id);
                }
            } else {
                n.usage.failed += 1;
                if n.usage.failed >= 2 && n.usage.failed > n.usage.verified {
                    n.state = NoteState::Expired;
                    n.expired_because = Some("più esiti falliti che riusciti".into());
                }
            }
        }
        activated
    }

    /// Il cliente apre `session`: se è nuova, la precedente si chiude ([`Workspace::end_session`]). Così
    /// l'inutilizzo si conta anche senza un evento esplicito di fine sessione.
    pub fn enter_session(&mut self, session: &str) {
        if self.last_session.as_deref() == Some(session) {
            return;
        }
        if let Some(prev) = self.last_session.replace(session.into()) {
            self.end_session(&prev);
        }
    }

    /// Chiusura di una sessione: le note non consultate contano una sessione d'inutilizzo.
    pub fn end_session(&mut self, session: &str) {
        for n in self.notes.iter_mut().filter(|n| n.state != NoteState::Expired && n.consulted_in.as_deref() != Some(session)) {
            n.idle_sessions += 1;
        }
    }

    /// Scadenza per codice (STALE: il modello riconosce un ricordo obsoleto solo metà delle volte):
    /// strumento sparito o con firma cambiata, motore cambiato, età, sessioni senza uso.
    pub fn refresh_notes(&mut self, catalog: &[ToolSpec], engine: &str, now: u64, policy: &NotePolicy) -> Vec<u64> {
        let mut out = Vec::new();
        for n in self.notes.iter_mut().filter(|n| n.state != NoteState::Expired) {
            let why = match catalog.iter().find(|s| s.name == n.tool) {
                None => Some(format!("lo strumento «{}» non c'è più", n.tool)),
                Some(s) if spec_fingerprint(s) != n.spec => Some(format!("la firma di «{}» è cambiata", n.tool)),
                Some(_) if n.engine != engine => Some(format!("motore {} → {engine}", n.engine)),
                Some(_) if now.saturating_sub(n.created) > policy.max_age => Some("troppo vecchia".into()),
                Some(_) if n.idle_sessions > policy.max_idle_sessions => Some(format!("{} sessioni senza uso", n.idle_sessions)),
                Some(_) => None,
            };
            if let Some(why) = why {
                n.state = NoteState::Expired;
                n.expired_because = Some(why);
                out.push(n.id);
            }
        }
        out
    }

    /// Le note per la scheda di turno: attive, non contaminate, legate a uno strumento in gioco, le più
    /// verificate prima; al più [`CARD_NOTES`] e, insieme, entro `budget_tokens` (mai oltre
    /// [`CARD_NOTE_TOKENS`]).
    pub fn turn_card_notes(&self, tools_in_play: &[&str], budget_tokens: usize) -> Vec<&Note> {
        let budget = budget_tokens.min(CARD_NOTE_TOKENS);
        let mut live: Vec<&Note> = self
            .notes
            .iter()
            .filter(|n| n.state == NoteState::Active && !n.origin.contaminated && tools_in_play.contains(&n.tool.as_str()))
            .collect();
        live.sort_by(|a, b| b.usage.verified.cmp(&a.usage.verified).then(b.last_used.cmp(&a.last_used)).then(a.id.cmp(&b.id)));
        let mut used = 0;
        let mut out = Vec::new();
        for n in live {
            let cost = approx_tokens(&n.card_line()) + 1;
            if out.len() == CARD_NOTES || used + cost > budget {
                continue;
            }
            used += cost;
            out.push(n);
        }
        out
    }

    /// Ricerca per parole (strumento e testo) fra le note non scadute; query vuota = le più recenti.
    pub fn search_notes(&self, query: &str, limit: usize) -> Vec<&Note> {
        let words: Vec<String> = query.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|w| w.chars().count() >= 3).map(str::to_lowercase).collect();
        let mut hits: Vec<(usize, &Note)> = self
            .notes
            .iter()
            .filter(|n| n.state != NoteState::Expired)
            .map(|n| {
                let hay = format!("{} {}", n.tool, n.text).to_lowercase();
                (words.iter().filter(|w| hay.contains(w.as_str())).count(), n)
            })
            .filter(|(score, _)| words.is_empty() || *score > 0)
            .collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.last_used.cmp(&a.1.last_used)).then(a.1.id.cmp(&b.1.id)));
        hits.into_iter().take(limit).map(|(_, n)| n).collect()
    }

    /// L'utente cancella una nota (D11: visibile e correggibile).
    pub fn remove_note(&mut self, id: u64) -> Result<Note, NoteError> {
        let i = self.notes.iter().position(|n| n.id == id).ok_or(NoteError::NotFound(id))?;
        Ok(self.notes.remove(i))
    }

    /// Risolve un riferimento `n…` mostrato al modello.
    pub fn note_by_ref(&self, r: &str) -> Option<&Note> {
        self.notes.iter().find(|n| note_ref(n.id) == r.trim())
    }
}
