// ok | chiamate: vettori, vettori, vettori
const s = vettori({op:"somma", a:"(3,4)", b:"(1,-2)"});
const n = vettori({op:"norma", a:"(4,2)"});
const ang = vettori({op:"angolo", a:"(4,2)", b:"(1,0)"});
console.log(s.risultato); console.log(n.risultato); console.log(ang.risultato);
