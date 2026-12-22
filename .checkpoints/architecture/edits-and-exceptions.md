---
slug: edits-and-exceptions
status: approved
---

# Edits and exceptions — slice 8a architecture

Companion to the spec, prepared together at Ben's request. Both documents were
explicitly approved for implementation on 2026-09-08. Prior architecture constraints
remain in force except the explicitly extended finalized-write boundary below.
Grounded in main at 94cf7e2: schema v6, atomic character-file saves, finalized
prefix/pending-level tail, shared engine operations, and level-scoped projection.

## Situations

### A working revision must not replace the playable character

Keep the top-level finalized log, sheet, and rules pin as the authoritative
baseline while editing. Add one optional revision workspace to that same
character document. It holds a session ID, baseline version, target level,
working log and its last saved sheet, completed-level boundary, cursor, captured
baseline sheet/log,
and durable operation records. The snapshot is deliberately small duplication:
it supports self-contained historical before/after views after later publication.
No second character file, sidecar transaction, database, event broker, or branch.
A pending level and a revision workspace are mutually exclusive. Existing
`finalized_through` keeps its current meaning outside a revision; the revision's
own boundary controls its wizard. Revision traffic has an explicit session
context and cannot be inferred merely from the presence of pending work.

All accepted writes use the existing store lock, draft version, and atomic save.
An apply replaces the baseline and appends the completed session in that one
save. Cancel appends the canceled session and clears the workspace in one save.
Unchanged closure is recorded as unchanged, not a fictional change. No write
exposes an intermediate playable sheet. Each accepted working change also saves
its candidate sheet, baseline diff, and needed descriptions atomically, even
when incomplete. Cancellation after a rules update archives these saved views.
Disk errors acknowledge no confirmed success. The current store ignores parent
directory open/fsync errors after rename; implementation must surface these.
A post-rename failure reports an uncertain save, preserves the potentially
committed file, and reconciles using the same operation ID after reloading.
Before claiming durable success on such a retry, retry the required directory
sync; repeated sync failure remains uncertain, not an ordinary success receipt.

### Reopening a level must expose the right validators

Split a log at structural advance decisions identified by the Ruleset boundary,
never by parsing game-specific IDs in routes/UI. Reopen level K by preserving
its prefix through the end of K and moving the later tail into the operation's
removed-decision record. K=1 is creation. K must exist in the current working
build (or baseline when starting), and cannot exceed the original target.
At the opened level the existing live-step projection, amend, and clear behavior
works without pretending old steps are live at the final level. Guards prevent
edits to earlier completed levels and direct edits to structural advance slots.
Reopen is the only way to move the working boundary backward.

To continue, project the complete current level and require `can_finalize`,
then append the next structural advance through the existing Ruleset boundary.
Retain the completed prefix in the workspace. Do not allow progression beyond
the captured target. At Apply, independently replay each level prefix and
validate that level's checklist, followed by the final sheet; do not trust a
cached completion flag or only the final projection. Reject malformed advance
sequences, duplicate slots/IDs, and invalid selections at the boundary. A class
change which cannot reach the target is refused before accepting the change.

A small pure level-partition/validation helper shared by server and WASM uses
the existing Ruleset/EngineOps surface. Extend that surface only if needed to
ask for narrative slots; no new game-aware engine or second wizard. Reopening
previews and mutations use the same planner. Candidate changes preview the
same cascade/amend result that a write will save, rather than today's generic
hypothetical substitution if its cascade behavior differs.

### History must keep superseded inputs, not only the last sheet

Schema v7 adds the optional workspace, completed revision sessions, and narrative
edit records. Each session contains its baseline snapshot, final candidate
snapshot, rules version, outcome, reason, start/end server times, and ordered
operations. Each operation preserves full added/removed/replaced decisions
(including order, source, and all roll sets), action, server time, request ID,
and request payload identity. Reopen truncation, clear, amend, roll/reuse, and stage advance pass through one
revision mutation/save boundary. Cursor updates save durably with session/version
guards but create no audit operation or receipt: repeating an equal cursor is a
no-op, and a stale update refuses. Narrative edits use one atomic
before/after record. Disk remains the provenance trust boundary.

