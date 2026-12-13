// errore runtime: Error: riga 3, colonna 1: comando sconosciuto «(1,0.5) B=(-1,-0.5)» (per un numero variabile usa A=slider(min, max, passo)) (suggerimento: correggi quella riga e richiama grafico con la scena intera) | chiamate: studia, limite, limite, grafico
const s = studia({ f: "x/(x^2+1)" });
console.log(JSON.stringify(s.risultato));
console.log(JSON.stringify(s.dati).slice(0,2000));
const l1 = limite({ f: "x/(x^2+1)", in: "inf" });
const l2 = limite({ f: "x/(x^2+1)", in: "-inf" });
console.log(JSON.stringify(l1.risultato), JSON.stringify(l2.risultato));
const g = grafico({ dsl: "vista: x=-6..6 y=-1..1 griglia\nf(x)=x/(x^2+1) col=blu\nA=(1,0.5) B=(-1,-0.5)" });
console.log(JSON.stringify(g.risultato));
