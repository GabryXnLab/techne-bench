# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('scene' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: limite, limite, deriva, grafico
print(limite({"f":"x^3-3*x","var":"x","in":"inf"})["risultato"])
print(limite({"f":"x^3-3*x","var":"x","in":"-inf"})["risultato"])
print(deriva(f="x^3-3*x", var="x", n=2)["risultato"])
g = grafico(scene="f(x)=x^3-3*x\nP(-1,2)\nP(1,-2)")
print(g["risultato"] if "risultato" in g else g)
