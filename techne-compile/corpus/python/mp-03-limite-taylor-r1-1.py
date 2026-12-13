# errore runtime: RuntimeError: parametro `/in`: "in" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: limite
a = limite(f="sin(x)/x", var="x", in_="0")
b = taylor(f="sin(x)", var="x", in_="0", ordine=5)
print(a["risultato"])
print(b["risultato"])
