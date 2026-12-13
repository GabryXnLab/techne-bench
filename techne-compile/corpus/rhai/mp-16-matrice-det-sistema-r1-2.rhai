// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('incognite' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 3, position 9) | chiamate: matrice, sistema_lineare
let d = matrice(#{"A": "[[2,1],[1,1]]", "op": "det"});
print(d.risultato);
let s = sistema_lineare(#{"equazioni": "2*x + y = 3; x + y = 2", "incognite": "x, y"});
print(s.risultato);
