// errore runtime: Error: parametro `/`: Additional properties are not allowed ('a' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: curva
const a = curva({ r: "(cos(t),sin(t))", var: "t", da: "0", a: "2*pi", op: "lunghezza" });
console.log(JSON.stringify(a.risultato));
const b = complessi({ z: "3+4*i", op: "forma" });
console.log(JSON.stringify(b.risultato));
