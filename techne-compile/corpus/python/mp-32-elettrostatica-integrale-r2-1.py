# ok | chiamate: elettrostatica, integra
r = elettrostatica(cariche="1e-9@(0,0)", punto="(1,0)", q_prova=1)
print(r["risultato"])
print(r["dati"])
i = integra(f="x^2", var="x", da="0", a="1")
print(i["risultato"])
