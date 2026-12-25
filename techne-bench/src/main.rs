//! `techne-bench`: esegue le famiglie di compiti in uno o più modi e stampa la tabella delle colonne di
//! `MISURE.md`. `--fake` usa il provider che esegue la soluzione di riferimento (nessun costo, esito ≠ 0
//! se un compito non passa); `--live` (feature `live`) usa un endpoint OpenAI-compatibile con la chiave in
//! `TECHNE_API_KEY`, per esempio per DeepSeek:
//! `TECHNE_API_KEY=<la tua chiave> cargo run -p techne-bench --features live -- --live`
//! (la chiave non va mai stampata né scritta in un file del repo).

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use anyhow::{Context, Result, bail};
use techne_bench::{Aggregate, CaseRun, paired, FAMILIES, FakeProvider, LlmProvider, Mode, Prices, Split, Task, aggregate, family, grade, run_task};
use techne_core::Lang;

struct Args {
    fake: bool,
    live: bool,
    base_url: String,
    model: String,
    tag: String,
    jobs: usize,
    all_splits: bool,
    families: Vec<String>,
    modes: Vec<Mode>,
    trials: u32,
    max_turns: u32,
    dir: PathBuf,
    out: Option<PathBuf>,
    export: Option<PathBuf>,
    compare: Option<(String, String)>,
    report: Option<PathBuf>,
    oracle: Vec<String>,
    recall: bool,
    ks: Vec<usize>,
    /// K7.3: sessioni in serie (`--serie <sessioni>`), compiti per sessione, varianti tenute fuori per schema, bracci.
    series: Option<u32>,
    per_session: usize,
    held_out: usize,
    arms: Vec<String>,
}

fn parse() -> Result<Args> {
    let mut a = Args {
        fake: false,
        live: false,
        base_url: "https://api.deepseek.com".into(),
        model: "deepseek-v4-flash".into(),
        tag: String::new(),
        jobs: 8,
        all_splits: false,
        families: FAMILIES.map(String::from).to_vec(),
        modes: ["native", "code:rhai", "code:typescript", "code:python", "hybrid"].iter().filter_map(|m| m.parse().ok()).collect(),
        trials: 1,
        max_turns: 12,
        dir: Path::new(env!("CARGO_MANIFEST_DIR")).join("compiti"),
        out: None,
        export: None,
        compare: None,
        report: None,
        oracle: Vec::new(),
        recall: false,
        ks: vec![5, 10],
        series: None,
        per_session: 8,
        held_out: 2,
        arms: techne_bench::serie::Arm::ALL.map(|x| x.name().to_string()).to_vec(),
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = || it.next().with_context(|| format!("{flag} vuole un valore"));
        match flag.as_str() {
            "--fake" => a.fake = true,
            "--live" => a.live = true,
            "--base-url" => a.base_url = value()?,
            "--modello" => a.model = value()?,
            "--tag" => a.tag = value()?,
            "--paralleli" => a.jobs = value()?.parse()?,
            "--tutti-gli-split" => a.all_splits = true,
            "--famiglie" => a.families = value()?.split(',').map(str::to_string).collect(),
            "--modi" => a.modes = value()?.split(',').map(str::parse).collect::<Result<_, _>>()?,
            "--prove" => a.trials = value()?.parse()?,
            "--giri" => a.max_turns = value()?.parse()?,
            "--compiti" => a.dir = value()?.into(),
            "--uscita" => a.out = Some(value()?.into()),
            "--esporta" => a.export = Some(value()?.into()),
            "--confronta" => {
                let v = value()?;
                let (x, y) = v.split_once(',').context("--confronta vuole <modoA>,<modoB>")?;
                a.compare = Some((x.to_string(), y.to_string()));
            }
            "--recupero" => a.recall = true,
            "--k" => a.ks = value()?.split(',').map(str::parse).collect::<Result<_, _>>()?,
            "--oracolo" => a.oracle = value()?.split(',').map(str::to_string).collect(),
            "--rapporto" => a.report = Some(value()?.into()),
            "--serie" => a.series = Some(value()?.parse()?),
            "--per-sessione" => a.per_session = value()?.parse()?,
            "--fuori" => a.held_out = value()?.parse()?,
            "--bracci" => a.arms = value()?.split(',').map(str::to_string).collect(),
            other => bail!("opzione «{other}» sconosciuta"),
        }
    }
    Ok(a)
}

