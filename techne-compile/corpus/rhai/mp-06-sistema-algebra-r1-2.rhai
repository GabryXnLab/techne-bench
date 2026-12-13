// ok | chiamate: sistema_lineare, algebra, algebra
let r = sistema_lineare(#{"equazioni": "x+y=5; x-y=1"});
print(r.risultato);
let a = algebra(#{"e": "x^2-y^2", "op": "fattorizza"});
print(a.risultato);
let b = algebra(#{"e": "(x+y)*(x-y)", "g": "x^2-y^2", "op": "equivalenti"});
print(b.risultato);
