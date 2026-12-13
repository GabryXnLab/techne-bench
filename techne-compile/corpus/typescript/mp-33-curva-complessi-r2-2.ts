// ok | chiamate: curva, complessi
const a = curva({ op: "lunghezza", r: "(cos(t),sin(t))", intervallo: "0<=t<=2*pi" });
console.log(JSON.stringify(a.risultato));
const b = complessi({ z: "3+4*i", op: "forma" });
console.log(JSON.stringify(b.risultato));
