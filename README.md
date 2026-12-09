# sipl-interpreter

[![CI](https://github.com/zahorodnyi/sipl-interpreter/actions/workflows/ci.yml/badge.svg)](https://github.com/zahorodnyi/sipl-interpreter/actions/workflows/ci.yml)

Parser, interpreter, derivation tree and semantic terms for SIPL, the language of the "Theory of Programming" course.

- `crates/sipl-core`: library with all language logic
- `crates/sipl-cli`: the `sipl` command, a thin client of the library
- `grammar/sipl.ebnf`: the grammar, with valid and invalid sample programs
- `examples/`: example programs

## Build

Requires Rust 1.85 or newer.

```bash
cargo build --release
cargo test --workspace
cargo install --path crates/sipl-cli
```

## Usage

```bash
sipl check examples/power.sipl
sipl run   examples/power.sipl X=5 Y=2
sipl trace examples/power.sipl X=5 Y=2
sipl tree  examples/power.sipl
sipl tree  examples/power.sipl --dot | dot -Tsvg > tree.svg
sipl term  examples/power.sipl
sipl term  examples/power.sipl --steps
sipl parse examples/power.sipl
```

Every command accepts `--json` and prints one JSON object: `{"ok": true, ...}` or `{"ok": false, "error": {...}}`.
Invalid arguments (exit code 2) are reported as plain text.

| Command | Fields on success |
|---------|-------------------|
| `parse` | `program`: AST with `span` (`start`, `end` byte offsets) on every node |
| `check` | none |
| `run` | `state`: variable to value |
| `trace` | `events`, `state` |
| `tree` | `tree`: nodes with `label`, `rule`, `span`, `children` |
| `term` | `notation`: course notation, `term`: term structure, `steps` with `--steps`: applied `NS_*` rules |

An error has `kind` (`syntax`, `runtime`, `io`) and `message`, plus `span`, `line` and `column` when it points into the source.
`trace` keeps `events` on a runtime error. Each event has an `event` field: `BeforeStatement` and `AfterStatement` with `span`,
`VariableChanged` with `name`, `old`, `new`, `span`, `ConditionEvaluated` with `span`, `value`, and `Finished` with `state`.
`run` and `trace` take initial values as `VAR=VALUE` and accept `--max-steps N`.

| Exit code | Meaning |
|----------:|---------|
| 0 | success |
| 1 | syntax error |
| 2 | invalid arguments |
| 3 | runtime error (undefined variable, overflow, step limit) |
| 4 | file cannot be read |

## Limitations

- Integers are 64-bit; overflow is reported as a runtime error.
- Only the operators of the course BNF are supported (no `div`, `mod`, `<`, `and`).
- Execution stops after `--max-steps` statements (default 1,000,000).
- SVG output needs Graphviz: `sipl tree` produces DOT only.

## Tasks

| ID | Task | Points |
|----|------|-------:|
| CORE-01 | Formal grammar | 0.5 |
| CORE-02 | Parser and typed AST with source spans | 1.5 |
| CORE-03 | Interpreter with step limit | 2.0 |
| CORE-04 | Execution events and trace | 1.0 |
| CORE-05 | CLI with JSON output | 1.0 |
| VIS-01 | Derivation tree (text, JSON, DOT) | 1.5 |
| SEM-01 | Semantic term | 2.0 |
| REL-01 | CI | 0.5 |
| REL-02 | Releases and changelog | 0.5 |
| | **Total points** | **10.5** |
