# ok | chiamate: taylor, integra, integra
t = taylor({"f":"e^x","var":"x","in":"0","ordine":2})
print(t["risultato"])
p = integra({"f":"1+x+x^2/2","var":"x","da":"0","a":"1"})
print(p["risultato"])
e = integra({"f":"e^x","var":"x","da":"0","a":"1"})
print(e["risultato"])
