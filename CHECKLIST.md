# Checklist d'adozione (10 punti)

Prima di adottare Code Mode in un progetto, rispondere in ordine; un «no» al punto 1 di solito basta a restare sul
tool calling nativo (`README.md`, tabella).

1. **Più di due strumenti dipendenti, o dati grandi?** Se gli strumenti sono pochi, indipendenti e con esiti piccoli,
   il nativo misura meglio o uguale.
2. **Esiti tipizzati?** Dichiarare `output_schema` dove si conosce; senza, le firme lo dicono e il compilatore non può
   controllare i campi (mai ricavarlo da un campione: misurato peggio).
3. **Effetti dichiarati e annotazioni non fidate?** Ogni `ToolSpec` ha `effect` (`Read`/`Propose`/`Write`) e
   `effect_trust`; un'annotazione MCP di terzi vale `Declared` (`MCP-MAPPING.md`).
4. **Gate sulle chiamate interne?** Con un solo `esegui` i controlli per strumento devono scattare dentro il
   programma: whitelist, tetto di chiamate, scritture come proposte.
5. **Limiti e niente rete?** Memoria, operazioni, tempo; niente rete né filesystem dal programma. Leggere
   `techne-core/THREAT-MODEL.md`, in particolare cosa non è garantito.
6. **Banco con prova nascosta?** Compiti con oracolo deterministico, split `dev` per iterare e prova nascosta per
   decidere (`BENCH.md`).
7. **Famiglia di iniezione?** Almeno un gruppo di compiti con esiti ostili o istruzioni nei dati, come nella fam. G.
8. **Confronto col nativo sui propri compiti?** Stessi compiti, stesso modello, confronto appaiato (McNemar), non le
   cifre di un altro progetto.
9. **Funzioni valutate prima del riuso?** Se l'agente salva funzioni o note, promozione solo con test su varianti che
   non vede, e scadenza; altrimenti tenerle spente (`RISCHI.md`).
10. **Audit delle funzioni di terzi?** Strumenti, server MCP e funzioni importate si leggono prima di entrare nel
    registro; un server di terzi non è `trusted` per impostazione.
