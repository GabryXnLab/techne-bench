// errore runtime: Error: parametro `/`: Additional properties are not allowed ('equazione' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: risolvi
const r = risolvi({ equazione: "x^2-5*x+6=0", var: "x" });
console.log(JSON.stringify(r.risultato));
const d = deriva({ f: "x^2-5*x+6", var: "x" });
console.log(JSON.stringify(d.risultato));
const s = studia({ f: "x^2-5*x+6", var: "x" });
console.log(JSON.stringify(s.risultato).slice(0,1500));
