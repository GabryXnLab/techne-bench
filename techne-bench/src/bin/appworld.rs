//! `techne-appworld`: corsa live del banco su compiti AppWorld (K3.8, facoltativa, fuori da verify.sh).
//! Serve il ponte in esecuzione (`scripts/appworld/prepara.sh`, poi `scripts/appworld/avvia-ponte.sh`) e
//! `TECHNE_API_KEY`. Esempio:
//! `TECHNE_API_KEY=… cargo run -p techne-bench --features appworld --bin techne-appworld -- --compiti 20 --modi native,stub:typescript --tetto 0.5`

use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use techne_bench::appworld::{AppWorldBackend, task_from_open};
use techne_bench::appworld_http::HttpBridge;
use techne_bench::{CaseRun, Mode, OpenAiClient, Prices, Verdict, aggregate, run_task_with};

/// Listino deepseek-flash, USD per MTok (stesso di `techne-bench`).
const PRICES: Prices = Prices { input_hit: 0.03, input_miss: 0.30, output: 1.20 };

fn main() -> Result<()> {
    let (mut ponte, mut split, mut n, mut modes, mut trials, mut turns) = ("http://127.0.0.1:7390".to_string(), "dev".to_string(), 20usize, vec!["native".to_string(), "stub:typescript".to_string()], 1u32, 20u32);
    let (mut model, mut base_url, mut cap, mut all_apps, mut out) = ("deepseek-v4-flash".to_string(), "https://api.deepseek.com".to_string(), 0.5f64, false, None::<String>);
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = || it.next().with_context(|| format!("{flag} vuole un valore"));
        match flag.as_str() {
            "--ponte" => ponte = value()?,
            "--split" => split = value()?,
            "--compiti" => n = value()?.parse()?,
            "--modi" => modes = value()?.split(',').map(String::from).collect(),
            "--prove" => trials = value()?.parse()?,
            "--giri" => turns = value()?.parse()?,
            "--modello" => model = value()?,
            "--base-url" => base_url = value()?,
            "--tetto" => cap = value()?.parse()?,
            "--uscita" => out = Some(value()?),
            "--tutte-le-app" => all_apps = true,
            other => bail!("opzione «{other}» sconosciuta"),
        }
    }
    let key = std::env::var("TECHNE_API_KEY").ok().filter(|k| !k.trim().is_empty()).context("manca TECHNE_API_KEY")?;
    let provider = OpenAiClient::new(&base_url, key)?;
    let bridge = Arc::new(Mutex::new(HttpBridge::new(&ponte)?));
    let ids: Vec<String> = bridge.lock().map_err(|_| anyhow::anyhow!("lock"))?.task_ids(&split)?.into_iter().take(n).collect();
    let parsed: Vec<(String, Mode)> = modes.iter().map(|m| Ok((m.clone(), m.parse::<Mode>()?))).collect::<Result<_>>()?;
    let mut runs: Vec<CaseRun> = Vec::new();
    let mut spent = 0.0;
    'all: for trial in 0..trials {
        for id in &ids {
            for (name, mode) in &parsed {
                if spent >= cap {
                    eprintln!("tetto di {cap} $ raggiunto: mi fermo");
                    break 'all;
                }
                let open = bridge.lock().map_err(|_| anyhow::anyhow!("lock"))?.open(id, all_apps)?;
                let session = open["sessione"].as_str().context("sessione mancante")?.to_string();
                let (task, routes) = task_from_open(id, &open).context("risposta /apri non valida")?;
                let backend = Arc::new(Mutex::new(AppWorldBackend::new(bridge.clone(), session.clone(), routes)));
                let trace = run_task_with(&task, *mode, &provider, &model, turns, backend);
                let (passed, notes) = bridge.lock().map_err(|_| anyhow::anyhow!("lock"))?.evaluate(&session)?;
                let trace = match trace {
                    Ok(t) => t,
                    Err(e) => {
                        eprintln!("ERRORE provider ({id}, {name}): {e}");
                        continue;
                    }
                };
                spent += PRICES.cost(&trace.usage);
                eprintln!("{id} [{name}] {} giri {} chiamate, {:.4} $ (totale {spent:.3})", trace.turns, trace.calls.len(), PRICES.cost(&trace.usage));
                runs.push(CaseRun { task: id.clone(), family: "W".into(), mode: name.clone(), trial, verdict: Verdict { passed, notes }, trace });
            }
        }
    }
    println!("{:<18} {:>6} {:>7} {:>6} {:>8} {:>9}", "modo", "compiti", "pass", "giri", "chiam.", "costo/pr");
    for r in aggregate(&runs, &PRICES) {
        println!("{:<18} {:>6} {:>6.0}% {:>6.1} {:>8.1} {:>9.5}", r.mode, r.tasks, r.pass_rate * 100.0, r.mean_turns, r.mean_tool_calls, r.cost_per_run);
    }
    println!("spesa totale: {spent:.3} $");
    if let Some(path) = out {
        std::fs::write(path, serde_json::to_string_pretty(&serde_json::json!({"runs": runs}))?)?;
    }
    Ok(())
}
