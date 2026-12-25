//! Lavori lunghi attraverso il protocollo MCP vero: avvio, stato, fermata in due tempi, riavvio.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rmcp::model::CallToolRequestParams;
use serde_json::{Value, json};
use techne_mcp::{JobsConfig, Options, RegistryFile, TechneMcp};

use crate::common::{Client, call, text, with_client};

fn registry(mark: &Path) -> RegistryFile {
    let obj = json!({"type": "object"});
    let order = mark.with_file_name("ordine");
    serde_json::from_value(json!({"tools": [
        {"name": "eco", "module": "prova", "description": "Ripete.", "input_schema": obj, "effect": "read", "command": ["cat"]},
        {"name": "simula", "module": "prova", "description": "Dura mezzo minuto.", "input_schema": obj, "effect": "read",
         "timeout_ms": 60_000, "command": ["sh", "-c", "cat >/dev/null; sleep 30; echo fatto"]},
        {"name": "annota", "module": "prova", "description": "Aggiunge al diario.", "input_schema": obj, "effect": "read",
         "command": ["sh", "-c", format!("cat >> {}", order.display())]},
        {"name": "scrivi", "module": "fs", "description": "Scrive un segno.", "input_schema": obj, "effect": "write",
         "command": ["sh", "-c", format!("cat > {}", mark.display())]}
    ]}))
    .unwrap()
}

struct Setup {
    dir: tempfile::TempDir,
    opts: Options,
}

impl Setup {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let opts = Options { jobs: Some(JobsConfig::new(dir.path().join("lavori"))), ..Options::default() };
        Setup { dir, opts }
    }

    fn jobs(&mut self) -> &mut JobsConfig {
        self.opts.jobs.as_mut().unwrap()
    }

    fn mark(&self) -> PathBuf {
        self.dir.path().join("scritto")
    }

    fn serve(&self, f: impl AsyncFnOnce(Client)) {
        let (reg, opts) = (registry(&self.mark()), self.opts.clone());
        with_client(async move || TechneMcp::open(reg, opts).await.unwrap(), f);
    }
}

async fn start(c: &Client, program: &str) -> String {
    let r = call(c, "avvia", json!({"programma": program})).await;
    assert_ne!(r.is_error, Some(true), "{}", text(&r));
    r.structured_content.unwrap()["id"].as_str().unwrap().to_string()
}

async fn status(c: &Client, id: &str, from: u64) -> Value {
    let r = call(c, "stato", json!({"id": id, "da": from})).await;
    assert_ne!(r.is_error, Some(true), "{}", text(&r));
    r.structured_content.unwrap()
}

