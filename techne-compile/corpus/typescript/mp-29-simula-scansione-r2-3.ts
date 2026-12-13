// ok | chiamate: scansione
const sc = scansione({modello:"molla", params:{k:100, m:1, b:0.5, F0:1}, variabile:"omega", grandezza:"ampiezza_a_regime", a:20, da:1, n:200});
console.log(sc.risultato);
const d = sc.dati as any;
console.log(Object.keys(d));
console.log(JSON.stringify(d).slice(0,900));
