# CLAUDE.md — techne

## Cos'è

Code Mode come libreria (l'agente scrive un programma che chiama gli strumenti in sandbox) più un banco di prova che lo
confronta col tool calling nativo. Workspace Rust; i crate sono duplicati in `athena/libs/techne-*` (non toccare Athena
da qui). `README.md` è in inglese (per un estraneo), `README.it.md` in italiano; i documenti di radice sono per agenti.

## I file tracciati sono pubblici

Il repo è pensato per diventare pubblico (specchio di build-kit, `.github/public-sync/`). Nei file tracciati niente
nomi di macchine, domini, IP di LAN o mesh, email personali, percorsi assoluti della home, segreti. La guardia:

```bash
scripts/verifica-pubblico.sh   # anche in CI; con BUILD_KIT_DIR e PUBLIC_SYNC_PATTERNS_FILE lancia anche lo scanner di build-kit
```

Ciò che serve solo al manutentore (`richieste/`, `jules_agent.yml`) è in `.github/public-sync/exclude`.

## Comandi

```bash
tachys prova                  # giro normale (prova solo ciò che il diff tocca); senza tachys: cargo test --workspace
cargo nextest run --workspace # tutto, senza cache; test d'integrazione: un binario per crate (tests/it/)
cargo run -p techne-bench -- --fake --compiti techne-example/compiti --famiglie X --tutti-gli-split --modi native,code:rhai
cargo run -p techne-bench --features live -- --live ...   # costa: chiave in TECHNE_API_KEY; vedi BENCH.md
```

Il banco `--live` spende denaro vero: non si lancia senza il via del proprietario. Le cifre del README sono di un solo
modello (DeepSeek flash); quelle di AppWorld e `tutor_multipasso` sono dichiarate nel registro di Athena, non rifatte qui.
