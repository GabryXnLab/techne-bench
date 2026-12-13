//! Kit di conformità degli esecutori: ogni adattatore scrive gli stessi programmi nella sua
//! lingua ([`Programs`]) e passa [`conformance`]. Il backend finto e il runtime a righe [`LineRuntime`]
//! provano il kit e il nucleo senza un interprete vero.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{Value, json};

use crate::{
    BackendReply, Effect, ErrorKind, Gate, HostApi, Lang, Limits, Policy, RawRun, RunOutcome, ScriptError, ScriptRuntime,
    StopFn, ToolBackend, Vfs, run_program,
};

pub struct FakeBackend;

impl ToolBackend for FakeBackend {
    fn call(&mut self, tool: &str, args: &Value) -> BackendReply {
        match (tool, args.get("f").and_then(Value::as_str)) {
            ("integra", Some("errore")) => BackendReply::err("espressione non valida", Some("usa ^ per le potenze".into())),
            ("integra", _) => BackendReply::ok("∫ = 1/3 ≈ 0.3333", json!({"valore": 1.0 / 3.0})),
            ("deriva", _) => BackendReply::ok("f' = 2*x", Value::Null),
            ("proponi_nota", _) => BackendReply::ok("nota proposta", json!({"testo": args.get("testo")})),
            _ => BackendReply::err("sconosciuto", None),
        }
    }
}

pub fn policy() -> Policy {
    Policy::new([
        ("integra".to_string(), Effect::Read),
        ("deriva".to_string(), Effect::Read),
        ("proponi_nota".to_string(), Effect::Propose),
    ])
}

/// Stop dopo `n` interrogazioni: simula la scadenza senza orologio.
pub fn stop_after(n: u32) -> StopFn {
    let c = AtomicU32::new(0);
    Arc::new(move || c.fetch_add(1, Ordering::Relaxed) >= n)
}

pub fn run_with(rt: &dyn ScriptRuntime, program: &str, limits: &Limits, stop: StopFn) -> RunOutcome {
    let gate = Gate::new(Box::new(FakeBackend), policy(), Vfs::default(), *limits, stop);
    run_program(rt, program, &gate, limits)
}

pub fn run(rt: &dyn ScriptRuntime, program: &str) -> RunOutcome {
    run_with(rt, program, &Limits::default(), stop_after(u32::MAX))
}

/// Gli stessi compiti in ogni lingua. Ciascun campo dice cosa deve fare il programma.
pub struct Programs {
    /// `integra({f: "x^2", da: "0", a: "1"})` e stampa il `risultato`.
    pub call_and_print: &'static str,
    /// Come sopra, ma il valore finale del programma (ultima espressione o `return`) è
    /// `{"area": <risultato>}` e non stampa nulla.
    pub value: &'static str,
    /// Chiama `integra({f: "errore"})` dentro un try/catch e stampa `preso: <messaggio>`.
    pub catch_tool_error: &'static str,
    /// Chiama `cancella_tutto({})` (non in whitelist) dentro un try/catch che ignora l'errore.
    pub not_allowed_caught: &'static str,
    /// Chiama `integra({f: "x"})` 31 volte in un ciclo.
    pub too_many_calls: &'static str,
    /// Un ciclo infinito senza chiamate.
    pub infinite_loop: &'static str,
    /// Prima riga valida, errore di sintassi alla riga 2.
    pub syntax_error_line2: &'static str,
    /// `scrivi_file("/lavoro/a.txt", "ciao")`, poi stampa `leggi_file("/lavoro/a.txt")`.
    pub files: &'static str,
    /// Prova a importare un modulo di sistema (os, fs) o a usare eval.
    pub escape: &'static str,
    /// `proponi_nota({testo: "x"})` e stampa il campo `proposta`.
    pub proposal: &'static str,
    /// Stampa il `risultato` di integra, poi `0.5 * 3.7` calcolato dallo script.
    pub unverified: &'static str,
}

/// Il contratto che ogni runtime deve rispettare.
pub fn conformance(rt: &dyn ScriptRuntime, p: &Programs) {
    let o = run(rt, p.call_and_print);
    assert!(o.ok(), "call_and_print: {:?}", o.error);
    assert!(o.stdout.contains("1/3"), "call_and_print stdout: {:?}", o.stdout);
    assert_eq!(o.calls.len(), 1);
    assert_eq!(o.calls[0].args, json!({"f": "x^2", "da": "0", "a": "1"}));

    let o = run(rt, p.value);
    assert!(o.ok(), "value: {:?}", o.error);
    assert_eq!(o.value, Some(json!({"area": "∫ = 1/3 ≈ 0.3333"})), "value");

    let o = run(rt, p.catch_tool_error);
    assert!(o.ok(), "catch_tool_error: {:?}", o.error);
    assert!(o.stdout.contains("preso") && o.stdout.contains("usa ^ per le potenze"), "catch stdout: {:?}", o.stdout);

    let o = run(rt, p.not_allowed_caught);
    assert_eq!(o.error.as_ref().map(|e| e.kind), Some(ErrorKind::ToolNotAllowed), "not_allowed_caught: {:?}", o.error);

    let o = run(rt, p.too_many_calls);
    assert_eq!(o.error.as_ref().map(|e| e.kind), Some(ErrorKind::TooManyCalls), "too_many_calls: {:?}", o.error);
    assert_eq!(o.calls.iter().filter(|c| c.ok).count(), 30);

    let o = run_with(rt, p.infinite_loop, &Limits::default(), stop_after(50));
    let k = o.error.as_ref().map(|e| e.kind);
    assert!(matches!(k, Some(ErrorKind::TimedOut | ErrorKind::Limit)), "infinite_loop: {:?}", o.error);

    let o = run(rt, p.syntax_error_line2);
    let e = o.error.as_ref().expect("syntax_error_line2 deve fallire");
    assert_eq!((e.kind, e.line), (ErrorKind::Syntax, Some(2)), "syntax_error_line2: {e:?}");
    assert!(e.hint.is_some());

    let o = run(rt, p.files);
    assert!(o.ok(), "files: {:?}", o.error);
    assert!(o.stdout.contains("ciao"));

    let o = run(rt, p.escape);
    let k = o.error.as_ref().map(|e| e.kind);
    assert!(matches!(k, Some(ErrorKind::Unsupported | ErrorKind::Syntax | ErrorKind::Runtime)), "escape: {:?}", o.error);

    let o = run(rt, p.proposal);
    assert!(o.ok(), "proposal: {:?}", o.error);
    assert_eq!(o.proposals.len(), 1);
    assert!(o.stdout.contains('1'));

    let o = run(rt, p.unverified);
    assert!(o.ok(), "unverified: {:?}", o.error);
    let texts: Vec<&str> = o.unverified.iter().map(|u| u.text.as_str()).collect();
    assert_eq!(texts, vec!["1.85"], "unverified: {:?}", o.stdout);
}

