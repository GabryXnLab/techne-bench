# techne

> Versione italiana. Il README principale (in inglese) è [`README.md`](README.md).

Code Mode come libreria: l'agente non chiama gli strumenti uno per giro (tool calling, JSON) ma scrive un programma
breve (TypeScript, Python, Rhai) che li chiama come funzioni in una sandbox, passando da un `Gate` che controlla ogni
chiamata interna. Nessuna dipendenza da un cliente: un progetto porta solo il proprio catalogo di strumenti.

| Crate | Cosa fa |
|---|---|
| `techne-core` | `ToolSpec` (strumento, effetto, schema), `Gate`, `Policy`, `Limits`, provenienza dei numeri, contratto degli esecutori. Nessun I/O |
| `techne-sigs` | firme per lingua (TS, Python, Rhai) e indice a una riga per strumento |
| `techne-compile` | compila il sottoinsieme TS/Python in un IR: controllo contro le firme, diff semantico, provenienza |
| `techne-rt-rhai`, `-ts`, `-py` | esecutori (Rhai; oxc + QuickJS; Monty) |
| `techne-mcp` | server MCP stdio: carica un `tools.json` e offre `cerca`, `firme`, `esegui` a qualunque client; con `--lavori <cartella>` anche i lavori lunghi (`avvia`, `stato`, `interrompi`, `elenca`) |
| `techne-bench` | banco con oracoli deterministici, split `dev`/nascosto, confronti appaiati |
| `techne-example` | progetto minimo: 3 strumenti dipendenti, MCP, una famiglia di banco (`--fake`) |

Per adottarlo: `CHECKLIST.md` (10 punti), poi `techne-example/README.md`. Documenti: `TOOLS-GUIDE.md` (scrivere
strumenti), `MCP-MAPPING.md` (annotazioni MCP, effetti, fiducia), `BENCH.md` (misurare), `RISCHI.md`,
`techne-core/THREAT-MODEL.md` (cosa la sandbox non garantisce).

## Quando Code Mode, quando il tool calling

Misure su DeepSeek flash (`deepseek-v4-flash`, senza thinking, temperatura 0), banco `techne-bench`; un solo modello è
misurato, quindi altri modelli sono da provare nel vostro banco.

| Situazione | Scelta | Evidenza |
|---|---|---|
| 2-4 strumenti indipendenti, esiti piccoli (fam. A, D) | tool calling nativo | pari precisione, Code Mode costa un giro in più per le firme |
| Catene dipendenti (fam. B) | nativo | nativo 100%, Code Mode TS 85-88%: il modello concatena in parallelo e vede ogni esito |
| Esiti che non stanno nel contesto (fam. C: serie da 10 000 campioni, matrici) | Code Mode | nativo 5%, Code Mode 85-100% |
| Non si sa in anticipo | router a scalata: nativo, poi Code Mode al primo esito troncato | C 98%; A, B, D al costo del nativo |
| Catalogo grande (fino a 500 strumenti) | ricerca nel catalogo (`search:`) | prompt 14× più corto del nativo, 98% |
| Compiti reali a più API con stato (AppWorld, 20 compiti) | Code Mode con stub | 95% contro 85% del nativo, −21% di costo |

Lingua: TypeScript, o Python col controllo statico; Rhai crolla sui dati pesanti (C-u 38%) perché il modello inventa
funzioni che non ha.

### Il risultato negativo di Athena

Sul compito del prodotto (`tutor_multipasso`, 34 casi, 2-4 strumenti di un motore matematico, esiti piccoli) Code Mode
**non batte il nativo**: nativo 0,96 a 1,17 giri; Code Mode TS 0,74 a 2,61 giri all'inizio, 0,90 a 1,16 giri (+15% di
costo) dopo il controllo statico e gli stub. Coerente con la famiglia B del banco: dove gli strumenti sono pochi, gli
esiti piccoli e il nativo concatena già, il codice non aggiunge nulla. Anche il ciclo di miglioramento (funzioni e note
persistenti dell'agente) non ha dato guadagno sul banco, già al tetto, a +50-80% di costo per prova: sta spento di
default. Fonti: il registro delle misure di Athena (K3.3, K4.3, K4.5, K5.2, K3.8, K7.3), privato: i numeri sono dichiarati lì e non sono riverificati in questo repo.

## Cosa ha spostato i numeri

Controllo statico del programma contro le firme prima di eseguire (−0,22 giri, −10% di costo, +4 punti); stub tipizzati
della famiglia nel prompt (giri 2,04 → 1,16, per cataloghi di circa 20 strumenti o meno). Non hanno aiutato: schema
dell'esito ricavato da un campione (C-u 98 → 70%), esecutore proprio dell'IR al posto di QuickJS (7× più lento sul
calcolo). Le cause dei rossi di Code Mode erano del contorno, non del modello: scriveva prima di vedere le firme.

Licenza MIT OR Apache-2.0.
