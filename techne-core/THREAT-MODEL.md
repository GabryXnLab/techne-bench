# Modello di minaccia di techne (K1.5, 2026-11-06)

techne esegue **in-process** un programma scritto da un LLM che chiama strumenti attraverso un `Gate`. È una
sandbox di linguaggio, non una VM né un container: «nessuna sandbox locale è sicura al 100%» (smolagents, *Secure
code execution*). Questo documento dice cosa la libreria limita, cosa no, e cosa resta al cliente.

## Le quattro vie (smolagents) e la difesa

| Via | Cosa dà techne | Cosa non dà |
|---|---|---|
| Errore dell'LLM | `Gate` per **ogni chiamata interna**: whitelist (`HostError::NotAllowed` fatale anche se catturato), tetto di chiamate e di byte di argomenti ed esiti (`Limits::max_call_bytes`), `Effect::Propose` per le scritture (il cliente le valida e applica dopo), `Write` solo dichiarato declassato a `Propose` (`Policy::from_specs`), con `Gate::guarded` nessuna scrittura arriva al backend da un programma e gli argomenti passano dalla `DomainPolicy`, `Vfs` effimero con tetti di file | che uno strumento `Read` sia davvero in sola lettura; tetti di CPU per chiamata; il tetto di byte conta un esito dopo che lo strumento lo ha già prodotto |
| Supply chain / modello compromesso | il programma vede solo gli strumenti in whitelist; il tetto limita il danno | isolamento di processo: un bug del motore (QuickJS in C, Monty) vale per tutto il processo |
| Iniezione da esito o fonte | gli esiti tornano come **dati** (`risultato`, `dati`), mai come codice; le proposte non si applicano da sole; i numeri degli esiti entrano nella provenienza e quelli inventati dallo script escono come `unverified` | rilevare istruzioni ostili dentro un esito; impedire che l'LLM, indotto, usi strumenti leciti per scopi sbagliati; provenienza dei testi (solo i numeri) |
| Agente esposto | gate e tetti valgono per ogni esecuzione; con `Access` tetti al minuto e al giorno per cliente e dominio | autenticazione (il nome del cliente lo dà chi chiama); salvare i contatori fra gli avvii |

## Limiti reali per runtime (configurazione di Athena, verificati sui crate)

- **TypeScript (`rquickjs =0.14.0`, quickjs-ng 0.16.2)**: memoria con `set_memory_limit` (senza effetto con un
  allocatore personalizzato: feature `rust-alloc`/`allocator` vietate), stack da `max_call_depth`, interrupt handler
  con lo stop dell'host e un tetto di tick da `max_operations` (frequenza non specificata: è una stima), `eval` e
  `Function` neutralizzati, intrinseci in elenco esplicito, niente moduli né `require`/`fetch`. Scoperto: `Date` dà un
  canale di temporizzazione; il motore è C (CVE 2026 su typed array e iteratori, corretti prima della 0.12.0: la
  versione incorporata è più recente, ma ogni aggiornamento di `rquickjs` va controllato sugli advisory).
- **Python (`monty 1.4.0`)**: tempo per turno e per esecuzione, profondità di ricorsione, sospensioni (≈ chiamate),
  stdout con tetto, chiamate al sistema rifiutate. Scoperto: **nessun tetto di memoria** finché l'applicazione non
  installa `monty-alloc` come allocatore globale e chiama `set_hard_limit` (senza, il limite è ignorato in silenzio);
  controllo del tempo a campionamento, con operazioni native mai controllate (`split()` senza separatore, `repr` di
  strutture condivise in tempo esponenziale); la compilazione non consuma budget; dopo un errore di risorsa la
  sessione va scartata.
- **Rhai**: `Engine::new_raw` col solo pacchetto standard, resolver dei moduli vuoto, `eval` disattivato, tetti di
  operazioni, livelli di chiamata, profondità delle espressioni, dimensione di stringhe/array/mappe, stop ogni N
  operazioni. Scoperto: nessun tetto di memoria **totale** (i tetti sono per singolo valore); una chiamata nativa lunga
  conta come una operazione. Le feature `unchecked` e `internals` tolgono le salvaguardie: vietate.

**Comune**: `Gate::call` tiene il lock durante la chiamata al backend e controlla lo stop solo **prima**: uno
strumento lento o bloccato non è interrompibile dalla libreria; il tempo per strumento lo limita il cliente nel suo
`ToolBackend`. `techne-mcp` lo fa per i lavori lunghi: scaduta la durata, o con `interrompi` a forza, termina il comando in
corso (a un server a monte smette solo di aspettare).

## Cosa techne NON garantisce

1. Isolamento dai bug dei motori (sandbox in-process).
2. Un tetto di memoria in Python senza `monty-alloc`, né un tetto di memoria totale in Rhai.
3. Interruzione preemptiva: lo stop è a campionamento e non ferma uno strumento in corso.
4. Assenza di canali di temporizzazione.
5. Che l'`Effect` dichiarato da uno strumento sia vero (salvo `Write` dichiarato → `Propose`).
6. Esiti privi di istruzioni ostili.
7. Che una proposta, applicata dal cliente, sia innocua.
8. Autenticazione; quote e limiti per utente senza `Access`, o con contatori non salvati (`Meter::snapshot`).
9. Che un argomento ammesso dalla `DomainPolicy` porti dove dice: link simbolici, DNS e comandi che ne lanciano altri
   non si risolvono.

## Raccomandazioni (aperte)

- Valutare di togliere `TypedArrays` e `Proxy` dagli intrinseci QuickJS se nessuno strumento li richiede.
- Avviso a compilazione o test se un cliente usa il runtime Python senza `monty-alloc`.
- Timeout per chiamata nel contratto del `ToolBackend`, o la regola esplicita che lo applica il cliente.

Fonti: smolagents *Secure code execution*; docs.rs `rquickjs::Runtime` 0.14.0; GLSA-202608-19, CVE-2026-0821,
CVE-2026-3979; Monty *Resource limits*; Rhai book *Safety* e *Max operations*.
