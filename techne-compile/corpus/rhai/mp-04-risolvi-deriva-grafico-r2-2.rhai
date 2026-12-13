// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('scena' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 7, position 9) | chiamate: risolvi, deriva, risolvi, grafico
let r = risolvi(#{"eq": "x^2-5*x+6=0", "var": "x"});
print(r.risultato);
let d = deriva(#{"f": "x^2-5*x+6", "var": "x"});
print(d.risultato);
let v = risolvi(#{"eq": "2*x-5=0", "var": "x"});
print(v.risultato);
let g = grafico(#{"scena": "f(x)=x^2-5*x+6\ng(x)=2.5\ng(x)=-0.25\npunto(2.5,-0.25)"});
print(g.risultato);
print(g.dati);