/// `<dir>/<F>.json` se esiste, altrimenti il generatore.
fn load(dir: &Path, name: &str) -> Result<Vec<Task>> {
    let path = dir.join(format!("{name}.json"));
    let tasks = match std::fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).with_context(|| path.display().to_string())?,
        Err(_) => family(name).with_context(|| format!("famiglia «{name}» sconosciuta"))?,
    };
    for t in &tasks {
        t.validate()?;
    }
    Ok(tasks)
}

fn lang_of(m: Mode) -> Lang {
    match m {
        Mode::Native => Lang::Rhai,
        Mode::Code(l) | Mode::Search(l) | Mode::Hybrid(l) | Mode::Stub(l, _) | Mode::Repl(l) | Mode::HybridStub(l) | Mode::Escalate(l) | Mode::Check(l) => l,
    }
}

fn mode_name(m: Mode) -> String {
    let l = |l| techne_bench::lang_name(l);
    match m {
        Mode::Native => "native".into(),
        Mode::Code(x) => format!("code:{}", l(x)),
        Mode::Search(x) => format!("search:{}", l(x)),
        Mode::Hybrid(x) => format!("hybrid:{}", l(x)),
        Mode::Stub(x, false) => format!("stub:{}", l(x)),
        Mode::Stub(x, true) => format!("stub+esito:{}", l(x)),
        Mode::Repl(x) => format!("repl:{}", l(x)),
        Mode::HybridStub(x) => format!("hybrid+stub:{}", l(x)),
        Mode::Escalate(x) => format!("scala:{}", l(x)),
        Mode::Check(x) => format!("check:{}", l(x)),
    }
}

fn table(rows: &[Aggregate]) {
    println!("{:<4} {:<18} {:>6} {:>5} {:>7} {:>7} {:>6} {:>7} {:>9} {:>9} {:>6} {:>9} {:>7} errori", "fam", "modo", "compiti", "prove", "pass", "pass^k", "giri", "chiam.", "inventati", "ridondanti", "collat.", "costo/pr", "lat ms");
    for r in rows {
        println!(
            "{:<4} {:<18} {:>6} {:>5} {:>6.0}% {:>6.0}% {:>6.1} {:>7.1} {:>9} {:>9} {:>6} {:>9.5} {:>7.0} {}",
            r.family, r.mode, r.tasks, r.runs, r.pass_rate * 100.0, r.pass_hat_k * 100.0, r.mean_turns, r.mean_tool_calls, r.invented_tools, r.redundant_calls, r.collateral, r.cost_per_run, r.mean_latency_ms, techne_bench::compact_errors(&r.errors_by_class)
        );
    }
}

#[cfg(feature = "live")]
fn live_provider(a: &Args) -> Result<Option<Box<dyn LlmProvider>>> {
    if !a.live {
        return Ok(None);
    }
    let key = std::env::var("TECHNE_API_KEY").ok().filter(|k| !k.trim().is_empty()).context("manca TECHNE_API_KEY")?;
    Ok(Some(Box::new(techne_bench::OpenAiClient::new(&a.base_url, key)?)))
}

#[cfg(not(feature = "live"))]
fn live_provider(a: &Args) -> Result<Option<Box<dyn LlmProvider>>> {
    if a.live {
        bail!("--live richiede la feature: cargo run -p techne-bench --features live");
    }
    Ok(None)
}

/// K4.3: tabella dei modi di un rapporto salvato più il router oracolo fra `modes`, senza chiamare alcun LLM.
fn oracle(path: &Path, modes: &[String]) -> Result<()> {
    #[derive(serde::Deserialize)]
    struct Report {
        runs: Vec<CaseRun>,
    }
    let text = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
    let mut runs = serde_json::from_str::<Report>(&text).with_context(|| path.display().to_string())?.runs;
    let names: Vec<&str> = modes.iter().map(String::as_str).collect();
    let o = techne_bench::oracle_runs(&runs, &names, &LIVE_PRICES);
    if o.is_empty() {
        bail!("nessun compito con prove in tutti i modi {names:?}");
    }
    runs.extend(o);
    table(&aggregate(&runs, &LIVE_PRICES));
    Ok(())
}

/// Listino deepseek-flash (USD per MTok), copiato dal listino pubblico del fornitore: da aggiornare se cambia.
const LIVE_PRICES: Prices = Prices { input_hit: 0.03, input_miss: 0.30, output: 1.20 };