History is evidence, not the derivation input: current replay folds only the
active log. Snapshots are stored data, labeled with their original pin; viewing
history never replays old logs against current rules. Store render-ready labels
and sheet differences with completed entries, and descriptions with operations,
so removed content stays readable after updates. Preserve raw decisions too;
labels are not substitutes for evidence. Missing legacy descriptions use stable
IDs and raw selections with an unavailable-label notice.

History summaries are fetched separately, newest first, 20 entries per page
with a stable monotonically increasing sequence cursor. Entry detail and its
operations are also paged (50 operations per page); individual recorded sets
remain expandable. Normal roster/sheet responses exclude the archive entirely.
A workspace response carries its current log and bounded summaries, not its
entire operation archive. Existing version_history is exposed in a separate
labeled section without converting or rewriting old events.

### Requests must remain idempotent after their decisions disappear

Decision IDs in the live log alone cannot deduplicate a revision: a later clear
can remove them. Every history-bearing revision or narrative mutation carries an operation
ID and expected character version; revision actions additionally require the
session ID. Store durable receipts with the workspace/history, scoped to the
character. Receipts are fields of canonical operation/session records; lookup
indexes are derived in memory, never a second durable ledger. Under the lock,
check existing receipt and payload identity first;
matching retries return an already-applied receipt plus current character state,
not a fabricated old draft. Reused IDs with changed payloads refuse. Otherwise
check session, version, rules pin, and legality before applying and saving once.
The first start receipt survives cancel/apply, so late start retries never open
another session. Terminal retries after further edits are acknowledgments only.

Existing creation/level-up endpoints keep their contract and refuse writes while
a revision exists; their retries cannot target the workspace. The revision API
reuses internal validated operations and components, not unsafe route fallback.
No client-chosen actor attribution. Current operator authority is unchanged;
this is not a DM permission system.

### Dice must survive cancellation without acquiring false provenance

New rolls use the existing entropy module and origin stamping. First check
receipts and request guards under the store lock: an acknowledged retry needs
no entropy, even if the source is unavailable. For unseen operations release
the lock to draw, then reacquire it and recheck receipt/version/session/pin
before saving. A race may waste entropy but cannot append another set.
No read, reopen, publication, or reuse draws dice.

The workspace's baseline and operation records are server-owned sources for
explicit reuse. A request references an existing saved decision/set in this
session and a destination slot, not submitted faces with an app-rolled tag.
Reuse is limited to the same slot and rules pin with a valid current shape;
validate it like a new selection while preserving faces, set order, and origin.
Restoring to an empty slot copies the selected recorded history once; reusing
into an occupied roll slot is refused to avoid accidental duplicated histories.
Later rerolls append normally. A switch away from rolling records the removed
history in the operation; switching back does not silently restore it.
Client entries retain the existing entered-only policy. Identity of a reused
choice is new; provenance of its recorded sets is unchanged and its source
reference is recorded in the operation.

### Details are a small atomic edit, not a new state system

Rulesets explicitly expose their existing narrative slot IDs (name, concept,
appearance/notes). The server uses this allowlist, never `Selection::Text` as
authorization. It accepts a batch for these slots only on an idle finalized
character with current pin, applies it to a candidate, validates the affected
fields and every level, derives the sheet, and saves with one history entry.
Narrative-only edits preserve mechanics and all non-target decisions; existing
required-name validation is included even when the character is above level 1.
Narrative replacements retain their original level partition and relative position;
an absent optional narrative slot is inserted into the creation partition. They
are not appended past later advances, which would hide required-name validation
at its original level. The sheet editor uses the same text controls. No free-form
arbitrary sheet keys.

### Rules versions and lifecycle actions cannot cross the workspace

Start requires current resolved data. If the binary's rules pin changes,
workspace projection/mutation/apply are blocked; provide stored baseline and
last saved candidate sheet read-only, plus raw/described operations. Cancel
requires session/version but no current-rules replay. Version-resolution routes
refuse while a workspace exists, including quiet re-pin writes. After cancel,
the existing resolution flow runs. Starting a fresh revision is explicit.

