# ok | chiamate: incertezza, regime
r = incertezza(espressione="R_1*R_2/(R_1+R_2)", op="gum", dati="R_1=1000±50, R_2=2000±100")
print(r["risultato"])
print(r["dati"])
a = regime(op="asintotica", f="R_1*R_2/(R_1+R_2)", regime="R_1>>R_2")
print(a["risultato"])
print(a["dati"])
