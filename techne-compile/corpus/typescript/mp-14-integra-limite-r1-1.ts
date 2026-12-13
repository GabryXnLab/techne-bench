// ok | chiamate: integra, limite
const a = integra({ f: "1/x^2", var: "x", da: "1", a: "inf" });
console.log(JSON.stringify(a.risultato));
const b = limite({ f: "-1/x", var: "x", in: "inf" });
console.log(JSON.stringify(b.risultato));
