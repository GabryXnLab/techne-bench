// ok | chiamate: curva, complessi
let a = curva(#{"r": "(cos(t),sin(t))", "op": "lunghezza", "intervallo": "0<=t<=2*pi"});
print(a.risultato);
let b = complessi(#{"z": "3+4*i", "op": "forma"});
print(b.risultato);
