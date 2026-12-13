use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use rmcp::ServiceExt;
use rmcp::transport::stdio;
use techne_mcp::{Options, RegistryFile, TechneMcp, parse_lang};

const USAGE: &str = "uso: techne-mcp --tools <tools.json> [--lingua rhai|typescript|python] [--timeout-s <n>]";

fn options() -> Result<(PathBuf, Options)> {
    let mut args = std::env::args().skip(1);
    let (mut file, mut opts) = (None, Options::default());
    while let Some(a) = args.next() {
        let mut value = || args.next().with_context(|| format!("{a} vuole un valore ({USAGE})"));
        match a.as_str() {
            "--tools" => file = Some(PathBuf::from(value()?)),
            "--lingua" => {
                let v = value()?;
                opts.lang = parse_lang(&v).with_context(|| format!("lingua «{v}» sconosciuta"))?;
            }
            "--timeout-s" => opts.timeout = Duration::from_secs(value()?.parse().context("--timeout-s vuole secondi")?),
            other => bail!("argomento sconosciuto: {other} ({USAGE})"),
        }
    }
    Ok((file.context(USAGE)?, opts))
}

fn main() -> Result<()> {
    let (file, opts) = options()?;
    let registry = RegistryFile::load(&file)?;
    // Multi-thread: `esegui` blocca un thread di spawn_blocking che rientra nel runtime per i server a monte.
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build()?;
    rt.block_on(async {
        // stdout è il canale MCP: nessun log lì.
        let server = TechneMcp::open(registry, opts).await.context("registro")?;
        let running = server.serve(stdio()).await.context("avvio del server MCP")?;
        running.waiting().await.context("server MCP")?;
        Ok(())
    })
}
