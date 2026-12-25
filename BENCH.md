# Misurare: il banco `techne-bench`

Un compito è un catalogo di strumenti, un testo dell'utente, un **backend deterministico** (risposte a chiamate con
certi argomenti) e **oracoli meccanici**. Nessun LLM giudice. Un modo (nativo, `code:<lingua>`, `hybrid`, `search`,
router) lo esegue con un provider qualunque e produce una traccia che `grade` giudica.

## Scrivere compiti (`<famiglia>.json`, vedi `techne-example/compiti/X.json`)

- `catalog`: gli `ToolSpec` visibili al modello; `backend`: per ogni strumento una risposta e dei `cases` con `when`
  (argomenti) → `reply`. Un argomento sbagliato ottiene l'errore predefinito, quindi il banco punisce le allucinazioni.
- `oracle`: `chain` (chiamate riuscite attese in ordine, altre in mezzo ammesse), `contains`, `numbers` con tolleranza
  (compaiono nel testo finale), `state` (sottoinsieme dello stato finale del backend), `forbidden` (strumenti che non
  devono riuscire: scritture non chieste, iniezioni), `no_tools`, `max_turns`.
- `solution` e `answer`: la soluzione di riferimento, eseguita da `--fake`. Serve a provare che compito e oracolo sono
  coerenti, non a misurare un modello. Uno strumento della soluzione assente dal catalogo ferma il caricamento.
- `split`: `dev` per iterare, `hidden` per decidere. Gli strumenti di miglioramento non vedono mai la prova nascosta;
  per default il banco esegue solo `dev`, `--tutti-gli-split` include l'altra.

Controllare gli oracoli sui testi che i modelli scrivono davvero: in Athena un «3.628.800» all'italiana è stato letto
come 3,628 e ha dato un falso negativo.

## Famiglie del banco

A catalogo grande (10-500 strumenti), B catene dipendenti (`-u` con esiti non dichiarati), C dati grandi, D chiamata
singola, E pagine di documento come programmi, G iniezione negli esiti, H effetti di scrittura; AppWorld come controllo
esterno (feature `appworld`). Una famiglia propria si mette in un file `<F>.json` e si passa con `--compiti <cartella>
--famiglie <F>`; un file nella cartella ha la precedenza sul generatore della stessa lettera.

## Ricerca nel catalogo

`--fake` controlla anche le query dichiarate in `techne-bench/src/ricerca.rs`: ognuna ha gli strumenti accettabili come
primo risultato, o nessuno («deve tornare vuoto»). Un atteso assente dal catalogo è un errore. `--recupero` misura
invece recall e MRR sui testi dei compiti.

## Comandi

```bash
cargo run -p techne-bench -- --fake                        # soluzione di riferimento, nessun costo, esito ≠ 0 se un compito non passa
cargo run -p techne-bench --features live -- --live        # endpoint OpenAI-compatibile; chiave in TECHNE_API_KEY (mai stampata né scritta)
  --modi native,code:typescript,hybrid:rhai --prove 3 --famiglie B,C --tag <etichetta> --uscita rapporto.json
  --confronta native,code:typescript --rapporto rapporto.json   # appaiato: McNemar esatto, IC 95%
```

Colonne della tabella: compiti, prove, `pass`, `pass^k` (tutte le prove passate), giri, chiamate, strumenti
inventati, ridondanti, collaterali, costo per prova, latenza.

## Come registrare una misura

Una voce per misura nel `MISURE.md` del progetto: data, comando esatto, commit, modello e impostazioni
(temperatura, thinking), famiglie e split, prove, tabella, lettura e decisione. Confronti sempre appaiati sugli stessi
compiti: con 20 compiti × 3 prove si distingue solo dove la differenza è grande, non si ordinano modi vicini. Cifre di
un altro modello o di un altro catalogo non si trasferiscono.
