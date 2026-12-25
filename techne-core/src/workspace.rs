//! Spazio di lavoro persistente dell'agente (K7.1, D51): funzioni scritte dall'agente come programmi,
//! che passano da bozza a promossa solo con un delta appaiato positivo misurato fuori dallo spazio
//! scrivibile (SkillsBench: skill non valutate valgono meno di niente; DGM: il valutatore non è
//! modificabile dall'agente). Una funzione promossa diventa un [`ToolSpec`] come gli altri (indice e
//! firme) e il suo corpo entra nel programma come funzione locale della stessa lingua ([`Workspace::prelude`]),
//! così le chiamate che fa restano nella traccia e nella provenienza. Puro: l'archivio lo implementa il
//! cliente con [`WorkspaceStore`].

use serde::{Deserialize, Serialize};

use crate::{Effect, Lang, ToolSpec, canonical_json};

mod names;
mod notes;
use names::{FN_NAME_MAX, valid_fn_name};
pub use notes::{Annotated, CARD_NOTE_TOKENS, CARD_NOTES, NOTE_MAX_CHARS, NewNote, Note, NoteError, NoteKind, NoteOrigin, NotePolicy, NoteState, NoteUsage, approx_tokens, kind_str, note_ref};

/// Impronta stabile fra esecuzioni e macchine (FNV-1a 64): serve a deduplicare e a confrontare firme,
/// non a difendersi da collisioni costruite.
pub fn fingerprint(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3))
}

/// L'impronta del contratto di uno strumento: nome, effetto e schemi (non la descrizione, che si può
/// riscrivere senza rompere chi lo chiama).
pub fn spec_fingerprint(s: &ToolSpec) -> u64 {
    let key = serde_json::json!([s.name, s.effect, canonical_json(s.input_schema.clone()), s.output_schema.clone().map(canonical_json)]);
    fingerprint(key.to_string().as_bytes())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FnState {
    Draft,
    Evaluated,
    Promoted,
    Obsolete,
}

/// Uno strumento chiamato dalla funzione, col contratto che aveva quando è stata valutata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dependency {
    pub tool: String,
    pub spec: u64,
}

/// Esito della valutazione appaiata: gli stessi compiti tenuti fuori, con e senza la funzione.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PairedEval {
    pub trials: u32,
    pub passed_with: u32,
    pub passed_without: u32,
}

