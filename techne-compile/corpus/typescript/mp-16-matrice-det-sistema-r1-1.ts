// errore runtime: Error: parametro `/op`: value is not one of "det", "inversa" or 16 other candidates (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: matrice
const d = matrice({ A: "[[2,1],[1,1]]", op: "determinante" });
console.log(JSON.stringify(d.risultato));
const s = sistema_lineare({ equazioni: "2*x + y = 3; x + y = 2", incognite: "x, y" });
console.log(JSON.stringify(s.risultato));
