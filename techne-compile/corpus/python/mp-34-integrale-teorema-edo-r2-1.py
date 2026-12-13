# ok | chiamate: integrale_multiplo, teorema, edo
a = integrale_multiplo(dominio="0<=x<=1; 0<=y<=1", f="x*y")
print(a["risultato"])
b = teorema(campo="(0, x*y)", dominio="0<=x<=1; 0<=y<=1", nome="green")
print(b["risultato"])
c = edo(equazione="y' = y", op="risolvi")
print(c["risultato"])
