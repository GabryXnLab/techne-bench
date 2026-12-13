# ok | chiamate: edo, sistema_lineare
r = edo(equazione="y'' + 4*y = 0", op="cauchy", x0="0", y0="1", y1="0")
print(r["risultato"])
print("---")
s = sistema_lineare(equazioni="2*a+b=5; a-b=1")
print(s["risultato"])
