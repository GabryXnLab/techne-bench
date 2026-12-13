// errore runtime: Error: matrice non leggibile: «a×b = (-1» non è un numero razionale (suggerimento: «a» si scrive per righe, per esempio [[1,2],[3,4]]; entrate intere, frazioni 1/2 o decimali) | chiamate: vettori, vettori
const a="(1,2,3)", b="(0,1,1)";
const pv=vettori({op:"prodotto_vettoriale",a,b});
const n=vettori({op:"norma",a:pv.risultato});
const ang=vettori({op:"angolo",a,b});
const ps=vettori({op:"prodotto_scalare",a,b});
const na=vettori({op:"norma",a}), nb=vettori({op:"norma",b});
console.log(pv.risultato); console.log(n.risultato); console.log(ang.risultato); console.log(ps.risultato, na.risultato, nb.risultato);
