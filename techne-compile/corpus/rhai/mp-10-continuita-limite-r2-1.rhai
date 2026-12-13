// ok | chiamate: continuita, limite
let a = continuita(#{"f": "sin(x)/x", "punto": "0"});
print(a.risultato);
let b = limite(#{"f": "1/x", "var": "x", "in": "0", "lato": "+"});
print(b.risultato);
