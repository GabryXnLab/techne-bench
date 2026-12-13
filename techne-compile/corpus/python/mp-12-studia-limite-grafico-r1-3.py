# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('righe' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: limite, limite, grafico
l1 = limite(f="x/(x^2+1)", var="x", **{"in":"inf"})
l2 = limite(f="x/(x^2+1)", var="x", **{"in":"-inf"})
print(l1["risultato"])
print(l2["risultato"])
g = grafico(righe="f(x)=x/(x^2+1)")
print(g["risultato"], g.get("dati"))
