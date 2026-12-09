# Changelog

All notable changes to this project are documented in this file.
The format follows Keep a Changelog and the project uses Semantic Versioning.

## [0.2.0] - 2026-12-09

### Added

- `sipl term --steps` prints every applied `NS_*` rule from program to semantic term (SEM-01)

## [0.1.0] - 2026-12-09

### Added

- Lexer, typed AST with source spans and recursive-descent parser for the course BNF (CORE-02)
- EBNF grammar with valid and invalid sample programs (CORE-01)
- Interpreter with runtime diagnostics and a step limit (CORE-03)
- Execution events and trace (CORE-04)
- `sipl` CLI: `parse`, `check`, `run`, `trace`, `tree`, `term`, JSON output and stable exit codes (CORE-05)
- Derivation tree as text, JSON and Graphviz DOT (VIS-01)
- Semantic terms in course notation (SEM-01)
- CI with formatting, lints, tests, MSRV check and coverage gate (REL-01)
- Release workflow that publishes binaries for Linux, macOS and Windows (REL-02)
