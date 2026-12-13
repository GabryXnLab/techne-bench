// ok | chiamate: inerzia, unita
const a = inerzia({ forma: "disco", m: 2, r: 0.5, d: 0.3 });
console.log(JSON.stringify(a, null, 1));
const b = unita({ op: "converti", espressione: "0.43 kg*m^2", a: "g*cm^2" });
console.log(JSON.stringify(b, null, 1));
