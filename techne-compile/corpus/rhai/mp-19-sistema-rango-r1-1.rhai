// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('incognite' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 1, position 9) | chiamate: sistema_lineare
let r = sistema_lineare(#{"equazioni": "x+2*y=4; 2*x+4*y=8", "incognite": "x, y"});
print(r.risultato);
let m = matrice(#{"A": "[[1,2],[2,4]]", "op": "rango"});
print(m.risultato);
