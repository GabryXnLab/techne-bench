// ok | chiamate: elettrostatica, integra
let r = elettrostatica(#{"cariche": "1e-9@(0,0)", "punto": "(1,0)"});
print(r.risultato);
let i = integra(#{"f": "x^2", "var": "x", "da": "0", "a": "1"});
print(i.risultato);
