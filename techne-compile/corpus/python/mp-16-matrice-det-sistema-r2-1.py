# errore runtime: RuntimeError: parametro `/op`: value is not one of "det", "inversa" or 16 other candidates (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: matrice
r = matrice(A="[[2,1],[1,1]]", op="determinante")
print(r["risultato"])
s = sistema_lineare(A="[[2,1],[1,1]]", b="[3,2]")
print(s["risultato"])
