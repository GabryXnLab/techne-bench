// ok | chiamate: grafico
const g = grafico({ dsl: "vista: x=-3..3 y=-4..4 griglia\nf(x)=x^3-3*x\nA=(-1,2)\nB=(1,-2)" });
console.log("GRAFICO:", JSON.stringify(g.risultato), JSON.stringify(g.dati));
