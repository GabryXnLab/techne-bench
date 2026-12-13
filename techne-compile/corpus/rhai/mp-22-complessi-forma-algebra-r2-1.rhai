// ok | chiamate: algebra, algebra
let a = algebra(#{"e": "(1+i)^2", "op": "espandi"});
print(a.risultato);
let b = algebra(#{"e": "x^2+1", "op": "fattorizza", "estensione": "i"});
print(b.risultato);
