// ok | chiamate: problema, problema
const p = problema({ dati: "v_0=15 m/s; a=-3 m/s^2; v=0 m/s", incognita: "t" });
console.log(JSON.stringify(p.risultato));
const p2 = problema({ dati: "v_0=15 m/s; a=-3 m/s^2; v=0 m/s", incognita: "d" });
console.log(JSON.stringify(p2.risultato));
