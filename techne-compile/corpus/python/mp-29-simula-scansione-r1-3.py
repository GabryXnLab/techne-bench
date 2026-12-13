# ok | chiamate: scansione
c = scansione(a=20, da=1, grandezza="ampiezza_a_regime", modello="molla", params={"k":100,"m":1,"b":0.5,"F0":1}, variabile="omega")
print(c["risultato"])
print({k:v for k,v in c["dati"].items() if k not in ("curve","punti")})
