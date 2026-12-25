//! Lavori lunghi: un programma avviato con un identificatore, seguito e fermato con chiamate successive.
//! Uno alla volta, in ordine d'arrivo. Ogni lavoro è un file JSON nella cartella configurata, riscritto a
//! ogni passo: dopo un riavvio ciò che risultava attivo diventa «interrotto», mai «finito».

use std::collections::BTreeMap;
use std::fs::{self, File, TryLockError};
use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use techne_core::{BackendReply, ErrorKind, Limits, StopFn, TRACE_BRIEF, ToolBackend};
use tokio::sync::mpsc;

use crate::backend::RegistryBackend;
use crate::run::Run;
use crate::tools::outcome_text;

const PREFIX: &str = "lavoro-";
const NAME_CHARS: usize = 80;

#[derive(Debug, Clone)]
pub struct JobsConfig {
    /// Cartella dei lavori, di un solo server alla volta.
    pub dir: PathBuf,
    /// Durata massima di un lavoro da quando parte; scaduta, termina anche lo strumento in corso.
    pub timeout: Duration,
    /// Lavori in coda o in corso insieme.
    pub max_active: usize,
    /// Lavori conservati: oltre, si cancellano i conclusi più vecchi.
    pub max_kept: usize,
}

impl JobsConfig {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        JobsConfig { dir: dir.into(), timeout: Duration::from_secs(30 * 60), max_active: 8, max_kept: 50 }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum JobsError {
    #[error("cartella dei lavori {path}: {source}")]
    Io { path: String, source: io::Error },
    #[error("la cartella dei lavori {0} è usata da un altro server: dagliene una propria")]
    Locked(String),
    #[error("già {0} lavori in coda o in corso: aspetta che uno finisca o fermalo")]
    Full(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum JobState {
    #[serde(rename = "in_coda")]
    Queued,
    #[serde(rename = "in_corso")]
    Running,
    /// Fermata chiesta, non ancora avvenuta: uno strumento in corso prosegue.
    #[serde(rename = "in_interruzione")]
    Stopping,
    #[serde(rename = "finito")]
    Finished,
    #[serde(rename = "fallito")]
    Failed,
    #[serde(rename = "interrotto")]
    Interrupted,
}

impl JobState {
    pub fn is_active(self) -> bool {
        matches!(self, JobState::Queued | JobState::Running | JobState::Stopping)
    }

    pub fn name(self) -> &'static str {
        match self {
            JobState::Queued => "in_coda",
            JobState::Running => "in_corso",
            JobState::Stopping => "in_interruzione",
            JobState::Finished => "finito",
            JobState::Failed => "fallito",
            JobState::Interrupted => "interrotto",
        }
    }
}

/// Il contenuto del file di un lavoro. Istanti in secondi Unix.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct JobRecord {
    pub id: String,
    pub nome: String,
    pub lingua: String,
    pub stato: JobState,
    pub creato: u64,
    pub iniziato: Option<u64>,
    /// Manca se il server si è chiuso prima di poterlo scrivere.
    pub finito: Option<u64>,
    /// Strumento in corso.
    pub in_chiamata: Option<String>,
    pub motivo: Option<String>,
    /// Una riga per chiamata conclusa, poi l'esito come lo dà `esegui`.
    pub uscita: String,
    /// Byte di uscita non conservati.
    pub tagliati: usize,
}

impl JobRecord {
    fn push(&mut self, text: &str, max: usize) {
        if !self.uscita.is_empty() {
            self.uscita.push('\n');
        }
        let room = max.saturating_sub(self.uscita.len());
        let cut = text.floor_char_boundary(room);
        self.uscita.push_str(&text[..cut]);
        self.tagliati += text.len() - cut;
    }

