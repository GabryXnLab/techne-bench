// ok | chiamate: studia
const s = studia({ f: "x^3-3*x" });
console.log("STUDIO:", JSON.stringify(s.risultato));
console.log("DATI:", JSON.stringify(s.dati).slice(0,2500));
