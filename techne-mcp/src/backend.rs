//! Il [`ToolBackend`] del registro: un comando per strumento o il server a monte. Gira nel thread
//! bloccante dell'esecuzione (`spawn_blocking`), quindi aspetta i processi e il runtime async in modo sincrono.

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;
use techne_core::{BackendReply, Effect, Policy, ToolBackend};
use tokio::runtime::Handle;

use crate::registry::{CommandTool, Registry, Route};
use crate::upstream::Upstream;

/// Ogni quanto si guarda se il comando è finito: abbastanza fitto per strumenti da millisecondi.
const POLL: Duration = Duration::from_millis(2);

pub struct RegistryBackend {
    registry: Arc<Registry>,
    upstreams: Arc<Vec<Upstream>>,
    policy: Policy,
    handle: Handle,
}

impl RegistryBackend {
    pub fn new(registry: Arc<Registry>, upstreams: Arc<Vec<Upstream>>, handle: Handle) -> Self {
        let policy = registry.policy();
        RegistryBackend { registry, upstreams, policy, handle }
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
            Some(Route::Command(t)) => run_command(t, args),
            Some(Route::Upstream(i)) => match self.upstreams.get(*i) {
                Some(u) => self.handle.block_on(u.call(tool, args)),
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

fn run_command(t: &CommandTool, args: &Value) -> BackendReply {
    let (program, rest) = match t.command.split_first() {
        Some(p) => p,
        None => return BackendReply::err(format!("strumento «{}» senza comando", t.spec.name), None),
    };
    let mut child = match Command::new(program).args(rest).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() {
        Ok(c) => c,
        Err(e) => return BackendReply::err(format!("avvio di «{program}»: {e}"), None),
    };
    // stdin scritto e chiuso prima di leggere: il comando vede EOF; stdout e stderr in thread propri
    // perché un esito grande non blocchi il processo sulla pipe piena.
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(args.to_string().as_bytes());
    }
    let out = child.stdout.take().map(drain);
    let err = child.stderr.take().map(drain);
    let deadline = Instant::now() + Duration::from_millis(t.timeout_ms);
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Ok(s),
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(format!("«{}» oltre {} ms: interrotto", t.spec.name, t.timeout_ms));
            }
            Ok(None) => std::thread::sleep(POLL),
            Err(e) => break Err(e.to_string()),
        }
    };
    let text = |h: Option<std::thread::JoinHandle<Vec<u8>>>| {
        h.and_then(|h| h.join().ok()).map(|b| String::from_utf8_lossy(&b).trim().to_string()).unwrap_or_default()
    };
    let (stdout, stderr) = (text(out), text(err));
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
        let r = run_command(&tool(&["cat"], 2000), &json!({"x": 1}));
        assert!(r.ok);
        assert_eq!(r.data, json!({"x": 1}));
        let r = run_command(&tool(&["sh", "-c", "echo male >&2; exit 2"], 2000), &json!({}));
        assert_eq!(r.error.as_deref(), Some("male"));
    }

    #[test]
    fn slow_commands_are_killed_at_the_timeout() {
        let t0 = Instant::now();
        let r = run_command(&tool(&["sleep", "5"], 50), &json!({}));
        assert!(!r.ok && r.error.unwrap().contains("oltre 50 ms"));
        assert!(t0.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn brief_is_capped_on_a_char_boundary() {
        let r = cap(BackendReply::ok("àààà", Value::Null), Some(3), Some("filtra prima"));
        assert_eq!(r.brief, "à… [troncato a 3 byte: filtra prima]");
    }
}
