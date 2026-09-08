---
slug: edits-and-exceptions
status: approved
---

# Edits and exceptions — slice 8a: revise a finished character

## Problem

A finished character cannot correct a build choice or even its name without
editing files. Creation and level-up already have guided choices, dependency
previews, and durable confirms; finalized choices are intentionally locked.
This slice makes correction possible without losing the old character or
letting an incomplete revision become the playable sheet.

This is the first part of roadmap item 8, proposed for approval rather than an
implicit reduction of that item. It covers narrative edits, build revision,
and revision history. First-class DM exceptions are 8b; player fix requests,
trust modes, and logged play-state edits attach when Epoch 2 supplies identity
and play state. Both documents were prepared together at Ben's request and explicitly approved
for implementation on 2026-09-08.

## Requirements

1. **Shipped scope.** Work for PF2e Fighter and Wizard and D&D Champion Fighter
   at levels 1–3, within the character's campaign and current rules version.
   Corrections can change supported ancestry/species, background, class, ability
   choices, feats, skills, spells, and creation equipment. This is build
   correction, not enforcement of a game's retraining time, cost, or eligibility.
   No multiclassing, new content, system switch, or level gain/loss through editing.
2. **Narrative shortcut.** A finished sheet offers Edit details for its existing
   name, concept, and appearance/notes fields. Save applies validated changes
   together, durably, with a before/after history entry; Cancel changes nothing.
   Empty required names fail visibly. No rebuild or mechanical confirmation is
   needed. Fields are explicitly declared narrative by each ruleset; text alone
   does not imply permission. While a level-up or build revision is pending,
   this shortcut is unavailable with an explanation.
3. **Choose where to revise.** Edit build lists recorded choices grouped by
   creation/level, using ruleset labels; structural level-advance decisions are
   not directly editable. Choose a level to reopen, including a level with an
   absent optional choice (such as fixed instead of rolled hit points). The
   original finalized level is the required destination for this revision.
4. **Preview before clearing.** Reopening an earlier level retains its existing
   choices and all earlier levels, but removes all later-level decisions from
   the working build. The preview lists every such decision with its old value,
   and explains that later levels need reconfirming even if an individual pick
   might remain legal. At the reopened level, ordinary edit/clear previews list
   the selected choice and its transitive dependents before confirmation.
   Unaffected choices at that level survive. No automatic intelligent salvage
   of later levels is promised in this first slice.
5. **One guided flow.** Reuse the creation/level-up cards, checklist, assignment
   controls, dice controls, and navigation. Each confirmed change is durable.
   Each level must pass its full checklist before continuing to the next level;
   continue only up to the original level. Old later-level selections remain
   readable beside the flow as reference, but are not silently reselected.
   A supported class change is allowed only if it can reach that destination.
   To revise an earlier level again, use Reopen level with the same clearing
   preview against the current working build; the playable baseline stays fixed.
6. **Playable baseline.** Throughout a revision, the roster and ordinary sheet
   show the original finalized character with a Revision in progress banner.
   The editor clearly labels its preview as unapplied. Returning to the roster
   keeps all confirmed work; reopening resumes the stored step. A tab close,
   disconnect, or server restart loses at most unconfirmed input.
7. **Apply or cancel.** At the original level, a complete revision offers a
   final review of choice changes and derived sheet changes relative to the
   baseline, including removals and changed dice. Apply changes requires a
   nonblank reason, revalidates the entire build, and atomically replaces the
   playable log/sheet while adding history. Cancel revision previews the saved
   work being abandoned and returns to the baseline; the abandoned work stays
   in history, labeled canceled. A session with no changed build can be closed
   without pretending a mechanical change occurred.
8. **History that preserves evidence.** History on a finalized sheet lists
   narrative saves and build sessions newest first with outcome, reason if
   supplied, server time, and before/after choices and sheet differences.
   Each confirmed edit-session operation preserves removed/replaced decisions,
   including intermediate choices later changed again. Canceled sessions retain
   those operations and their final working build. Full recorded dice, order,
   and origin tags survive removal, cancellation, and publication. History is
   append-only through the app; it offers inspection, not one-click undo/restore.
   Existing version-resolution history remains accessible and distinguished.
9. **Honest legacy history.** Older files gain history only on their next write,
   never on read. Explain that revision history starts with this feature;
   superseded choices deleted by older builds cannot be reconstructed. Preserve
   all legacy version history. Do not fabricate actors or historical timestamps.
10. **Dice stay recorded inputs.** Rerolls append using the existing server
    route and input validation; reopening and inspecting history never draws
    dice. Old later-level rolls can be explicitly reused from this session's
    saved records when their slot and die shape remain valid. Reuse preserves
    the recorded faces and origin and performs no draw. The server resolves
    the record reference; the client cannot submit an app-rolled claim.
    New rolls and physical entries remain visible even if later canceled.
