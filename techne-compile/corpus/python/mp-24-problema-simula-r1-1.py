# errore runtime: RuntimeError: il template «cinematica» non ha il parametro «g» (suggerimento: parametri di cinematica (* obbligatori, SI, angoli in radianti): x0 [-1000000..1000000], y0 [-1000000..1000000], vx0 [-100 | chiamate: problema, simula
r = problema(dati="h=20 m; v_0=0 m/s", incognita="t")
print(r["risultato"])
print(r["dati"])
s = simula(modello="cinematica", params={"h":20,"v0":0,"g":9.81})
print(s["risultato"])
print(s["dati"])
