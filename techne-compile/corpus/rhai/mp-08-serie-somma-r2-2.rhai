// errore tool: Runtime error: parametro `/a`: value is not of type "string" (suggerimento: correggi quel parametro e richiama lo strumento) (line 3, position 9) | chiamate: serie, somma
let s = serie(#{"op": "convergenza", "termine": "1/n^2", "var": "n", "inizio": 1});
print(s.risultato);
let p = somma(#{"op": "somma", "termine": "1/n^2", "var": "n", "da": 1, "a": 10});
print(p.risultato);
let pn = somma(#{"op": "somma", "termine": "1/n^2", "var": "n", "da": 1, "a": 10, "forma": "numerico:10"});
print(pn.risultato);
