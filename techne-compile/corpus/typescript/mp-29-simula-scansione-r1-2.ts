// ok | chiamate: scansione
const sc = scansione({modello:"molla", params:{k:100,m:1,b:0.5,F0:1}, variabile:"omega", grandezza:"ampiezza_a_regime", a:20, da:1, n:100});
console.log(sc.risultato);
console.log(JSON.stringify(sc.dati).slice(0,600));
