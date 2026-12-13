# ok | chiamate: simula
s = simula(modello="cinematica", params={"x0":0,"y0":20,"vx0":0,"vy0":0,"ax1":0,"ay1":-9.81,"t1":2.02})
print(s["risultato"])
print(s.get("dati"))
