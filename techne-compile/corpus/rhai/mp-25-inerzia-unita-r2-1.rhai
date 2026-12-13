// ok | chiamate: inerzia, unita
let r = inerzia(#{"forma":"disco","m":2,"r":0.5,"d":0.3});
print(r.risultato);
print(r.dati);
let u = unita(#{"op":"converti","espressione":`${r.dati.I} kg*m^2`,"a":"g*cm^2"});
print(u.risultato);
print(u.dati);
