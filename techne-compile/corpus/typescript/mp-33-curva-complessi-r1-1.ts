// ok | chiamate: curva, complessi
const a = curva({op:"lunghezza", r:"(cos(t), sin(t))", intervallo:"0<=t<=2*pi"});
console.log(a.risultato);
const b = complessi({op:"forma", z:"3+4i"});
console.log(b.risultato);
