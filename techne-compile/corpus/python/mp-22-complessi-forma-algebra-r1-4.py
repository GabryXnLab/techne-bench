# errore runtime: RuntimeError: passo «verifica» sconosciuto (suggerimento: usa uno fra: semplifica, espandi, fattorizza, raccogli, denominatore_comune, riduci, fratti_semplici, trig_semplifica, trig_espandi, trig_ridu | chiamate: algebra, algebra
a = algebra(e="(1+i)^2", op="semplifica", forma="espandi; complessa:cartesiana")
print(a["risultato"])
b = algebra(e="x^2+1", op="fattorizza", estensione="i", forma="verifica")
print(b["risultato"])
c = algebra(e="(x+i)*(x-i)", op="espandi")
print(c["risultato"])
