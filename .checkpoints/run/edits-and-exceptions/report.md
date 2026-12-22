# Character corrections and revision history — report

Checkpoint: `edits-and-exceptions` (8a) · Branch: `checkpoint/edits-and-exceptions`

Status: **accepted 2026-12-22**. The full-suite time limit is enforced by hosted CI
on the pull request; see the verification caveat below.

## What changed and why

Finalized characters can now be corrected without replacing their playable build
with an incomplete draft. **Edit details** saves narrative fields atomically.
**Edit creation / Edit level** opens a separate working revision, reuses the
wizard, and preserves the baseline until the original level is complete and
**Apply changes** is confirmed with a reason.

Reopening an earlier level previews the later choices that leave the working
build. Changing a choice uses the engine's actual dependency cascade. Every
level must independently validate before continuing or applying. Previously
recorded dice can be reused by reference; removed choices, intermediate rolls,
and canceled work remain in paginated history with their saved descriptions,
original inputs, origins and sheet comparisons.

The workspace, baseline, history and operation receipts live in one schema-7
character document and share the existing atomic save. A stale tab stops with
the current state. A retry of the same saved operation acknowledges its receipt,
even after clearing, applying, canceling or starting another session, without
redrawing dice. Post-rename sync failures remain explicitly uncertain until a
retry successfully reconciles durability.

This delivers correction/audit slice 8a. DM exceptions, ownership, trust modes,
approval requests and retraining costs remain the later roadmap work described
in the approved spec. History begins here; older discarded decisions cannot be
recovered. Reopening an early level deliberately requires later choices to be
reconfirmed, even when a person believes they remain legal.

## How to verify

Both verification campaigns are already present on this machine, populated
with sample characters, and checked with the server's verification command.
The launchers use the already-built server and absolute data/name-pool paths;
no build, directory creation, or fixture setup is required. Run either command
from any terminal directory, or run both in separate terminals. Open the address
printed by each server (normally ports 8081 and 8082; a busy port advances to the
next available one).

**Pathfinder 2e campaign:**

```sh
/Users/bmsepan/src/dm.ai/campaign-verify-edits-8a-pf2e/start.sh
```

**D&D campaign:**

```sh
/Users/bmsepan/src/dm.ai/campaign-verify-edits-8a-dnd5e/start.sh
```

| Campaign | Prepared characters | What to verify |
|---|---|---|
| Pathfinder 2e | Torvald (Fighter 1), Sylvenne (Wizard 3) | Start a fresh narrative or build correction; use Sylvenne for earlier-level reopening. |
| Pathfinder 2e | Sylvenne (resume example) | Already has a level-2 working revision over a playable level-3 baseline; resume/reload immediately. |
| Pathfinder 2e | Torvald (history example) | Already has a narrative save, an applied correction with a reason, and a canceled session. |
| D&D | Brannock (Fighter 3), Ysolde (Fighter 3) | Fresh corrections; Ysolde has recorded ability-score and HP rolls ready to inspect/reuse. |
| D&D | Ysolde (history example) | Already has a canceled revision containing an additional app-rolled HP record. |

Changes you make persist in these dedicated sample campaign directories.
History examples are ready now, so step 6 does not depend on completing the
other walkthroughs. Setup verification found four Pathfinder characters and
three D&D characters, with zero problems; both launchers, roster/history routes,
and the served UI assets were checked successfully.

1. **Correct a name.** Open a finalized character, choose Edit character → Edit
   details, change its name/notes and save. It returns to the playable sheet at
   the same level. Confirm the wording feels like a correction, not DM approval.
2. **Inspect an earlier-level correction.** On a level-3 character choose Edit
   level 2. Before continuing, read the named level-3 removals. Confirm this
   conservative reselection cost is acceptable. Reopen, change one choice and
   inspect its dependent-choice preview and checklist.
3. **Leave and resume.** Return to the playable sheet; it should still show the
   original level-3 build and a revision banner. Reload and resume. Confirmed
   working choices should still be present, while the baseline stays unchanged.
