# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('e' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: matrice, risolvi
a = matrice(A="[[4,1],[2,3]]", op="autovalori")
print(a["risultato"])
b = risolvi(e="x^2-7*x+10=0", var="x")
print(b["risultato"])
