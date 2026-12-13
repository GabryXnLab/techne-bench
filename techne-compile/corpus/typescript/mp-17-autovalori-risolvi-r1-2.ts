// errore runtime: Error: parametro `/op`: value is not one of "det", "inversa" or 16 other candidates (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: risolvi, matrice
const b = risolvi({ eq: "x^2-7*x+10=0", var: "x" });
console.log(JSON.stringify(b.risultato));
const c = matrice({ A: "[[4,1],[2,3]]", op: "determinante" });
console.log(JSON.stringify(c.risultato));
const d = matrice({ A: "[[4,1],[2,3]]", op: "traccia" });
console.log(JSON.stringify(d.risultato));
