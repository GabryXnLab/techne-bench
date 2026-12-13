// ok | chiamate: numeri, numeri
const a = numeri({op:"frazione_continua", valore:"355/113"});
console.log(JSON.stringify(a));
const b = numeri({op:"approssima_razionale", valore:"3.14159", den_max:"100"});
console.log(JSON.stringify(b));
