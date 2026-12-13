// ok | chiamate: algebra, algebra
let a = algebra(#{"e": "(1+i)^2", "op": "semplifica", "forma": "complessa:cartesiana"});
print(a.risultato);
let b = algebra(#{"e": "x^2+1", "op": "fattorizza", "forma": "fattorizza:C"});
print(b.risultato);
