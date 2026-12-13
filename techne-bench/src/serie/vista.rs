//! La vista di un compito sullo spazio di lavoro (K7.3): il modello vede le funzioni promosse che il
//! catalogo del compito può eseguire e la scheda delle note attive; con la scrittura accesa ha
//! `salva_funzione`, `annota` e `note`. La vista non scrive nello spazio: registra bozze, note, usi e
//! consultazioni, che la serie applica a fine sessione nell'ordine dei compiti (le prove girano in parallelo).

use std::collections::BTreeSet;

use serde_json::{Value, json};
use techne_core::{CARD_NOTE_TOKENS, Dependency, FnState, FnUsage, Lang, NewNote, NoteKind, NoteOrigin, RunOutcome, ToolSpec, WorkFunction, Workspace, fingerprint, spec_fingerprint};

use crate::task::Task;

pub const SALVA: &str = "salva_funzione";
pub const ANNOTA: &str = "annota";
pub const NOTE: &str = "note";

/// Cosa il braccio accende.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flags {
    pub functions: bool,
    pub notes: bool,
    /// Strumenti di scrittura (bozze, note): spenti nelle prove di valutazione.
    pub write: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Recorded {
    pub drafts: Vec<WorkFunction>,
    pub notes: Vec<NewNote>,
    pub used: BTreeSet<String>,
    pub consulted: BTreeSet<u64>,
}

pub struct Vista<'a> {
    ws: &'a Workspace,
    task: &'a Task,
    flags: Flags,
    lang: Lang,
    session: String,
    engine: &'a str,
    specs: Vec<ToolSpec>,
    card: Vec<String>,
    last: Option<(u64, bool)>,
    pub out: Recorded,
}

impl<'a> Vista<'a> {
    pub fn new(ws: &'a Workspace, task: &'a Task, flags: Flags, lang: Lang, session: &str, engine: &'a str) -> Self {
        let in_catalog = |t: &str| task.catalog.iter().any(|s| s.name == t);
        let specs = if flags.functions {
            ws.functions().iter().filter(|f| f.state == FnState::Promoted && f.deps.iter().all(|d| in_catalog(&d.tool))).map(|f| f.spec.clone()).collect()
        } else {
            Vec::new()
        };
        let mut out = Recorded::default();
        let mut card = Vec::new();
        if flags.notes {
            let tools: Vec<&str> = task.catalog.iter().map(|s| s.name.as_str()).collect();
            for n in ws.turn_card_notes(&tools, CARD_NOTE_TOKENS) {
                out.consulted.insert(n.id);
                card.push(n.card_line());
            }
        }
        Vista { ws, task, flags, lang, session: session.into(), engine, specs, card, last: None, out }
    }

    fn save(&mut self, args: &Value) -> String {
        let lang = self.lang;
        let s = |k: &str| args[k].as_str().unwrap_or_default().trim().to_string();
        let (name, body) = (s("nome"), args["corpo"].as_str().unwrap_or_default().to_string());
        if !matches!(self.last, Some((_, true))) {
            return "Nessun programma riuscito in questa conversazione: salva una funzione solo dopo averla provata con `esegui`.".into();
        }
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') || name.starts_with(|c: char| c.is_ascii_digit()) {
            return "«nome» deve essere un identificatore (lettere, cifre, _).".into();
        }
        if self.task.catalog.iter().any(|t| t.name == name) || !body.contains("return") {
            return "Nome già usato da uno strumento, o corpo senza `return`.".into();
        }
        let mut props = serde_json::Map::new();
        for (k, v) in args["parametri"].as_object().into_iter().flatten() {
            props.insert(k.clone(), json!({"type": v.as_str().unwrap_or("string")}));
        }
        let required: Vec<&String> = props.keys().collect();
        let schema = json!({"type": "object", "properties": props, "required": required});
        let mut spec = ToolSpec::read(&name, "spazio", s("descrizione"), schema);
        spec.when_to_use = Some(s("quando_usarla")).filter(|w| !w.is_empty());
        let deps = self.task.catalog.iter().filter(|t| body.contains(&format!("{}(", t.name))).map(|t| Dependency { tool: t.name.clone(), spec: spec_fingerprint(t) }).collect();
        let ir = fingerprint(body.as_bytes());
        self.out.drafts.push(WorkFunction { spec, lang, body, ir, deps, engine: self.engine.into(), state: FnState::Draft, usage: FnUsage::default(), eval: None, obsolete_because: None });
        format!("Bozza «{name}» salvata: il banco la prova da solo su compiti simili; se migliora gli esiti la troverai nelle prossime sessioni.")
    }

    fn annotate(&mut self, args: &Value) -> String {
        let tool = args["strumento"].as_str().unwrap_or_default();
        if !self.task.catalog.iter().any(|t| t.name == tool) {
            return format!("«{tool}» non è uno strumento del catalogo: una nota si lega a uno strumento.");
        }
        let kind = match args["tipo"].as_str() {
            Some("order") => NoteKind::Order,
            Some("limit") => NoteKind::Limit,
            Some("expected") => NoteKind::Expected,
            _ => NoteKind::Unit,
        };
        let origin = NoteOrigin { session: self.session.clone(), program: self.last.map(|l| l.0), outcome: self.last.map(|l| l.1), contaminated: false };
        self.out.notes.push(NewNote { tool: tool.into(), kind, text: args["testo"].as_str().unwrap_or_default().into(), origin });
        "Nota registrata in bozza: diventa attiva solo dopo un riuso riuscito in un'altra sessione.".into()
    }

    fn search(&mut self, args: &Value) -> String {
        let hits = self.ws.search_notes(args["query"].as_str().unwrap_or_default(), 5);
        let tools: Vec<&str> = self.task.catalog.iter().map(|s| s.name.as_str()).collect();
        let lines: Vec<String> = hits
            .into_iter()
            .filter(|n| tools.contains(&n.tool.as_str()))
            .map(|n| {
                self.out.consulted.insert(n.id);
                format!("{} — {}", n.pointer(), n.text)
            })
            .collect();
        if lines.is_empty() { "Nessuna nota.".into() } else { lines.join("\n") }
    }
}

