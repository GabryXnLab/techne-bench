# ok | chiamate: deriva, deriva, algebra
d = deriva(f="3*e^(-2*x)", var="x")
print(d["risultato"])
c = deriva(f="3*e^(-2*x)", var="x", n=1)
# controllo: y' + 2y
a = algebra(e="3*e^(-2*x) + 2*(3*e^(-2*x))", op="semplifica")
print(a["risultato"])
