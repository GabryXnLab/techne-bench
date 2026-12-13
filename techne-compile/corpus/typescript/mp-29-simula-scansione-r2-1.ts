// errore runtime: Error: parametri non fisici: serve da < a (suggerimento: parametri di molla: k, m, x0, v0, b, F0, omega; la grandezza è il nome di un fatto della simulazione (es. ampiezza_a_regime, gittata)) | chiamate: simula, scansione
const s = simula({modello:"molla", params:{k:100, m:1, x0:0.1}});
console.log(s.risultato);
console.log(JSON.stringify(s.dati).slice(0,800));
const sc = scansione({modello:"molla", params:{k:100, m:1, b:0.5, F0:1}, variabile:"omega", grandezza:"ampiezza_a_regime", a:1, da:20, n:200});
console.log(sc.risultato);
console.log(JSON.stringify(sc.dati).slice(0,1200));
