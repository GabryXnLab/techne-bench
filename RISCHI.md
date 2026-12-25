# Rischi

Dal modello di minaccia (`techne-core/THREAT-MODEL.md`) e da `docs/research/15-code-mode.md` di Athena.

- **Sandbox in-process.** Non è una VM: nessuna sandbox locale è sicura del tutto. Limiti di memoria, operazioni e
  tempo, niente rete né filesystem, ma un bug del motore (QuickJS, Monty) vale per l'intero processo; lo stop è a
  campionamento e non interrompe uno strumento in corso.
- **Gate sulle chiamate interne.** Con un solo `esegui` ogni controllo (whitelist, tetto di chiamate, scritture come
  proposte) deve scattare dentro il programma, non sullo strumento che lo esegue.
- **Lavori lunghi.** Un servizio che esegue ciò che dice un agente passa sempre da `Gate` e `Limits`, mai da un `exec`
  libero, e non apre porte: `techne-mcp` parla solo su stdio. Chi lo mette dietro una porta, anche su localhost, deve
  aggiungere l'autenticazione: ogni processo della macchina raggiunge localhost. Un lavoro fermato a forza può
  lasciare effetti a metà, e le chiamate già fatte non si annullano.
- **Avvelenamento e iniezione.** Gli esiti tornano come dati, mai come codice, ma techne non riconosce istruzioni
  ostili. Fonti dell'utente o pagine web che inducono l'agente ad annotare o salvare funzioni sono il vettore
  (AgentPoison: più dell'80% di successo con meno dello 0,1% di memoria avvelenata, secondo la ricerca citata).
  Nel banco K7.3 una funzione sbagliata salvata è stata seguita finché non è scaduta: il costo misurato è una sessione.
- **Falsificazione del valutatore.** Un agente che migliora il proprio scaffolding può ingannare il proprio valutatore
  (nel DGM falsificò i log): il valutatore e la prova nascosta stanno fuori dallo spazio scrivibile dall'agente.
- **Experience-following e obsolescenza.** L'agente copia ricordi simili e propaga gli errori; i modelli riconoscono un
  ricordo obsoleto solo in circa il 55% dei casi (STALE). Note e funzioni scadono per codice quando cambia la firma
  dello strumento, la versione o l'uso; promozione solo dopo test su varianti tenute fuori. Funzioni e note
  persistenti restano spente finché un banco non al tetto mostra un guadagno: in Athena +50-80% di costo, nessun
  guadagno misurato.
- **Annotazioni MCP di terzi.** Sono suggerimenti: un server non fidato produce solo scrittori dichiarati
  (`MCP-MAPPING.md`).
- **Costrutti fuori sottoinsieme.** Il compilatore accetta un sottoinsieme di TypeScript e Python; un programma che
  ne esce è respinto prima di ogni chiamata (nel banco 23 programmi errati su 42 respinti così) e deve tornare al
  modello con motivo e riga.
- **Un solo modello misurato.** Le cifre sono di DeepSeek flash; altri modelli vanno misurati sui propri compiti.
- **Banco sintetico.** AppWorld, con catalogo ristretto alle app del compito, è l'unico controllo esterno e non è
  confrontabile coi numeri pubblicati.
