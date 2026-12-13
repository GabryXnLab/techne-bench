# errore runtime: RuntimeError: «cauchy» richiede almeno «y0» = y(x0) (suggerimento: al secondo ordine servono anche «y1» = y'(x0)) | chiamate: edo
r = edo(equazione="y' + 2*y = 0", funzione="y", var="x", op="cauchy", valori="3")
print(r["risultato"])
d = deriva(f="3*exp(-2*x)", var="x")
print(d["risultato"])
