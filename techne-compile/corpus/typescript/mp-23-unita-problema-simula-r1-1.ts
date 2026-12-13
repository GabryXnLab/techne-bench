// ok | chiamate: unita, simula
const u = unita({op:"converti", espressione:"72 km/h", a:"m/s"});
console.log(u.risultato, JSON.stringify(u.dati));
const s = simula({modello:"cinematica", params:{v0:20, a:-4}});
console.log(s.risultato, JSON.stringify(s.dati).slice(0,800));
