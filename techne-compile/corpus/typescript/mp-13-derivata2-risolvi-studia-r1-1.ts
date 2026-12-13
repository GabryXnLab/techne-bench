// errore runtime: Error: parametro `/`: Additional properties are not allowed ('equazione' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: deriva, risolvi
const d2 = deriva({ f: "x^4-2*x^2", var: "x", n: 2 });
console.log("d2:", JSON.stringify(d2.risultato));
const s = risolvi({ equazione: "12*x^2-4=0", var: "x" });
console.log("risolvi:", JSON.stringify(s.risultato));
const st = studia({ f: "x^4-2*x^2", var: "x" });
console.log("studia:", JSON.stringify(st.risultato).slice(0,3000));