/// Lo stato appena `done` è vero; al più 10 s, meno dei 30 di `simula`.
async fn wait(c: &Client, id: &str, done: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..1000 {
        let s = status(c, id, 0).await;
        if done(&s) {
            return s;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("mai arrivato: {}", status(c, id, 0).await);
}

#[test]
fn a_long_job_is_followed_stopped_in_two_steps_and_honest_after_a_crash() {
    let s = Setup::new();
    let crashed = Setup::new();
    let copy = crashed.dir.path().join("lavori");
    s.serve(async |c| {
        let id = start(&c, "eco(#{x: 1}); simula(#{});").await;
        let running = wait(&c, &id, |s| s["in_chiamata"] == "simula").await;
        assert_eq!((&running["stato"], &running["completa"]), (&json!("in_corso"), &json!(false)));
        assert!(running["uscita"].as_str().unwrap().starts_with("[chiamata 1] eco: "), "{running}");
        assert_eq!(status(&c, &id, 0).await["stato"], "in_corso");
        // Il disco com'è se il server muore adesso.
        std::fs::create_dir_all(&copy).unwrap();
        std::fs::copy(s.dir.path().join("lavori").join(format!("{id}.json")), copy.join(format!("{id}.json"))).unwrap();

        // `forza` senza il primo tempo vale come primo tempo: lo strumento prosegue.
        let r = call(&c, "interrompi", json!({"id": id, "forza": true})).await;
        assert_eq!(r.structured_content.unwrap()["stato"], "in_interruzione");
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(status(&c, &id, 0).await["in_chiamata"], "simula");
        call(&c, "interrompi", json!({"id": id, "forza": true})).await;
        let end = wait(&c, &id, |s| s["stato"] == "interrotto").await;
        assert_eq!(end["motivo"], "fermato a forza su richiesta");
        assert_eq!(end["completa"], true);
    });
    crashed.serve(async |c| {
        let r = call(&c, "elenca", json!({})).await;
        let job = r.structured_content.unwrap()["lavori"][0].clone();
        assert_eq!((&job["stato"], &job["finito"]), (&json!("interrotto"), &Value::Null));
        assert!(job["motivo"].as_str().unwrap().contains("durante «simula»"), "{job}");
        // Il numero non si riusa.
        assert_ne!(start(&c, "1").await, job["id"].as_str().unwrap());
    });
}

#[test]
fn jobs_pass_the_same_gate_and_limits_as_esegui() {
    let s = Setup::new();
    s.serve(async |c| {
        let id = start(&c, "scrivi(#{x: 1}); print(\"ok\");").await;
        let end = wait(&c, &id, |s| s["completa"] == true).await;
        assert_eq!(end["stato"], "finito");
        assert!(end["uscita"].as_str().unwrap().contains("[proposta 1] scrivi {\"x\":1}"), "{end}");
        let id = start(&c, "for i in 0..31 { eco(#{x: i}); }").await;
        let end = wait(&c, &id, |s| s["stato"] == "fallito").await;
        let r = call(&c, "stato", json!({"id": id, "da": end["prossimo"]})).await;
        assert_eq!(r.structured_content.unwrap()["uscita"], "");
        assert!(end["uscita"].as_str().unwrap().contains("TooManyCalls"), "{end}");
    });
    assert!(!s.mark().exists(), "uno scrittore dichiarato non deve girare");
}

#[test]
fn output_is_read_in_pages_without_gaps() {
    let mut s = Setup::new();
    s.opts.limits.max_stdout = 40;
    s.serve(async |c| {
        let id = start(&c, "for i in 0..5 { eco(#{x: i}); }").await;
        wait(&c, &id, |s| s["stato"] == "finito").await;
        let (mut all, mut from) = (String::new(), 0);
        loop {
            let p = status(&c, &id, from).await;
            let page = p["uscita"].as_str().unwrap();
            assert!(page.len() <= 40);
            all.push_str(page);
            from = p["prossimo"].as_u64().unwrap();
            if p["completa"] == true {
                break;
            }
        }
        let calls = all.lines().filter(|l| l.starts_with("[chiamata ")).count();
        assert_eq!(calls, 5, "{all}");
        assert!(all.ends_with("(nessuna uscita)"), "{all}");
    });
}

#[test]
fn queue_and_archive_have_a_ceiling() {
    let mut s = Setup::new();
    s.jobs().max_active = 2;
    s.jobs().max_kept = 2;
    s.serve(async |c| {
        let long = start(&c, "simula(#{});").await;
        let queued = start(&c, "eco(#{});").await;
        let r = call(&c, "avvia", json!({"programma": "1"})).await;
        assert!(r.is_error == Some(true) && text(&r).contains("già 2 lavori"), "{}", text(&r));
        assert_eq!(status(&c, &queued, 0).await["stato"], "in_coda");
        let r = call(&c, "interrompi", json!({"id": queued})).await;
        assert_eq!(r.structured_content.unwrap()["stato"], "interrotto");
        // Il terzo toglie il concluso più vecchio, non quello in corso.
        start(&c, "2").await;
        let r = call(&c, "stato", json!({"id": queued})).await;
        assert_eq!(r.is_error, Some(true));
        assert!(status(&c, &long, 0).await["stato"] != "interrotto");
    });
    // Alla chiusura il lavoro in corso è stato terminato, non lasciato a girare.
    let left: Vec<Value> = std::fs::read_dir(s.dir.path().join("lavori"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .map(|p| serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap())
        .collect();
    assert_eq!(left.len(), 2);
    assert!(left.iter().all(|j| j["stato"] == "interrotto"), "{left:?}");
}

#[test]
fn queued_jobs_run_in_order_of_arrival() {
    let s = Setup::new();
    s.serve(async |c| {
        let mut last = String::new();
        for n in 1..=5 {
            last = start(&c, &format!("annota(#{{n: {n}}});")).await;
        }
        wait(&c, &last, |s| s["completa"] == true).await;
    });
    let order: String = (1..=5).map(|n| format!("{{\"n\":{n}}}")).collect();
    assert_eq!(std::fs::read_to_string(s.dir.path().join("ordine")).unwrap(), order);
}

#[test]
fn a_duration_too_long_for_the_clock_means_no_deadline() {
    let mut s = Setup::new();
    s.jobs().timeout = Duration::MAX;
    s.serve(async |c| {
        let id = start(&c, "eco(#{});").await;
        let end = wait(&c, &id, |s| s["completa"] == true).await;
        assert_eq!(end["stato"], "finito", "{end}");
    });
}

#[test]
fn a_job_past_its_duration_fails_and_takes_the_tool_with_it() {
    let mut s = Setup::new();
    s.jobs().timeout = Duration::from_millis(300);
    s.serve(async |c| {
        let id = start(&c, "simula(#{});").await;
        let end = wait(&c, &id, |s| s["completa"] == true).await;
        assert_eq!(end["stato"], "fallito");
        assert!(end["uscita"].as_str().unwrap().contains("terminato a forza"), "{end}");
    });
}

#[test]
fn jobs_are_off_by_default_and_a_folder_has_one_server() {
    let mut s = Setup::new();
    s.serve(async |c| {
        assert_eq!(c.list_all_tools().await.unwrap().len(), 7);
        let e = TechneMcp::open(registry(&s.mark()), s.opts.clone()).await.err().expect("cartella già in uso");
        assert!(e.to_string().contains("un altro server"), "{e}");
    });
    s.opts.jobs = None;
    s.serve(async |c| {
        assert_eq!(c.list_all_tools().await.unwrap().len(), 3);
        assert!(c.call_tool(CallToolRequestParams::new("elenca")).await.is_err());
    });
}
