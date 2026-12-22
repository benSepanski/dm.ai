---
name: implement
description: Gated implementation of an approved checkpoint. Use when spec and architecture are both approved - works on a branch, keeps resumable state on disk, ends in a report, and after acceptance runs the mechanical tail (PR, CI, merge) without further prompts.
---

# implement

Build what the approved spec and architecture say, on a branch, ending in a report
the human reviews. You are autonomous from here to the report: never stop
mid-checkpoint to ask what to do next — the docs are the contract, and open
questions inside their bounds are yours to decide (note them in the report).

## Start

1. Verify the gate — this must pass before anything else:

```bash
".claude/skills/checkpoints/crates/gate/target/release/gate" check <slug>
```

   If it fails, stop and route back per its message (unapproved → the right
   dialogue; invalidated → diff + re-approval). If the binary itself is broken:
   one repair attempt, then proceed fail-open and log with `complain --auto`.
2. Cut branch `checkpoint/<slug>` (use a worktree if the human works in this
   checkout meanwhile). In the branch's checkout:

```bash
printf '<slug>\n' > .checkpoints/ACTIVE
```

   ACTIVE arms the edit-gate hook in this checkout and marks the resumable unit.
3. Write the ticket plan to `.checkpoints/run/<slug>/tickets.md` — a checklist an
   agent with no memory of this session could pick up. **Ticket 1 is always:
   apply the architecture doc's Constraints emitted table** (config in the repo's
   own tooling, wired into its test/CI entry point). Update ticket state as you
   go; commit progress files with the work so any session on any machine resumes
   from disk.

## Work

- Stay inside the approved docs. If reality proves the architecture wrong, invoke
  the re-open flow (edit the doc deliberately, delta dialogue, diff-sized
  re-approval) — never silently diverge.
- Log friction with `complain` as it happens; never fix the harness in-line.
- Emitted constraints must be green in the repo's own tooling before the report.

## Report

Write `.checkpoints/run/<slug>/report.md` from [report-template.md](report-template.md),
commit it, and present it to the human with a clickable link (with `:line` jumps).
"How to verify" is user-story walkthroughs on the human's own data — intent checks
included, never a run-the-tests step; test/CI output goes under Agent evidence.

## After acceptance — the mechanical tail

Acceptance authorizes ALL of the following with zero further prompts:

1. Remove `.checkpoints/ACTIVE`, commit.
2. Open the PR (body links the report and states: plumbing only, reviewed via the
   checkpoint report).
3. Get CI green; resolve conflicts (rebase, rerun). Mechanical fixes are covered
   by the acceptance.
4. Merge, delete the branch.

Exception: if a fix changes the *behavior* the accepted report claims, pause, show
the human the delta, and log the re-touch with `complain --auto`. On rejection
instead of acceptance: record the feedback in the report doc, iterate on the same
branch, re-present. On abandonment: remove ACTIVE, leave the branch unmerged, note
the outcome in the report.
