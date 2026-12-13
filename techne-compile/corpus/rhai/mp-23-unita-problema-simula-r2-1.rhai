// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('quantita' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 1, position 9) | chiamate: unita
let u = unita(#{"quantita": "v = 72 km/h", "op": "quantita"}); print(u.risultato);
let p = problema(#{"dati": "v0 = 72 km/h, a = -4 m/s^2, v = 0", "incognita": "t"}); print(p.risultato);
let s = simula(#{"template": "moto_uniformemente_accelerato", "v0": 20, "a": -4}); print(s.risultato); print(s.dati);
