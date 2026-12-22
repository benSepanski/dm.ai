# Constraint starter catalog

Prefer a tool the target repo already runs; add config, not infrastructure. A small
script in the repo's own `checks/` is the fallback when nothing below fits. Wire
every emitted constraint into whatever the repo's existing test/CI entry point is —
a constraint that only runs when checkpoints is present does not count as emitted.

## Rust

| Need | Tool |
|---|---|
| Ban an API or import pattern | `clippy.toml` `disallowed-methods` / `disallowed-types` |
| Lint policy | `[lints]` in Cargo.toml, `#![deny]` at crate root |
| Dependency bans, licenses, duplicates | `cargo-deny` (`deny.toml`) |
| Crate isolation / layering | a `checks/` test over Cargo.tomls (see this repo's own `checks/`) |
| Perf budget | an asserting test or `criterion` threshold in CI |

## TypeScript / JavaScript

| Need | Tool |
|---|---|
| Ban imports between layers | `eslint` `no-restricted-imports`, or `dependency-cruiser` rules |
| Ban an API | `eslint` `no-restricted-syntax` / `no-restricted-properties` |
| Type discipline | `tsconfig` `strict` family flags |
| Package boundary rules | `dependency-cruiser` config |

## Python

| Need | Tool |
|---|---|
| Ban imports between layers | `import-linter` contracts (`.importlinter`) |
| Ban an API / pattern | `ruff` rules incl. `flake8-tidy-imports` banned-api |
| Type discipline | `mypy`/`pyright` strictness in project config |

## Any repo

| Need | Tool |
|---|---|
| Enforce in CI | a job in the repo's existing CI config running the above |
| File/layout rules, custom invariants | a small standalone test in the repo's `checks/` |
| Perf budget | an asserting test with a stated threshold from the architecture doc |
