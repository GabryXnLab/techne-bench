# errore runtime: RuntimeError: parametro `/in`: "in" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: studia, limite
s = studia(f="x/(x^2+1)")
print(s["risultato"])
l1 = limite(f="x/(x^2+1)", var="x", in_="inf")
l2 = limite(f="x/(x^2+1)", var="x", in_="-inf")
print(l1["risultato"])
print(l2["risultato"])
g = grafico(righe="f(x)=x/(x^2+1)")
print(g["risultato"], g.get("dati"))