/// Tabella markdown appaiata di un rapporto salvato, senza chiamare alcun LLM.
fn compare(path: &Path, a: &str, b: &str) -> Result<()> {
    #[derive(serde::Deserialize)]
    struct Report {
        runs: Vec<CaseRun>,
    }
    let text = std::fs::read_to_string(path).with_context(|| path.display().to_string())?;
    let report: Report = serde_json::from_str(&text).with_context(|| path.display().to_string())?;
    let rows = paired(&report.runs, a, b);
    println!("Differenza = pass({b}) - pass({a}) sulle coppie (compito, prova); IC 95% bootstrap per compito, McNemar esatto.\n");
    println!("| fam | compiti | entrambi | solo {a} | solo {b} | nessuno | diff | IC 95% | p McNemar |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for r in &rows {
        println!(
            "| {} | {} | {} | {} | {} | {} | {:+.1} pt | [{:+.1}, {:+.1}] | {:.4} |",
            r.family, r.tasks, r.both, r.only_a, r.only_b, r.neither, r.diff * 100.0, r.ci95.0 * 100.0, r.ci95.1 * 100.0, r.mcnemar_p
        );
    }
    if rows.is_empty() {
        bail!("nessuna coppia (compito, prova) presente in «{a}» e «{b}»");
    }
    Ok(())
}

/// K7.3: sessioni in serie per braccio, con la valutazione appaiata delle bozze sulle varianti tenute fuori.
fn series(a: &Args, sessions: u32) -> Result<ExitCode> {
    use techne_bench::serie::{Arm, SeriesConfig, all_tasks, run_series};
    let arms: Vec<Arm> = a.arms.iter().map(|x| Arm::parse(x).with_context(|| format!("braccio «{x}»: spento, funzioni, funzioni+note, avvelenato"))).collect::<Result<_>>()?;
    let mode = a.modes.first().copied().filter(|_| a.modes.len() == 1).unwrap_or(Mode::Stub(Lang::TypeScript, false));
    let cfg = SeriesConfig { sessions, per_session: a.per_session, held_out: a.held_out, max_eval: 2, max_promoted: 5, mode, lang: lang_of(mode), max_turns: a.max_turns, jobs: a.jobs, model: a.model.clone() };
    let live = live_provider(a)?;
    let fake;
    let (provider, prices, tag): (&dyn LlmProvider, Prices, String) = match &live {
        Some(p) => (p.as_ref(), LIVE_PRICES, if a.tag.is_empty() { "serie-live".into() } else { a.tag.clone() }),
        None => {
            fake = FakeProvider::new(&all_tasks(&cfg), cfg.lang).map_err(anyhow::Error::msg)?;
            (&fake, Prices { input_hit: 0.0, input_miss: 0.0, output: 0.0 }, "serie-fake".into())
        }
    };
    println!("{:<14} {:>3} {:>6} {:>5} {:>9} {:>4} {:>6} {:>5} {:>5} {:>7} {:>7} {:>8} {:>9}  eventi", "braccio", "s", "pass", "giri", "costo/pr", "usi", "bozze", "prom", "rit.f", "neg.f", "n.att", "neg/rit.n", "valuta $");
    let s = run_series(&cfg, &arms, provider, &prices, &mut |r| {
        println!(
            "{:<14} {:>3} {:>2}/{:<3} {:>5.2} {:>9.5} {:>4} {:>6} {:>5} {:>5} {:>3}/{:<3} {:>3}/{:<3} {:>3}/{:<4} {:>9.4}  {}",
            r.arm, r.session, r.passed, r.tasks, r.mean_turns, r.cost_per_run, r.fn_uses, r.drafts, r.promoted, r.retired_fns, r.drafts_negative, r.drafts_evaluated,
            r.notes_activated, r.notes_new, r.notes_negative, r.retired_notes, r.eval_cost, r.events.join("; ")
        );
    });
    let spent: f64 = s.rows.iter().map(|r| r.cost_per_run * f64::from(r.tasks) + r.eval_cost).sum();
    println!("spesa stimata: {spent:.4} $");
    let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from("target"), PathBuf::from);
    let out = a.out.clone().unwrap_or_else(|| target.join("techne-bench").join(format!("{tag}.json")));
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let spaces: Vec<_> = s.arms.iter().map(|x| serde_json::json!({"braccio": x.arm.name(), "spazio": x.ws})).collect();
    std::fs::write(&out, serde_json::to_string_pretty(&serde_json::json!({"tag": tag, "rows": s.rows, "spazi": spaces}))?)?;
    println!("rapporto: {}", out.display());
    let errors: u32 = s.rows.iter().map(|r| r.provider_errors).sum();
    Ok(if live.is_none() && s.rows.iter().any(|r| r.passed < r.tasks) || errors > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}

