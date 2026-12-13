# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('righe' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: integra, deriva, grafico
r = integra(f="x*e^x", var="x", costante=True)
print(r["risultato"])
d = deriva(f="(x-1)*e^x", var="x")
print(d["risultato"])
g = grafico(righe="f(x)=(x-1)*e^x")
print(g["risultato"] if "risultato" in g else g)
print(g.get("dati"))
