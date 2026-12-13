// ok | chiamate: matrice
const r = matrice({ A: "[[1,2,3],[2,4,6],[1,0,1]]", op: "nucleo" });
console.log(JSON.stringify(r, null, 1).slice(0, 2000));
