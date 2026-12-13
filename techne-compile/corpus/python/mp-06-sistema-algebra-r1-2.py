# errore runtime: RuntimeError: parametro `/op`: value is not one of "semplifica", "espandi" or 14 other candidates (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: sistema_lineare, algebra
r = sistema_lineare(equazioni="x+y=5; x-y=1")
print(r["risultato"])
print(r.get("dati"))
a = algebra(e="x^2-y^2", op="sostituisci", var="x", valore="3")
