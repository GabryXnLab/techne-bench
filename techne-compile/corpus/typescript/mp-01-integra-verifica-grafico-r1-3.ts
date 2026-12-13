// ok | chiamate: grafico
const g = grafico({ dsl: "vista: x=-4..4 y=-3..6 griglia\nf(x)=(x-1)*e^x col=blu" });
console.log(JSON.stringify(g.risultato));
