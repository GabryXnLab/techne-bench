# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('incognite' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: sistema_lineare
r = sistema_lineare(equazioni="x+y=5; x-y=1", incognite="x, y")
print(r["risultato"])
a = algebra(e="(x+y)*(x-y)", op="espandi")
print(a["risultato"])
b = algebra(e="x^2-y^2", op="fattorizza")
print(b["risultato"])
