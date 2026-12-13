# ok | chiamate: elettrostatica
r = elettrostatica(cariche="1e-9@(0,0)", punto="(1,0)", linee=12, equipotenziali=3)
print(r["risultato"])
print({k: v for k, v in r["dati"].items() if k != "equipotenziali"})
