# errore runtime: RuntimeError: parametri non fisici: serve da < a (suggerimento: parametri di molla: k, m, x0, v0, b, F0, omega; la grandezza è il nome di un fatto della simulazione (es. ampiezza_a_regime, gittata)) | chiamate: scansione
sc = scansione(a=1, da=20, grandezza="ampiezza_a_regime", modello="molla", params={"k":100,"m":1,"b":0.5,"F0":1}, variabile="omega", n=200)
print(sc["risultato"])
d = sc.get("dati", {})
print(list(d.keys()))
for k,v in d.items():
    if k!="curve":
        print(k, v)
