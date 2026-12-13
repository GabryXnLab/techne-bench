// ok | chiamate: edo, deriva, algebra, algebra
const r = edo({ equazione: "y' + 2*y = 0", op: "cauchy", x0: "0", y0: "3" });
console.log(r.risultato);
const d = deriva({ f: "3*exp(-2*x)", var: "x" });
console.log(d.risultato);
const c = algebra({ e: "3*exp(-2*x)", op: "semplifica" });
console.log(JSON.stringify(c.risultato).slice(0,300));
const chk = algebra({ e: "-6*exp(-2*x) + 2*(3*exp(-2*x))", op: "semplifica" });
console.log(chk.risultato);
