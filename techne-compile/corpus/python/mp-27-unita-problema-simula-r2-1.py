# ok | chiamate: unita, simula
r = unita(op="converti", espressione="54 km/h", a="m/s")
print(r["risultato"])
s = simula(modello="cinematica", params={"v0": 15, "a": -3, "x0": 0})
print(s["risultato"])
print(s.get("dati"))
