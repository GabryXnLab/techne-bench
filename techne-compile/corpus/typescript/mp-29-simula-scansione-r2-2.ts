// errore runtime: Error: parametri non fisici: serve da < a (suggerimento: parametri di molla: k, m, x0, v0, b, F0, omega; la grandezza è il nome di un fatto della simulazione (es. ampiezza_a_regime, gittata)) | chiamate: scansione
const sc = scansione({modello:"molla", params:{k:100, m:1, b:0.5, F0:1}, variabile:"omega", grandezza:"ampiezza_a_regime", a:1, da:20, n:200});
console.log(sc.risultato);
const d = sc.dati as any;
console.log(Object.keys(d));
const c = d.curve?.find((x:any)=>x.nome!=="fase");
console.log(JSON.stringify(c).slice(0,600));
