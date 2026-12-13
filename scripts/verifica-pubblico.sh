#!/usr/bin/env bash
# Guardia: i file tracciati di questo repo sono pubblici. Cerca percorsi di macchina, IP privati, email e
# chiavi note nei file tracciati (esclusi quelli di .github/public-sync/exclude). Stampa solo file:riga, mai il
# testo trovato; esce con 1 se trova qualcosa.
# Facoltativo, per i modelli personali che non stanno in nessun repo: con BUILD_KIT_DIR (checkout di build-kit)
# e PUBLIC_SYNC_PATTERNS_FILE lancia anche lo scanner di build-kit sull'albero di HEAD.
set -euo pipefail
cd "$(dirname "$0")/.."

EXCL=(':!.github/public-sync' ':!.github/workflows/public-sync.yml' ':!.github/workflows/jules_agent.yml'
      ':!richieste' ':!scripts/verifica-pubblico.sh' ':!Cargo.lock')
GENERIC='(/home/[a-z][a-z0-9_-]*/|~/repos/|(^|[^0-9.])(10\.[0-9]{1,3}|192\.168|172\.(1[6-9]|2[0-9]|3[01])|100\.(6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7]))\.[0-9]{1,3}\.[0-9]{1,3}|[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[a-z]{2,}|-----BEGIN [A-Z ]*PRIVATE KEY|AKIA[0-9A-Z]{16}|gh[pousr]_[A-Za-z0-9]{36}|sk-[A-Za-z0-9_-]{32,})'
OK_EMAIL='(@example\.(com|org|invalid)|@users\.noreply\.github\.com|@x\.com)'

hits=$(git grep -nIE -e "$GENERIC" -- . "${EXCL[@]}" | grep -vE "$OK_EMAIL" | cut -d: -f1,2 || true)
if [ -n "$hits" ]; then echo "$hits"; echo "verifica-pubblico: occorrenze sopra (file:riga)" >&2; exit 1; fi

if [ -n "${BUILD_KIT_DIR:-}" ] && [ -n "${PUBLIC_SYNC_PATTERNS_FILE:-}" ]; then
  tree=$(git write-tree 2>/dev/null || git rev-parse 'HEAD^{tree}')
  out=$(python3 "$BUILD_KIT_DIR/public-sync/sync.py" scan "$tree" --extra-patterns "$PUBLIC_SYNC_PATTERNS_FILE" || true)
  out=$(printf '%s\n' "$out" | grep -E '^\| `' | grep -vE '^\| `(\.github/public-sync/|\.github/workflows/jules_agent.yml|richieste/|scripts/verifica-pubblico.sh)' || true)
  if [ -n "$out" ]; then echo "$out"; echo "verifica-pubblico: scanner di build-kit" >&2; exit 1; fi
fi
echo "verifica-pubblico: nessuna occorrenza"
