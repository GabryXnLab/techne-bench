// ok | chiamate: serie, somma, serie
const c = serie({ op: "convergenza", termine: "1/n^2", var: "n", inizio: 1 });
console.log("CONV:", c.risultato);
const s = somma({ op: "somma", termine: "1/k^2", var: "k", da: "1", a: "10", forma: "numerico:10" });
console.log("PARZ:", s.risultato);
const t = serie({ op: "somma", termine: "1/n^2", var: "n", inizio: 1 });
console.log("TOT:", t.risultato);
