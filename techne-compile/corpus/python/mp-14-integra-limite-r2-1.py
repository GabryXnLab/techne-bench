# errore runtime: RuntimeError: parametro `/in`: "in" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: integra, limite
a = integra(f="1/x^2", var="x", da="1", a="inf")
print(a["risultato"])
b = limite(f="-1/x", var="x", in_="inf")
print(b["risultato"])
