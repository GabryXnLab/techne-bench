// ok | chiamate: simula
const s = simula({modello:"cinematica", params:{x0:0, y0:20, vx0:0, vy0:0, ax1:0, ay1:-9.81, t1:2.1}});
console.log(JSON.stringify(s.risultato).slice(0,1500));
console.log(JSON.stringify(s.dati).slice(0,1500));
