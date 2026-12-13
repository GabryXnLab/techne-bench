// ok | chiamate: complessi, algebra
const a = complessi({ op: "forma", z: "(1+i)^2" });
console.log(JSON.stringify(a.risultato));
const b = algebra({ e: "x^2+1", op: "fattorizza", estensione: "i" });
console.log(JSON.stringify(b.risultato));
