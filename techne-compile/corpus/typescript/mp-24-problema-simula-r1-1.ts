// errore runtime: Error: il template «cinematica» non ha il parametro «h» (suggerimento: parametri di cinematica (* obbligatori, SI, angoli in radianti): x0 [-1000000..1000000], y0 [-1000000..1000000], vx0 [-1000000..1 | chiamate: problema, simula
const r = problema({dati:"h=20 m", incognita:"t"});
console.log(JSON.stringify(r, null, 1).slice(0,2000));
const s = simula({modello:"cinematica", params:{h:20}});
console.log(JSON.stringify(s, null, 1).slice(0,2000));
