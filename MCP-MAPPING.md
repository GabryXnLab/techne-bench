# Mappa delle annotazioni MCP

`techne-mcp` fa due cose: espone `cerca`, `firme`, `esegui` come un server MCP, e può caricare server MCP a monte i
cui strumenti entrano nel registro. Le annotazioni MCP (`readOnlyHint`, `destructiveHint`, `idempotentHint`,
`openWorldHint`) sono **suggerimenti**, non garanzie: valgono solo se il server è fidato.

## Server a monte (`tools.json`, voce `upstream`)

| Annotazione del server a monte | `trusted: false` (predefinito) | `trusted: true` |
|---|---|---|
| `readOnlyHint: true` | `Write`, `Declared` | `Read`, `Verified` |
| `readOnlyHint` falso o assente | `Write`, `Declared` | `Write`, `Verified` |
| `idempotentHint: true` | ignorato (`idempotent: false`) | `idempotent: true` |

Con `Write` solo dichiarato la `Policy` lo declassa a proposta: lo strumento non scrive dentro il programma.
Un server fidato è una scelta del cliente per iscritto, non una deduzione.

## Strumenti da comando (`tools.json`, voce con `command`)

Argomenti come JSON su stdin; stdout è l'esito (se è JSON, anche `dati`); codice d'uscita ≠ 0 è un errore dello
strumento col testo dello stderr; `timeout_ms` predefinito 10 s. Qui `effect` e `effect_trust` li scrive chi scrive il
registro.

## Annotazioni del server techne-mcp

I tre strumenti esposti sono annotati dal registro: `cerca` e `firme` sono `readOnly`; `esegui` è `readOnly` solo se
nel registro non c'è nessun scrittore verificato, altrimenti `readOnlyHint: false` e `destructiveHint: true`.
Un client non deve fidarsi di queste annotazioni più di quanto il registro le giustifichi.

## Cosa non fa

Non rileva istruzioni ostili negli esiti (tornano come dati, mai come codice) né verifica che un server dica il vero.
Vedi `techne-core/THREAT-MODEL.md` e `RISCHI.md`.
