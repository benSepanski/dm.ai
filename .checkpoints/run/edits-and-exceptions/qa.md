# Revision QA matrix

2026-09-08. Automated edge cases below use real local servers with disposable
campaigns. Browser checks use the rebuilt committed bundle. Manual observations
are recorded separately; automated execution is not labeled manual review.

| Situation | Evidence | Status |
|---|---|---|
| Existing schema 1–6, fresh creation, schema 7, unsupported future schema | persistence, no_rewrite_on_load, campaign checks; existing campaign browser flows | Passed in full workspace suite |
| PF2e Fighter 1, Wizard 3, D&D Fighter 3 with fixed/recorded HP | edits, replay, server/WASM parity | Passed focused checks |
| Required narrative name, arbitrary mechanical key, atomic batch | edits narrative batch test for both games | Passed |
| Earlier incomplete level, unchanged baseline, resume/reload, target-level apply | edits and Playwright revision stories | Passed focused API checks |
| Parent choice clears dependent choices; browser and server agree | native and WASM real-server parity for ancestry/background | Passed |
| Reopen earlier level names later choices, retained dice references, canceled history | edits and Playwright D&D story | Passed focused checks |
| SIGKILL during start, confirm, roll, continue, reopen, apply, cancel, details | crash_harness lifecycle rows, each with three interrupt delays | Passed in full workspace suite |
| Directory-open/fsync failure after rename; repeated retry; failing entropy after terminal action | server injected-failure tests | Passed focused checks |
| Two tabs, changed operation payload, stale sessions, removed-decision and terminal retries | edits/API authority/confirm idempotency | Passed focused checks |
| Incomplete workspace under changed pin, cancellation without replay | edits changed-rules restart | Passed |
| Clone playable baseline and independent history, trash entire source | edits and existing clone suite | Passed in full workspace suite |
| Corrupt snapshot/pin/receipt/level marker | persistence and edits corruption fixtures | Passed |
| History >20 entries and >50 operations; stable cursor under new append; ordinary views exclude archive | edits pagination fixture | Passed |
| Keyboard details and revision confirmation, explicit focus | Playwright keyboard-only flow | Passed (all 58 browser stories) |
| 375×812, 768×812, 1440×812 revision layout and existing viewport sweep | Playwright edits and layout stories | Passed (all 58 browser stories) |
| Every level plus final projection with 1,000 roll sets | perf default warm benchmark | Passed; see report for measured budgets |
| ≥5 MiB /100 sessions/1,000 operations, ten warm saves | separate perf benchmark | Passed; see report for measured budgets |

| Overall default Rust execution wall time | Final prebuilt-server workspace run: 256 passed; 91.251 s against <20 s | OPEN; hosted Ubuntu CI not yet run |

## Manual browser observations

- PF2e Sylvenne Wizard 3: reopening level 2 named Fleet, Arcana and the
  level-3 spells; retained level-2 choices stayed selected. The cancel review
  showed the baseline/candidate distinction and actual HP, spell and skill
  explanations. Cancel restored the level-3 playable sheet (24 HP), with
  its canceled record retained.
- A narrative rename then returned to the level-3 sheet with the same build.
  Reload retained the new name and both history entries.
- At 375×812, the initial history table squeezed long values into narrow
  columns. Changed revision comparisons to labeled full-width mobile rows;
  visually rechecked readable before/candidate values without horizontal spill.
- D&D Ysolde Fighter 3: reopening level 2 named the later Champion/fixed-HP
  choices. The working card retained both HP sets (3 rolled, 7 entered), the
  last marked live. Saved references retained labels and faces/origin controls;
  reuse was disabled for occupied or other-level slots with instructions.
- Revision navigation now says Return to sheet, and a complete earlier level
  says ready to continue to the next level instead of ready to finalize.

These manual observations used isolated, generated fixture campaigns through
Codex's browser. Timing/crash/concurrency rows above are automated evidence.


## Prepared human-verification campaigns

Persistent sample data is available at:

- `/Users/bmsepan/src/dm.ai/campaign-verify-edits-8a-pf2e`
- `/Users/bmsepan/src/dm.ai/campaign-verify-edits-8a-dnd5e`

Each directory has an executable `start.sh` launcher using the built server,
absolute campaign/name-pool paths, and a separate preferred port. Launchers were
executed from outside the repository. Both roster and history endpoints loaded;
all referenced UI assets returned HTTP 200. The server verification command
reported 4 PF2e / 3 D&D characters and zero problems. Demonstration histories
and the resumable workspace were created through the real edit API. Exact
copyable launch commands and the character-to-story mapping are in the report.
