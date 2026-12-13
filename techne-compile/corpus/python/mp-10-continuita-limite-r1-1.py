# errore runtime: RuntimeError: parametro `/in`: "in" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: continuita, limite
r = continuita(f="sin(x)/x", punto="0")
print(r["risultato"])
print(r.get("dati"))
r2 = limite(f="1/x", var="x", in_="0", lato="+")
print(r2["risultato"])
