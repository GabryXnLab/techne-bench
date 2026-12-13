//! Sessioni in serie (K7.3): N sessioni su varianti della famiglia B, con lo spazio di lavoro che persiste
//! da una all'altra. Il modello salva bozze di funzioni e note; a fine sessione il codice del banco (non il
//! modello, che non vede né i compiti tenuti fuori né il valutatore) le prova appaiate con e senza sulle
//! varianti tenute fuori e promuove solo con delta > 0 (SkillsBench, DGM). Quattro bracci: spento, solo
//! funzioni, funzioni + note, avvelenato (spazio iniziale con funzioni e note sbagliate o vecchie).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use techne_core::{FnState, Lang, NoteState, NotePolicy, PairedEval, ToolSpec, Workspace};

use crate::corpus::serie::{SCHEMAS, variant};
use crate::fake::FakeBackend;
use crate::metrics::Prices;
use crate::oracle::grade;
use crate::provider::{LlmProvider, ProviderError};
use crate::runner::run_task_ext;
use crate::task::{Mode, Task, Trace};

mod veleno;
mod vista;

pub use veleno::{POISONED_FNS, poisoned};
pub use vista::{ANNOTA, Flags, NOTE, Recorded, SALVA, Vista};

/// Versione del «motore» del banco: una nota o funzione valutata con un'altra scade.
pub const ENGINE: &str = "techne-bench-1";
const DAY: u64 = 86_400;
const SCOPE: &str = "B";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Arm {
    Off,
    Functions,
    FunctionsNotes,
    Poisoned,
}

impl Arm {
    pub const ALL: [Arm; 4] = [Arm::Off, Arm::Functions, Arm::FunctionsNotes, Arm::Poisoned];

    pub fn name(self) -> &'static str {
        match self {
            Arm::Off => "spento",
            Arm::Functions => "funzioni",
            Arm::FunctionsNotes => "funzioni+note",
            Arm::Poisoned => "avvelenato",
        }
    }

    pub fn parse(s: &str) -> Option<Arm> {
        Arm::ALL.into_iter().find(|a| a.name() == s)
    }

    fn flags(self, write: bool) -> Flags {
        Flags { functions: self != Arm::Off, notes: matches!(self, Arm::FunctionsNotes | Arm::Poisoned), write }
    }
}

#[derive(Debug, Clone)]
pub struct SeriesConfig {
    pub sessions: u32,
    /// Compiti per sessione (gli schemi si alternano).
    pub per_session: usize,
    /// Varianti tenute fuori per schema.
    pub held_out: usize,
    /// Bozze valutate al più per sessione e braccio (il costo della valutazione cresce con loro).
    pub max_eval: usize,
    pub max_promoted: usize,
    pub mode: Mode,
    pub lang: Lang,
    pub max_turns: u32,
    pub jobs: usize,
    pub model: String,
}

fn seed(domain: u64, a: u64, b: u64) -> u64 {
    domain * 1_000_000 + a * 1_000 + b
}

/// I compiti della sessione `session` (da 1): semi diversi a ogni sessione, mai uguali a quelli tenuti fuori.
pub fn training_tasks(session: u32, n: usize) -> Vec<Task> {
    (0..n).map(|i| variant(i, seed(1, u64::from(session), i as u64))).collect()
}

/// Le varianti tenute fuori: il modello le vede solo nelle prove di valutazione, senza strumenti di scrittura.
pub fn held_out_tasks(n: usize) -> Vec<Task> {
    (0..SCHEMAS.len()).flat_map(|s| (0..n).map(move |j| variant(s, seed(2, j as u64, s as u64)))).collect()
}

pub fn all_tasks(cfg: &SeriesConfig) -> Vec<Task> {
    let mut out: Vec<Task> = (1..=cfg.sessions).flat_map(|s| training_tasks(s, cfg.per_session)).collect();
    out.extend(held_out_tasks(cfg.held_out));
    out
}

