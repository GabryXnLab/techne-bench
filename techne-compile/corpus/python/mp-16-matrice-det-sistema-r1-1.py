# ok | chiamate: matrice, sistema_lineare
d = matrice(A="[[2,1],[1,1]]", op="det")
print(d["risultato"])
s = sistema_lineare(matrice="[[2,1,3],[1,1,2]]")
print(s["risultato"])
