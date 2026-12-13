// ok | chiamate: vettori, vettori, vettori
const na=vettori({op:"norma",a:"(1,2,3)"});
const nb=vettori({op:"norma",a:"(0,1,1)"});
const ps=vettori({op:"prodotto_scalare",a:"(1,2,3)",b:"(0,1,1)"});
console.log(na.risultato); console.log(nb.risultato); console.log(ps.risultato);
