// ok | chiamate: regime
const b = regime({ op: "asintotica", f: "R_1*R_2/(R_1+R_2)", regime: "R_1>>R_2" });
console.log(JSON.stringify(b, null, 1));
