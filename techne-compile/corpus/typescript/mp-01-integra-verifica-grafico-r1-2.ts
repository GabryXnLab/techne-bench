// errore runtime: Error: parametro `/`: Additional properties are not allowed ('spec' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: grafico
const g = grafico({ spec: "f(x)=(x-1)*e^x" });
console.log(JSON.stringify(g.risultato));