Clone folds/copies the baseline according to existing version guards, strips the
workspace and revision archive from the new identity, and records its source ID;
existing version provenance is preserved under the clone contract. Source data
is untouched. Trash/restore retains the complete source document. v1–v6 files
load byte-identically with empty revision fields in memory; upgrade only on a
write. Newer schemas refuse in place. Parse validation checks workspace exclusivity,
markers, sequence/receipt uniqueness, and required snapshots. Unknown historical
rules are not corruption. Invalid archive structure follows existing quarantine
behavior (preserved file and visible problem), never silent history deletion.
`verify` checks baseline replay as today, workspace replay when its pin is current,
and history structural integrity without requiring historical runtimes.

## Boundaries

```text
Sheet: playable baseline + revision banner + details/history actions
Wizard: working revision + checklist + baseline comparison
       | explicit session/version/operation IDs
       v
Server: authority, receipts, level lifecycle, history views, one atomic save
       |                         |
       v                         v
Ruleset / EngineOps          Private character document (schema v7)
level partitions,           baseline + optional workspace + archive
validation, sheet/diff       preserved together, no sidecar
       ^
WASM: same pure planners and projections for responsive previews
```

Filesystem and clock remain server-only; entropy remains only in the existing
dice module. Ruleset-specific slot IDs and arithmetic stay in rulesets. Storage
types remain private; API views are explicit allowlists. Historical evidence
never becomes a second derivation mechanism. No additional package dependency
or checkpoint runtime is needed. The generated WASM bindings/binary and ui/dist
must be rebuilt and verified when implementation changes their inputs.

## Failure modes

| Situation | Behavior and visible result |
|---|---|
| Crash or failed save during any edit/start/advance/apply/cancel | Old or complete next document; no half-replaced sheet. Post-rename sync errors report uncertain save; reload and retry sync with the same operation ID before confirming durability. |
| Replaced decision retried after clear, cancel, apply, or new session | Durable receipt acknowledges once without drawing entropy; conflicting payload refuses; never resurrects work. |
| Two tabs or stale preview | Version/session conflict returns current state; stop and refresh; no automatic resubmission. |
| Missing dependent declaration makes survivor fail replay | Mutation refuses with named decision and leaves file intact; regression fixture fixes the ruleset graph rather than bypassing validation. |
| Earlier level incomplete but final sheet derivable | Independent per-level validation blocks Continue/Apply and identifies the level/slot. |
| Rules update mid-session, including keep-old/re-pin | Stored views remain readable; all writes except cancel blocked; resolve after cancel. |
| Reused roll missing, wrong slot/pin/shape, or occupied destination | Typed refusal, no write or entropy call; user can choose fixed, enter, or roll where allowed. |
| Invalid narrative field or arbitrary mechanical key | Typed field error and no partial save. |
| Large archive | Bounded history responses; normal views omit archive; full-file writes retained and benchmarked. No pruning. |
| Unknown/deleted historical content | Saved labels/snapshots and raw selections shown, never silently recomputed. |
| Corrupt workspace/archive or newer schema | Preserve file through existing quarantine/refusal policy and report; other characters load. |
| Clone/delete while editing | Clone uses baseline; trash carries all work and history; stale editing tab gets missing/current-state response. |
| Browser engine fails or disagrees with server | Existing loud engine-error flow; no browser fallback arithmetic or inferred success. |

## Performance budgets

| Budget | Value | Asserted where |
|---|---|---|
| Full per-level validation plus final projection, level 3 with 1,000 roll sets | < 20 ms native warm mean over 100 runs | `checks/perf.rs` |
| History summary page | At most 20 entries, no raw logs/operation lists | `checks/edits.rs` |
| History operation page | At most 50 operations, stable order/cursor | `checks/edits.rs` |
| Single mutation save with 100 sessions / 1,000 total operations, document at least 5 MiB | < 500 ms warm mean over 10 local temp-dir writes; includes serialization/fsync/rename | `checks/perf.rs` |
| Default Rust test execution / WASM raw size | Existing < 20 s / ≤ 2.5 MiB | `.github/workflows/ci.yml` |

