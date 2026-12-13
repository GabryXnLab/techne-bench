// errore runtime: Error: parametro `/`: Additional properties are not allowed ('quantita' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: unita
const u = unita({ quantita: "v=54 km/h", richiesta: "m/s" });
console.log(JSON.stringify(u.risultato));
const s = simula({ template: "moto", parametri: { v0: 15, a: -3, x0: 0, T: 5 } });
console.log(JSON.stringify(s.risultato));
console.log(JSON.stringify(s.dati && s.dati.id ? s.dati.id : s.dati));
