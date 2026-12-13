// ok | chiamate: scansione
let r = scansione(#{"modello":"molla","params":#{"k":100,"m":1,"b":0.5,"F0":1},"variabile":"omega","da":1,"a":20,"grandezza":"ampiezza_a_regime","n":200});
let p = r.dati.punti;
print(p[0]);
print(p[100]);
print(p[199]);
print(r.dati.picco);
print(r.dati.larghezza);
print(r.dati.qualita);
