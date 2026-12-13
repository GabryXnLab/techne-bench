# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('var' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: risolvi, deriva, studia
r1 = risolvi(eq="x^2-5*x+6=0", var="x")
print(r1["risultato"])
r2 = deriva(f="x^2-5*x+6", var="x")
print(r2["risultato"])
r3 = studia(f="x^2-5*x+6", var="x")
print(r3["risultato"])
