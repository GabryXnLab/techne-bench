# ok | chiamate: simula
s = simula(modello="cinematica", params={"x0":0,"y0":20,"vx0":0,"vy0":0,"ax1":0,"ay1":-9.81,"t1":2.02,"ax2":0,"ay2":0,"t2":0.01,"ax3":0,"ay3":0})
print(s["risultato"])
print(s["dati"])
