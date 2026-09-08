# Edits and exceptions 8a — implementation

Approved 2026-09-08. Scope: narrative saves, staged finalized-build revisions,
recorded-dice reuse, immutable history. Spec/architecture are the contract.
plate_layout: single. Local checkpoint commits only until report acceptance.

- [x] 1. Emit constraints: checks/edits.rs target, existing layering/schema/CI gates, separate archive performance check.
- [x] 2. Pure level partitions, per-level validation, exact edit previews, narrative allowlists and WASM parity.
- [x] 3. Schema v7 workspace/history, canonical receipts, save uncertainty, validation and migration fixtures.
- [x] 4. Revision/details/history APIs, dice reuse, stale guards and existing-route isolation.
- [x] 5. Baseline sheet, reusable wizard mode, details/history UI and mobile/browser stories.
- [ ] 6. Lifecycle/version/crash/retry/performance coverage, full gates, generated WASM/UI rebuild.
  Functional checks, all new performance budgets, generated assets and browser tests pass.
  OPEN: overall Rust suite <20 s wall-time gate; final local run 91.251 s.
  Keep the Ubuntu CI threshold intact; hosted CI/publication awaits report acceptance.
- [x] 7. Review implementation, resolve code findings, commit the report and present
  the result with the remaining timing-verification gate explicitly open.
