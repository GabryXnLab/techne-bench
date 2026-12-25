//! Il [`ToolBackend`] del registro: un comando per strumento o il server a monte. Gira nel thread
//! bloccante dell'esecuzione (`spawn_blocking`), quindi aspetta i processi e il runtime async in modo sincrono.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;
use techne_core::{BackendReply, Effect, Policy, StopFn, ToolBackend};
use tokio::runtime::Handle;

use crate::proc;
use crate::registry::{CommandTool, Registry, Route};
use crate::upstream::Upstream;

/// Ogni quanto si guarda se il comando è finito: abbastanza fitto per strumenti da millisecondi.
const POLL: Duration = Duration::from_millis(2);
/// Dopo il primo secondo, e per i server a monte: uno strumento da minuti non merita 500 risvegli al secondo.
const POLL_SLOW: Duration = Duration::from_millis(50);

pub struct RegistryBackend {
    registry: Arc<Registry>,
    upstreams: Arc<Vec<Upstream>>,
    policy: Policy,
    handle: Handle,
    kill: Option<StopFn>,
}

impl RegistryBackend {
    pub fn new(registry: Arc<Registry>, upstreams: Arc<Vec<Upstream>>, handle: Handle) -> Self {
        let policy = registry.policy();
        RegistryBackend { registry, upstreams, policy, handle, kill: None }
    }

    /// Quando `kill` diventa vero lo strumento in corso si termina, invece di aspettarne la fine.
    pub fn with_kill(mut self, kill: StopFn) -> Self {
        self.kill = Some(kill);
        self
    }
}

impl ToolBackend for RegistryBackend {
    fn call(&mut self, tool: &str, args: &Value) -> BackendReply {
        // Uno scrittore non verificato non si esegue: diventa una proposta che il cliente applicherà
        // dopo averla vista (l'LLM propone, non scrive).
        if self.policy.effect(tool) == Some(Effect::Propose) {
            return BackendReply::ok(format!("proposta registrata: {tool}, da approvare"), Value::Null);
        }
        let reply = match self.registry.route(tool) {
            Some(Route::Command(t)) => run_command(t, args, self.kill.as_ref()),
            Some(Route::Upstream(i)) => match self.upstreams.get(*i) {
                Some(u) => match &self.kill {
                    None => self.handle.block_on(u.call(tool, args)),
                    Some(kill) => self.handle.block_on(async {
                        tokio::select! {
                            r = u.call(tool, args) => r,
                            () = until(kill) => BackendReply::err(format!("«{tool}» abbandonato: il server a monte può averlo ancora in corso"), None),
                        }
                    }),
                },
                None => BackendReply::err(format!("server a monte di «{tool}» non connesso"), None),
            },
            None => BackendReply::err(format!("strumento «{tool}» sconosciuto"), None),
        };
        match self.registry.get(tool) {
            Some(spec) => cap(reply, spec.max_result_bytes, spec.truncation_hint.as_deref()),
            None => reply,
        }
    }
}

async fn until(cond: &StopFn) {
    while !cond() {
        tokio::time::sleep(POLL_SLOW).await;
    }
}

fn cap(mut r: BackendReply, max: Option<usize>, hint: Option<&str>) -> BackendReply {
    let Some(max) = max.filter(|m| r.brief.len() > *m) else {
        return r;
    };
    // Un brief JSON si riduce restando valido (K4.8); il testo libero si taglia come prima.
    if let Ok(v) = serde_json::from_str::<Value>(&r.brief) {
        r.brief = techne_core::shape_for_model(&v, max, hint).text;
        return r;
    }
    let mut cut = max;
    while !r.brief.is_char_boundary(cut) {
        cut -= 1;
    }
    r.brief.truncate(cut);
    r.brief.push_str(&format!("… [troncato a {max} byte{}]", hint.map(|h| format!(": {h}")).unwrap_or_default()));
    r
}

fn drain(mut from: impl Read + Send + 'static) -> std::thread::JoinHandle<Vec<u8>> {
    std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = from.read_to_end(&mut buf);
        buf
    })
}

