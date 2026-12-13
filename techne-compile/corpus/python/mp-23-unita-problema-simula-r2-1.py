# ok | chiamate: unita, simula
r = unita(op="converti", espressione="72 km/h", a="m/s")
print(r["risultato"])
s = simula(modello="cinematica", params={"v0": 20, "a": -4})
print(s["risultato"])
print(s.get("dati"))
