// errore runtime: Error: parametro `/`: Additional properties are not allowed ('spec' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: integra, deriva, grafico
const i = integra({ f: "x*e^x", var: "x", costante: true });
console.log(JSON.stringify(i.risultato));
const d = deriva({ f: "x*e^x - e^x", var: "x" });
console.log(JSON.stringify(d.risultato));
const g = grafico({ spec: "f(x)=x*e^x\ng(x)=(x-1)*e^x" });
console.log(JSON.stringify(g.risultato));
