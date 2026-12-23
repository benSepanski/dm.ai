---
slug: dm-abilities
status: approved
---

# DM abilities — slice 8b architecture

Companion to the approved spec. Grounded in main at dea974f: schema v7, atomic
character-file saves, revision workspace and history from 8a, one engine shared by the
server and the browser. Earlier architecture constraints stay in force.

## Situations

### Abilities live beside the decision log, not in it

The log is an ordered list of choices that level-up, revision, reopening and clearing all
cut, reorder and replay by position. An ability is not a choice in that sequence: it must
survive all of those untouched, and it has no level. So the character document gains a
separate list of current abilities. The playable sheet becomes a function of three
things: the finalized log, the current abilities, and the rules data.

This refines the vision, which says exceptions are recorded in the decision log. They are
recorded in the same document with the same durability and history, but not as decisions.
Implementation updates `docs/VISION.md` to say so, and drops the in-app fix-request flow
that Ben has replaced with approval at the table.

### The build must never see an ability

Folding the log produces the build state that drives option lists, prerequisites, pick
counts and the checklist. None of that code receives abilities. Only sheet derivation does:
it adjusts a private copy of the build state, returns the finished sheet, and never hands
the copy back.

This matters because one Intelligence value feeds both the sheet and the number of skill
and language picks. Adjusting the shared value would reopen finished characters.

### Every calculation applies modifiers in one order

1. Attribute or ability-score modifiers and granted training and feat effects, on the
   sheet's copy. Everything downstream then recalculates through the existing arithmetic.
2. Direct modifiers on derived values, such as Armor Class or attack rolls.
3. Floors: hit points and D&D scores at 1, Speed at 0.

An attack-roll or damage-roll modifier applies to every attack on the sheet. Sums cannot
overflow. The order in which abilities were added never changes a result. With no
abilities, output is identical to today's, byte for byte.

### A granted feat applies only what cannot open a choice

Each ruleset sorts every kind of feat effect it knows into *applied* or *not applied, with
a reason*. Fixed effects apply: speed, hit points, senses, attacks, fixed training, fixed
Lore. Effects that open or resize a choice do not: choose a skill, choose a feat, bonus
languages. The sorting must cover every kind, so adding a new effect without deciding is a
build error. Granted training is "at least trained": it never lowers a rank or creates a
replacement pick. Anything both chosen and granted counts once, judged by content ID.
A granted spell is listed under its ability and touches neither slots nor spellbook.

### An ability outlives the content it grants

Each grant stores the content's ID plus the name and text as they were when granted. While
the ID exists, the sheet uses current data. If it disappears, the sheet shows the stored
name and text marked "no longer calculated". An unknown ID is never an error. The same
rule covers a modifier whose value is not on this sheet: kept, marked, not applied.

### No path may forget abilities

Creation, projection, level-up gains, revision previews and apply, clone, version
resolution, verify and the browser preview each calculate a sheet. The shared engine
operations that produce a sheet take the ability list as a **required** input, and so do
the browser's engine requests. Leaving it out fails to compile. Passing an empty list by
mistake would still compile, so every path is also tested with an ability present. Only
unfinished characters legitimately pass an empty list.

Abilities cannot change while a level-up or revision is pending, so a revision's captured
baseline and its candidate always use the same list. Clone copies the list, including for
an older-pinned character whose stored sheet is copied verbatim.

### The version check must notice more than numbers

Today a rules update counts as identical when all displayed values match. A grant that
stopped being calculated may leave every number alone while changing what the sheet
claims. So the DM abilities section shows each modifier's and grant's status as a displayed
value, which the existing comparison already covers. Wording changes alone still do not count.

### The DM menu is a separate place with its own door

It has its own page, reached by one link on a finished sheet, and its own read and write
endpoints. Creation, level-up and revision routes and screens do not learn about it. The
read endpoint returns current abilities with reasons, the values this character's sheet
offers for adjustment, the grantable content, and why editing is blocked, if it is. The
ordinary sheet carries no reasons.

The browser previews changes with the shared engine as the DM types, and compares old and
new with the same comparison the server uses. Those pure comparison functions move from the
server to the shared engine crate; nothing else moves.

### The DM saves exactly what the form showed

Save sends the ability and the differences the DM saw. The server calculates its own
result, stores only that, and uses the submitted differences for one purpose: if they do
not match, it saves nothing, keeps the form and shows the correct ones. This covers a
preview that lagged behind typing and a tab older than an upgraded server.

A stored sheet can already differ from a fresh calculation, after a hand edit or an app
update. Any ability save would then change unrelated values. The form shows those
differences separately as "recalculated", and history records them separately. They are
never credited to the ability.

