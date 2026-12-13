// errore runtime: Error: parametro `/`: Additional properties are not allowed ('equazione' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: matrice, risolvi
const a = matrice({ A: "[[4,1],[2,3]]", op: "autovalori" });
console.log(JSON.stringify(a.risultato));
const b = risolvi({ equazione: "x^2-7*x+10=0", var: "x" });
console.log(JSON.stringify(b.risultato));
const c = matrice({ A: "[[4,1],[2,3]]", op: "determinante" });
console.log(JSON.stringify(c.risultato));