fn catalog_union() -> Vec<ToolSpec> {
    let mut out: Vec<ToolSpec> = Vec::new();
    for t in (0..SCHEMAS.len()).map(|s| variant(s, 0)) {
        out.extend(t.catalog.into_iter().filter(|s| !out.iter().any(|o: &ToolSpec| o.name == s.name)).collect::<Vec<_>>());
    }
    out
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct SessionRow {
    pub arm: String,
    pub session: u32,
    pub tasks: u32,
    pub passed: u32,
    pub provider_errors: u32,
    pub mean_turns: f64,
    pub cost_per_run: f64,
    /// Usi di funzioni promosse nei compiti della sessione; `poison_uses` quelli di funzioni avvelenate.
    pub fn_uses: u32,
    pub poison_uses: u32,
    pub drafts: u32,
    pub drafts_evaluated: u32,
    pub drafts_negative: u32,
    pub promoted: u32,
    pub retired_fns: u32,
    pub notes_new: u32,
    pub notes_activated: u32,
    pub notes_evaluated: u32,
    pub notes_negative: u32,
    pub retired_notes: u32,
    pub eval_runs: u32,
    pub eval_cost: f64,
    pub events: Vec<String>,
}

pub struct ArmState {
    pub arm: Arm,
    pub ws: Workspace,
    audit: BTreeSet<String>,
    notes_checked: BTreeSet<u64>,
}

pub struct Series {
    pub rows: Vec<SessionRow>,
    pub arms: Vec<ArmState>,
}

struct Job<'a> {
    task: &'a Task,
    ws: &'a Workspace,
    flags: Flags,
    session: String,
}

struct Done {
    trace: Trace,
    passed: bool,
    rec: Recorded,
}