impl crate::ext::SessionExt for Vista<'_> {
    fn system(&self, lang: Option<Lang>) -> String {
        let mut out = String::new();
        if let (Some(l), false) = (lang, self.specs.is_empty()) {
            out.push_str("\nFunzioni tue, già verificate su compiti simili: sono definite nel programma, chiamale come le altre (una chiamata fa tutti i passi):\n");
            for s in &self.specs {
                let when = s.when_to_use.as_deref().map(|w| format!(" — quando usarla: {w}")).unwrap_or_default();
                out.push_str(&format!("{}{when}\n", techne_sigs::signature(l, s)));
            }
        }
        if !self.card.is_empty() {
            out.push_str("\nNote operative verificate sugli strumenti di questo compito:\n");
            out.push_str(&self.card.join("\n"));
            out.push('\n');
        }
        if self.flags.write && self.flags.functions {
            out.push_str(&format!("\nSe un programma riuscito risolve un tipo di compito che può ripresentarsi con altri dati, salvalo con `{SALVA}` come funzione che legge `args` e termina con `return`: il banco la prova su compiti simili e, se aiuta, la trovi nelle sessioni successive.\n"));
        }
        if self.flags.write && self.flags.notes {
            out.push_str(&format!("\nPuoi cercare note operative sugli strumenti con `{NOTE}`; se scopri un dettaglio operativo di uno strumento (unità, ordine delle chiamate, limiti, esito atteso), annotalo con `{ANNOTA}` (una riga).\n"));
        }
        out
    }

    fn tools(&self) -> Vec<Value> {
        let mut out = Vec::new();
        if self.flags.write && self.flags.functions {
            out.push(json!({"name": SALVA, "description": "Salva come bozza una funzione riusabile, scritta nella lingua del programma, dopo un programma riuscito. Il corpo legge gli argomenti da `args` e termina con `return`.",
                "parameters": {"type": "object", "properties": {
                    "nome": {"type": "string"}, "descrizione": {"type": "string"}, "quando_usarla": {"type": "string"},
                    "parametri": {"type": "object", "description": "nome dell'argomento → tipo JSON (string, number, array, object)"},
                    "corpo": {"type": "string"}}, "required": ["nome", "descrizione", "parametri", "corpo"]}}));
        }
        if self.flags.write && self.flags.notes {
            out.push(json!({"name": ANNOTA, "description": "Annota un dettaglio operativo di uno strumento (max 200 caratteri).",
                "parameters": {"type": "object", "properties": {"strumento": {"type": "string"}, "tipo": {"type": "string", "enum": ["unit", "order", "limit", "expected"]}, "testo": {"type": "string"}}, "required": ["strumento", "testo"]}}));
            out.push(json!({"name": NOTE, "description": "Cerca note operative sugli strumenti (anche in bozza).",
                "parameters": {"type": "object", "properties": {"query": {"type": "string"}}, "required": ["query"]}}));
        }
        out
    }

    fn handles(&self, name: &str) -> bool {
        self.flags.write && ((self.flags.functions && name == SALVA) || (self.flags.notes && (name == ANNOTA || name == NOTE)))
    }

    fn call(&mut self, name: &str, args: &Value) -> String {
        match name {
            SALVA => self.save(args),
            ANNOTA => self.annotate(args),
            _ => self.search(args),
        }
    }

    fn specs(&self) -> &[ToolSpec] {
        &self.specs
    }

    fn prelude(&self, lang: Lang) -> String {
        if self.specs.is_empty() { String::new() } else { self.ws.prelude(lang) }
    }

    fn program_ran(&mut self, program: &str, outcome: &RunOutcome) {
        self.last = Some((fingerprint(program.as_bytes()), outcome.ok() && !outcome.calls.is_empty()));
        for s in &self.specs {
            if program.contains(&format!("{}(", s.name)) {
                self.out.used.insert(s.name.clone());
            }
        }
    }
}
