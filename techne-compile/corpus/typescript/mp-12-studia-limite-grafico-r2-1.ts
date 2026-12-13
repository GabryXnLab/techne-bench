// ok | chiamate: studia, limite, limite, grafico
const s = studia({ f: "x/(x^2+1)" });
console.log(JSON.stringify(s.risultato));
console.log(JSON.stringify(s.dati));
const l1 = limite({ f: "x/(x^2+1)", in: "inf" });
const l2 = limite({ f: "x/(x^2+1)", in: "-inf" });
console.log(l1.risultato, "|", l2.risultato);
const g = grafico({ dsl: "vista: x=-6..6 y=-1..1 griglia\nf(x)=x/(x^2+1)\nA=(1,0.5)\nB=(-1,-0.5)\nmax: y=0.5 tratt\nmin: y=-0.5 tratt" });
console.log(JSON.stringify(g.risultato), JSON.stringify(g.dati));
