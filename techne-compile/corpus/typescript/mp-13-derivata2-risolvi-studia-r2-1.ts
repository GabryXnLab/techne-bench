// ok | chiamate: deriva, deriva, risolvi, studia
const d1 = deriva({ f: "x^4-2*x^2", var: "x", n: 1 });
const d2 = deriva({ f: "x^4-2*x^2", var: "x", n: 2 });
const r = risolvi({ eq: "6*x^2-4=0", var: "x" });
const s = studia({ f: "x^4-2*x^2" });
console.log("D1:", d1.risultato);
console.log("D2:", d2.risultato);
console.log("FPP:", r.risultato);
console.log("STUDIA:", s.risultato);
console.log("DATI:", JSON.stringify(s.dati).slice(0,3000));
