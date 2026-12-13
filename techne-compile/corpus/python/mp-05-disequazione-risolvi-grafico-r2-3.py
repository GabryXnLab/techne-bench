# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('scena' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: risolvi, grafico
r = risolvi(eq="x-1=0", var="x")
print(r["risultato"])
g = grafico(scena="f(x)=(x-1)/(x+2)\npunto(1,0)")
print(g["risultato"])
print(g.get("dati"))
