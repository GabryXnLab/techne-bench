# ok | chiamate: curva, complessi
r1 = curva(op="lunghezza", r="(cos(t),sin(t))", intervallo="0<=t<=2*pi")
print(r1["risultato"])
r2 = complessi(z="3+4*i", op="forma")
print(r2["risultato"])
