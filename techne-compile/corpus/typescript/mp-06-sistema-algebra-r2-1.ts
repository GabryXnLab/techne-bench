// errore runtime: Error: parametro `/`: Additional properties are not allowed ('incognite' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: sistema_lineare
const r = sistema_lineare({ equazioni: "x+y=5; x-y=1", incognite: "x, y" });
console.log(JSON.stringify(r.risultato));
const a = algebra({ e: "(x+y)*(x-y)", g: "x^2-y^2", op: "equivalenti" });
console.log(JSON.stringify(a.risultato));
const b = algebra({ e: "(x+y)*(x-y)", op: "espandi" });
console.log(JSON.stringify(b.risultato));
