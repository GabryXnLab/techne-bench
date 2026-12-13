// errore tool: Runtime error: il template «cinematica» non ha il parametro «h» (suggerimento: parametri di cinematica (* obbligatori, SI, angoli in radianti): x0 [-1000000..1000000], y0 [-1000000..1000000], vx0 [-10 | chiamate: problema, simula
let p = problema(#{"dati": "h=20 m; v_0=0 m/s", "incognita": "t"});
print(p.risultato);
let s = simula(#{"modello": "cinematica", "params": #{"h": 20.0, "v0": 0.0}});
print(s.risultato);
print(s.dati);