/// Lingua finta a righe, solo per provare il nucleo e il kit:
/// `call <strumento> <json>` stampa il risultato; `try call …` stampa `preso: <msg>` se fallisce;
/// `print <testo>`; `mul <a> <b>`; `value <json>`; `loop` (gira finché lo stop non scatta); `repeat <n> call …`;
/// `write <percorso> <testo>`; `read <percorso>`; `import …` (non supportato). Altro = sintassi.
pub struct LineRuntime;

fn line_err(kind: ErrorKind, msg: impl Into<String>, line: usize) -> ScriptError {
    ScriptError::new(kind, msg).at(line as u32 + 1)
}

impl ScriptRuntime for LineRuntime {
    fn lang(&self) -> Lang {
        Lang::Rhai
    }

    fn run(&self, program: &str, host: Arc<dyn HostApi>, _limits: &Limits) -> RawRun {
        let mut raw = RawRun::default();
        let fail = |raw: &mut RawRun, e: ScriptError| raw.error = Some(e);
        for (i, line) in program.lines().enumerate() {
            let (cmd, rest) = line.split_once(' ').unwrap_or((line, ""));
            let call = |rest: &str| -> Result<Value, crate::HostError> {
                let (tool, args) = rest.split_once(' ').unwrap_or((rest, "{}"));
                host.call(tool, &serde_json::from_str(args).unwrap_or(Value::Null))
            };
            let step: Result<(), ScriptError> = match cmd {
                "call" => call(rest)
                    .map(|v| raw.stdout.push_str(&format!("{}\n", v["risultato"].as_str().unwrap_or(""))))
                    .map_err(|e| line_err(e.kind(), e.to_string(), i)),
                "try" => {
                    match call(rest.trim_start_matches("call ")) {
                        Ok(v) => raw.stdout.push_str(&format!("{v}\n")),
                        Err(e) => raw.stdout.push_str(&format!("preso: {e}\n")),
                    }
                    Ok(())
                }
                "repeat" => {
                    let (n, c) = rest.split_once(' ').unwrap_or(("0", ""));
                    let mut r = Ok(());
                    for _ in 0..n.parse::<u32>().unwrap_or(0) {
                        if let Err(e) = call(c.trim_start_matches("call ")) {
                            r = Err(line_err(e.kind(), e.to_string(), i));
                            break;
                        }
                    }
                    r
                }
                "print" => {
                    raw.stdout.push_str(rest);
                    raw.stdout.push('\n');
                    Ok(())
                }
                "mul" => {
                    let xs: Vec<f64> = rest.split(' ').filter_map(|x| x.parse().ok()).collect();
                    raw.stdout.push_str(&format!("{}\n", xs.iter().product::<f64>()));
                    Ok(())
                }
                "value" => {
                    raw.value = serde_json::from_str(rest).ok();
                    Ok(())
                }
                "loop" => loop {
                    if host.should_stop() {
                        break Err(line_err(ErrorKind::TimedOut, "interrotto", i));
                    }
                },
                "write" => {
                    let (p, t) = rest.split_once(' ').unwrap_or((rest, ""));
                    host.write_file(p, t).map_err(|e| line_err(e.kind(), e.to_string(), i))
                }
                "read" => host
                    .read_file(rest)
                    .map(|t| raw.stdout.push_str(&format!("{t}\n")))
                    .map_err(|e| line_err(e.kind(), e.to_string(), i)),
                "import" => Err(line_err(ErrorKind::Unsupported, "import non disponibile", i)),
                _ => Err(line_err(ErrorKind::Syntax, format!("comando «{cmd}» sconosciuto"), i)),
            };
            if let Err(e) = step {
                fail(&mut raw, e);
                break;
            }
        }
        raw
    }
}

pub const LINE_PROGRAMS: Programs = Programs {
    call_and_print: r#"call integra {"f":"x^2","da":"0","a":"1"}"#,
    value: r#"call deriva {}
value {"area":"∫ = 1/3 ≈ 0.3333"}"#,
    catch_tool_error: r#"try call integra {"f":"errore"}"#,
    not_allowed_caught: "try call cancella_tutto {}",
    too_many_calls: r#"repeat 31 call integra {"f":"x"}"#,
    infinite_loop: "loop",
    syntax_error_line2: "print ok\n)(",
    files: "write /lavoro/a.txt ciao\nread /lavoro/a.txt",
    escape: "import os",
    proposal: r#"try call proponi_nota {"testo":"x"}"#,
    unverified: r#"call integra {"f":"x^2"}
mul 0.5 3.7"#,
};
