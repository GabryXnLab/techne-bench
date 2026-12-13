# ok | chiamate: sistema_lineare, algebra, algebra
r = sistema_lineare(equazioni="x+y=5; x-y=1")
print(r["risultato"])
a = algebra(e="(x+y)*(x-y)", op="espandi")
print(a["risultato"])
b = algebra(e="x^2-y^2", op="fattorizza")
print(b["risultato"])
