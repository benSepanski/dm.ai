# Both Fighters to level 20 — implementation

Approved 2026-12-22 with an explicit "approve and build". Spec and architecture are the
contract. Local commits only until the report is accepted. An independent code review runs
before the report. Never `git add -A`: `campaign*` and `app-data` hold live data.

Rust builds here need `export CFLAGS="-isysroot $(xcrun --show-sdk-path)"`. Any rules, engine or
UI change means rebuilding `ui/src/engine/pkg` and `ui/dist`.

- [x] 1. Constraints: save old characters from the current release (before any rule change);
      `checks/leveling.rs` target; per-class caps; level-literal scan.
- [x] 2. One door for eligibility: adding a choice refuses what its card shows unavailable;
      replay never judges eligibility; closed prerequisite kinds.
- [x] 3. Follow-up choices per feat holder; "Unfinished from earlier levels"; choices earned
      after creation (skills, languages, replacements).
- [x] 4. Rules review and corrections name and tolerate old picks, missing and unused answers.
- [x] 5. Pathfinder Fighter table to 20 with the feats already shipped.
- [x] 6. D&D Fighter and Champion to 20, score increases, Epic Boons.
- [x] 7. Recheck shipped content for changes by level 20; reference checker to all levels.
- [x] 8. Pathfinder feats, level by level.
- [x] 9. Next-level offer; list order; browser walkthroughs.
- [x] 10. Hand-checked characters at 5, 10, 15, 20; budgets; parity; crash, clone, DM abilities.
- [ ] 11. VISION and feature map; rebuild WASM and dist; full checks.
- [ ] 12. Independent code review, fixes, report.
