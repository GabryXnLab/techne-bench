// errore tool: Runtime error: «cauchy» richiede almeno «y0» = y(x0) (suggerimento: al secondo ordine servono anche «y1» = y'(x0)) (line 1, position 9) | chiamate: edo
let r = edo(#{"equazione": "y'' + 4*y = 0", "funzione": "y", "var": "x", "op": "cauchy", "valori": "1, 0"}); print(r.risultato);
let s = sistema_lineare(#{"equazioni": "2*a + b = 5; a - b = 1", "incognite": "a, b"}); print(s.risultato);
