// ok | chiamate: vettori, vettori, vettori
const s = vettori({op:"somma", a:"(3,4)", b:"(1,-2)"});
console.log("somma:", s.risultato);
const n = vettori({op:"norma", a:"(4,2)"});
console.log("norma:", n.risultato);
const ang = vettori({op:"angolo", a:"(4,2)", b:"(1,0)"});
console.log("angolo:", ang.risultato, JSON.stringify(ang.dati));
