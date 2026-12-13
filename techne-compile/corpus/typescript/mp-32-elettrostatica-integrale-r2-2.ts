// ok | chiamate: elettrostatica, integra
const a = elettrostatica({ cariche: "1e-9@(0,0)", punto: "(1,0)" });
console.log(JSON.stringify(a.risultato));
const b = integra({ f: "x^2", var: "x", da: "0", a: "1" });
console.log(JSON.stringify(b.risultato));
