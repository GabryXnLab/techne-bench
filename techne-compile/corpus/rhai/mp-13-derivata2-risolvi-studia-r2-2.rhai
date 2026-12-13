// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('var' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 3, position 9) | chiamate: risolvi, studia
let r = risolvi(#{"eq": "12*x^2-4=0", "var": "x"});
print(r.risultato);
let s = studia(#{"f": "x^4-2*x^2", "var": "x"});
print(s.risultato);
