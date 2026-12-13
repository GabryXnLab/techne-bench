# errore runtime: RuntimeError: parametro `/in`: "in" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: taylor
t = taylor(f="e^x", in_="0", ordine=2)
print(t["risultato"])
p = integra(f="1+x+x^2/2", var="x", da="0", a="1")
print(p["risultato"])
e = integra(f="e^x", var="x", da="0", a="1")
print(e["risultato"])
