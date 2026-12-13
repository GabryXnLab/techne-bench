# errore runtime: RuntimeError: riga 3, colonna 1: argomenti non validi per «t»: atteso un nome diverso da x, y, t, e, pi (suggerimento: correggi quella riga e richiama grafico con la scena intera) | chiamate: grafico
g = grafico(dsl="vista: x=-1..6 y=-3..8 griglia\nf(x)=x^2-5*x+6\nt(x)=-1/4\nV=(5/2,-1/4)")
print(g.get("risultato"), g.get("dati"))
