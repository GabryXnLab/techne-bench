# errore runtime: RuntimeError: parametro `/in`: "in" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: integra, deriva, limite
r1 = integra(f="2*x/(x^2+1)", var="x", costante=True)
print(r1["risultato"])
r2 = deriva(f="ln(x^2+1)", var="x")
print(r2["risultato"])
r3 = limite(f="ln(x^2+1)/x", var="x", in_="inf")
print(r3["risultato"])
r4 = grafico(righe="f(x)=ln(x^2+1)")
print(r4["risultato"])
