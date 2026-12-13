# ok | chiamate: numeri, numeri
a = numeri(op="frazione_continua", valore="355/113")
print(a["risultato"])
b = numeri(op="approssima_razionale", valore="3.14159", den_max="100")
print(b["risultato"])