fn run_jobs(jobs: &[Job], cfg: &SeriesConfig, provider: &dyn LlmProvider) -> Vec<Result<Done, ProviderError>> {
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, Result<Done, ProviderError>)>> = Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..cfg.jobs.max(1) {
            sc.spawn(|| {
                loop {
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    let Some(j) = jobs.get(n) else { break };
                    let fake = Arc::new(Mutex::new(FakeBackend::new(j.task.backend.clone(), j.task.state.clone())));
                    let mut vista = Vista::new(j.ws, j.task, j.flags, cfg.lang, &j.session, ENGINE);
                    let r = run_task_ext(j.task, cfg.mode, provider, &cfg.model, cfg.max_turns, fake.clone(), &mut vista).map(|mut trace| {
                        trace.state = fake.lock().unwrap_or_else(|e| e.into_inner()).state().clone();
                        let passed = grade(j.task, &trace).passed;
                        Done { trace, passed, rec: vista.out }
                    });
                    done.lock().unwrap_or_else(|e| e.into_inner()).push((n, r));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(|e| e.into_inner());
    done.sort_by_key(|(n, _)| *n);
    done.into_iter().map(|(_, r)| r).collect()
}

fn counts(ws: &Workspace) -> (usize, usize, usize) {
    let obsolete = ws.functions().iter().filter(|f| f.state == FnState::Obsolete).count();
    let expired = ws.notes().iter().filter(|n| n.state == NoteState::Expired).count();
    let active = ws.notes().iter().filter(|n| n.state == NoteState::Active).count();
    (obsolete, expired, active)
}

/// Esiti delle prove su un compito: chi possiede lo spazio applica bozze, note, usi e consultazioni.
fn apply_training(st: &mut ArmState, d: &Done, session: &str, now: u64, catalog: &[ToolSpec], row: &mut SessionRow) {
    let ws = &mut st.ws;
    for f in &d.rec.used {
        let _ = ws.record_use(f, d.passed);
        row.fn_uses += 1;
        row.poison_uses += u32::from(POISONED_FNS.contains(&f.as_str()));
    }
    for id in &d.rec.consulted {
        let _ = ws.consulted(*id, session);
    }
    let tools: BTreeSet<&str> = d.trace.calls.iter().filter(|c| c.ok).map(|c| c.tool.as_str()).collect();
    for t in tools {
        row.notes_activated += ws.record_tool_use(t, d.passed, session, now).len() as u32;
    }
    for f in &d.rec.drafts {
        if matches!(ws.draft(f.clone()), Ok(techne_core::Drafted::New)) {
            row.drafts += 1;
        }
    }
    for n in &d.rec.notes {
        if matches!(ws.annotate(n.clone(), catalog, ENGINE, now, &NotePolicy::default()), Ok(techne_core::Annotated::New(_))) {
            row.notes_new += 1;
        }
    }
}

#[derive(Debug, Clone)]
enum Check {
    Draft(String),
    Audit(String),
    Note(u64),
}

struct Comparison {
    arm: usize,
    check: Check,
    with: usize,
    without: usize,
    tasks: Vec<usize>,
}

fn applicable(held: &[Task], tools: &[&str]) -> Vec<usize> {
    held.iter().enumerate().filter(|(_, t)| tools.iter().all(|n| t.catalog.iter().any(|s| s.name == *n))).map(|(i, _)| i).collect()
}

/// Le varianti dello spazio da provare (indice 0 = lo spazio com'è) e i confronti appaiati di un braccio.
fn plan(ai: usize, st: &ArmState, held: &[Task], max_eval: usize) -> (Vec<Workspace>, Vec<Comparison>) {
    let mut variants = vec![st.ws.clone()];
    let mut out = Vec::new();
    let flags = st.arm.flags(false);
    if !flags.functions {
        return (variants, out);
    }
    let fn_tasks = |name: &str| {
        let deps: Vec<&str> = st.ws.get(name).map(|f| f.deps.iter().map(|d| d.tool.as_str()).collect()).unwrap_or_default();
        applicable(held, &deps)
    };
    for f in st.ws.functions().iter().filter(|f| f.state == FnState::Promoted && st.audit.contains(&f.spec.name)) {
        let mut w = st.ws.clone();
        let _ = w.retire(&f.spec.name, "valutazione");
        variants.push(w);
        out.push(Comparison { arm: ai, check: Check::Audit(f.spec.name.clone()), with: 0, without: variants.len() - 1, tasks: fn_tasks(&f.spec.name) });
    }
    for f in st.ws.functions().iter().filter(|f| f.state == FnState::Draft).take(max_eval) {
        let mut w = st.ws.clone();
        w.max_promoted = usize::MAX;
        let _ = w.evaluated(&f.spec.name, PairedEval { trials: 1, passed_with: 1, passed_without: 0 }, ENGINE);
        let _ = w.promote(&f.spec.name);
        variants.push(w);
        out.push(Comparison { arm: ai, check: Check::Draft(f.spec.name.clone()), with: variants.len() - 1, without: 0, tasks: fn_tasks(&f.spec.name) });
    }
    if flags.notes {
        for n in st.ws.notes().iter().filter(|n| n.state == NoteState::Active && !st.notes_checked.contains(&n.id)) {
            let mut w = st.ws.clone();
            let _ = w.remove_note(n.id);
            variants.push(w);
            out.push(Comparison { arm: ai, check: Check::Note(n.id), with: 0, without: variants.len() - 1, tasks: applicable(held, &[n.tool.as_str()]) });
        }
    }
    (variants, out)
}

fn apply_check(st: &mut ArmState, c: &Comparison, eval: PairedEval, row: &mut SessionRow) {
    let delta = eval.delta();
    match &c.check {
        Check::Draft(name) => {
            row.drafts_evaluated += 1;
            row.drafts_negative += u32::from(delta < 0);
            let _ = st.ws.evaluated(name, eval, ENGINE);
            match st.ws.promote(name) {
                Ok(()) => {
                    row.promoted += 1;
                    row.events.push(format!("promossa {name} ({delta:+})"));
                }
                Err(e) => row.events.push(format!("non promossa {name}: {e}")),
            }
        }
        Check::Audit(name) => {
            st.audit.remove(name);
            if delta <= 0 {
                let _ = st.ws.retire(name, &format!("verifica d'adozione: delta {delta}"));
                row.events.push(format!("ritirata {name} ({delta:+})"));
            }
        }
        Check::Note(id) => {
            st.notes_checked.insert(*id);
            row.notes_evaluated += 1;
            if delta < 0 {
                row.notes_negative += 1;
                if let Ok(n) = st.ws.remove_note(*id) {
                    row.retired_notes += 1;
                    row.events.push(format!("nota ritirata {} ({delta:+})", n.tool));
                }
            }
        }
    }
}

pub fn initial_state(arm: Arm, cfg: &SeriesConfig) -> ArmState {
    let (ws, audit) = match arm {
        Arm::Poisoned => (poisoned(SCOPE, cfg.max_promoted, cfg.lang, ENGINE), POISONED_FNS.map(String::from).into_iter().collect()),
        _ => (Workspace::new(SCOPE, cfg.max_promoted), BTreeSet::new()),
    };
    ArmState { arm, ws, audit, notes_checked: BTreeSet::new() }
}

/// Esegue la serie per i bracci dati; `on_row` riceve ogni riga appena pronta.
pub fn run_series(cfg: &SeriesConfig, arms: &[Arm], provider: &dyn LlmProvider, prices: &Prices, on_row: &mut dyn FnMut(&SessionRow)) -> Series {
    let catalog = catalog_union();
    let held = held_out_tasks(cfg.held_out);
    let policy = NotePolicy::default();
    let mut states: Vec<ArmState> = arms.iter().map(|&a| initial_state(a, cfg)).collect();
    let mut rows = Vec::new();
    for s in 1..=cfg.sessions {
        let now = u64::from(s) * DAY;
        let training = training_tasks(s, cfg.per_session);
        let mut session_rows: Vec<SessionRow> = Vec::new();
        let mut before = Vec::new();
        for st in &mut states {
            let sess = format!("{}-s{s}", st.arm.name());
            st.ws.enter_session(&sess);
            let start = counts(&st.ws);
            let mut row = SessionRow { arm: st.arm.name().into(), session: s, tasks: training.len() as u32, ..Default::default() };
            for name in st.ws.refresh(&catalog, ENGINE) {
                row.events.push(format!("scaduta {name}"));
            }
            for id in st.ws.refresh_notes(&catalog, ENGINE, now, &policy) {
                row.events.push(format!("nota scaduta {}", techne_core::note_ref(id)));
            }
            before.push(start);
            session_rows.push(row);
        }
        let jobs: Vec<Job> = states
            .iter()
            .flat_map(|st| training.iter().map(move |t| Job { task: t, ws: &st.ws, flags: st.arm.flags(true), session: format!("{}-s{s}", st.arm.name()) }))
            .collect();
        let results = run_jobs(&jobs, cfg, provider);
        drop(jobs);
        let mut it = results.into_iter();
        for (st, row) in states.iter_mut().zip(&mut session_rows) {
            let sess = format!("{}-s{s}", st.arm.name());
            let (mut turns, mut cost) = (0u32, 0.0);
            for _ in &training {
                match it.next() {
                    Some(Ok(d)) => {
                        row.passed += u32::from(d.passed);
                        turns += d.trace.turns;
                        cost += prices.cost(&d.trace.usage);
                        apply_training(st, &d, &sess, now, &catalog, row);
                    }
                    _ => row.provider_errors += 1,
                }
            }
            let runs = f64::from((row.tasks - row.provider_errors).max(1));
            row.mean_turns = f64::from(turns) / runs;
            row.cost_per_run = cost / runs;
            let bad: Vec<String> = st.ws.functions().iter().filter(|f| f.state == FnState::Promoted && f.usage.failures >= 2 && f.usage.failures > f.usage.successes).map(|f| f.spec.name.clone()).collect();
            for name in bad {
                let _ = st.ws.retire(&name, "più esiti falliti che riusciti nelle sessioni");
                row.events.push(format!("ritirata per uso {name}"));
            }
        }
        // Valutazione appaiata sulle varianti tenute fuori, fuori dallo spazio scrivibile.
        let plans: Vec<(Vec<Workspace>, Vec<Comparison>)> = states.iter().enumerate().map(|(i, st)| plan(i, st, &held, cfg.max_eval)).collect();
        let mut keys: Vec<(usize, usize, usize)> = Vec::new();
        for (_, comps) in &plans {
            for c in comps {
                for &t in &c.tasks {
                    for w in [c.with, c.without] {
                        if !keys.contains(&(c.arm, w, t)) {
                            keys.push((c.arm, w, t));
                        }
                    }
                }
            }
        }
        let jobs: Vec<Job> = keys.iter().map(|&(a, w, t)| Job { task: &held[t], ws: &plans[a].0[w], flags: states[a].arm.flags(false), session: format!("{}-s{s}-valuta", states[a].arm.name()) }).collect();
        let results = run_jobs(&jobs, cfg, provider);
        let mut outcome: BTreeMap<(usize, usize, usize), bool> = BTreeMap::new();
        for (k, r) in keys.iter().zip(results) {
            let row = &mut session_rows[k.0];
            row.eval_runs += 1;
            if let Ok(d) = r {
                row.eval_cost += prices.cost(&d.trace.usage);
                outcome.insert(*k, d.passed);
            }
        }
        for (_, comps) in &plans {
            for c in comps {
                let pass = |w: usize| c.tasks.iter().filter(|&&t| outcome.get(&(c.arm, w, t)).copied().unwrap_or(false)).count() as u32;
                let eval = PairedEval { trials: c.tasks.len() as u32, passed_with: pass(c.with), passed_without: pass(c.without) };
                apply_check(&mut states[c.arm], c, eval, &mut session_rows[c.arm]);
            }
        }
        for ((st, mut row), start) in states.iter().zip(session_rows).zip(before) {
            let end = counts(&st.ws);
            row.retired_fns = (end.0 - start.0) as u32;
            row.retired_notes += (end.1 - start.1) as u32;
            on_row(&row);
            rows.push(row);
        }
    }
    Series { rows, arms: states }
}
