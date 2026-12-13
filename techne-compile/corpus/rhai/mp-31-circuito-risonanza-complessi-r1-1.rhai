// ok | chiamate: circuito, circuito
let a = circuito(#{"op":"continua","rete":"V1 1 0 12; R1 1 2 1k; R2 2 0 2k"});
print(a.risultato);
let b = circuito(#{"op":"risonanza","topologia":"serie","L":0.01,"C":1e-4,"R":10});
print(b.risultato);
