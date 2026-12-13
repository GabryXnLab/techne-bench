// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('punti' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 1, position 9) | chiamate: elettrostatica
let e = elettrostatica(#{"cariche": "1e-9@(0,0)", "punti": "(1,0)"});
print(e.risultato);
let i = integra(#{"f": "x^2", "var": "x", "da": "0", "a": "1"});
print(i.risultato);
