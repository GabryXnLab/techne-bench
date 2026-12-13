// ok | chiamate: sistema_lineare, matrice
const s = sistema_lineare({ equazioni: "x+2*y=4; 2*x+4*y=8" });
console.log(s.risultato);
const m = matrice({ A: "[[1,2],[2,4]]", op: "rango" });
console.log(m.risultato);
