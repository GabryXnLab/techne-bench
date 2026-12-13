# ok | chiamate: numeri, numeri
r = numeri(valore="355/113", op="frazione_continua")
print(r["risultato"])
r2 = numeri(valore="3.14159", op="approssima_razionale", den_max="100")
print(r2["risultato"])
