// errore tool: Runtime error: parametro `/modello`: "modello" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) (line 3, position 9) | chiamate: problema, simula
let p = problema(#{"dati": "v_0=54 km/h; a=-3 m/s^2; v=0 m/s", "incognita": "t"});
print(p.risultato);
let s = simula(#{"template": "moto", "parametri": #{"v0": 15, "a": -3}});
print(s.risultato);
print(s.dati);
