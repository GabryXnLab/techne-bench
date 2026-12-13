# ok | chiamate: edo
r = edo(equazione="y' + 2*y = 0", op="cauchy", x0="0", y0="3")
print(r["risultato"])
print(r["dati"] if isinstance(r.get("dati"), str) else str(r.get("dati"))[:800])
