// errore runtime: Error: parametro `/`: Additional properties are not allowed ('punti' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: elettrostatica
const a = elettrostatica({ cariche: "1e-9@(0,0)", punti: "(1,0)" });
console.log(JSON.stringify(a.risultato).slice(0,1500));
const b = integra({ f: "x^2", var: "x", da: "0", a: "1" });
console.log(JSON.stringify(b.risultato).slice(0,800));
