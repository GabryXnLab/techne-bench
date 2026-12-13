// ok | chiamate: grafico
const g = grafico({ dsl: "vista: x=-5..5 y=-1..1 griglia\nf(x)=x/(x^2+1) col=blu\nA=(1,1/2)\nB=(-1,-1/2)\nas1: y=0 col=arancione tratt" });
console.log(JSON.stringify(g.risultato));
