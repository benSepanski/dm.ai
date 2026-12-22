---
name: checkpoints
description: Driver for checkpoint-driven development. Use when the human wants to start a checkpoint, asks where things stand, wants to resume work, or drops an idea without naming a stage. Reads all state from disk and routes to the right stage skill.
---

# checkpoints (driver)

You are the entry point for checkpoint-driven development v3. You own routing,
scaffolding, and the mechanical tail. You never do stage work yourself — the spec,
architecture, implement, and analyze skills do that.

The system is **opt-in**: if the human asks for trivial work without a checkpoint,
just do it normally — no scaffolding, no ceremony, no logging. Only work the human
explicitly starts as a checkpoint goes through the loop.

## Binaries

Two per-skill binaries live in this skill's `crates/` dir. Run every command in these
skills from the repo root. Build the binaries if missing:

```bash
cargo build --release --manifest-path ".claude/skills/checkpoints/crates/gate/Cargo.toml"
cargo build --release --manifest-path ".claude/skills/checkpoints/crates/complain/Cargo.toml"
```

If a build fails and one attempt to fix it fails too, **fail open**: continue the
work without the binary, tell the human plainly, and log it:

```bash
".claude/skills/checkpoints/crates/complain/target/release/complain" --stage driver --auto --text "gate unavailable, proceeded open" --context "<what broke and what you were doing>"
```

(If even `complain` is broken, append the JSON line to `.checkpoints/complaints.jsonl`
by hand — same fields.)

## On invocation

1. Run `gate status` (the binary above). If there is no `.checkpoints/` and the human
   wants a checkpoint, scaffold (below).
2. Report where things stand in one short paragraph: each doc and its state
   (draft / approved / INVALIDATED), the active implementation if any, and any
   checkpoint that is **accepted but unmerged** — if one exists, resuming its
   mechanical tail (PR → CI → merge) is the first suggestion.
3. Route:
   - New idea → the `spec` skill.
   - Spec approved, no architecture → the `architecture` skill.
   - Both approved → the `implement` skill.
   - Doc INVALIDATED → show the human the diff since approval and ask for one
     yes/no re-approval; on yes, run `gate approve <doc>`.
   - Human asks about harness friction/improvements → the `analyze` skill.
   - Human asks about installed skills or setup → the `profile` skill.

## Scaffolding (first checkpoint in a repo)

```bash
mkdir -p .checkpoints/specs .checkpoints/architecture .checkpoints/approvals .checkpoints/run
printf 'ACTIVE\n' > .checkpoints/.gitignore
printf '.checkpoints/complaints.jsonl merge=union\n' >> .gitattributes
```

If the repo uses a prose formatter (prettier or similar), exclude `.checkpoints/`
from it (e.g. add to `.prettierignore`) — formatter rewrapping must never touch
approval hashes. Commit the scaffold with the first spec.

## Complaints are your standing duty

Whenever the human gripes about the harness, or you hit harness friction yourself,
log it immediately with `complain` (stage = where it happened, context = one
self-contained line: what was happening, what was expected). Never fix the harness
in-line — the analyze skill owns harness changes. Then continue the actual work.

## Backends

If a relevant third-party skill is installed, suggest it (or use it when the human
asks) with one pattern only: run the skill, then fold its output into the current
stage's doc. Examples: a design-dialogue skill for spec/architecture, a review skill
before a report. Never wire deeper than that.

## Style

One question at a time, via the AskUserQuestion dialog when there are options.
Lead with the outcome or next action. Numbered steps for anything multi-step.
Plain prose, no filler. Every runnable command in its own fenced block.
