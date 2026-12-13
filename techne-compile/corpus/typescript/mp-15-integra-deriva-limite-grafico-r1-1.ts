// errore runtime: Error: parametro `/`: Additional properties are not allowed ('spec' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: integra, deriva, limite, grafico
const a = integra({ f: "2*x/(x^2+1)", var: "x", costante: true });
console.log(JSON.stringify(a.risultato));
const d = deriva({ f: "ln(x^2+1)", var: "x" });
console.log(JSON.stringify(d.risultato));
const l = limite({ f: "ln(x^2+1)/x", var: "x", in: "inf" });
console.log(JSON.stringify(l.risultato));
const g = grafico({ spec: "f(x)=ln(x^2+1)" });
console.log(JSON.stringify(g.risultato));
