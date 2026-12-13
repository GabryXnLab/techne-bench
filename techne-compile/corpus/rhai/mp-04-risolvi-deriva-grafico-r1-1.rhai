// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('equazione' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 1, position 9) | chiamate: risolvi
let r = risolvi(#{"equazione": "x^2-5x+6=0", "var": "x"});
print(r.risultato);
let d = deriva(#{"f": "x^2-5x+6", "var": "x"});
print(d.risultato);
let g = grafico(#{"righe": "f(x)=x^2-5*x+6\ng(x)=2*x-5\nP(2.5,-0.25)"});
print(g.risultato);
print(g.dati);