### Saves and history follow 8a

Each add, edit or remove carries an operation ID and the expected character version. Under
the store lock the server checks for an existing receipt, then version, then blocked
states, then limits and content IDs, then the differences. It writes the new list, new
sheet and history entry in one atomic save. The receipt, version, blocked-state and
uncertain-save steps are 8a's, shared as plain functions rather than written again.

History stays one list with one sequence. An entry's body is either an 8a revision or an
ability change: the ability before and after, reason, server time, rules version, sheet
differences and receipt. Existing entries keep their stored form. Operation IDs are unique
across both kinds and are checked before saving, so a save can never produce a file the
loader rejects. Loading checks structure only, never form limits or content IDs.

## Boundaries

```text
 Player screens                          DM menu page
 sheet · wizard · revision               add · edit · remove · reasons
        |  (sheet results only)                 |
        v                                       v
 existing routes                         ability routes
        \______________  _______________________/
                       \/
          Server: lock, receipts, limits, one atomic save
              |                              |
              v                              v
     Shared engine                    Character document (schema v8)
     log ──fold──> build state        log + abilities + sheet
                     |     \          + history
                     |      \         (both kinds, one list)
                     v       v
              choices and   sheet copy + abilities ──> sheet
              checklist     (private copy)
              (never see abilities)
              ^
              Browser runs the same engine for previews
```

- Each ruleset alone decides which values can be adjusted, what can be granted, and what
  an effect does. Server, browser and engine core handle opaque IDs and labels.
- Ability storage types stay private to persistence. API views are explicit field lists.
- No new crate, package dependency, sidecar file or background work.

## Failure modes

| Situation | Behavior and visible result |
|---|---|
| Crash or disk error during a save | The old or the new document, never a mix. If the file may have been replaced, the save is reported as uncertain and the same operation can be retried safely. |
| Retried add, edit or remove, even after later changes | Acknowledged once from its receipt. The same ID with different content is refused. |
| Stale tab | Conflict with the current character; the typed form is kept. Saving again is a new, deliberate act. |
| Edit or remove of an ability another tab removed | Conflict as above; nothing is recreated. |
| Pending level-up or revision, or unfinished character | Changes refused with the reason. Reading still works from stored data. |
| Any rules version other than the current one, including a character kept on old rules | Changes refused, because recalculating would replace the kept sheet. The menu says abilities stay fixed until the character moves to current rules. |
| Preview differs from the server's result | Nothing saved; form kept; correct differences shown. A tab older than the server is asked to reload. |
| Preview still catching up | Save waits until the preview matches the form; late results for earlier input are discarded. |
| Stored sheet had already drifted | Unrelated differences shown and recorded separately as recalculated. |
| Unknown value or content ID, blank name or reason, or a limit exceeded | Refused with the field named; nothing saved. |
| Granted content removed by a rules update | Stored name and text shown, marked not calculated; the version flow shows the difference; the character opens and resolves. |
| Modifier target gone after a revision | Kept, marked not applied, and shown in the revision preview before Apply. |
| Rules update makes the build itself fail to replay | Existing version flow, with the stored sheet still readable. Abilities are preserved in every resolution. |
| Stored sheet differs from log plus abilities | `verify` reports it and clone refuses, as today. Neither repairs silently. |
| Malformed ability data, or abilities on an unfinished character's file | Existing quarantine and report; other characters load. |
| Older build opens a v8 file | Existing refusal; nothing rewritten. |
| Browser engine fails | Existing loud error. The menu shows no preview and Save is disabled, because the DM could not see the effect. |

## Performance budgets

| Budget | Value | Asserted where |
|---|---|---|
| Level-3 projection with 50 abilities, each with 5 modifiers and a grant | < 20 ms native warm mean over 100 runs | `checks/perf.rs` |
| One ability save with 1,000 ability entries added to 8a's large-history fixture | < 500 ms warm mean over 10 local writes | `checks/perf.rs`, in the existing separate history step |
| History page | At most 20 entries of either kind | `checks/abilities.rs` |
| Rust test time and WASM size | Existing < 20 s and ≤ 2.5 MiB | `.github/workflows/ci.yml` |

Limits, enforced by the server and mirrored in the form: each modifier from −999 to +999
and not zero; name and situation 120 characters; reason 1,000; rules text 10,000. There is no
cap on how many abilities, modifiers or grants, beyond the existing request-size limit.

## Constraints emitted

New real-server tests go in one new target, `checks/abilities.rs`, registered in
`checks/Cargo.toml`.

