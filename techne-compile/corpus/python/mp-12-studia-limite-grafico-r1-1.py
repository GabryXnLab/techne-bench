# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('var' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: studia
s = studia(f="x/(x^2+1)", var="x")
print(s["risultato"])
l1 = limite(f="x/(x^2+1)", var="x", in_="inf")
l2 = limite(f="x/(x^2+1)", var="x", in_="-inf")
print(l1["risultato"])
print(l2["risultato"])
g = grafico(righe="f(x)=x/(x^2+1)")
print(g["risultato"], g.get("dati"))
