// ok | chiamate: sistema_lineare, algebra, algebra
const r = sistema_lineare({ equazioni: "x+y=5; x-y=1" });
console.log(JSON.stringify(r.risultato));
const a = algebra({ e: "(x+y)*(x-y)", g: "x^2-y^2", op: "equivalenti" });
console.log(JSON.stringify(a.risultato));
const b = algebra({ e: "(x+y)*(x-y)", op: "espandi" });
console.log(JSON.stringify(b.risultato));
