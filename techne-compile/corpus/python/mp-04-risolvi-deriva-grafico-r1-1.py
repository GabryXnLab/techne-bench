# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('e' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: risolvi
r1 = risolvi(e="x^2-5*x+6=0", var="x")
print(r1["risultato"])
r2 = deriva(f="x^2-5*x+6", var="x")
print(r2["risultato"])
r3 = studia(f="x^2-5*x+6", var="x")
print(r3["risultato"])
