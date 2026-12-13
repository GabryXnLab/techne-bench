// ok | chiamate: edo, sistema_lineare
const a = edo({equazione:"y'' + 4*y = 0", op:"cauchy", x0:"0", y0:"1", y1:"0"});
console.log(a.risultato);
const b = sistema_lineare({equazioni:"2*a+b=5; a-b=1"});
console.log(b.risultato);
