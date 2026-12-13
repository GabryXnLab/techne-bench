// ok | chiamate: taylor, integra, integra
let t = taylor(#{"f": "exp(x)", "in": "0", "ordine": 2});
print(t.risultato);
let p = integra(#{"f": "1+x+x^2/2", "var": "x", "da": "0", "a": "1"});
print(p.risultato);
let e = integra(#{"f": "exp(x)", "var": "x", "da": "0", "a": "1"});
print(e.risultato);
print(e.dati);
