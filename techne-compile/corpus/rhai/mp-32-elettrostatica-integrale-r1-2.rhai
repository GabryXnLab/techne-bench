// ok | chiamate: elettrostatica, integra
let e = elettrostatica(#{"cariche": "1e-9@(0,0)", "punto": "(1,0)"});
print(e.risultato);
let i = integra(#{"f": "x^2", "var": "x", "da": "0", "a": "1"});
print(i.risultato);
