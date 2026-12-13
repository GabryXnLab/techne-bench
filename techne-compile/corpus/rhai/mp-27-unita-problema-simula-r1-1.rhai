// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('converti' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 1, position 9) | chiamate: unita
let u = unita(#{"quantita": "v=54 km/h", "converti": "m/s"});
print(u.risultato);
let p = problema(#{"dati": "v0=54 km/h, a=-3 m/s^2, v=0", "incognita": "t"});
print(p.risultato);
let s = simula(#{"template": "moto", "parametri": #{"v0": 15, "a": -3}});
print(s.risultato);
print(s.dati);
