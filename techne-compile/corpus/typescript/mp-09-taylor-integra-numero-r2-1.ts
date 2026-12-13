// ok | chiamate: taylor, integra, integra
const t = taylor({ f: "e^x", in: "0", ordine: 2 });
console.log(JSON.stringify(t.risultato));
const i1 = integra({ f: "1+x+x^2/2", var: "x", da: "0", a: "1" });
console.log(JSON.stringify(i1.risultato));
const i2 = integra({ f: "e^x", var: "x", da: "0", a: "1" });
console.log(JSON.stringify(i2.risultato));
