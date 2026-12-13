// ok | chiamate: simula
try {
  const s = simula({ template: "moto", parametri: { v0: 15, a: -3, T: 5 } });
  console.log(JSON.stringify(s.risultato));
  console.log(JSON.stringify(s.dati));
} catch (e) { console.log(String(e)); }
