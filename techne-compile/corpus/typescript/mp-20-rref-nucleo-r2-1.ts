// ok | chiamate: matrice, matrice
const r = matrice({ A: "[[1,2,3],[2,4,6],[1,0,1]]", op: "rref" });
console.log(JSON.stringify(r.risultato).slice(0,2000));
const n = matrice({ A: "[[1,2,3],[2,4,6],[1,0,1]]", op: "nucleo" });
console.log(JSON.stringify(n.risultato).slice(0,2000));
