# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('e' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: disequazione, risolvi
d = disequazione(ineq="(x-1)/(x+2)>=0", var="x")
print(d["risultato"])
r = risolvi(e="x-1=0", var="x")
print(r["risultato"])
