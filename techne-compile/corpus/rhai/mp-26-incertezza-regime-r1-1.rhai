// ok | chiamate: incertezza, regime
let a = incertezza(#{"espressione": "R_1*R_2/(R_1+R_2)", "op": "gum", "dati": "R_1=1000±50, R_2=2000±100"});
print(a.risultato);
let b = regime(#{"op": "asintotica", "f": "R_1*R_2/(R_1+R_2)", "regime": "R_1>>R_2", "termini": 2});
print(b.risultato);
