# ok | chiamate: incertezza, regime
r1 = incertezza(espressione="R_1*R_2/(R_1+R_2)", op="gum", dati="R_1=1000±50, R_2=2000±100")
print(r1["risultato"])
r2 = regime(op="asintotica", f="R_1*R_2/(R_1+R_2)", regime="R_1>>R_2")
print(r2["risultato"])
