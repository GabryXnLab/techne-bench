// errore runtime: Error: parametro `/`: Additional properties are not allowed ('max_denominatore' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: numeri, numeri
const a = numeri({ valore: "355/113", op: "frazione_continua" });
console.log(JSON.stringify(a));
const b = numeri({ valore: "3.14159", op: "approssimazione_razionale", max_denominatore: 100 });
console.log(JSON.stringify(b));
