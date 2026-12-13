// ok | chiamate: circuito, circuito
const a = circuito({ rete: "V1 1 0 12; R1 1 2 1k; R2 2 0 2k", op: "continua" });
console.log(JSON.stringify(a.risultato).slice(0,1500));
const b = circuito({ rete: "V1 1 0 1; R1 1 2 1; L1 2 3 0.01; C1 3 0 1e-4", op: "risonanza" });
console.log(JSON.stringify(b.risultato).slice(0,1500));
