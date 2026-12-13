// errore tool: Runtime error: parametro `/op`: "op" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) (line 1, position 9) | chiamate: serie
let s = serie(#{"termine": "1/n^2", "var": "n", "da": 1});
print(s.risultato);
let p = somma(#{"op": "somma", "termine": "1/n^2", "var": "n", "da": 1, "a": 10});
print(p.risultato);
let pn = somma(#{"op": "somma", "termine": "1/n^2", "var": "n", "da": 1, "a": 10, "forma": "numerico:10"});
print(pn.risultato);