impl PairedEval {
    pub fn delta(&self) -> i64 {
        i64::from(self.passed_with) - i64::from(self.passed_without)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FnUsage {
    pub uses: u32,
    pub successes: u32,
    pub failures: u32,
    /// Bozze uguali (stessa impronta) proposte di nuovo: contano come domanda, non come copie.
    pub duplicates: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkFunction {
    /// Nome, descrizione, `when_to_use` e schema degli argomenti; l'effetto è sempre [`Effect::Read`].
    pub spec: ToolSpec,
    pub lang: Lang,
    /// Corpo della funzione: legge `args`, chiama strumenti, termina con `return`.
    pub body: String,
    /// Impronta dell'IR (`techne_compile::fingerprint`), o del testo per le lingue senza front-end.
    pub ir: u64,
    pub deps: Vec<Dependency>,
    /// Versione del motore del cliente all'ultima valutazione.
    pub engine: String,
    pub state: FnState,
    #[serde(default)]
    pub usage: FnUsage,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eval: Option<PairedEval>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub obsolete_because: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum WorkspaceError {
    /// Il nome rifiutato, tagliato poco oltre il tetto.
    #[error("«{0}» non è un nome di funzione: lettere ASCII, cifre e _, non inizia con una cifra, al più {max} caratteri, non è una parola riservata della sua lingua", max = FN_NAME_MAX)]
    BadName(String),
    #[error("«{0}» non esiste nello spazio di lavoro")]
    NotFound(String),
    #[error("una funzione dell'agente è solo in lettura: «{0}» dichiara un effetto diverso")]
    NotRead(String),
    #[error("«{name}» esiste già con un altro corpo")]
    NameTaken { name: String },
    #[error("«{name}» è {state:?}: serve {want:?}")]
    State { name: String, state: FnState, want: FnState },
    #[error("«{name}» non migliora i compiti tenuti fuori (delta {delta})")]
    NotBetter { name: String, delta: i64 },
    #[error("già {max} funzioni promosse in «{scope}»: ritirane una prima")]
    Full { scope: String, max: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drafted {
    New,
    /// Stessa impronta di una funzione esistente: si conta la domanda su quella.
    SameAs(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Workspace {
    /// Ambito (in Athena la materia): le funzioni non attraversano gli ambiti.
    pub scope: String,
    /// Tetto delle funzioni promosse, perché l'indice resti corto.
    pub max_promoted: usize,
    #[serde(deserialize_with = "loaded_functions")]
    functions: Vec<WorkFunction>,
    /// Note operative (D52), in `notes.rs`; assenti negli archivi di prima di K7.2.
    #[serde(default)]
    notes: Vec<Note>,
    #[serde(default)]
    contaminated: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    last_session: Option<String>,
}

/// Un archivio salvato prima del controllo (o scritto a mano) può avere nomi che `draft` rifiuta. La funzione
/// resta leggibile ma nasce obsoleta, quindi fuori da indice e preludio: rifiutare l'intero archivio
/// farebbe perdere anche le funzioni buone e le note.
fn loaded_functions<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<WorkFunction>, D::Error> {
    let mut functions = Vec::<WorkFunction>::deserialize(d)?;
    for f in functions.iter_mut().filter(|f| !valid_fn_name(&f.spec.name, f.lang)) {
        f.state = FnState::Obsolete;
        f.obsolete_because = Some("il nome non è valido per la sua lingua".into());
    }
    Ok(functions)
}

impl Workspace {
    pub fn new(scope: impl Into<String>, max_promoted: usize) -> Self {
        Workspace { scope: scope.into(), max_promoted, functions: Vec::new(), notes: Vec::new(), contaminated: Vec::new(), last_session: None }
    }

    pub fn functions(&self) -> &[WorkFunction] {
        &self.functions
    }

    pub fn get(&self, name: &str) -> Option<&WorkFunction> {
        self.functions.iter().find(|f| f.spec.name == name)
    }

    fn get_mut(&mut self, name: &str) -> Result<&mut WorkFunction, WorkspaceError> {
        self.functions.iter_mut().find(|f| f.spec.name == name).ok_or_else(|| WorkspaceError::NotFound(name.into()))
    }

    /// Salva una bozza. Il codice generato non eredita permessi: solo [`Effect::Read`].
    pub fn draft(&mut self, mut f: WorkFunction) -> Result<Drafted, WorkspaceError> {
        if !valid_fn_name(&f.spec.name, f.lang) {
            return Err(WorkspaceError::BadName(f.spec.name.chars().take(FN_NAME_MAX + 1).collect()));
        }
        if f.spec.effect != Effect::Read {
            return Err(WorkspaceError::NotRead(f.spec.name));
        }
        if let Some(same) = self.functions.iter_mut().find(|x| x.ir == f.ir && x.lang == f.lang && x.state != FnState::Obsolete) {
            same.usage.duplicates += 1;
            return Ok(Drafted::SameAs(same.spec.name.clone()));
        }
        if let Some(i) = self.functions.iter().position(|x| x.spec.name == f.spec.name) {
            if self.functions[i].state != FnState::Obsolete {
                return Err(WorkspaceError::NameTaken { name: f.spec.name });
            }
            self.functions.remove(i);
        }
        f.state = FnState::Draft;
        f.eval = None;
        f.obsolete_because = None;
        self.functions.push(f);
        Ok(Drafted::New)
    }

    /// Registra la valutazione appaiata fatta dal cliente fuori dallo spazio scrivibile.
    pub fn evaluated(&mut self, name: &str, eval: PairedEval, engine: &str) -> Result<(), WorkspaceError> {
        let f = self.get_mut(name)?;
        if !matches!(f.state, FnState::Draft | FnState::Evaluated) {
            return Err(WorkspaceError::State { name: name.into(), state: f.state, want: FnState::Draft });
        }
        f.state = FnState::Evaluated;
        f.eval = Some(eval);
        f.engine = engine.into();
        Ok(())
    }

    pub fn promote(&mut self, name: &str) -> Result<(), WorkspaceError> {
        let promoted = self.functions.iter().filter(|f| f.state == FnState::Promoted).count();
        let (scope, max) = (self.scope.clone(), self.max_promoted);
        let f = self.get_mut(name)?;
        let delta = match (f.state, f.eval) {
            (FnState::Evaluated, Some(e)) => e.delta(),
            (state, _) => return Err(WorkspaceError::State { name: name.into(), state, want: FnState::Evaluated }),
        };
        if delta <= 0 {
            return Err(WorkspaceError::NotBetter { name: name.into(), delta });
        }
        if promoted >= max {
            return Err(WorkspaceError::Full { scope, max });
        }
        f.state = FnState::Promoted;
        Ok(())
    }

    pub fn retire(&mut self, name: &str, why: &str) -> Result<(), WorkspaceError> {
        let f = self.get_mut(name)?;
        f.state = FnState::Obsolete;
        f.obsolete_because = Some(why.into());
        Ok(())
    }

    pub fn record_use(&mut self, name: &str, ok: bool) -> Result<(), WorkspaceError> {
        let u = &mut self.get_mut(name)?.usage;
        u.uses += 1;
        if ok { u.successes += 1 } else { u.failures += 1 }
        Ok(())
    }

    /// Rende obsolete le funzioni valutate o promosse che chiamano uno strumento sparito o cambiato di
    /// contratto, o valutate con un altro motore (AGENTI §6). Restituisce i nomi toccati.
    pub fn refresh(&mut self, catalog: &[ToolSpec], engine: &str) -> Vec<String> {
        let mut out = Vec::new();
        for f in self.functions.iter_mut().filter(|f| matches!(f.state, FnState::Evaluated | FnState::Promoted)) {
            let why = f.deps.iter().find_map(|d| match catalog.iter().find(|s| s.name == d.tool) {
                None => Some(format!("lo strumento «{}» non c'è più", d.tool)),
                Some(s) if spec_fingerprint(s) != d.spec => Some(format!("la firma di «{}» è cambiata", d.tool)),
                Some(_) => None,
            });
            let why = why.or_else(|| (f.engine != engine).then(|| format!("motore {} → {engine}", f.engine)));
            if let Some(why) = why {
                f.state = FnState::Obsolete;
                f.obsolete_because = Some(why);
                out.push(f.spec.name.clone());
            }
        }
        out
    }

    /// Le funzioni promosse come strumenti, per indice e firme (regola 8 del cliente).
    pub fn promoted_specs(&self) -> Vec<ToolSpec> {
        self.promoted(None).map(|f| f.spec.clone()).collect()
    }

    fn promoted(&self, lang: Option<Lang>) -> impl Iterator<Item = &WorkFunction> {
        self.functions.iter().filter(move |f| f.state == FnState::Promoted && lang.is_none_or(|l| f.lang == l))
    }

    /// Le funzioni promosse di `lang` come definizioni locali, da anteporre al programma dell'agente.
    pub fn prelude(&self, lang: Lang) -> String {
        let mut out = String::new();
        for f in self.promoted(Some(lang)) {
            let name = &f.spec.name;
            match lang {
                Lang::TypeScript => out.push_str(&format!("function {name}(args) {{\n{}\n}}\n", indent(&f.body, "  "))),
                Lang::Python => out.push_str(&format!("def {name}(args):\n{}\n", indent(&f.body, "    "))),
                Lang::Rhai => out.push_str(&format!("fn {name}(args) {{\n{}\n}}\n", indent(&f.body, "  "))),
            }
        }
        out
    }
}

fn indent(body: &str, pad: &str) -> String {
    body.lines().map(|l| if l.trim().is_empty() { String::new() } else { format!("{pad}{l}") }).collect::<Vec<_>>().join("\n")
}

/// Archivio del cliente. `load` distingue i tre stati della regola 1: errore (non ho potuto leggere),
/// `None` (non c'è), `Some` (c'è): un errore non va mai trattato come spazio vuoto da sovrascrivere.
pub trait WorkspaceStore {
    type Error;
    fn load(&self, scope: &str) -> Result<Option<Workspace>, Self::Error>;
    fn save(&mut self, ws: &Workspace) -> Result<(), Self::Error>;
}
