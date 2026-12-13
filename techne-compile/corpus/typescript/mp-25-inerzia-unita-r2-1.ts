// ok | chiamate: inerzia, unita
const r = inerzia({ forma: "disco", m: 2, r: 0.5, d: 0.3 });
console.log(r.risultato);
const u = unita({ op: "converti", espressione: "0.34 kg*m^2", a: "g*cm^2" });
console.log(u.risultato);
