# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('var' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: deriva, studia
r1 = deriva(f="x^3-3*x", var="x")
print(r1["risultato"])
r2 = studia(f="x^3-3*x", var="x")
print(r2["risultato"])
r3 = risolvi(e="3*x^2-3=0", var="x")
print(r3["risultato"])