4. **Finish or cancel.** Complete each working level and continue to the original
   level. Review the changes, read the old/candidate values and explanations,
   enter a correction reason, and apply. Alternatively cancel: the baseline
   remains playable and the confirmed work becomes a canceled history entry.
5. **Inspect recorded dice.** On a D&D character with prior rolls, expand Previous
   choices and recorded dice. Read the stored faces and origins. Reuse requires
   the same slot in the reopened level and an empty destination; it should not
   look like rolling again. Cancel afterward and inspect the preserved evidence.
6. **Read history on a phone.** Open Change history, choose an applied/canceled
   entry, inspect changes and its confirmed operations, and expand the raw dice
   evidence if useful. At phone width, before/candidate values appear on labeled
   full-width lines. Check that the distinction is clear without prior context.

The reproducible edge-case matrix and manual observations are in [qa.md](qa.md).

## Constraints now enforced

| Architecture constraint | Implementation and executable evidence |
|---|---|
| Core stays game/IO/time/entropy-free; UI rules-blind; storage private | Existing `checks/crate_layering.rs`, compiler visibility, Clippy and ESLint scan new code; the server tests select games through `shipped_rulesets`, with literal inputs in fixtures. |
| Schema exclusivity, snapshot/receipt integrity, old reads and future refusal | Private `persistence/revisions.rs` and `storage.rs`; `checks/persistence.rs`, `no_rewrite_on_load.rs`, `campaign.rs`, `edits.rs`. Active snapshots must match the playable document; current-pin level markers are checked before edits and by `verify`. |
| Independent level validation, fixed target, prefix guards, exact cascade | Shared `engine-core/revision.rs`; `checks/edits.rs` exercises native/server preview and clear equality, missing creation requirements and complete rebuilding. `checks/replay.rs` includes a shared PF2e Wizard-3 fixture. |
| Atomic narrative allowlist and required name | Both-game narrative batch tests in `checks/edits.rs`, including invalid names, arbitrary keys and non-target preservation. |
| Atomic lifecycle and uncertain saves | Eight revision SIGKILL action rows in `checks/crash_harness.rs`; directory-open/fsync failure and reconciliation tests in the server revision module. |
| Session/version conflicts and durable idempotency | `checks/edits.rs` plus existing authority/idempotency checks; removed-decision, terminal and new-session receipt retries, changed-payload refusal. |
| Full dice evidence; no forgery or redraw on retry | Reuse/raw-file tests in `checks/edits.rs`; failing entropy after apply/cancel in server unit tests; existing dice authority and layering checks. |
| Old write routes isolated; changed-pin cancellation needs no replay | Old-route matrix and changed-rules restart in `checks/edits.rs`; baseline version-resolution tests remain in the full suite. |
| Clone baseline and independent archive; trash whole document | `checks/edits.rs`, existing `clone.rs` and D&D clone fidelity assertions now explicitly verify source provenance. |
| Bounded, stable history; ordinary views exclude archives | 23-entry/53-operation pagination fixture in `checks/edits.rs`; stable cursors after another append, strict summary shape and ordinary-payload omissions. Saved roll labels come from stored descriptions. |
| Server/WASM plans, checklist and projected values agree | `ui/src/engine/parity.test.ts` compares complete real-server/WASM projections and dependent clearing for both games; native equivalent in `checks/edits.rs`. |
| Keyboard and responsive stories | `ui/e2e/edits.spec.ts`: 375, 768 and 1440 widths, earlier-level dice/cancel flow, keyboard-only details/reopen/cancel with focus assertions. Existing layout/browser stories run alongside. Manual matrix in `qa.md`. |
| Performance, bundle and generated bindings | `checks/perf.rs` asserts full level validation and a separately invoked large-history save budget; `.github/workflows/ci.yml` retains execution, size, freshness and warm-build checks. |

All rows run through the repository's existing test/build tooling. The Rust execution-budget job uses an explicitly prebuilt server, avoiding
repeated Cargo invocations without skipping any test. The UI job
now explicitly builds the native authority for its server/WASM parity tests.
The large-history benchmark runs separately from the default Rust execution
budget. No checkpoint runtime or new package dependency was added to the product.

