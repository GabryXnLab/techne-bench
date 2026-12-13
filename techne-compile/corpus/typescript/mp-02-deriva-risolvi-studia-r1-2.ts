// errore runtime: Error: parametro `/`: Additional properties are not allowed ('equazione' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: studia, risolvi
const s = studia({ f: "x^3-3*x" });
console.log("STUDIO:", JSON.stringify(s.risultato));
const r = risolvi({ equazione: "3*x^2-3=0", var: "x" });
console.log("STAZIONARI:", JSON.stringify(r.risultato));
const g = grafico({ spec: "f(x)=x^3-3*x" });
console.log("GRAFICO:", JSON.stringify(g.risultato), JSON.stringify(g.dati));
