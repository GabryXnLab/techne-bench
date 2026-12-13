# errore runtime: RuntimeError: parametro `/r`: "r" is a required property (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: curva
a = curva(equazione="(cos(t),sin(t))", var="t", da="0", a="2*pi", op="lunghezza")
print(a["risultato"])
b = complessi(z="3+4*i", op="forma")
print(b["risultato"])
