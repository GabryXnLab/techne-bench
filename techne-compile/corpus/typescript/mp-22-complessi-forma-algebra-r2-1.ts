// errore runtime: Error: parametro `/`: Additional properties are not allowed ('e' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: complessi
const a = complessi({ e: "(1+i)^2", op: "forma" });
console.log(JSON.stringify(a.risultato));
const b = algebra({ e: "x^2+1", op: "fattorizza", estensione: "i" });
console.log(JSON.stringify(b.risultato));
