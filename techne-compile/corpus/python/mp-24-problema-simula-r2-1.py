# errore runtime: RuntimeError: il template «cinematica» non ha il parametro «h» (suggerimento: parametri di cinematica (* obbligatori, SI, angoli in radianti): x0 [-1000000..1000000], y0 [-1000000..1000000], vx0 [-100 | chiamate: problema, simula
r = problema(dati="h=20 m; v_0=0 m/s", incognita="t")
print(r["risultato"])
print(r.get("dati"))
s = simula(modello="cinematica", params={"h": 20, "v0": 0})
print(s["risultato"])
print(s.get("dati"))
