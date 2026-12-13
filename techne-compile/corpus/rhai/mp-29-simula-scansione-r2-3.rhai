// ok | chiamate: scansione
let c = scansione(#{"modello":"molla","params":#{"k":100,"m":1,"b":0.5,"F0":1},"variabile":"omega","da":1,"a":20,"grandezza":"ampiezza_a_regime","n":200});
let p = c.dati.punti;
let righe = [];
for i in 0..p.len() { righe.push("punto(" + p[i][0] + "," + p[i][1] + ")"); }
print(righe.len());
print(righe[0]);
print(righe[199]);
