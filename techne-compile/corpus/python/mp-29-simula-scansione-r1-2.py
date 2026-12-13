# errore runtime: RuntimeError: parametri non fisici: serve da < a (suggerimento: parametri di molla: k, m, x0, v0, b, F0, omega; la grandezza è il nome di un fatto della simulazione (es. ampiezza_a_regime, gittata)) | chiamate: scansione
c = scansione(a=1, da=20, grandezza="ampiezza_a_regime", modello="molla", params={"k":100,"m":1,"b":0.5,"F0":1}, variabile="omega")
print(c["risultato"])
print({k:v for k,v in c["dati"].items() if k not in ("curve","punti")})
