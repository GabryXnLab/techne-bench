// errore runtime: Error: grandezza «v0» sconosciuta al formulario (suggerimento: dati come «m=2 kg; h=5 m»; simboli: t=tempo, T=periodo, f=frequenza, x=posizione, x_0=posizione iniziale, d=spostamento, h=altezza, r=rag | chiamate: unita, problema
const u = unita({ op: "converti", espressione: "54 km/h", a: "m/s" });
console.log(JSON.stringify(u.risultato));
const p = problema({ dati: "v0=54 km/h, a=-3 m/s^2, v=0", incognita: "t" });
console.log(JSON.stringify(p.risultato));
