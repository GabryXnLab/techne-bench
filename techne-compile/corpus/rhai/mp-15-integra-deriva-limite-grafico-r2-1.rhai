// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('righe' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 7, position 9) | chiamate: integra, deriva, limite, grafico
let a = integra(#{"f": "2*x/(x^2+1)", "var": "x", "costante": true});
print(a.risultato);
let d = deriva(#{"f": "ln(x^2+1)", "var": "x"});
print(d.risultato);
let l = limite(#{"f": "ln(x^2+1)/x", "var": "x", "in": "inf"});
print(l.risultato);
let g = grafico(#{"righe": "f(x)=ln(x^2+1)"});
print(g.risultato);
