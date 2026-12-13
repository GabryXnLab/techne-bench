// ok | chiamate: incertezza, incertezza, regime
const g = incertezza({espressione:"R_1*R_2/(R_1+R_2)", op:"gum", dati:"R_1=1000±50, R_2=2000±100"});
console.log("GUM:", g.risultato);
const i = incertezza({espressione:"R_1*R_2/(R_1+R_2)", op:"intervallo", dati:"R_1=[950,1050], R_2=[1900,2100]"});
console.log("INTERV:", i.risultato);
const a = regime({op:"asintotica", f:"R_1*R_2/(R_1+R_2)", regime:"R_1>>R_2", termini:2});
console.log("ASINT:", a.risultato);
