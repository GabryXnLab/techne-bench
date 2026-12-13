# errore runtime: RuntimeError: il template «cinematica» non ha il parametro «t» (suggerimento: parametri di cinematica (* obbligatori, SI, angoli in radianti): x0 [-1000000..1000000], y0 [-1000000..1000000], vx0 [-100 | chiamate: unita, simula
r = unita(op="converti", espressione="72 km/h", a="m/s")
print(r["risultato"])
r2 = simula(modello="cinematica", params={"v0": 20, "a": -4, "x0": 0, "t": 5})
print(r2["risultato"])
print(r2.get("dati"))
