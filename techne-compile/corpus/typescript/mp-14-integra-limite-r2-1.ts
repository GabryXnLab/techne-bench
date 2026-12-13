// ok | chiamate: integra, limite, limite
const a = integra({ f: "1/x^2", var: "x", da: "1", a: "inf" });
console.log(JSON.stringify(a.risultato));
const b = limite({ f: "-1/x", var: "x", in: "inf" });
console.log(JSON.stringify(b.risultato));
const c = limite({ f: "-1/x", var: "x", in: "1" });
console.log(JSON.stringify(c.risultato));
