# errore runtime: RuntimeError: parametro `/in`: "in" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: risolvi, limite
r3 = risolvi(eq="3*x^2-3=0", var="x")
print(r3["risultato"])
r4 = limite(f="x^3-3*x", var="x", in_="inf")
print(r4["risultato"])
r5 = limite(f="x^3-3*x", var="x", in_="-inf")
print(r5["risultato"])
r6 = deriva(f="x^3-3*x", var="x", n=2)
print(r6["risultato"])
