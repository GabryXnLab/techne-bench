// ok | chiamate: algebra, algebra
const a = algebra({ e: "(1+i)^2", op: "espandi" });
console.log(JSON.stringify(a.risultato));
const b = algebra({ e: "x^2+1", op: "fattorizza", estensione: "i" });
console.log(JSON.stringify(b.risultato));
