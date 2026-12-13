# Contributing to techne

Bug reports and discussion are welcome without any formality. Contributions are accepted under the project's
license (MIT OR Apache-2.0, at your option); no separate agreement is required.

## Workflow

1. Open an issue first for anything larger than a small fix, so we agree on scope.
2. `cargo test --workspace` must pass, and `scripts/verifica-pubblico.sh` must print "nessuna occorrenza".
3. Every logic fix has a test. A benchmark claim needs its command and its numbers (see `BENCH.md`).
4. Small, atomic commits; no unrelated reformatting.
