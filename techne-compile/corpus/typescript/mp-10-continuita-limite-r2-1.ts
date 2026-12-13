// ok | chiamate: continuita, limite
const a = continuita({ f: "sin(x)/x", punto: "0" });
console.log(JSON.stringify(a.risultato));
const b = limite({ f: "1/x", var: "x", in: "0", lato: "+" });
console.log(JSON.stringify(b.risultato));
