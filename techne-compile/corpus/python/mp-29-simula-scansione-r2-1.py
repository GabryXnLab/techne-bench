# errore runtime: RuntimeError: parametri non fisici: serve da < a (suggerimento: parametri di molla: k, m, x0, v0, b, F0, omega; la grandezza è il nome di un fatto della simulazione (es. ampiezza_a_regime, gittata)) | chiamate: simula, scansione
s = simula(modello="molla", params={"k":100,"m":1,"x0":0.1})
print(s["risultato"])
print(s.get("dati"))
sc = scansione(a=1, da=20, grandezza="ampiezza_a_regime", modello="molla", params={"k":100,"m":1,"b":0.5,"F0":1}, variabile="omega", n=200)
print(sc["risultato"])
print(sc.get("dati"))
