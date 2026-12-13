// ok | chiamate: grafico
const g = grafico({ dsl: "vista: x=-6..6 y=-1..4 griglia\nf(x)=ln(x^2+1)" });
console.log(JSON.stringify(g.risultato));
