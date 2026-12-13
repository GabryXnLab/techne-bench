// errore runtime: Error: parametro `/op`: value is not one of "somma", "differenza" or 15 other candidates (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: vettori
const r = vettori({ a: "(1,2,3)", b: "(0,1,1)", op: "tutto" });
console.log(JSON.stringify(r, null, 1).slice(0, 3000));
