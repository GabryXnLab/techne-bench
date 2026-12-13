// ok | chiamate: limite, taylor
let a = limite(#{"f": "sin(x)/x", "var": "x", "in": "0"});
print(a.risultato);
let b = taylor(#{"f": "sin(x)", "var": "x", "in": "0", "ordine": 5});
print(b.risultato);
