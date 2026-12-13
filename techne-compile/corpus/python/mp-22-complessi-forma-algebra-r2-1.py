# ok | chiamate: complessi, algebra
a = complessi(op="forma", z="(1+i)^2")
print(a["risultato"])
b = algebra(e="x^2+1", op="fattorizza", estensione="i", var="x")
print(b["risultato"])
