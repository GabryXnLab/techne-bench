# errore runtime: RuntimeError: parametro `/in`: "in" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: studia, limite
s = studia(f="x/(x^2+1)")
print(s["risultato"])
l = limite(f="x/(x^2+1)", var="x", in_="inf")
print(l["risultato"])
g = grafico(righe="f(x)=x/(x^2+1)")
print(g["risultato"], g.get("dati"))
