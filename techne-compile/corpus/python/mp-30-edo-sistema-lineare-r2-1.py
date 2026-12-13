# ok | chiamate: edo, sistema_lineare
r1 = edo(equazione="y'' + 4*y = 0", op="cauchy", x0="0", y0="1", y1="0")
print(r1["risultato"])
print("---")
r2 = sistema_lineare(equazioni="2*a+b=5; a-b=1")
print(r2["risultato"])
print(r2.get("dati"))
