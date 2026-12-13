# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('variabili' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: sistema_lineare
r = sistema_lineare(equazioni="x+y=5; x-y=1", variabili="x, y")
print(r["risultato"])
print(r.get("dati"))
