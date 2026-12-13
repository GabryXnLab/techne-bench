// errore tool: Runtime error: parametro `/modello`: "modello" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) (line 2, position 9) | chiamate: problema, simula
let p = problema(#{"dati": "v_0=20 m/s; a=-4 m/s^2; v=0 m/s", "incognita": "t"}); print(p.risultato);
let s = simula(#{"template": "moto_uniformemente_accelerato", "v0": 20, "a": -4}); print(s.risultato); print(s.dati);
