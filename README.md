# Code Mode wins on large results (85-100 % against 5 %) and loses on dependent chains (85-88 % against 100 %)

Reproduce with the live command in [Reproducing the benchmark](#reproducing-the-benchmark) (families B and C, `dev`
split, 3 trials, then `--confronta`). It costs money (about 0.9 USD at listing prices of November 2026), so it was
**not re-run for this README**: the figures are declared in the measurement log of the author's private product repository,
not re-verified here. Details, intervals and the native baseline are below.

# techne

Code Mode as a library, and a benchmark that tells you when not to use it.

Instead of calling tools one per turn (JSON function calling), the agent writes a short program (TypeScript, Python
or Rhai) that calls the tools as functions inside a sandbox. Every inner call goes through a `Gate` that enforces an
allow-list, call caps and "writes become proposals". The library has no client dependency: a project brings only its
own tool catalogue.

What is worth looking at is the **benchmark** (`techne-bench`): deterministic oracles (no LLM judge), a `dev` split
for iterating and a held-out split for deciding, paired comparisons (exact McNemar), and the negative results
reported next to the positive ones.

Built by directing AI coding agents; every claim below is backed by a test or a measurement in this repo (the few
figures that come from a declared source outside it are marked as such). The method and its tools: [turncost](https://github.com/GabryXnLab/turncost).

Developed in a private repository; this mirror receives one commit per sync. The CI workflow in `.github/workflows/ci.yml`
**has never run on GitHub**: the repository was private and the workflow was written for the public mirror. Until it has
run there, treat the green `cargo test --workspace` and the `--fake` replay below, run locally, as the only evidence of a
working build.

## Status

Version 0.1.0, not published on crates.io. The API is not stable. Measured on **one model only**
(`deepseek-v4-flash`, no thinking, temperature 0); the bench is partly synthetic. See [Limits](#limits).

## Quickstart (no API key, no network to any model)

Needs Rust (the toolchain is pinned in `rust-toolchain.toml`; `rustup` picks it up). The first build compiles
QuickJS, Monty and the oxc parser, so allow a few minutes.

```bash
git clone https://github.com/GabryXnLab/techne && cd techne
cargo test --workspace
cargo run -p techne-bench -- --fake --compiti techne-example/compiti --famiglie X --tutti-gli-split --modi native,code:rhai
```

The second command replays the reference solution of two example tasks and exits 0 when both pass their oracles in
both modes (expected: `pass 100%`). It proves that tasks and oracles are consistent; it measures no model.

To use the library from an MCP client, `techne-mcp` loads a `tools.json` and exposes `cerca` (search), `firme`
(signatures) and `esegui` (run):

```bash
cargo run -p techne-mcp -- --tools techne-example/tools.json
```

See `techne-example/README.md` for the client configuration and a three-tool dependent chain.

## When Code Mode, when native tool calling

Measured with `techne-bench` on `deepseek-v4-flash`. Families A-D: 20 tasks each (`dev` split), 3 trials, cap of 12
turns, mechanical grading. Another model, or your own tools, may differ: measure on your own tasks.

**The baseline ("native").** The same tasks, the same backend and the same system prompt, with every tool of the catalogue
exposed as a plain JSON function (name, description, input schema) and no Code Mode tools. The model may issue several
calls per turn and sees each result, shaped to at most 4096 bytes (a truncation marker and the tool's hint when it is
longer; this is what makes family C hard for native). It is not a tuned native agent: no retries beyond the 12-turn
cap, no result paging, no tool-specific prompts. A stronger native setup could close part of the gap on family C.

**How sure are the percentages.** Each cell is 20 tasks x 3 trials = 60 graded runs. 95 % Wilson intervals, computed from
the percentages assuming 60 runs (trials of one task are not independent, so the real intervals are somewhat wider):
5 % is 2-14 %, 85 % is 74-92 %, 88 % is 76-93 %, 100 % is 94-100 %. The 100 % against 85-88 % on family B and the
5 % against 85 % on family C do not overlap; any difference smaller than that, including between Code Mode languages,
is not established.

| Situation | Choice | Evidence |
|---|---|---|
| 2-4 independent tools, small results (families A, D) | native tool calling | same accuracy; Code Mode costs one extra turn to read the signatures |
| Dependent chains (family B) | native | native 100%, Code Mode TypeScript 85-88%: the model chains calls in parallel and sees every result |
| Results too big for the context (family C: 10,000-sample series, matrices) | Code Mode | native 5%, Code Mode 85-100% |
| You don't know in advance | escalation router: native first, Code Mode at the first truncated result | C 98%; A, B, D at native cost |
| Large catalogue (up to 500 tools) | catalogue search (`search:` mode) | prompt 14x shorter than native, 98% |
| Realistic multi-API tasks with state (AppWorld, 20 tasks, 1 trial) | Code Mode with typed stubs | 95% vs 85% native, -21% cost |

Language: TypeScript, or Python with the static check; Rhai collapses on heavy data (C-u 38%) because the model
invents functions it does not have.

Read the AppWorld row with care: 20 tasks and one trial means 19 vs 17 passes, a difference that does not reach
significance. The catalogue was restricted to the apps of each task to bound cost, so the numbers are not comparable
with published AppWorld results.

### Negative results

- **Dependent chains (family B):** native wins, 100% against 85-88%.
- **A real product task:** on `tutor_multipasso` of the author's tutoring product (34 cases, 2-4 tools of a maths
  engine, small results) Code Mode does **not beat native**: native 0.96 pass at 1.17 turns; Code Mode TypeScript
  0.74 at 2.61 turns at first, 0.90 at 1.16 turns (+15% cost) after static checking and stubs. With few tools, small
  results and a native model that already chains, code adds nothing.
- **Self-improvement:** persistent agent-written functions and notes gave no gain on a bench already at ceiling, for
  +50-80% cost per trial. They stay off by default.
- **What did not help:** a result schema inferred from a sample (C-u 98% to 70%); a custom executor for the IR
  instead of QuickJS (7x slower on compute).
- **What did help:** a static check of the program against the signatures before running (-0.22 turns, -10% cost,
  +4 points); typed stubs of the family in the prompt (turns 2.04 to 1.16, for catalogues of about 20 tools or fewer).
  The red results of Code Mode were mostly caused by the surroundings, not the model: it wrote before seeing the
  signatures.

Where the numbers come from: the bench numbers are reproducible with the commands below (not re-run for this README, see the
top of the page); the AppWorld and
`tutor_multipasso` numbers come from the measurement log of the author's private product repository and are
**declared, not re-verified here**.

## Reproducing the benchmark

```bash
# Cost-free reference replay of the generated families, all modes
cargo run -p techne-bench -- --fake

# Live run against any OpenAI-compatible endpoint; the key is read from TECHNE_API_KEY, never printed or written
TECHNE_API_KEY=... cargo run -p techne-bench --features live -- --live \
  --base-url https://api.deepseek.com --modello deepseek-v4-flash \
  --modi native,code:typescript --prove 3 --famiglie A,B,C,D --tag mymodel --uscita rapporto.json

# Paired comparison (exact McNemar, 95% CI) on the saved report
cargo run -p techne-bench -- --confronta native,code:typescript --rapporto rapporto.json
```

Cost: the baseline above (families A-D, `dev`, native and Code Mode TypeScript, 3 trials) consumes about 5.9 M input
and 0.11 M output tokens per model; the original DeepSeek run of those two modes cost about 0.9 USD (declared in the author's log, listing of
November 2026). Multiply the token counts by your provider's listing. `BENCH.md` describes how to write tasks and register a measurement. The `hidden` split is
hidden from the improvement tooling, not secret: the tasks are in this repository, so for a real decision write your
own.

## Crates

| Crate | What it does |
|---|---|
| `techne-core` | `ToolSpec` (tool, effect, schema), `Gate`, `Policy`, `Limits`, provenance of numbers, executor contract. No I/O |
| `techne-sigs` | per-language signatures (TS, Python, Rhai) and a one-line index per tool |
| `techne-compile` | compiles the TS/Python subset to an IR: check against signatures, semantic diff, provenance |
| `techne-rt-rhai`, `-ts`, `-py` | executors (Rhai; oxc + QuickJS; Monty) |
| `techne-mcp` | stdio MCP server: loads a `tools.json`, offers `cerca`, `firme`, `esegui` to any client; with `--lavori <dir>` also long-running jobs (`avvia`, `stato`, `interrompi`, `elenca`) |
| `techne-bench` | benchmark with deterministic oracles, `dev`/held-out split, paired comparisons |
| `techne-example/` | minimal project data (not a crate): 3 dependent tools, MCP config, one bench family (`--fake`) |

## Limits

- **One model measured.** Everything above is `deepseek-v4-flash`. Other models are untested.
- **Partly synthetic bench.** The families are generated or hand-written; AppWorld is the only external check and is
  not comparable with published numbers. With 20 tasks x 3 trials only large differences are visible; close modes
  cannot be ranked.
- **The sandbox is in-process, not a VM.** A bug in the engine (QuickJS, Monty) affects the whole process; the stop is
  sampled and does not interrupt a tool already running. techne does not recognise hostile instructions in results.
  Read `techne-core/THREAT-MODEL.md` and `RISCHI.md`.
- **Language subset.** Programs outside the supported TS/Python subset are rejected before any call and must go back
  to the model with the reason.

## Documentation

The in-depth documents are written for AI agents and are in Italian: `CHECKLIST.md` (10-point adoption checklist),
`TOOLS-GUIDE.md` (writing tools), `MCP-MAPPING.md` (MCP annotations, effects, trust), `BENCH.md` (measuring),
`RISCHI.md` (risks), `techne-core/THREAT-MODEL.md`. An Italian README is in `README.it.md`.

## License

MIT OR Apache-2.0, at your option (`LICENSE-MIT`, `LICENSE-APACHE`).
