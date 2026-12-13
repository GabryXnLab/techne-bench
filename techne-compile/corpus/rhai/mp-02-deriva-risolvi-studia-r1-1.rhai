// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('var' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 3, position 9) | chiamate: deriva, studia
let d = deriva(#{"f": "x^3-3*x", "var": "x"});
print(d.risultato);
let s = studia(#{"f": "x^3-3*x", "var": "x"});
print(s.risultato);