    /// Da `from` (byte), al più `max` byte: il testo, dove comincia davvero e dove riprendere.
    pub fn page(&self, from: usize, max: usize) -> (&str, usize, usize) {
        let start = self.uscita.floor_char_boundary(from);
        // Almeno un carattere, o chi legge non avanza mai.
        let end = self.uscita.floor_char_boundary(start.saturating_add(max.max(4)));
        (&self.uscita[start..end], start, end)
    }
}

#[derive(Default)]
struct Control {
    /// Primo tempo: il programma si ferma al prossimo controllo.
    stop: AtomicBool,
    /// Secondo tempo: termina anche lo strumento in corso.
    force: AtomicBool,
}

struct Entry {
    rec: JobRecord,
    ctl: Arc<Control>,
}

struct Table {
    jobs: BTreeMap<u64, Entry>,
    next: u64,
}

struct Shared {
    cfg: JobsConfig,
    max_output: usize,
    table: Mutex<Table>,
    /// Il lock della cartella: vive finché l'ultimo lavoro ha scritto il suo stato.
    _lock: File,
}

struct Work {
    n: u64,
    ctl: Arc<Control>,
    run: Run,
    program: String,
}

pub(crate) struct Jobs {
    shared: Arc<Shared>,
    /// Un canale con un solo lettore: l'ordine di partenza è quello di arrivo, non quello di scheduling.
    queue: mpsc::UnboundedSender<Work>,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn id(n: u64) -> String {
    format!("{PREFIX}{n}")
}

fn number(id: &str) -> Option<u64> {
    id.strip_prefix(PREFIX)?.parse().ok()
}

fn shorten(s: &str, max: usize) -> String {
    match s.char_indices().nth(max) {
        Some((i, _)) => format!("{}…", &s[..i]),
        None => s.to_string(),
    }
}

fn create_private_dir(dir: &Path) -> io::Result<()> {
    let mut b = fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(dir)
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Table> {
        self.table.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn path(&self, n: u64) -> PathBuf {
        self.cfg.dir.join(format!("{}.json", id(n)))
    }

    /// Scrittura a fianco e rinomina: una chiusura a metà lascia il file precedente intero.
    fn save(&self, n: u64, rec: &JobRecord) -> io::Result<()> {
        let tmp = self.cfg.dir.join(format!("{}.tmp", id(n)));
        fs::write(&tmp, serde_json::to_vec(rec)?)?;
        fs::rename(&tmp, self.path(n))
    }

    /// A lavoro avviato un errore di scrittura non lo ferma: lo stato in memoria resta giusto.
    fn save_or_log(&self, n: u64, rec: &JobRecord) {
        if let Err(e) = self.save(n, rec) {
            eprintln!("techne-mcp: stato di {} non scritto: {e}", rec.id);
        }
    }

    fn update(&self, n: u64, f: impl FnOnce(&mut JobRecord)) {
        if let Some(e) = self.lock().jobs.get_mut(&n) {
            f(&mut e.rec);
            self.save_or_log(n, &e.rec);
        }
    }

    fn evict(&self, t: &mut Table) {
        while t.jobs.len() > self.cfg.max_kept {
            let Some(n) = t.jobs.iter().find(|(_, e)| !e.rec.stato.is_active()).map(|(n, _)| *n) else { break };
            t.jobs.remove(&n);
            if let Err(e) = fs::remove_file(self.path(n)) {
                eprintln!("techne-mcp: {} non cancellato: {e}", id(n));
            }
        }
    }

    /// Falso se il lavoro è stato fermato mentre era in coda.
    fn begin(&self, n: u64) -> bool {
        let mut t = self.lock();
        let Some(e) = t.jobs.get_mut(&n).filter(|e| e.rec.stato == JobState::Queued) else { return false };
        e.rec.stato = JobState::Running;
        e.rec.iniziato = Some(now());
        self.save_or_log(n, &e.rec);
        true
    }

    fn finish(&self, n: u64, ok: bool, text: &str) {
        let mut t = self.lock();
        let Some(e) = t.jobs.get_mut(&n) else { return };
        e.rec.stato = if ok {
            JobState::Finished
        } else if e.ctl.stop.load(Ordering::SeqCst) {
            JobState::Interrupted
        } else {
            JobState::Failed
        };
        if e.rec.stato != JobState::Interrupted {
            e.rec.motivo = None;
        }
        e.rec.finito = Some(now());
        e.rec.in_chiamata = None;
        e.rec.push(text, self.max_output);
        self.save_or_log(n, &e.rec);
        self.evict(&mut t);
    }

    fn work(self: &Arc<Self>, n: u64, ctl: &Arc<Control>, run: Run, program: &str) {
        let result = catch_unwind(AssertUnwindSafe(|| {
            // Una durata che trabocca l'`Instant` vale come nessuna scadenza.
            let deadline = Instant::now().checked_add(self.cfg.timeout);
            let expired = move || deadline.is_some_and(|d| Instant::now() >= d);
            let c = ctl.clone();
            let stop: StopFn = Arc::new(move || c.stop.load(Ordering::SeqCst) || expired());
            let c = ctl.clone();
            let kill: StopFn = Arc::new(move || c.force.load(Ordering::SeqCst) || expired());
            let shared = self.clone();
            run.execute(program, stop, move |b| Box::new(Watched { inner: b.with_kill(kill), shared, n, calls: 0 }))
        }));
        match result {
            Ok(mut o) => {
                // «Tempo scaduto» sarebbe falso per un lavoro fermato da chi lo ha avviato.
                if ctl.stop.load(Ordering::SeqCst)
                    && let Some(e) = o.error.as_mut().filter(|e| e.kind == ErrorKind::TimedOut)
                {
                    e.hint = None;
                }
                self.finish(n, o.ok(), &outcome_text(&o));
            }
            Err(_) => self.finish(n, false, "[errore interno] l'esecuzione si è chiusa in modo anomalo"),
        }
    }
}

/// Scrive nel lavoro quale strumento è in corso e com'è andata ogni chiamata.
struct Watched {
    inner: RegistryBackend,
    shared: Arc<Shared>,
    n: u64,
    calls: u32,
}

impl ToolBackend for Watched {
    fn call(&mut self, tool: &str, args: &Value) -> BackendReply {
        self.shared.update(self.n, |r| r.in_chiamata = Some(tool.to_string()));
        let reply = self.inner.call(tool, args);
        self.calls += 1;
        let what = match &reply.error {
            Some(e) => format!("errore: {}", shorten(e, TRACE_BRIEF)),
            None => shorten(&reply.brief, TRACE_BRIEF),
        };
        let max = self.shared.max_output;
        self.shared.update(self.n, |r| {
            r.in_chiamata = None;
            r.push(&format!("[chiamata {}] {tool}: {what}", self.calls), max);
        });
        reply
    }
}

impl Jobs {
    /// Va chiamata dentro il runtime: avvia chi esegue la coda.
    pub fn open(cfg: JobsConfig, limits: &Limits) -> Result<Self, JobsError> {
        let shown = cfg.dir.display().to_string();
        let io_err = |source| JobsError::Io { path: shown.clone(), source };
        create_private_dir(&cfg.dir).map_err(io_err)?;
        let lock = File::create(cfg.dir.join("server.lock")).map_err(io_err)?;
        lock.try_lock().map_err(|e| match e {
            TryLockError::WouldBlock => JobsError::Locked(shown.clone()),
            TryLockError::Error(source) => io_err(source),
        })?;

        let mut table = Table { jobs: BTreeMap::new(), next: 1 };
        for f in fs::read_dir(&cfg.dir).map_err(io_err)? {
            let path = f.map_err(io_err)?.path();
            if path.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let Some(n) = path.file_stem().and_then(|s| s.to_str()).and_then(number) else { continue };
            // Anche un file illeggibile occupa il suo numero: non lo si sovrascrive.
            table.next = table.next.max(n.saturating_add(1));
            match fs::read(&path).map_err(|e| e.to_string()).and_then(|b| serde_json::from_slice::<JobRecord>(&b).map_err(|e| e.to_string())) {
                Ok(rec) if rec.id == id(n) => {
                    table.jobs.insert(n, Entry { rec, ctl: Arc::default() });
                }
                Ok(_) => eprintln!("techne-mcp: {} ignorato: identificatore diverso dal nome", path.display()),
                Err(e) => eprintln!("techne-mcp: {} ignorato: {e}", path.display()),
            }
        }
        let shared = Shared { cfg, max_output: limits.max_file_bytes, table: Mutex::new(table), _lock: lock };
        {
            let mut t = shared.lock();
            for (n, e) in t.jobs.iter_mut().filter(|(_, e)| e.rec.stato.is_active()) {
                e.rec.motivo = Some(match (e.rec.stato, e.rec.in_chiamata.take()) {
                    (JobState::Queued, _) => "il server si è chiuso prima che partisse".into(),
                    (_, Some(tool)) => format!("il server si è chiuso durante «{tool}»: l'esito di quella chiamata non è noto, le precedenti restano fatte"),
                    (_, None) => "il server si è chiuso mentre era in corso: le chiamate già fatte restano fatte".into(),
                });
                e.rec.stato = JobState::Interrupted;
                shared.save_or_log(*n, &e.rec);
            }
            shared.evict(&mut t);
        }
        let shared = Arc::new(shared);
        let (queue, mut waiting) = mpsc::unbounded_channel::<Work>();
        let worker = shared.clone();
        tokio::spawn(async move {
            while let Some(Work { n, ctl, run, program }) = waiting.recv().await {
                let shared = worker.clone();
                // Lo stato finale lo scrive il thread bloccante: questa attività può sparire col runtime.
                let _ = tokio::task::spawn_blocking(move || {
                    if shared.begin(n) {
                        shared.work(n, &ctl, run, &program);
                    }
                })
                .await;
            }
        });
        Ok(Jobs { shared, queue })
    }

    /// Mette il programma in coda.
    pub fn start(&self, nome: Option<String>, lingua: &str, program: String, run: Run) -> Result<JobRecord, JobsError> {
        let (n, rec, ctl) = {
            let mut t = self.shared.lock();
            let max = self.shared.cfg.max_active;
            if t.jobs.values().filter(|e| e.rec.stato.is_active()).count() >= max {
                return Err(JobsError::Full(max));
            }
            let n = t.next;
            let first = program.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
            let rec = JobRecord {
                id: id(n),
                nome: shorten(nome.as_deref().unwrap_or(first), NAME_CHARS),
                lingua: lingua.to_string(),
                stato: JobState::Queued,
                creato: now(),
                iniziato: None,
                finito: None,
                in_chiamata: None,
                motivo: None,
                uscita: String::new(),
                tagliati: 0,
            };
            self.shared.save(n, &rec).map_err(|source| JobsError::Io { path: self.shared.cfg.dir.display().to_string(), source })?;
            t.next += 1;
            let ctl: Arc<Control> = Arc::default();
            t.jobs.insert(n, Entry { rec: rec.clone(), ctl: ctl.clone() });
            self.shared.evict(&mut t);
            (n, rec, ctl)
        };
        // Il lettore vive quanto questo mittente: l'invio non fallisce.
        let _ = self.queue.send(Work { n, ctl, run, program });
        Ok(rec)
    }

    pub fn get(&self, id: &str) -> Option<JobRecord> {
        self.shared.lock().jobs.get(&number(id)?).map(|e| e.rec.clone())
    }

    /// Dal più recente.
    pub fn list(&self) -> Vec<JobRecord> {
        self.shared.lock().jobs.values().rev().map(|e| e.rec.clone()).collect()
    }

    /// Primo tempo: il programma si ferma al prossimo controllo, lo strumento in corso prosegue. `force`
    /// vale solo dopo il primo tempo e termina anche lo strumento. Un lavoro concluso resta com'è.
    pub fn interrupt(&self, id: &str, force: bool) -> Option<JobRecord> {
        let n = number(id)?;
        let mut t = self.shared.lock();
        let e = t.jobs.get_mut(&n)?;
        match e.rec.stato {
            JobState::Queued => {
                e.rec.stato = JobState::Interrupted;
                e.rec.finito = Some(now());
                e.rec.motivo = Some("fermato su richiesta prima di partire".into());
            }
            JobState::Running => {
                e.ctl.stop.store(true, Ordering::SeqCst);
                e.rec.stato = JobState::Stopping;
                e.rec.motivo = Some("fermato su richiesta".into());
            }
            JobState::Stopping if force => {
                e.ctl.force.store(true, Ordering::SeqCst);
                e.rec.motivo = Some("fermato a forza su richiesta".into());
            }
            _ => return Some(e.rec.clone()),
        }
        self.shared.save_or_log(n, &e.rec);
        Some(e.rec.clone())
    }
}

impl Drop for Jobs {
    /// Il cliente se n'è andato: nessuno può più seguire i lavori, quindi non sopravvivono al server.
    fn drop(&mut self) {
        let mut t = self.shared.lock();
        for (n, e) in t.jobs.iter_mut().filter(|(_, e)| e.rec.stato.is_active()) {
            e.ctl.stop.store(true, Ordering::SeqCst);
            e.ctl.force.store(true, Ordering::SeqCst);
            e.rec.motivo = Some("fermato dalla chiusura del server".into());
            if e.rec.stato == JobState::Queued {
                e.rec.stato = JobState::Interrupted;
                e.rec.finito = Some(now());
            } else {
                e.rec.stato = JobState::Stopping;
            }
            self.shared.save_or_log(*n, &e.rec);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> JobRecord {
        JobRecord {
            id: id(1),
            nome: String::new(),
            lingua: "rhai".into(),
            stato: JobState::Queued,
            creato: 0,
            iniziato: None,
            finito: None,
            in_chiamata: None,
            motivo: None,
            uscita: String::new(),
            tagliati: 0,
        }
    }

    #[test]
    fn output_is_capped_and_pages_rebuild_it_on_char_boundaries() {
        let mut r = record();
        r.push("àèìòù", 100);
        r.push("àèìòù", 16);
        assert_eq!((r.uscita.as_str(), r.tagliati), ("àèìòù\nàè", 6));
        let (mut at, mut all) = (0, String::new());
        while at < r.uscita.len() {
            let (text, start, next) = r.page(at, 5);
            assert!(start == at && next > at && text.len() <= 5);
            all.push_str(text);
            at = next;
        }
        assert_eq!(all, r.uscita);
        assert_eq!(r.page(999, 5), ("", r.uscita.len(), r.uscita.len()));
    }

    #[test]
    fn saved_state_names_match_the_shown_ones() {
        for s in [JobState::Queued, JobState::Running, JobState::Stopping, JobState::Finished, JobState::Failed, JobState::Interrupted] {
            assert_eq!(serde_json::to_value(s).unwrap(), s.name());
        }
    }

    #[test]
    fn only_our_ids_are_accepted() {
        assert_eq!(number("lavoro-12"), Some(12));
        assert_eq!(number("../lavoro-12"), None);
        assert_eq!(number("lavoro-../x"), None);
    }
}
