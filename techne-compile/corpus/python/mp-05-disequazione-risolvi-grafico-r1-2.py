# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('spec' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: disequazione, grafico
r = disequazione(ineq="(x-1)/(x+2)>=0", var="x")
print(r["risultato"])
print(r.get("dati"))
g = grafico(spec="f(x)=(x-1)/(x+2)")
print(g["risultato"])
