# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('a' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: curva
r1 = curva(r="(cos(t),sin(t))", var="t", da="0", a="2*pi", op="lunghezza")
print(r1["risultato"])
r2 = complessi(z="3+4*i", op="forma")
print(r2["risultato"])
