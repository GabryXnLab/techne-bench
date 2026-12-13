// ok | chiamate: grafico
const g = grafico({ dsl: "vista: x=-1..6 y=-3..8 griglia\nf(x)=x^2-5*x+6\ng(x)=2*x-6.25 col=rosso\nP=(2.5,-0.25)" });
console.log(JSON.stringify(g.risultato));
console.log(JSON.stringify(g.dati));