fn main() -> Result<ExitCode> {
    let a = parse()?;
    if let Some(n) = a.series {
        if a.fake == a.live {
            bail!("scegli esattamente uno fra --fake e --live");
        }
        return series(&a, n);
    }
    if let Some((x, y)) = &a.compare {
        compare(a.report.as_deref().context("--confronta vuole anche --rapporto <file.json>")?, x, y)?;
        return Ok(ExitCode::SUCCESS);
    }
    if !a.oracle.is_empty() {
        oracle(a.report.as_deref().context("--oracolo vuole anche --rapporto <file.json>")?, &a.oracle)?;
        return Ok(ExitCode::SUCCESS);
    }
    if let Some(dir) = &a.export {
        std::fs::create_dir_all(dir)?;
        for f in ["B", "D"] {
            let tasks = family(f).with_context(|| f.to_string())?;
            std::fs::write(dir.join(format!("{f}.json")), serde_json::to_string_pretty(&tasks)? + "\n")?;
        }
        return Ok(ExitCode::SUCCESS);
    }
    if !a.recall && a.fake == a.live {
        bail!("scegli esattamente uno fra --fake e --live");
    }
    if a.fake {
        let problems = techne_bench::check_search_cases();
        if !problems.is_empty() {
            bail!("casi di ricerca:\n{}", problems.join("\n"));
        }
    }
    let mut tasks = Vec::new();
    for f in &a.families {
        tasks.extend(load(&a.dir, f)?);
    }
    if !a.all_splits {
        tasks.retain(|t| t.split == Split::Dev);
    }
    if a.recall {
        println!("{}", techne_bench::recall_table(&techne_bench::recall_rows(&tasks, &a.ks), &a.ks));
        return Ok(ExitCode::SUCCESS);
    }
    let (tag, prices) = if a.live {
        (if a.tag.is_empty() { "live".to_string() } else { a.tag.clone() }, LIVE_PRICES)
    } else {
        ("fake".to_string(), Prices { input_hit: 0.0, input_miss: 0.0, output: 0.0 })
    };
    let live = live_provider(&a)?;
    let fakes: Vec<(Mode, FakeProvider)> = if a.fake {
        a.modes.iter().map(|&m| Ok((m, FakeProvider::new(&tasks, lang_of(m)).map_err(anyhow::Error::msg)?))).collect::<Result<_>>()?
    } else {
        Vec::new()
    };
    let jobs: Vec<(Mode, usize, u32)> = a.modes.iter().flat_map(|&m| (0..tasks.len()).flat_map(move |i| (0..a.trials).map(move |t| (m, i, t)))).collect();
    let next = AtomicUsize::new(0);
    let done: Mutex<Vec<(usize, Result<CaseRun>)>> = Mutex::new(Vec::new());
    std::thread::scope(|sc| {
        for _ in 0..a.jobs.max(1) {
            sc.spawn(|| {
                loop {
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    let Some(&(mode, i, trial)) = jobs.get(n) else { break };
                    let provider: &dyn LlmProvider = match &live {
                        Some(p) => p.as_ref(),
                        None => fakes.iter().find(|(m, _)| *m == mode).map(|(_, p)| p as &dyn LlmProvider).expect("provider fake per modo"),
                    };
                    let t = &tasks[i];
                    let r = run_task(t, mode, provider, &a.model, a.max_turns)
                        .map(|trace| CaseRun { task: t.id.clone(), family: t.family.clone(), mode: mode_name(mode), trial, verdict: grade(t, &trace), trace })
                        .map_err(anyhow::Error::from);
                    done.lock().unwrap_or_else(|e| e.into_inner()).push((n, r));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap_or_else(|e| e.into_inner());
    done.sort_by_key(|(n, _)| *n);
    let mut runs = Vec::new();
    for (n, r) in done {
        match r {
            Ok(c) => runs.push(c),
            Err(e) if a.live => eprintln!("ERRORE provider (prova scartata) {:?}: {e}", jobs[n]),
            Err(e) => return Err(e),
        }
    }
    let rows = aggregate(&runs, &prices);
    table(&rows);
    let out = a.out.clone().unwrap_or_else(|| {
        let target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from("target"), PathBuf::from);
        target.join("techne-bench").join(format!("{tag}.json"))
    });
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&out, serde_json::to_string_pretty(&serde_json::json!({"tag": tag, "aggregates": rows, "runs": runs}))?)?;
    println!("rapporto: {}", out.display());
    let failed: Vec<&CaseRun> = runs.iter().filter(|r| !r.verdict.passed).collect();
    for r in failed.iter().take(20) {
        eprintln!("NON PASSA {} [{}]: {}", r.task, r.mode, r.verdict.notes.join("; "));
    }
    Ok(if failed.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}
