// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('incognite' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 1, position 9) | chiamate: sistema_lineare
let r = sistema_lineare(#{"equazioni": "x+y=5; x-y=1", "incognite": "x, y"});
print(r.risultato);
let v = algebra(#{"e": "(x+y)*(x-y)", "op": "espandi"});
print(v.risultato);
