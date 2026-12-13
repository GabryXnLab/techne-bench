// ok | chiamate: circuito, circuito
const a = circuito({ op: "continua", rete: "V1 1 0 12; R1 1 2 1k; R2 2 0 2k" });
console.log(a.risultato);
const b = circuito({ op: "risonanza", topologia: "serie", R: 10, L: 0.01, C: 1e-4 });
console.log(b.risultato);
