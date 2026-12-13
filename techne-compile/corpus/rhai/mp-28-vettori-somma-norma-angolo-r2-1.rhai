// ok | chiamate: vettori, vettori, vettori
let s = vettori(#{"op":"somma","a":"(3,4)","b":"(1,-2)"});
print(s.risultato);
let n = vettori(#{"op":"norma","a":"(4,2)"});
print(n.risultato);
let an = vettori(#{"op":"angolo","a":"(4,2)","b":"(1,0)"});
print(an.risultato);
