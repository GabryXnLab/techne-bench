// ok | chiamate: studia
const st = studia({ f: "x^4-2*x^2" });
console.log("studia:", JSON.stringify(st.risultato).slice(0,4000));
console.log("dati:", JSON.stringify(st.dati).slice(0,3000));
