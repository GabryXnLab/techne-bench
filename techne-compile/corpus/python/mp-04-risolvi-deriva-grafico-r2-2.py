# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('var' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: risolvi, deriva, studia
r = risolvi(eq="x^2-5*x+6=0", var="x")
print(r["risultato"])
d = deriva(f="x^2-5*x+6", var="x")
print(d["risultato"])
s = studia(f="x^2-5*x+6", var="x")
print(s["risultato"])
