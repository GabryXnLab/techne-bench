// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('a' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 1, position 9) | chiamate: curva
let a = curva(#{"r": "(cos(t),sin(t))", "var": "t", "op": "lunghezza", "da": "0", "a": "2*pi"});
print(a.risultato);
let b = complessi(#{"z": "3+4*i", "op": "forma"});
print(b.risultato);
