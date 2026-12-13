// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('in' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 1, position 9) | chiamate: unita
let u = unita(#{"quantita": "54 km/h", "in": "m/s"});
print(u.risultato);
let p = problema(#{"dati": "v0 = 54 km/h, a = -3 m/s^2, v = 0", "incognita": "t"});
print(p.risultato);
let s = simula(#{"tipo": "moto", "parametri": #{"v0": 15, "a": -3}});
print(s.risultato);
print(s.dati);
