// ok | chiamate: edo, deriva, algebra, algebra
let r = edo(#{"equazione": "y' + 2*y = 0", "op": "cauchy", "x0": "0", "y0": "3"});
print(r.risultato);
print("---");
let d = deriva(#{"f": "3*exp(-2*x)", "var": "x"});
print(d.risultato);
print("---");
let c = algebra(#{"e": "3*exp(-2*x) + 2*(3*exp(-2*x))", "op": "semplifica"});
print(c.risultato);
print("---");
let c2 = algebra(#{"e": "(-6*exp(-2*x)) + 2*(3*exp(-2*x))", "op": "semplifica"});
print(c2.risultato);
