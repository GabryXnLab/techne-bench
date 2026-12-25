use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, bail};
use rmcp::ServiceExt;
use rmcp::transport::stdio;
use techne_core::{Access, DomainPolicy, Meter};
use techne_mcp::{JobsConfig, Options, RegistryFile, TechneMcp, parse_lang};

const USAGE: &str = "uso: techne-mcp --tools <tools.json> [--lingua rhai|typescript|python] [--timeout-s <n>] [--lavori <cartella> [--lavoro-timeout-s <n>]] [--politica <politica.json> [--cliente <nome>]]";

/// Un giorno: un valore enorme farebbe traboccare l'`Instant` della scadenza a ogni `esegui`.
const MAX_TIMEOUT_S: u64 = 86_400;

struct Cli {
    file: PathBuf,
    opts: Options,
    access: Option<Access>,
}

fn options(mut args: impl Iterator<Item = String>) -> Result<Cli> {
    let (mut file, mut opts, mut job_timeout) = (None, Options::default(), None);
    let (mut policy, mut client) = (None, None);
    while let Some(a) = args.next() {
        let mut value = || args.next().with_context(|| format!("{a} vuole un valore ({USAGE})"));
        match a.as_str() {
            "--tools" => file = Some(PathBuf::from(value()?)),
            "--lingua" => {
                let v = value()?;
                opts.lang = parse_lang(&v).with_context(|| format!("lingua «{v}» sconosciuta"))?;
            }
            "--timeout-s" => {
                let s: u64 = value()?.parse().context("--timeout-s vuole secondi")?;
                if s > MAX_TIMEOUT_S {
                    bail!("--timeout-s al più {MAX_TIMEOUT_S} secondi");
                }
                opts.timeout = Duration::from_secs(s);
            }
            "--lavori" => opts.jobs = Some(JobsConfig::new(value()?)),
            "--lavoro-timeout-s" => job_timeout = Some(Duration::from_secs(value()?.parse().context("--lavoro-timeout-s vuole secondi")?)),
            "--politica" => policy = Some(PathBuf::from(value()?)),
            "--cliente" => client = Some(value()?),
            other => bail!("argomento sconosciuto: {other} ({USAGE})"),
        }
    }
    if let Some(t) = job_timeout {
        opts.jobs.as_mut().context("--lavoro-timeout-s vuole --lavori")?.timeout = t;
    }
    let access = match policy {
        Some(path) => {
            let text = std::fs::read_to_string(&path).with_context(|| format!("lettura di {}", path.display()))?;
            let policy: DomainPolicy = serde_json::from_str(&text).with_context(|| format!("politica {}", path.display()))?;
            let now = Arc::new(|| SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()));
            Some(Access::new(policy, client.as_deref().unwrap_or("mcp"), Arc::new(Meter::default()), now))
        }
        None if client.is_some() => bail!("--cliente vale solo con --politica ({USAGE})"),
        None => None,
    };
    Ok(Cli { file: file.context(USAGE)?, opts, access })
}

fn main() -> Result<()> {
    let Cli { file, opts, access } = options(std::env::args().skip(1))?;
    let registry = RegistryFile::load(&file)?;
    // Multi-thread: `esegui` blocca un thread di spawn_blocking che rientra nel runtime per i server a monte.
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async {
        // stdout è il canale MCP: nessun log lì.
        let mut server = TechneMcp::open(registry, opts).await.context("registro")?;
        if let Some(access) = access {
            // Un nome scritto male è un divieto che non vieta: si dice, ma uno strumento a monte può comparire dopo.
            for gap in access.policy().dangling_rules(server.registry().await?.specs()) {
                eprintln!("politica: {gap}");
            }
            server = server.with_access(Arc::new(access));
        }
        let running = server.serve(stdio()).await.context("avvio del server MCP")?;
        running.waiting().await.context("server MCP")?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_timeout(s: &str) -> Result<Cli> {
        options(["--tools", "t.json", "--timeout-s", s].into_iter().map(String::from))
    }

    #[test]
    fn a_timeout_that_would_overflow_the_deadline_is_refused() {
        assert_eq!(with_timeout("86400").unwrap().opts.timeout, Duration::from_secs(MAX_TIMEOUT_S));
        for s in ["86401", "18446744073709551615"] {
            let e = with_timeout(s).err().unwrap().to_string();
            assert!(e.contains("al più 86400"), "{e}");
        }
    }
}
