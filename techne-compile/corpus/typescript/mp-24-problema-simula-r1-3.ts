// ok | chiamate: simula
const s = simula({modello:"cinematica", params:{y0:20, vy0:0, ay1:-9.81, t1:2.0193}});
console.log(s.risultato);
console.log(JSON.stringify(s.dati.fatti));
console.log(JSON.stringify((s.dati as any).scena ?? null).slice(0,300));
