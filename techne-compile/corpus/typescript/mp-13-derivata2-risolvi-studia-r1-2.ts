// errore runtime: Error: parametro `/`: Additional properties are not allowed ('var' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: risolvi, studia
const s = risolvi({ eq: "12*x^2-4=0", var: "x" });
console.log("risolvi:", JSON.stringify(s.risultato));
const st = studia({ f: "x^4-2*x^2", var: "x" });
console.log("studia:", JSON.stringify(st.risultato).slice(0,4000));
