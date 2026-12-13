// errore tool: Runtime error: parametro `/op`: "op" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) (line 3, position 9) | chiamate: teorema, edo
let b = teorema(#{"nome": "green", "campo": "(0, x*y)", "dominio": "0<=x<=1; 0<=y<=1"});
print(b.risultato);
let c = edo(#{"equazione": "y' = y", "funzione": "y(x)", "risolvi": true});
print(c.risultato);
