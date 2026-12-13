# ok | chiamate: curva, complessi
a = curva(op="lunghezza", r="(cos(t),sin(t))", intervallo="0<=t<=2*pi")
print(a["risultato"])
b = complessi(z="3+4*i", op="forma")
print(b["risultato"])
