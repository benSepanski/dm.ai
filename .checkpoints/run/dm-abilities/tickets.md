# DM abilities (8b) — implementation

Approved 2026-12-22, with an explicit "approve and build". Spec and architecture are the
contract. Local commits only until the report is accepted. Ben also asked for an
independent code review before the report.

Design in one paragraph: `types::DmAbility` (no reason field) is what the engine sees.
`engine-core/src/abilities.rs` sums modifiers and collects grants into `AbilityEffects`,
the only thing a ruleset's `derive_sheet` receives, and works out which sheet entries
each contribution touched by re-deriving without it. Reasons live only in the private
stored `AbilityRecord`, the DM-menu view and history.

- [x] 1. Constraints: `checks/abilities.rs` target, required ability argument on every
      sheet-producing operation, exhaustive effect sorting with clippy lint.
- [x] 2. Shared engine: effects, attribution, DM abilities section, moved sheet comparison,
      browser preview message.
- [x] 3. Both rulesets: adjustable values, grants, overlay on a private state copy, floors.
- [x] 4. Schema v8: ability list, tagged history bodies, receipts across both kinds.
- [x] 5. Ability routes; clone, verify, level-up, revision and version flow include them.
- [ ] 6. DM menu page, sheet marks, history rendering.
- [ ] 7. Checks for every constraint row, crash rows, budgets, parity, browser stories.
- [ ] 8. VISION and feature map; rebuild WASM and ui/dist.
- [ ] 9. Independent code review, fixes, report.
