// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('a' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 1, position 9) | chiamate: integrale_multiplo
let a = integrale_multiplo(#{"f": "x*y", "var": "x, y", "da": "0, 0", "a": "1, 1"});
print(a.risultato);
let b = teorema(#{"op": "green", "campo": "(0, x*y)", "dominio": "x da 0 a 1, y da 0 a 1"});
print(b.risultato);
let c = edo(#{"equazione": "y' = y", "funzione": "y(x)", "risolvi": true});
print(c.risultato);
