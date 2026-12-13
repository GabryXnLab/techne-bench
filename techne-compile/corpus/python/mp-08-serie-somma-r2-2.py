# errore runtime: RuntimeError: parametro `/op`: "op" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: serie, serie, somma
r = serie(op="convergenza", termine="1/n^2", var="n", inizio=1)
print(r["risultato"])
print(r.get("dati"))
s = serie(op="somma", termine="1/n^2", var="n", inizio=1)
print(s["risultato"])
p = somma(termine="1/n^2", var="n", da=1, a=10)
print(p["risultato"])
print(p.get("dati"))
