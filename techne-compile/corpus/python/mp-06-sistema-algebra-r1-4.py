# ok | chiamate: algebra, algebra
a = algebra(e="x^2-y^2", op="semplifica", forma="sostituisci:x=3; sostituisci:y=2; numerico")
print(a["risultato"])
b = algebra(e="(x+y)*(x-y)", op="semplifica", forma="sostituisci:x=3; sostituisci:y=2; numerico")
print(b["risultato"])
