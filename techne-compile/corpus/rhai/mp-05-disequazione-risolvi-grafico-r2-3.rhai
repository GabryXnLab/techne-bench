// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('righe' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 3, position 9) | chiamate: risolvi, grafico
let r = risolvi(#{"eq": "x-1 = 0", "var": "x"});
print(r.risultato);
let g = grafico(#{"righe": "f(x)=(x-1)/(x+2)\npunto(1,0)\nverticale(x=-2)"});
print(g.risultato);
