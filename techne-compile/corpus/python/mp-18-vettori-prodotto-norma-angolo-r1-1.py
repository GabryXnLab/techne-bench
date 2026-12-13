# errore runtime: RuntimeError: parametro `/a`: value is not of type "string" (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: vettori, vettori, vettori
a="(1,2,3)"; b="(0,1,1)"
for op in ["prodotto_vettoriale","norma","angolo"]:
    if op=="norma":
        r=vettori(op="prodotto_vettoriale",a=a,b=b)
        print(r["risultato"])
        r2=vettori(op="norma",a=str(r["dati"].get("risultato_vettore","")) if False else None)
    print(op, vettori(op=op,a=a,b=b)["risultato"])
