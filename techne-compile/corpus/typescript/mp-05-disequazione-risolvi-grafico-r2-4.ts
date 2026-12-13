// ok | chiamate: grafico
const g = grafico({ dsl: "vista: x=-6..6 y=-6..6 griglia\nf(x)=(x-1)/(x+2)\nA=(1,0)\nx=-2 tratt" });
console.log(JSON.stringify(g.risultato), JSON.stringify(g.dati));
