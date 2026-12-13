// errore tool: Runtime error: parametro `/op`: value is not one of "det", "inversa" or 16 other candidates (suggerimento: correggi quel parametro e richiama lo strumento) (line 1, position 9) | chiamate: matrice
let d = matrice(#{"A": "[[2,1],[1,1]]", "op": "determinante"});
print(d.risultato);
let s = sistema_lineare(#{"equazioni": "2*x + y = 3; x + y = 2", "incognite": "x, y"});
print(s.risultato);
