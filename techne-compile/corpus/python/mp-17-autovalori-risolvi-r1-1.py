# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('e' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: matrice, risolvi
a = matrice(op="autovalori", A="[[4,1],[2,3]]")
print(a["risultato"])
b = risolvi(e="x^2-7*x+10=0", var="x")
print(b["risultato"])
