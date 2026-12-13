// ok | chiamate: grafico
const g = grafico({ dsl: "vista: x=-6..6 y=-2..6 griglia\nf(x)=ln(x^2+1)" });
console.log(JSON.stringify(g.risultato));
