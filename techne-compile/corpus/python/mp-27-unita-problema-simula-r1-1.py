# errore runtime: RuntimeError: il template «cinematica» non ha il parametro «t» (suggerimento: parametri di cinematica (* obbligatori, SI, angoli in radianti): x0 [-1000000..1000000], y0 [-1000000..1000000], vx0 [-100 | chiamate: unita, simula
r = unita(op="converti", espressione="54 km/h", a="m/s")
print(r["risultato"])
r2 = simula(modello="cinematica", params={"v0": 15, "a": -3, "x0": 0, "t": 5})
print(r2["risultato"])
print(r2["dati"] if "dati" in r2 else "")
