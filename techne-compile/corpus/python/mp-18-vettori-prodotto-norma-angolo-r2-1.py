# errore runtime: RuntimeError: matrice non leggibile: «a×b = (-1» non è un numero razionale (suggerimento: «a» si scrive per righe, per esempio [[1,2],[3,4]]; entrate intere, frazioni 1/2 o decimali) | chiamate: vettori, vettori, vettori
a="(1,2,3)"; b="(0,1,1)"
for op in ["prodotto_vettoriale","norma","angolo"]:
    if op=="norma":
        r=vettori(op="prodotto_vettoriale",a=a,b=b)
        print(r["risultato"])
        r2=vettori(op="norma",a="("+str(r["risultato"]).strip("()")+")")
        print(r2["risultato"])
    else:
        r=vettori(op=op,a=a,b=b)
        print(op, r["risultato"])
