// ok | chiamate: vettori, vettori, vettori
for (const op of ["prodotto_vettoriale","norma","angolo"]) {
  const r = vettori({ op, a: "(1,2,3)", b: "(0,1,1)" });
  console.log(op, "=>", r.risultato);
}
