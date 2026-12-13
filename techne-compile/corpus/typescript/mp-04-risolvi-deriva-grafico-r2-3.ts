// errore runtime: Error: parametro `/`: Additional properties are not allowed ('spec' was unexpected) (suggerimento: correggi quel parametro e richiama lo strumento) | chiamate: studia, grafico
const s = studia({ f: "x^2-5*x+6" });
console.log(JSON.stringify(s.risultato).slice(0,2000));
const g = grafico({ spec: "f(x)=x^2-5*x+6\ng(x)=-1/4\npunto(2.5,-0.25)" });
console.log(JSON.stringify(g).slice(0,600));
