# ok | chiamate: complessi, algebra, algebra
r1 = complessi(op="radici", z="8", n=3)
print(r1["risultato"])
r2 = algebra(e="x^3-8", op="fattorizza", var="x")
print(r2["risultato"])
r3 = algebra(e="x^3-8", op="fattorizza", var="x", estensione="i*sqrt(3)")
print(r3["risultato"])
