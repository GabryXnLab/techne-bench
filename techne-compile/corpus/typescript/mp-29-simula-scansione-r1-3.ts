// errore runtime: Error: parametro `/`: Additional properties are not allowed ('scena' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: scansione, grafico
const sc = scansione({modello:"molla", params:{k:100,m:1,b:0.5,F0:1}, variabile:"omega", grandezza:"ampiezza_a_regime", a:20, da:1, n:100});
const pts = (sc.dati as any).punti as number[][];
const righe = pts.map(p=>`(${p[0].toFixed(3)},${p[1].toFixed(5)})`).join(" ");
console.log(righe.length);
const g = grafico({scena: "omega (rad/s) -> ampiezza (m)\n" + "punti " + righe});
console.log(JSON.stringify(g).slice(0,400));
