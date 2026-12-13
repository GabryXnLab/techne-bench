// ok | chiamate: integrale_multiplo, teorema, edo
const a = integrale_multiplo({ dominio: "0<=x<=1; 0<=y<=1", f: "x*y" });
console.log("INT:", a.risultato);
const b = teorema({ campo: "(0, x*y)", dominio: "0<=x<=1; 0<=y<=1", nome: "green" });
console.log("GREEN:", b.risultato);
const c = edo({ equazione: "y' = y", op: "risolvi" });
console.log("EDO:", c.risultato);
