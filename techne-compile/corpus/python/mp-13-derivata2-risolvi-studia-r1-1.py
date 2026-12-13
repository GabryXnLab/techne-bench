# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('e' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: deriva, deriva, risolvi
d1 = deriva(f="x^4-2*x^2", var="x")
print(d1["risultato"])
d2 = deriva(f="x^4-2*x^2", var="x", n=2)
print(d2["risultato"])
r = risolvi(e="12*x^2-4", var="x")
print(r["risultato"])
s = studia(f="x^4-2*x^2", var="x")
print(s["risultato"])
