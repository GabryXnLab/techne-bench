// errore runtime: Error: riga 3, colonna 1: argomenti non validi per «t»: atteso un nome diverso da x, y, t, e, pi (suggerimento: correggi quella riga e richiama grafico con la scena intera) | chiamate: grafico
const g = grafico({ dsl: "vista: x=-1..6 y=-2..8 griglia\nf(x)=x^2-5*x+6\nt(x)=-1/4 col=rosso tratt\nV=(2.5,-0.25)\nA=(2,0)\nB=(3,0)" });
console.log(JSON.stringify(g).slice(0,800));
