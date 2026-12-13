# ok | chiamate: inerzia, unita
r = inerzia(forma="disco", m=2, r=0.5, d=0.3)
print(r["risultato"])
print(r["dati"])
u = unita(op="converti", espressione=f"{r['dati'].get('I')} kg*m^2", a="g*cm^2") if isinstance(r.get("dati"), dict) else None
print(u)