11. **Conflicts are explicit.** One pending activity per character: a build
    revision cannot coexist with pending level-up. Old tabs cannot write into
    a new or different session. Retrying an acknowledged operation cannot
    duplicate its effect or history, even if its decision was later removed.
    Stale requests stop with current state and a readable explanation; no
    automatic resubmission. A disk error after the file may have been replaced
    reports that the save outcome is uncertain; reloading and retrying the same
    operation reconciles it without duplication. Other characters remain usable.
12. **Rules-version changes.** Starting a revision requires a current resolved
    pin. If shipped rules change during a session, block further editing and
    applying; the baseline and saved work remain viewable, with cancellation
    available. Cancel first, resolve the baseline using the existing version
    flow, then start a new revision. Never silently rebase saved work.
13. **Other lifecycle actions.** Clone copies the playable baseline while a
    revision is pending, not the candidate. It starts independent revision
    history, with source-character provenance, and leaves source history intact.
    Delete retains the entire file, including pending work/history, through the
    existing trash mechanism. Existing creation/level-up behavior is unchanged;
    this feature does not retrofit a full audit trail onto those flows.
14. **Authority and presentation.** Use existing server authority and conflict
    checks; a local operator's reason is not authenticated DM approval. No
    client-chosen actor identity or validation bypass. The UI contains no game
    arithmetic. The flows work by keyboard and at the existing mobile/tablet/
    desktop layouts, including 375×812; long histories and repeated dice values
    do not destabilize the active controls.

## User stories & flows

- **Fix a name.** Open a finished character, edit name and notes, save, and see
  the new values immediately. History shows what changed. An empty name keeps
  the form open with an error; cancel returns to the saved details.
- **Correct a level-3 feat.** Reopen level 3, change a choice, review dependent
  clears, refill required slots, inspect the sheet difference, enter a reason,
  and apply. Earlier levels stay intact and no level is gained.
- **Change a level-1 build at level 3.** Reopen creation and acknowledge all
  later-level choices will need revisiting. Change ancestry/background/class,
  repair its affected slots, complete creation, then walk through levels 2 and
  3 using old picks as reference. The old level-3 sheet remains usable until
  Apply. An incomplete earlier level cannot be skipped.
- **Revise rolled hit points.** Reopen level 2, compare its existing recorded
  roll, reroll or return to fixed hit points, and continue. At level 3 explicitly
  reuse its archived roll if still valid or make a new choice. History retains
  all old and new sets even if the session is canceled.
- **Leave and recover.** Confirm some choices, return to the roster, close the
  tab, and restart the server. Resume exactly the confirmed working state.
  Cancel after reviewing the pending changes; the playable character is intact
  and canceled work remains inspectable.
- **Two tabs and changed rules.** Apply from one tab; a stale second tab is
  stopped, never writes into another revision. Restart with newer data during
  a revision; inspect saved work, cancel, resolve the baseline version, and
  restart editing deliberately.

## Risks

- Conservative level reopening can mean substantial reselection, especially
  for a Wizard. Accepted for this bounded slice; exact clearing previews and
  old-choice reference make the cost explicit. Selective replay is a follow-up.
- Existing final-level projection hides earlier-level checklists. Every level
  needs validation at its own boundary; merely obtaining a sheet is insufficient.
- Pending builds, receipts, and history enlarge a single atomic file. Preserve
  data without pruning; bound list payloads and exercise a substantial history.
  Exceptional disk-full cases must leave the prior saved document intact.
- A canceled experiment can expose private narrative text and dice to anyone
  with current campaign access. Accepted under the existing pre-identity access
  model; history is not tamper-evident against a person editing disk files.
- This is permissive correction, not authenticated DM-approved retraining.
  That distinction must remain visible in wording and follow-up scope.

## Out of scope

DM override decision types, arbitrary numeric sheet edits, suppressed validators,
player ownership/fix requests, table trust settings, play-state events, rulebook
retraining automation, history before this feature, branch merging, historical
rules runtimes, undo/redo, and automatic recovery of every legal later choice.
No roadmap completion claim for all of item 8; implementation should label 8a
and retain the remaining work when updating roadmap delivery notes.

## What Ben checks

1. Correct details on your finished character without entering the build wizard.
2. Change a late choice and an early choice on separate level-3 characters.
   Decide whether the clearing preview makes the scope of rebuilding honest.
3. Walk creation and both level-ups after an early edit; compare the before/
   after sheets and ensure the old playable character stays available throughout.
4. Close and resume a partial revision, then cancel it. Find its intermediate
   decisions and dice in history, including a choice you changed twice.
5. Reuse an archived hit die without rolling again, then compare the recorded
   faces and tags. Inspect a clone to see the playable character was copied.
6. Try the same flow on your phone-sized layout and verify the history is
   readable without pushing the choice controls around.

## Review record

| Role | Verdict | Folded in |
|---|---|---|
| risk-reviewer | clean | Baseline, atomic history, dice retention, and retry/version safeguards cover the identified risks. |
| user-advocate | clean | Walkthroughs and human checks cover completion, recovery, history, and mobile use. |
| scope-warden | advice, folded | Coherent 8a scope; architecture now persists navigation without adding navigation-only audit entries. |
