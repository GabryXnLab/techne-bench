// ok | chiamate: integra, limite
let a = integra(#{"f": "1/x^2", "var": "x", "da": "1", "a": "inf"});
print(a.risultato);
let b = limite(#{"f": "-1/x", "var": "x", "in": "inf"});
print(b.risultato);