| Rule | Enforced by | Config lives at |
|---|---|---|
| No sheet-producing path omits abilities | Compiler: plain required list, not optional and with no default, on engine operations, revision helpers and browser requests; empty-list mistakes caught by the lifecycle tests below | `crates/engine-core/src/ruleset.rs`, `crates/engine-core/src/revision.rs`, `crates/types/src/engine_msg.rs` |
| Choice and checklist code receives no abilities, and derivation returns only a sheet | Compiler: function signatures | `crates/engine-core/src/slot.rs`, `crates/engine-core/src/engine.rs` |
| Abilities never change steps, options, meters, checklist or finalize status | Property test over complete characters of every class at levels 1–3, with every adjustable value and every grant | `checks/abilities.rs` |
| Every feat effect kind is sorted as applied or not applied | Compiler exhaustive match, with `clippy::wildcard_enum_match_arm` denied on that function | `crates/ruleset-pf2e/src/`, `crates/ruleset-dnd5e/src/` |
| Every offered value moves its own entry and its dependents, marks each changed entry, names the ability, and returns exactly on removal | Table-driven test over every offered value in both games | `checks/abilities.rs` |
| Situational modifiers change no value; addition order is irrelevant; floors hold; extremes do not overflow | Property tests | `checks/abilities.rs` |
| No abilities means identical output, and opening a file never rewrites it | Existing goldens unchanged; v1–v7 load fixtures, v8 round trip, v9 refusal | `checks/replay.rs`, `checks/dnd5e.rs`, `checks/no_rewrite_on_load.rs`, `checks/persistence.rs` |
| Saves are atomic, deduplicated and conflict-checked; uncertain saves reconcile | Kill rows for add, edit and remove; injected sync failure; retry and stale-version tests | `checks/crash_harness.rs`, `checks/abilities.rs`, server unit tests |
| Changes refused in every blocked state; limits and unknown IDs refused server-side | State and input matrix against the real server | `checks/api_authority.rs`, `checks/abilities.rs` |
| Clone, verify, level-up, revision and version resolution preserve and include abilities; missing content never blocks | Lifecycle fixtures with an ability present | `checks/clone.rs`, `checks/version_guard.rs`, `checks/abilities.rs` |
| Granted training never lowers a rank; granted spells change no slots or spellbook; a floor that applied appears in the breakdown | Tests over every skill and rank, every spell, and each floor | `checks/abilities.rs` |
| The server stores only its own result; mismatched or forged differences save nothing | Real-server test | `checks/api_authority.rs` |
| Drift that predates an ability is never credited to it | Fixture with an altered stored sheet | `checks/abilities.rs` |
| A changed grant status with equal numbers counts as a rules difference; wording alone does not | Fixture pair | `checks/version_guard.rs` |
| Operation IDs are unique across both history kinds; 8a history loads and saves unchanged | Collision and round-trip fixtures | `checks/abilities.rs`, `checks/persistence.rs` |
| Chosen and granted content counts once, and removal keeps the choice | Both orders, in both games | `checks/abilities.rs` |
| Reasons appear only in the DM menu and history responses | Payload field assertions | `checks/api_authority.rs` |
| History is newest first with stable pages when both kinds are mixed | Mixed-history pagination fixture | `checks/abilities.rs` |
| Server and browser agree on adjusted sheets and differences | Parity test on the committed browser engine | `ui/src/engine/parity.test.ts` |
| Core and server name no game; storage stays private; the UI imports no rules data or raw engine binary | Existing layering, privacy and ESLint checks | `checks/crate_layering.rs`, `ui/eslint.config.js` |
| Player screens gain no controls, and the menu works by keyboard and at 375, 768 and 1440 widths | Browser stories, including assertions that wizard and revision screens contain no DM-menu control, and that the menu says "recorded", warns about secrets and notes duplicates | `ui/e2e/abilities.spec.ts` |

That the browser contains no game arithmetic at all is left to code review; the parity test
covers its results. Left to Ben's review: whether a situational modifier could be
mistaken for part of the total, whether partly applied feats read clearly, and whether the
player's screens still feel simple.

## Review record

| Role | Verdict | Folded in |
|---|---|---|
| constraint-auditor | block, resolved | Rows added for forged previews and granted training; file locations corrected; compiler claim narrowed; missing spec details covered. |
| failure-mode-reviewer | block, resolved | Existing drift never credited to an ability; kept-old rules, stale previews, ID collisions and abilities on unfinished files covered. |
| simplicity-warden | advice, folded | One history list; no separate state type; status shown as values so the comparison is reused; 8a's save checks shared. |
