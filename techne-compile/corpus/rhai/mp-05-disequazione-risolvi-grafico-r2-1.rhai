// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('f' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 1, position 9) | chiamate: disequazione
let d = disequazione(#{"f": "(x-1)/(x+2) >= 0", "var": "x"});
print(d.risultato);
let r = risolvi(#{"equazione": "x-1 = 0", "var": "x"});
print(r.risultato);
let g = grafico(#{"righe": "f(x)=(x-1)/(x+2)\npunto(1,0)\nverticale(x=-2)"});
print(g.risultato);
