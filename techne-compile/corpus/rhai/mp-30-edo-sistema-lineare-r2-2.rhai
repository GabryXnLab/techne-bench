// errore tool: Runtime error: parametro `/`: Additional properties are not allowed ('incognite' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) (line 2, position 9) | chiamate: edo, sistema_lineare
let r = edo(#{"equazione": "y'' + 4*y = 0", "funzione": "y", "var": "x", "op": "cauchy", "x0": "0", "y0": "1", "y1": "0"}); print(r.risultato);
let s = sistema_lineare(#{"equazioni": "2*a + b = 5; a - b = 1", "incognite": "a, b"}); print(s.risultato);
