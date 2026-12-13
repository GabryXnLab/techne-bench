// ok | chiamate: algebra, complessi
const a = algebra({ e: "x^3-8", op: "fattorizza" });
console.log(a.risultato);
const c = complessi({ z: "8", op: "radici", n: 3 });
console.log(JSON.stringify(c.risultato));
