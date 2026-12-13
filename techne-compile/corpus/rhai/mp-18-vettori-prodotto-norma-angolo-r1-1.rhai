// ok | chiamate: vettori, vettori, vettori, vettori, vettori
let pv = vettori(#{"op":"prodotto_vettoriale","a":"(1,2,3)","b":"(0,1,1)"});
print(pv.risultato);
let n = vettori(#{"op":"norma","a":"(1,2,3)"});
print(n.risultato);
let nb = vettori(#{"op":"norma","a":"(0,1,1)"});
print(nb.risultato);
let ang = vettori(#{"op":"angolo","a":"(1,2,3)","b":"(0,1,1)"});
print(ang.risultato);
let ps = vettori(#{"op":"prodotto_scalare","a":"(1,2,3)","b":"(0,1,1)"});
print(ps.risultato);
