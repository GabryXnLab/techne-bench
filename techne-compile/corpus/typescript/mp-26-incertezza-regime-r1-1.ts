// errore runtime: Error: parametro `/op`: "op" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: incertezza
const a = incertezza({ formula: "R_1*R_2/(R_1+R_2)", variabili: "R_1=1000±50, R_2=2000±100" });
console.log(JSON.stringify(a, null, 1));
const b = regime({ formula: "R_1*R_2/(R_1+R_2)", variabili: "R_1, R_2", tipo: "asintotica", limite: "R_1>>R_2" });
console.log(JSON.stringify(b, null, 1));
