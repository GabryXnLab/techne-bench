# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('righe' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: limite, grafico
r3 = limite(f="ln(x^2+1)/x", var="x", **{"in":"inf"})
print(r3["risultato"])
r4 = grafico(righe="f(x)=ln(x^2+1)")
print(r4["risultato"])
