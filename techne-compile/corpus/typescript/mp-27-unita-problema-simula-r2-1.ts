// errore runtime: Error: parametro `/`: Additional properties are not allowed ('obiettivo' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: unita
const u = unita({ quantita: "v=54 km/h", obiettivo: "m/s" });
console.log(JSON.stringify(u.risultato));
const p = problema({ dati: "v0=54 km/h, a=-3 m/s^2, v=0", incognita: "t" });
console.log(JSON.stringify(p.risultato));
const s = simula({ template: "proiettile", parametri: {} });
console.log(JSON.stringify(s.risultato).slice(0,500));
