// ok | chiamate: sistema_lineare, matrice
let r = sistema_lineare(#{"equazioni": "x+2*y=4; 2*x+4*y=8"});
print(r.risultato);
let m = matrice(#{"A": "[[1,2],[2,4]]", "op": "rango"});
print(m.risultato);
