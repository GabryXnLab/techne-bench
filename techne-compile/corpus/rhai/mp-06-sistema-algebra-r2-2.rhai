// ok | chiamate: sistema_lineare, algebra, algebra
let r = sistema_lineare(#{"equazioni": "x+y=5; x-y=1"});
print(r.risultato);
let v = algebra(#{"e": "(x+y)*(x-y)", "op": "espandi"});
print(v.risultato);
let w = algebra(#{"e": "x^2-y^2", "op": "semplifica"});
print(w.risultato);