fn run_command(t: &CommandTool, args: &Value, kill: Option<&StopFn>) -> BackendReply {
    let (program, rest) = match t.command.split_first() {
        Some(p) => p,
        None => return BackendReply::err(format!("strumento «{}» senza comando", t.spec.name), None),
    };
    let mut command = Command::new(program);
    command.args(rest).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    proc::own_group(&mut command);
    let mut child = match command.spawn() {
        Ok(c) => c,
        Err(e) => return BackendReply::err(format!("avvio di «{program}»: {e}"), None),
    };
    // stdout e stderr in thread propri perché un esito grande non blocchi il processo sulla pipe piena.
    let out = child.stdout.take().map(drain);
    let err = child.stderr.take().map(drain);
    // stdin in un thread: un comando che non legge non deve fermare la scadenza. A scrittura finita si chiude
    // e il comando vede EOF; se il comando muore la scrittura fallisce e il thread esce.
    if let Some(mut stdin) = child.stdin.take() {
        let input = args.to_string();
        std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
    }
    let started = Instant::now();
    // `timeout_ms` viene da `tools.json`: se trabocca l'`Instant` vale come nessuna scadenza.
    let deadline = started.checked_add(Duration::from_millis(t.timeout_ms));
    let expired = || deadline.is_some_and(|d| Instant::now() >= d);
    let closed = |h: &Option<std::thread::JoinHandle<Vec<u8>>>| h.as_ref().is_none_or(std::thread::JoinHandle::is_finished);
    let status = loop {
        match proc::exited(&mut child) {
            // Finito il comando, un nipote può ancora tenere aperte le pipe: anche l'EOF ha la scadenza.
            Ok(true) if closed(&out) && closed(&err) => break child.wait().map_err(|e| e.to_string()),
            Ok(_) if expired() => {
                proc::kill_group(&mut child);
                break Err(format!("«{}» oltre {} ms: interrotto", t.spec.name, t.timeout_ms));
            }
            Ok(_) if kill.is_some_and(|k| k()) => {
                proc::kill_group(&mut child);
                return BackendReply::err(format!("«{}» terminato a forza: può aver lasciato effetti a metà", t.spec.name), None);
            }
            Ok(_) => std::thread::sleep(if started.elapsed() < Duration::from_secs(1) { POLL } else { POLL_SLOW }),
            Err(e) => break Err(e.to_string()),
        }
    };
    let text = |h: Option<std::thread::JoinHandle<Vec<u8>>>| {
        h.and_then(|h| h.join().ok()).map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or_default()
    };
    // Dopo un errore non si aspettano le pipe: chi è uscito dal gruppo può tenerle ancora aperte.
    let (stdout, stderr) = if status.is_ok() { (text(out), text(err)) } else { Default::default() };
    match status {
        Ok(s) if s.success() => {
            let data = serde_json::from_str(&stdout).unwrap_or(Value::Null);
            BackendReply::ok(stdout, data)
        }
        Ok(s) => {
            let why = if stderr.is_empty() { format!("uscita con {s}") } else { stderr };
            BackendReply::err(why, None)
        }
        Err(e) => BackendReply::err(e, Some("dati più piccoli o un tempo più lungo in tools.json (timeout_ms)".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use techne_core::ToolSpec;

    fn tool(cmd: &[&str], timeout_ms: u64) -> CommandTool {
        CommandTool { spec: ToolSpec::read("t", "m", "d", json!({})), command: cmd.iter().map(|s| s.to_string()).collect(), timeout_ms }
    }

    #[test]
    fn stdout_json_becomes_data_and_failure_carries_stderr() {
        let r = run_command(&tool(&["cat"], 2000), &json!({"x": 1}), None);
        assert!(r.ok);
        assert_eq!(r.data, json!({"x": 1}));
        let r = run_command(&tool(&["sh", "-c", "echo male >&2; exit 2"], 2000), &json!({}), None);
        assert_eq!(r.error.as_deref(), Some("male"));
    }

    /// Un comando che non legge stdin, con argomenti più grandi della pipe, non blocca la scadenza.
    #[cfg(unix)]
    #[test]
    fn a_command_ignoring_a_large_stdin_still_times_out() {
        let t = tool(&["sleep", "5"], 100);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(run_command(&t, &json!({"x": "a".repeat(1 << 20)}), None)));
        let r = rx.recv_timeout(Duration::from_secs(3)).expect("run_command bloccato sulla scrittura di stdin");
        assert!(!r.ok && r.error.unwrap().contains("oltre 100 ms"));
    }

    #[test]
    fn slow_commands_are_killed_at_the_timeout() {
        let t0 = Instant::now();
        let r = run_command(&tool(&["sleep", "5"], 50), &json!({}), None);
        assert!(!r.ok && r.error.unwrap().contains("oltre 50 ms"));
        assert!(t0.elapsed() < Duration::from_secs(2));
    }

    /// Esegue il comando in un thread a parte: un'attesa senza fine diventa un test rosso, non appeso.
    #[cfg(unix)]
    fn bounded(t: CommandTool) -> BackendReply {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(run_command(&t, &json!({}), None)));
        rx.recv_timeout(Duration::from_secs(4)).expect("run_command non è tornato entro la scadenza")
    }

    #[cfg(unix)]
    #[test]
    fn a_grandchild_holding_the_pipes_does_not_extend_the_timeout() {
        for script in ["sleep 30; true", "sleep 30 & echo ok"] {
            let r = bounded(tool(&["sh", "-c", script], 200));
            assert!(!r.ok && r.error.unwrap().contains("oltre 200 ms"), "{script}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_timeout_kills_the_grandchildren_too() {
        let dir = tempfile::tempdir().unwrap();
        let mark = dir.path().join("vivo");
        let script = format!("(sleep 1; : > '{}') & wait", mark.display());
        assert!(!bounded(tool(&["sh", "-c", &script], 100)).ok);
        std::thread::sleep(Duration::from_millis(1500));
        assert!(!mark.exists(), "il nipote è sopravvissuto alla scadenza");
    }

    #[test]
    fn a_forced_stop_takes_the_children_of_the_command_too() {
        let dir = tempfile::tempdir().unwrap();
        let late = dir.path().join("tardi");
        // Il figlio in sottofondo scrive il segno solo se sopravvive al comando.
        let script = format!("(sleep 1; : > '{}') & wait", late.display());
        let t0 = Instant::now();
        let kill: StopFn = Arc::new(move || t0.elapsed() > Duration::from_millis(50));
        let r = run_command(&tool(&["sh", "-c", &script], 60_000), &json!({}), Some(&kill));
        assert!(!r.ok && r.error.unwrap().contains("terminato a forza"));
        std::thread::sleep(Duration::from_millis(1500));
        assert!(!late.exists());
    }

    #[test]
    fn a_timeout_too_long_for_the_clock_means_no_deadline() {
        let r = run_command(&tool(&["cat"], u64::MAX), &json!({"x": 1}), None);
        assert!(r.ok);
    }

    #[test]
    fn brief_is_capped_on_a_char_boundary() {
        let r = cap(BackendReply::ok("àààà", Value::Null), Some(3), Some("filtra prima"));
        assert_eq!(r.brief, "à… [troncato a 3 byte: filtra prima]");
    }
}
