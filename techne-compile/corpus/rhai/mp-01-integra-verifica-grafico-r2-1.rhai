// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('righe' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 5, position 9) | chiamate: integra, deriva, grafico
let r = integra(#{"f": "x*e^x", "var": "x", "costante": true});
print(r.risultato);
let d = deriva(#{"f": "e^x*(x-1)", "var": "x"});
print(d.risultato);
let g = grafico(#{"righe": "f(x)=e^x*(x-1)"});
print(g.risultato);
