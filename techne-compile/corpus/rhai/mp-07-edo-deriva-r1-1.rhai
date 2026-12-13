// errore tool: Runtime error: parametro `/op`: "op" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) (line 1, position 9) | chiamate: edo
let r = edo(#{"equazione": "y' + 2*y = 0", "funzione": "y", "var": "x", "cauchy": "y(0)=3"});
print(r.risultato);
let d = deriva(#{"f": "3*exp(-2*x)", "var": "x"});
print(d.risultato);
