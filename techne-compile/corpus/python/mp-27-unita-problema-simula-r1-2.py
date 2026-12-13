# ok | chiamate: simula
r2 = simula(modello="cinematica", params={"x0": 0, "y0": 0, "vx0": 15, "vy0": 0, "ax1": -3, "ay1": 0, "t1": 5})
print(r2["risultato"])
print(r2.get("dati"))
