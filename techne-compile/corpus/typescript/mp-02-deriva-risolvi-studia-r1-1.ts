// errore runtime: Error: parametro `/`: Additional properties are not allowed ('var' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: deriva, studia
const d = deriva({ f: "x^3-3*x", var: "x" });
console.log("DERIVATA:", JSON.stringify(d.risultato));
const s = studia({ f: "x^3-3*x", var: "x" });
console.log("STUDIO:", JSON.stringify(s.risultato));
const r = risolvi({ equazione: "3*x^2-3=0", var: "x" });
console.log("STAZIONARI:", JSON.stringify(r.risultato));
const g = grafico({ spec: "f(x)=x^3-3*x" });
console.log("GRAFICO:", JSON.stringify(g.risultato), JSON.stringify(g.dati));
