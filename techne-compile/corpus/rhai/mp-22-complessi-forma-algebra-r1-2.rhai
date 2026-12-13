// ok | chiamate: algebra, algebra
let a = algebra(#{"e": "(1+i)^2", "op": "semplifica"});
print(a.risultato);
let b = algebra(#{"e": "(x+i)*(x-i)", "op": "espandi"});
print(b.risultato);
