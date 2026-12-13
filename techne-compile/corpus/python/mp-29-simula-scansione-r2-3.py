# ok | chiamate: scansione
sc = scansione(a=20, da=1, grandezza="ampiezza_a_regime", modello="molla", params={"k":100,"m":1,"b":0.5,"F0":1}, variabile="omega", n=200)
print(sc["risultato"])
d = sc.get("dati", {})
print(list(d.keys()))
for k,v in d.items():
    if k!="curve":
        print(k, v)
