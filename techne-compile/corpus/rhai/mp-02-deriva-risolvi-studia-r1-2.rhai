// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('equazione' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 3, position 9) | chiamate: studia, risolvi
let s = studia(#{"f": "x^3-3*x"});
print(s.risultato);
let r = risolvi(#{"equazione": "3*x^2-3=0", "var": "x"});
print(r.risultato);
