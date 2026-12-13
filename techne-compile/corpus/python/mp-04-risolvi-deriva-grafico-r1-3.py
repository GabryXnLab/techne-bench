# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('righe' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: studia, grafico
r3 = studia(f="x^2-5*x+6")
print(r3["risultato"])
g = grafico(righe="f(x)=x^2-5*x+6\ng(x)=-0.25\npunto(2.5,-0.25)")
print(g.get("risultato"))
