# errore runtime: RuntimeError: bersaglio «i^2=-1» sconosciuto nel passo «riscrivi» (suggerimento: usa uno fra: esp, sin, cos, tan, sinhcosh, log, atan, tratti, heaviside) | chiamate: algebra
a = algebra(e="(1+i)^2", op="espandi", forma="riscrivi:i^2=-1")
print(a["risultato"])
b = algebra(e="x^2+1", op="fattorizza", estensione="i", forma="verifica")
print(b["risultato"])
