# ok | chiamate: algebra, algebra, algebra
a = algebra(e="x^2-y^2", op="semplifica", forma="sostituisci:x=3; sostituisci:y=2")
print(a["risultato"])
b = algebra(e="(x+y)*(x-y)", op="semplifica", forma="sostituisci:x=3; sostituisci:y=2")
print(b["risultato"])
c = algebra(e="x^2-y^2", g="(x+y)*(x-y)", op="equivalenti")
print(c["risultato"])
