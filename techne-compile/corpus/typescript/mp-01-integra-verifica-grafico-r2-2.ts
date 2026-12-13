// ok | chiamate: grafico
const g = grafico({ dsl: "f(x)=x*e^x\ng(x)=(x-1)*e^x" });
console.log(JSON.stringify(g.risultato));
