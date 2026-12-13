// ok | chiamate: matrice, matrice
const c = matrice({ A: "[[4,1],[2,3]]", op: "det" });
console.log(JSON.stringify(c.risultato));
const p = matrice({ A: "[[4,1],[2,3]]", op: "polinomio_caratteristico" });
console.log(JSON.stringify(p.risultato));
