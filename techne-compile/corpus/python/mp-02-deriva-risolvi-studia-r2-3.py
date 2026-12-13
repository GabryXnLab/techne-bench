# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('scena' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: risolvi, grafico
r = risolvi(eq="3*x^2-3=0", var="x")
print(r["risultato"])
g = grafico(scena="f(x)=x^3-3*x\nP(-1,2)\nP(1,-2)")
print(g["risultato"])
