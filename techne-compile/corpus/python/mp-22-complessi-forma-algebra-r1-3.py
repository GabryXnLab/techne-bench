# ok | chiamate: algebra, algebra, algebra
a = algebra(e="(1+i)^2", op="semplifica")
print(a["risultato"])
b = algebra(e="(1+i)^2", op="forme_alternative")
print(b["risultato"])
c = algebra(e="(x+i)*(x-i)", g="x^2+1", op="equivalenti")
print(c["risultato"])
