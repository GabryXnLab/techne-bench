// ok | chiamate: unita, simula
let u = unita(#{"op":"converti","espressione":"72 km/h","a":"m/s"});
print(u.risultato);
let s = simula(#{"modello":"cinematica","params":#{"v0":20.0,"a":-4.0}});
print(s.risultato);
print(s.dati);
