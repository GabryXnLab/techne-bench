# ok | chiamate: limite, taylor
a = limite({"f":"sin(x)/x","var":"x","in":"0"})
b = taylor({"f":"sin(x)","var":"x","in":"0","ordine":5})
print(a["risultato"])
print(b["risultato"])
