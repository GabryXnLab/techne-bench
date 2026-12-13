// ok | chiamate: simula, scansione
let s = simula(#{"modello":"molla","params":#{"k":100,"m":1,"x0":0.1}});
print(s.risultato);
print(s.dati);
let r = scansione(#{"modello":"molla","params":#{"k":100,"m":1,"b":0.5,"F0":1},"variabile":"omega","da":1,"a":20,"grandezza":"ampiezza_a_regime","n":200});
print(r.risultato);
print(r.dati);
