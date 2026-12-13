// ok | chiamate: serie, somma, somma
const c = serie({ op: "convergenza", termine: "1/n^2", var: "n", inizio: 1 });
console.log("CONVERGENZA:", c.risultato);
const s = somma({ op: "somma", termine: "1/k^2", var: "k", da: "1", a: "10" });
console.log("PARZIALE10:", s.risultato);
const t = somma({ op: "somma", termine: "1/k^2", var: "k", da: "1", a: "inf" });
console.log("TOTALE:", t.risultato);
