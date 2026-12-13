// ok | chiamate: unita, simula
const u = unita({op:"converti", espressione:"72 km/h", a:"m/s"});
console.log(u.risultato);
const s = simula({modello:"cinematica", params:{v0:20, a:-4}});
console.log(JSON.stringify(s.risultato).slice(0,1500));
console.log(JSON.stringify(s.dati).slice(0,800));
