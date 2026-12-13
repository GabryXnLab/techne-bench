// errore runtime: Error: manca «a» (suggerimento: un vettore si scrive (1,2,3) oppure (1,2)) | chiamate: vettori, vettori, vettori, vettori, vettori, vettori
const a="(1,2,3)", b="(0,1,1)";
const pv=vettori({op:"prodotto_vettoriale",a,b});
console.log(pv.risultato);
const n=vettori({op:"norma",a:"(-1,1,1)"});
console.log(n.risultato);
const ang=vettori({op:"angolo",a,b});
console.log(ang.risultato);
const ps=vettori({op:"prodotto_scalare",a,b});
const na=vettori({op:"norma",a}), nb=vettori({op:"norma",b});
console.log(ps.risultato, na.risultato, nb.risultato);
