# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('e' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: sistema_lineare
r = sistema_lineare(e=["x+2*y=4","2*x+4*y=8"], var="x, y")
print(r["risultato"])
m = matrice(A="[[1,2],[2,4]]", op="rango")
print(m["risultato"])
