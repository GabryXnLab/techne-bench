// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('equazione' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 5, position 9) | chiamate: deriva, deriva, risolvi
let d1 = deriva(#{"f": "x^4-2*x^2", "var": "x", "n": 1});
let d2 = deriva(#{"f": "x^4-2*x^2", "var": "x", "n": 2});
print(d1.risultato);
print(d2.risultato);
let r = risolvi(#{"equazione": "12*x^2-4=0", "var": "x"});
print(r.risultato);
let s = studia(#{"f": "x^4-2*x^2", "var": "x"});
print(s.risultato);
