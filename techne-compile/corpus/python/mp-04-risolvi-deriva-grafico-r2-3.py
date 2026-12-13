# errore runtime: RuntimeError: parametro `/`: Additional properties are not allowed ('scena' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: studia, grafico
s = studia(f="x^2-5*x+6")
print(s["risultato"])
g = grafico(scena="f(x)=x^2-5*x+6\ng(x)=-0.25\npunto(2.5,-0.25)")
print(g.get("risultato"), g.get("dati"))