Large-history storage timing runs in an explicit ignored performance test invoked
by a separate CI step outside the default 20-second suite. No synthetic payload
cap on stored history; existing request-body limits remain. Network latency and
phone rendering are review targets, not hardware-independent assertions.

## Constraints emitted

All tests below run through the existing checks crate/CI, with the new test target
registered in `checks/Cargo.toml`; no harness installation is needed at runtime.

| Rule | Enforced by | Config lives at |
|---|---|---|
| Core remains game/IO/time/entropy-free; UI remains rules-blind; storage stays private | Existing dependency/source checks, clippy and compiler privacy, extended over new code | `checks/crate_layering.rs`, `clippy.toml`, `ui/eslint.config.js` |
| Baseline/workspace exclusivity, valid markers, archive/receipt sequences; v1–v6 no rewrite, v7 roundtrip, v8 refusal | Schema fixtures and parse tests | `checks/persistence.rs`, `checks/no_rewrite_on_load.rs` |
| Every level validates; target level fixed; direct advances/earlier-prefix writes blocked; exact preview/write cascade parity | Engine property tests and both-system real-server fixtures including missing level-1 required choices | `checks/replay.rs`, `checks/edits.rs` |
| Narrative allowlist only, required name at level 3, no mechanical/non-target change, batch atomicity | Real-server tests for both rulesets | `checks/edits.rs` |
| Baseline unchanged during partial work; candidate views and history/receipts atomic; post-rename errors remain uncertain until sync succeeds | SIGKILL rows for start, confirm, roll, continue, reopen, apply, cancel, narrative save; injected directory-open/fsync failure and retry | `checks/crash_harness.rs`, `checks/persistence.rs` |
| Session/version guards on every mutation; durable dedup after removal/terminal actions; changed-payload refusal | Real-server concurrency/retry tests, current-state receipt assertions | `checks/confirm_idempotency.rs`, `checks/api_authority.rs`, `checks/edits.rs` |
| Full intermediate/removed dice evidence survives cancellation; reuse cannot forge or redraw | Fixed/failing entropy injection including acknowledged roll retries after apply/cancel, raw-file assertions, forged-reference requests | `checks/edits.rs`, `checks/api_authority.rs` |
| Old endpoints cannot mutate workspace; version resolution blocked until cancellation; cancel needs no replay | State-transition matrix across existing mutation routes; changed-rules restart with incomplete candidate and replay-free view/cancel | `checks/api_authority.rs`, `checks/version_guard.rs` |
| Clone uses baseline and independent archive; trash retains entire document | Lifecycle fixtures including pending and canceled revisions | `checks/clone.rs`, `checks/persistence.rs` |
| Archive omitted from ordinary views; pagination stable/bounded; old labels readable without old runtime | API payload assertions and historical-content fixtures | `checks/edits.rs` |
| Server and WASM revision plan/checklist/diffs agree | Shared fixtures and committed-binary parity tests | `checks/replay.rs`, `ui/src/engine/parity.test.ts` |
| Stories work by keyboard and at 375×812 plus existing layout sweep; history and previews label baseline/candidate | Playwright flows and focused UI tests | `ui/e2e/edits.spec.ts`, `ui/src/` tests |
| Timing/size budgets and generated bindings remain enforced | Asserting benchmarks, separate history timing step, existing CI gates | `checks/perf.rs`, `.github/workflows/ci.yml` |

Human review owns intelligibility of clearing explanations, acceptable reselection
cost, history readability, and truthful correction wording. Automated checks cover
content/state invariants, not whether a human finds a sentence helpful. File
provenance remains as trustworthy as disk, an explicitly accepted spec risk.

## Review record

| Role | Verdict | Folded in |
|---|---|---|
| constraint-auditor | advice, folded | Replaced nonexistent dependency-cruiser path with the existing ESLint enforcement configuration. |
| failure-mode-reviewer | findings resolved | Receipt lookup before entropy; explicit post-rename sync uncertainty/reconciliation; candidate views persisted on every change for replay-free cancellation. |
| simplicity-warden | advice, folded | No new orchestration; cursor saves have no audit entries; receipts live in canonical operations with derived lookup indexes. |
