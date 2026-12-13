// ok | chiamate: somma, somma
let p = somma(#{"op": "somma", "termine": "1/n^2", "var": "n", "da": "1", "a": "10"});
print(p.risultato);
let pn = somma(#{"op": "somma", "termine": "1/n^2", "var": "n", "da": "1", "a": "10", "forma": "numerico:10"});
print(pn.risultato);
