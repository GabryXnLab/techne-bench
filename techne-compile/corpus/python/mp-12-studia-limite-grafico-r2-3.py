# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('righe' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: limite, grafico
l = limite(f="x/(x^2+1)", var="x", **{"in":"inf"})
print(l["risultato"])
g = grafico(righe="f(x)=x/(x^2+1)")
print(g["risultato"], g.get("dati"))
