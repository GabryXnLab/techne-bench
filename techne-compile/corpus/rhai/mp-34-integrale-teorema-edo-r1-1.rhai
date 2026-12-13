// ok | chiamate: integrale_multiplo, teorema, edo
let a = integrale_multiplo(#{"f": "x*y", "dominio": "0<=x<=1; 0<=y<=1"});
print(a.risultato);
let b = teorema(#{"campo": "(0, x*y)", "dominio": "0<=x<=1; 0<=y<=1", "nome": "green"});
print(b.risultato);
let c = edo(#{"equazione": "y' = y", "op": "risolvi"});
print(c.risultato);
