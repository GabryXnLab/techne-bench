# errore runtime: RuntimeError: parametro `/op`: "op" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: serie
r = serie(termine="1/n^2", var="n", da=1, a="inf")
print(r["risultato"])
print(r.get("dati"))
s = somma(termine="1/n^2", var="n", da=1, a=10)
print(s["risultato"])
print(s.get("dati"))
