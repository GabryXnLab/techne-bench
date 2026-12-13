// errore runtime: Error: parametro `/`: Additional properties are not allowed ('equazione' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: risolvi
const r = risolvi({ equazione: "x^2-5*x+6=0", var: "x" });
console.log(JSON.stringify(r.risultato));
const d = deriva({ f: "x^2-5*x+6", var: "x" });
console.log(JSON.stringify(d.risultato));
const g = grafico({ spec: "f(x)=x^2-5*x+6\ng(x)=2*x-6.25\nP(2.5,-0.25)" });
console.log(JSON.stringify(g.risultato));
