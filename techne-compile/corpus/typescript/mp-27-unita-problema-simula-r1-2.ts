// errore tool_not_allowed: strumento «leggi_firme» non disponibile in questo ruolo | chiamate: unita, leggi_firme
const u = unita({ op: "converti", espressione: "54 km/h", a: "m/s" });
console.log(JSON.stringify(u.risultato));
const f = leggi_firme("simula");
console.log(JSON.stringify(f).slice(0,3000));
