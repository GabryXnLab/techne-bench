// errore runtime: Error: parametro `/`: Additional properties are not allowed ('equazione' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: disequazione, risolvi
const d = disequazione({ ineq: "(x-1)/(x+2)>=0", var: "x" });
console.log(JSON.stringify(d.risultato));
console.log(JSON.stringify(d.dati));
const r = risolvi({ equazione: "x-1=0", var: "x" });
console.log(JSON.stringify(r.risultato));
const g = grafico({ spec: "f(x)=(x-1)/(x+2)\npunto(1,0)\nverticale(x=-2)" });
console.log(JSON.stringify(g.risultato), JSON.stringify(g.dati));
