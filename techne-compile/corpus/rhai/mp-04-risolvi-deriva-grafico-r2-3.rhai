// errore tool: Runtime error: riga 3, colonna 1: argomenti non validi per «t»: atteso un nome diverso da x, y, t, e, pi (suggerimento: correggi quella riga e richiama grafico con la scena intera) (line 1, position 9 | chiamate: grafico
let g = grafico(#{"dsl": "vista: x=-1..6 y=-2..4 griglia\nf(x)=x^2-5*x+6 col=blu\nt(x)=-0.25 col=rosso\nV=(2.5,-0.25)"});
print(g.risultato);
print(g.dati);
