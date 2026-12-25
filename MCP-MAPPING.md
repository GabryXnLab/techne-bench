# Mappa delle annotazioni MCP

`techne-mcp` fa due cose: espone `cerca`, `firme`, `esegui` (e, con `--lavori`, i lavori lunghi) come un server MCP, e può caricare server MCP a monte i
cui strumenti entrano nel registro. Le annotazioni MCP (`readOnlyHint`, `destructiveHint`, `idempotentHint`,
`openWorldHint`) sono **suggerimenti**, non garanzie: valgono solo se il server è fidato.

## Server a monte (`tools.json`, voce `upstream`)

| Annotazione del server a monte | `trusted: false` (predefinito) | `trusted: true` |
|---|---|---|
| `readOnlyHint: true` | `Write`, `Declared` | `Read`, `Verified` |
| `readOnlyHint` falso o assente | `Write`, `Declared` | `Write`, `Verified` |
| `idempotentHint: true` | ignorato (`idempotent: false`) | `idempotent: true` |

Con `Write` solo dichiarato la `Policy` lo declassa a proposta: lo strumento non scrive dentro il programma.
Con `--politica <politica.json>` (`TOOLS-GUIDE.md`) anche una scrittura verificata resta una proposta e gli strumenti
spenti non si vedono; i contatori dei tetti vivono quanto il processo.
Un server fidato è una scelta del cliente per iscritto, non una deduzione.

## Strumenti da comando (`tools.json`, voce con `command`)

Argomenti come JSON su stdin; stdout è l'esito (se è JSON, anche `dati`); codice d'uscita ≠ 0 è un errore dello
strumento col testo dello stderr; `timeout_ms` predefinito 10 s. Qui `effect` e `effect_trust` li scrive chi scrive il
registro.

## Annotazioni del server techne-mcp

I tre strumenti esposti sono annotati dal registro: `cerca` e `firme` sono `readOnly`; `esegui` è `readOnly` solo se
nel registro non c'è nessun scrittore verificato, altrimenti `readOnlyHint: false` e `destructiveHint: true`.
Un client non deve fidarsi di queste annotazioni più di quanto il registro le giustifichi.

## Lavori lunghi (`--lavori <cartella>`, spenti se manca)

`esegui` risponde entro `--timeout-s` (30 s). Per strumenti che durano minuti:

| Strumento | Cosa fa | Annotazione |
|---|---|---|
| `avvia` | come `esegui`, ma torna subito un `id`; un lavoro alla volta, gli altri in coda (8 attivi al massimo) | come `esegui` |
| `stato` | stato e una pagina di uscita (`da` → `prossimo`, al più `max_stdout` byte): una riga per chiamata, poi l'esito | `readOnly` |
| `interrompi` | primo tempo: il programma si ferma al prossimo controllo, lo strumento in corso finisce; poi, con `forza`, si termina anche lo strumento | `destructive` |
| `elenca` | i lavori conservati (50, poi via i conclusi più vecchi) | `readOnly` |

- Stati: `in_coda`, `in_corso`, `in_interruzione`, `finito`, `fallito`, `interrotto`. Gate, policy e `Limits` sono quelli
  di `esegui`; cambia solo la durata (`--lavoro-timeout-s`, 30 minuti). Il `timeout_ms` di ogni strumento vale ancora:
  a uno strumento lungo va alzato in `tools.json`.
- Un file JSON per lavoro nella cartella, che è di un solo server alla volta. Contiene argomenti ed esiti: su Unix la
  cartella nuova è leggibile solo dal proprietario.
- I lavori non sopravvivono al server: alla chiusura si terminano; dopo un arresto brusco quelli attivi si
  ritrovano `interrotto`, con lo strumento che era in corso e di cui non si conosce l'esito.
- `forza` termina il comando e, su Unix, i figli rimasti nel suo gruppo di processi. A un server a monte si smette
  solo di aspettare: può proseguire.

## Cosa non fa

Non rileva istruzioni ostili negli esiti (tornano come dati, mai come codice) né verifica che un server dica il vero.
Vedi `techne-core/THREAT-MODEL.md` e `RISCHI.md`.
