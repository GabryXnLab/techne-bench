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

## Politica per dominio ed effetto

`Gate::guarded(backend, &specs, access, …)` al posto di `Gate::new(backend, policy, …)`. Il dominio è `ToolSpec.module`;
le `specs` sono quelle originali del registro. Cosa succede a una chiamata:

| Livello | `Read` | `Propose` | `Write` diretta | `Write` in un programma |
|---|---|---|---|---|
| `off` (predefinito) | rifiutata | rifiutata | rifiutata | rifiutata |
| `read` | eseguita | rifiutata | rifiutata | rifiutata |
| `propose` | eseguita | proposta | proposta | proposta |
| `write` | eseguita | proposta | eseguita se `Verified`, altrimenti proposta | **proposta** |

Una scrittura in un programma non arriva mai a `ToolBackend::call`: passa da `ToolBackend::propose`, che di suo
registra e basta (sostituirlo per dare un'anteprima, senza scrivere). Solo un `Propose` `Verified` esegue `call`, per
calcolare la proposta. Con `Gate::new` resta il comportamento precedente: un `Write` ammesso dalla `Policy` si esegue, e
uno declassato da `Policy::from_specs` arriva a `call`, dove è il cliente a non doverlo applicare.

```json
{"scopes": [
  {"levels": {"fs": "write", "*": "read"},
   "deny": [{"domain": "fs", "when": {"arg": "path", "is": {"path_under": ["/etc"]}}}],
   "limits": {"*": {"calls_per_minute": 60}, "fs": {"writes_per_day": 20}}},
  {"levels": {"fs": "propose"},
   "require": [{"tool": "ssh_run", "match": {"arg": "host", "is": {"host": ["*.example.com"]}}}]}
]}
```

- **Ambiti** dal più largo al più stretto (generale, cliente, sessione). Il livello lo dà il più stretto che lo dice;
  `deny` e `require` si sommano; di ogni tetto vale il minore. Ciò che nessun ambito deve riaprire va in `deny`, non in
  un livello `off`.
- **`deny` vince sempre**, da qualunque ambito. **`require`**: l'argomento deve corrispondere, o la chiamata è rifiutata.
- **Confronti**: `one_of` (interi esatti), `host` (`host`, `host:porta` o un URL con `schema://`), `path_under`, `command`
  (prime parole, niente sintassi di shell).
  Ciò che è ambiguo (`..`, `127.1`, `utente@host` o `host/x` senza schema, `sudo rm`, un argomento
  dichiarato ma assente) è rifiutato da entrambe le regole.
  Solo argomenti di primo livello, dichiarati ovunque lo schema lo consenta (rami, `$ref` locali); un `$ref` che non si
  risolve o `patternProperties` contano come «forse dichiarato», quindi rifiutato se l'argomento manca. Link
  simbolici, DNS e programmi che ne lanciano altri non si vedono.
- **Tetti** per cliente e dominio, su finestre mobili di 60 secondi e 24 ore. Le scritture si contano quando si applicano,
  non quando si propongono. L'orologio lo dà il cliente; `Meter::snapshot` va salvato, o il conto riparte a ogni avvio.
- `DomainPolicy::dangling_rules(&specs)` elenca le regole che non toccano nessuno strumento: un nome scritto male è un
  divieto che non vieta. Usarlo in un test.
- Indice, firme e controllo statico vanno fatti con `access.effective_specs(&specs)`. In `techne-mcp`: `--politica` e
  `--cliente`. Le chiamate dirette (native) passano da `access.decide(spec, args)`.

**Approvare una proposta.** Dopo l'esecuzione `gate.take_sealed()` dà le `SealedProposal`, serializzabili: argomenti,
anteprima, `numbers` (per ogni numero degli argomenti le chiamate che lo contengono e se è scritto nel programma;
`computed()` = l'ha calcolato lo script, o è un intero da 2^53 in su, che non si può attribuire) e `hash`. Mostrare soprattutto i numeri calcolati. Dopo l'approvazione, in
quest'ordine: il cliente ricontrolla il mondo di adesso, `access.authorize(&proposta, spec)` ricontrolla hash, politica e
tetto, poi si applica. L'hash non ha chiave: prova che la proposta non è cambiata, non chi l'ha scritta. Che non sia
applicata due volte lo garantisce il cliente.

## Test del catalogo in un cliente

```rust
#[test]
fn catalogo_completo() {
    let escluse = [("app.quit", "chiude l'app: solo a mano")];
    let mancanze = techne_core::coverage_gaps(&azioni(), &specs(), &escluse, |a| a.replace('.', "_"));
    assert!(mancanze.is_empty(), "{mancanze:#?}");
    let testi = techne_core::description_gaps(&specs());
    assert!(testi.is_empty(), "{testi:#?}");
}
```

`coverage_gaps`: ogni azione ha uno strumento o un'esclusione motivata, e nessuna esclusione è superata.
`description_gaps`: descrizione di strumento e parametri (anche annidati), nomi doppi, esempi quando i parametri sono
complessi (annidati, alternative, `$ref`, `pattern`/`format`, più di quattro) e coerenti con lo schema.
