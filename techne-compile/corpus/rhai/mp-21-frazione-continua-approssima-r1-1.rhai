// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('max_denominatore' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 3, position 9) | chiamate: numeri, numeri
let a = numeri(#{"valore": "355/113", "op": "frazione_continua"});
print(a.risultato);
let b = numeri(#{"valore": "3.14159", "op": "approssimazioni_razionali", "max_denominatore": 100});
print(b.risultato);
