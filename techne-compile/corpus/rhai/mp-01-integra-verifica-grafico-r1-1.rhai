// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('scena' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 5, position 9) | chiamate: integra, deriva, grafico
let r = integra(#{"f": "x*e^x", "var": "x", "costante": true});
print(r.risultato);
let d = deriva(#{"f": "x*e^x - e^x + C", "var": "x"});
print(d.risultato);
let g = grafico(#{"scena": "f(x)=(x-1)*e^x"});
print(g.risultato);
