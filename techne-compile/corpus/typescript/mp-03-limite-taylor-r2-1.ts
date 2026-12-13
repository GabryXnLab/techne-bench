// ok | chiamate: limite, taylor
const a = limite({ f: "sin(x)/x", var: "x", in: "0" });
console.log(JSON.stringify(a.risultato));
const b = taylor({ f: "sin(x)", var: "x", in: "0", ordine: 5 });
console.log(JSON.stringify(b.risultato));
