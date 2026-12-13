// ok | chiamate: edo, deriva, algebra
const r = edo({ equazione: "y' + 2*y = 0", op: "cauchy", x0: "0", y0: "3" });
console.log(JSON.stringify(r, null, 1).slice(0, 2500));
const d = deriva({ f: "3*exp(-2*x)", var: "x" });
console.log(d.risultato);
const c = algebra({ e: "3*exp(-2*x)", g: "y", op: "semplifica" }).risultato;
console.log(c);
