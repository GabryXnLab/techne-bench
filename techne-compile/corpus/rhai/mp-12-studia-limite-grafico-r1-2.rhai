// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('righe' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 7, position 9) | chiamate: studia, limite, limite, grafico
let s = studia(#{"f": "x/(x^2+1)"});
print(s.risultato);
let l1 = limite(#{"f": "x/(x^2+1)", "var": "x", "in": "inf"});
print(l1.risultato);
let l2 = limite(#{"f": "x/(x^2+1)", "var": "x", "in": "-inf"});
print(l2.risultato);
let g = grafico(#{"righe": "f(x)=x/(x^2+1)"});
print(g.risultato);
print(g.dati);
