// errore runtime: Error: parametro `/`: Additional properties are not allowed ('formula' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: incertezza, regime
const a = incertezza({ espressione: "R_1*R_2/(R_1+R_2)", op: "gum", dati: "R_1=1000±50, R_2=2000±100" });
console.log(JSON.stringify(a, null, 1));
const b = regime({ formula: "R_1*R_2/(R_1+R_2)", variabili: "R_1, R_2", tipo: "asintotica", limite: "R_1>>R_2" });
console.log(JSON.stringify(b, null, 1));
