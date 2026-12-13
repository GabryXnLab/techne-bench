// ok | chiamate: integra, deriva
const r = integra({ f: "x*e^x", var: "x", costante: true });
console.log(JSON.stringify(r.risultato));
const d = deriva({ f: "x*e^x", var: "x" });
console.log(JSON.stringify(d.risultato));
