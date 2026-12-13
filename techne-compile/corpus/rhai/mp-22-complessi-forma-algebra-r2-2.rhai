// errore tool: Runtime error: passo «verifica» sconosciuto (suggerimento: usa uno fra: semplifica, espandi, fattorizza, raccogli, denominatore_comune, riduci, fratti_semplici, trig_semplifica, trig_espandi, trig_rid | chiamate: algebra, algebra
let a = algebra(#{"e": "(1+i)^2", "op": "semplifica"});
print(a.risultato);
let b = algebra(#{"e": "x^2+1", "op": "fattorizza", "estensione": "i", "forma": "verifica"});
print(b.risultato);
