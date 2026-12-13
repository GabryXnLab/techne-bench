// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('equazione' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 3, position 9) | chiamate: matrice, risolvi
let a = matrice(#{"A": "[[4,1],[2,3]]", "op": "autovalori"});
print(a.risultato);
let r = risolvi(#{"equazione": "x^2-7*x+10=0", "var": "x"});
print(r.risultato);
