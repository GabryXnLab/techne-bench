// errore runtime: Error: parametro `/modello`: "modello" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: simula
const s = simula({ template: "proiettile", parametri: { v0: 15, angolo: 0, h0: 0, b: 0 } });
console.log(JSON.stringify(s).slice(0,800));
