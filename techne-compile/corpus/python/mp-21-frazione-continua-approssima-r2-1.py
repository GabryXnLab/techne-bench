# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('max_denominatore' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: numeri, numeri
r = numeri(valore="355/113", op="frazione_continua")
print(r["risultato"])
r2 = numeri(valore="3.14159", op="approssimazioni_razionali", max_denominatore=100)
print(r2["risultato"])
