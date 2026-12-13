// ok | chiamate: simula
const s = simula({modello:"cinematica", params:{y0:20, vy0:0, ay1:-9.81, t1:2.02}});
console.log(JSON.stringify(s).slice(0,1500));
