# Scrivere strumenti per agenti

Sintesi delle indicazioni di Anthropic (*Writing tools for agents*) e di smolagents (*Building good agents*), come
applicate ai campi di `ToolSpec`.

- **Un nome, un compito, un prefisso di modulo.** `module` raggruppa indice e firme; l'indice è una riga per
  strumento (la prima frase di `description`). Il nome deve essere univoco nel registro.
- **Descrizione: prima frase = cosa fa; poi quando sceglierlo.** `when_to_use` è l'innesco che il modello legge:
  scriverlo come se fosse per un collega nuovo (unità, formati, quando preferire un altro strumento).
- **Parametri non ambigui.** Nomi specifici (`cliente_id`, non `id`), `description` per ogni proprietà, `required`
  esplicito, enumerazioni al posto di stringhe libere. Quasi tutti gli errori misurati sul corpus (413 programmi) erano
  di argomento, nessuno di sintassi.
- **Consolidare.** Uno strumento che fa il lavoro di una catena fissa vale più di tre strumenti che il modello deve
  concatenare; ma non fondere ciò che ha effetti diversi.
- **Esito tipizzato con `output_schema`.** Abilita il concatenamento e il controllo statico dei campi. Dichiararlo
  solo se vero: uno schema ricavato da un campione ha fatto scendere C-u da 98 a 70%. Tener presente la busta
  `{risultato, dati}` quando si controllano i campi.
- **Risposta concisa e dettagliata.** Esiti grandi: `max_result_bytes` e `truncation_hint` dicono al modello come
  chiedere il resto (filtro, paginazione); l'esito troncato è anche il segnale con cui il router passa a Code Mode.
- **Errori che dicono la correzione.** «argomenti non riconosciuti» costa un giro; «`codice` deve essere come
  `ord-4100`» no. Nel banco, la firma dello strumento dentro l'errore ha portato Rhai da 0,75 a 0,83.
- **Esempi** (`examples`) per i formati non ovvi, uno o due.
- **`idempotent: true`** solo se ripetere la chiamata dà lo stesso esito senza effetti: il compilatore può
  deduplicarla.
- **Effetto onesto.** `Read` per ciò che non modifica nulla; una scrittura è `Propose` (il cliente valida e applica) o
  `Write` ammesso esplicitamente dalla `Policy`.
- **Catalogo piccolo.** Oltre qualche decina di strumenti gli stub nel prompt non convengono: usare la ricerca.
- **Insieme di prova separato** da quello su cui si itera (`BENCH.md`).
