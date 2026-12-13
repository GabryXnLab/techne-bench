# errore runtime: RuntimeError: parametro `/in`: "in" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: integra, limite
r1 = integra(f="1/x^2", var="x", da="1", a="inf")
print(r1["risultato"])
r2 = limite(f="-1/x", var="x", in_="inf")
print(r2["risultato"])