## Decisions made inside the contract

- `EngineOps::revalidate` performs one validated replay without constructing
  option catalogs or repeated historical labels. The ordinary final projection
  is still authoritative. This keeps the per-level/1,000-roll-set check within
  budget without changing the existing legacy fold semantics.
- Projection moves slot views into their steps, and persistence serializes
  borrowed document fields. Both avoid duplicating large recorded histories.
- Operation payloads are canonical typed requests stored alongside the actual
  changes, rather than client-provided hashes or a separate receipt database.
  Cursor navigation uses version/session protection without adding audit rows.
- D&D exposes its existing Name and Appearance fields; PF2e additionally exposes
  Character concept. The narrative shortcut creates no new rules fields.
- History comparisons reuse `SheetDiffTable`; revision panels switch to labeled
  full-width rows on narrow screens. Normal creation/level-up messaging remains
  unchanged; revision checklists name Continue or Review instead of Finalize.
- Structural snapshot/receipt corruption follows quarantine; an inconsistent
  current-pin level marker is also reported by `verify` and blocks editing while
  preserving replay-free cancellation. Historical pins are not reinterpreted.

## Agent evidence

- Rust workspace: **256 passed, 0 failed, 3 intentionally ignored**.
  Final prebuilt-server run: **91.251 s** locally, above the <20 s CI budget.
  Rerun 2026-12-22 after merging `main` (dependency updates, no app code changes):
  same counts, **48 s** straight after a fresh build, then **12 s**.
- UI: 79 tests passed; final focused checklist/comparison tests also passed.
- Browser: all 58 Playwright stories passed (1.3 minutes), including all five new
  revision stories and the existing both-game crash, concurrency and layout suite.
- TypeScript strict checking, ESLint, Rust formatting, Clippy and cargo-deny pass.
  Cargo-deny reports only the existing unused BSD-2-Clause license allowance.
- Full per-level validation plus final projection with 1,000 roll sets:
  **3.697202 ms** warm mean (budget <20 ms).
- Archive: **5,596,600 bytes**, 100 sessions and 1,000 operations;
  **408.254329 ms** mean over ten warm mutation saves (budget <500 ms).
- Warm incremental native + WASM rebuild: **5.926 s** best of two, with
  `CARGO_INCREMENTAL=1` and `--no-opt` as in CI (budget <10 s).
- Canonical optimized WASM: **1,781,508 bytes** (budget ≤2,621,440); source and
  dist WASM bytes match. Default generated JS/TypeScript matched after rebuilding;
  canonical optimized assets were restored after the warm-build measurement.
- Spec/architecture hash gate passes. No approved-document edits were needed.

**Verification caveat:** local end-to-end Rust execution has exceeded the
20-second CI budget despite passing tests (54.058 s, 71.044 s, then
91.251 s on the final source). No local full-suite timing pass is claimed. A prebuilt-server path keeps repeated
Cargo startup outside the timing window; independent revision crash actions now
run as separate standard tests, retaining every interrupt delay and assertion.
The host's endpoint scanner was observed consuming substantial CPU during the
slow runs; this is context, not proof of the cause. The Ubuntu CI budget remains
unchanged and enforced. The 2026-12-22 rerun fits a first-run cost, since only the
run straight after a build was slow, but the cause is still unproven. This report
was finalized before hosted CI ran, so it claims no hosted wall-time result.

Independent bounded audits: the failure-mode reviewer found no blocking issue
in the final durability, provenance and publication paths. The constraint audit
identified missing receipt correspondence, marker checks, pagination assertions,
keyboard coverage and broader parity; all were implemented and exercised.

## Complaints logged

None. The iterations above were implementation and test corrections, not changes
to the checkpoint harness.

## Delivery state

Spec and architecture approval: recorded 2026-09-08, commit `c9879fb`.
Report acceptance: recorded 2026-12-22. Push, PR, hosted CI and merge follow
acceptance; their results are on the pull request, not claimed here.
