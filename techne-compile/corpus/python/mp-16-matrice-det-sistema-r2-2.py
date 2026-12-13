# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('A' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: matrice, sistema_lineare
r = matrice(A="[[2,1],[1,1]]", op="det")
print(r["risultato"])
s = sistema_lineare(A="[[2,1],[1,1]]", b="[3,2]")
print(s["risultato"])
