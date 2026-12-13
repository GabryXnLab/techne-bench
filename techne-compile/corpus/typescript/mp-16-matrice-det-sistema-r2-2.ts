// errore runtime: Error: parametro `/`: Additional properties are not allowed ('incognite' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: matrice, sistema_lineare
const d = matrice({ A: "[[2,1],[1,1]]", op: "det" });
console.log(d.risultato);
const s = sistema_lineare({ equazioni: "2*x + y = 3; x + y = 2", incognite: "x, y" });
console.log(s.risultato);
