# Esempio minimo

Tre strumenti dipendenti (`trova_ordine` → `scheda_cliente` → `temperatura`), un registro `tools.json` per
`techne-mcp` e una famiglia di banco `X` di due compiti (uno `dev`, uno `hidden`). Gli strumenti sono comandi `sh`
che restituiscono JSON fisso: servono a mostrare la forma, non a fare qualcosa.

I comandi si lanciano dalla radice del repo (percorsi `techne-example/...`).

## Banco con `--fake`

```bash
cargo run -p techne-bench -- --fake --compiti techne-example/compiti --famiglie X --tutti-gli-split --modi native,code:rhai
```

Esce con codice 0 se la soluzione di riferimento supera gli oracoli di entrambi i compiti in entrambi i modi
(atteso: `pass 100%`). Un provider vero: `--live` (feature `live`, chiave in `TECHNE_API_KEY`), vedi `BENCH.md`.

## Uso via MCP

```bash
cargo run -p techne-mcp -- --tools techne-example/tools.json
```

Il server parla MCP su stdio. Configurazione di un client (per esempio Claude Code, `.mcp.json`):

```json
{"mcpServers": {"techne": {"command": "cargo", "args": ["run", "-q", "-p", "techne-mcp", "--", "--tools", "techne-example/tools.json"]}}}
```

Il client vede `cerca`, `firme` ed `esegui`; l'indice degli strumenti è nelle istruzioni del server. `esegui` vuole
`programma`; in Rhai la catena si scrive così (la busta dell'esito ha `risultato` e `dati`):

```
let o = trova_ordine(#{codice: "ord-100"});
let c = scheda_cliente(#{cliente_id: o.dati.cliente_id});
temperatura(#{citta: c.dati.citta})
```

## Adattarlo

1. Sostituire i comandi di `tools.json` con i propri (o aggiungere voci `upstream` per server MCP; `MCP-MAPPING.md`).
2. Scrivere compiti propri in `compiti/<F>.json` con la stessa forma di `X.json` (`BENCH.md`).
3. Percorrere `CHECKLIST.md`.
