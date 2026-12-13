// ok | chiamate: edo, deriva
let r = edo(#{"equazione": "y' + 2*y = 0", "op": "cauchy", "funzione": "y", "var": "x", "x0": "0", "y0": "3"});
print(r.risultato);
let d = deriva(#{"f": "3*exp(-2*x)", "var": "x"});
print(d.risultato);
