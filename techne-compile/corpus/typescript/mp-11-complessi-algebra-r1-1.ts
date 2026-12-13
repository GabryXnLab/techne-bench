// ok | chiamate: complessi, algebra, algebra
const a = complessi({op:"radici", z:"8", n:3});
console.log(a.risultato);
const b = algebra({e:"x^3-8", op:"fattorizza"});
console.log(b.risultato);
const c = algebra({e:"x^3-8", op:"fattorizza", estensione:"sqrt(3)"});
console.log(c.risultato);
