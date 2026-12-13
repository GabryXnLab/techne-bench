// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('scena' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 3, position 9) | chiamate: risolvi, grafico
let r = risolvi(#{"eq": "3*x^2-3=0", "var": "x"});
print(r.risultato);
let g = grafico(#{"scena": "f(x)=x^3-3*x\ng(x)=3*x^2-3\nA=(-1,2)\nB=(1,-2)"});
print(g.risultato);
print(g.dati);
