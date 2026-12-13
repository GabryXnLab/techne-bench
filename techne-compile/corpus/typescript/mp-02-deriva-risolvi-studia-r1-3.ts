// errore runtime: Error: parametro `/`: Additional properties are not allowed ('spec' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: risolvi, grafico
const r = risolvi({ eq: "3*x^2-3=0", var: "x" });
console.log("STAZIONARI:", JSON.stringify(r.risultato));
const g = grafico({ spec: "f(x)=x^3-3*x" });
console.log("GRAFICO:", JSON.stringify(g.risultato), JSON.stringify(g.dati));
