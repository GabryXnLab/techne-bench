// errore tool: Runtime error: grandezza «v0» sconosciuta al formulario (suggerimento: dati come «m=2 kg; h=5 m»; simboli: t=tempo, T=periodo, f=frequenza, x=posizione, x_0=posizione iniziale, d=spostamento, h=altezz | chiamate: unita, problema
let u = unita(#{"op": "converti", "espressione": "72 km/h", "a": "m/s"}); print(u.risultato);
let p = problema(#{"dati": "v0 = 72 km/h, a = -4 m/s^2, v = 0", "incognita": "t"}); print(p.risultato);
let s = simula(#{"template": "moto_uniformemente_accelerato", "v0": 20, "a": -4}); print(s.risultato); print(s.dati);
