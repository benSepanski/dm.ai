# checkpoints v3 — design dialogue working notes

> Moved from the `claude-panski` repo on 2026-12-22, when this workflow came to live in
> dm.ai. The text below is the original record: where it says plugin, checkpoints repo or
> `analyses/`, read `.claude/skills/`, this repo and `.checkpoints/analyses/`.

Working doc for the v3 design conversation (2026-08-26). Seeds the eventual v3 design
doc; this repo's contents are otherwise slated for hard deletion.

## Diagnosis of v2

Not "the harness is fun to work on." The spiral was structural:

- **Overfitting** — features added against individual incidents, not a spec.
- **Feature interaction** — the extra features then caused their own problems.
- **Change amplification** — a shared-core Rust workspace (20+ crates, everything
  depending on `core`/`seams`) meant small changes fanned out into large work.
- No stable spec/architecture to converge toward, so the project spiraled instead of
  closing.

**Closure goal:** v3 must be stable and closed enough that agents could eventually
maintain it autonomously. Dogfooding is the closure proof: v3 is specced and
architected using its own loop.

## The loop

```
idea ──► [1] SPEC DIALOGUE ──────► spec.md (approved)
              risks, requirements, user stories, flows
              ▼
         [2] ARCHITECTURE DIALOGUE ──► architecture.md (approved)
              situations, not implementations
              └─► constraints emitted as TARGET-REPO tooling config
                  (lint rules, import bans, CI gates — checkpoints
                   writes them, never runs them)
              ▼
         [3] IMPLEMENT ──► code + report (user-story walkthroughs)

cross-cutting:  friction ──► append .checkpoints/complaints.jsonl
rarely:         [4] ANALYZE ──► complaints + transcripts → batched,
                                data-driven harness changes
```

## Decisions

| # | Decision | Notes |
|---|----------|-------|
| 1 | v2 hard-deleted; fresh repo; tick plugin version in marketplace file | no code carried forward |
| 2 | Skills-only harness: driver, spec, architecture, implement, analyze | plus style skills |
| 3 | Style/profile skills imported: pstack `unslop` ([no-session/pstack](https://github.com/no-session/pstack)), ayghri `i-have-adhd`, custom style skill (one-question-at-a-time via question dialog) | build a profile |
| 4 | Imported skills as optional backends: run skill → fold output into current stage doc | suggested by agent or requested by user; no bindings/seams framework |
| 5 | State lives in the target repo under `.checkpoints/` (specs/, architecture/, complaints.jsonl), committed | no store |
| 6 | Stage ordering is **hard** inside the system | implement refuses without approved architecture |
| 7 | The system is **opt-in per unit of work** | trivial work is just done outside it, on request; no classifier |
| 8 | Dialogues happen in conversation but always produce/work on a doc | |
| 9 | Evidence capture minimal: append-only complaints.jsonl (timestamp, stage, gripe, session id) | schema growth is a known doom-loop re-entry point |
| 10 | Scripts: per-skill **standalone Rust crates**, no shared workspace-internal deps, no path deps between skill crates — enforced by a programmatic check over Cargo.tomls | v2's failure was shared-core coupling, not Rust; install step compiles each |
| 11 | Script inventory (candidate): gate, complain, doc-lint | ~3 tiny programs; everything else is Markdown ("pstack rule") |
| 12 | Doc review: declared roles (per-stage roles file: name, review prompt, what it may block on), stage skill runs them as subagents, one round by default; gate checks only that a review record is attached | no programmatic review loop |
| 13 | **Leverage built-ins, don't rebuild**: prefer Claude Code's native features — plan mode for dialogue stages, the Workflow tool for deterministic fan-out in implement, hooks for the hard gate, AskUserQuestion for forks, subagents for roles — and 3rd-party skills as backends | a v3 feature must justify why a built-in doesn't already cover it |
| 14 | **Hash-pinned approval**: skill runs `gate approve <doc>` after an explicit conversational yes; approval records a content hash; implement's gate re-hashes, so any post-approval edit invalidates automatically | gate crate stays tiny |
| 15 | **No-nag budget: 3 human touches per checkpoint** (approve spec, approve architecture, accept report). Approved docs are frozen by convention (edits require explicit re-open, so invalidation is deliberate, never incidental); re-approval shows the diff since last approval and asks one yes/no | |
| 16 | **Resume is file-derived**: implement keeps tickets/progress as files in the checkpoint dir; any fresh session resumes from disk + gate; no session affinity | follows from #5 |
| 17 | **Branch per checkpoint; PRs are plumbing.** Implement works on a branch (worktree when parallel). Ben reviews the *report* (optionally checks out the branch to run things) — never the PR. Acceptance durably authorizes the mechanical tail: open PR, get CI green, resolve conflicts, merge — zero further prompts. Rejection = branch iterates; failure/abandon = branch left unmerged, no revert machinery | exception: a *behavioral* change to what the accepted report claims re-touches Ben; expected rare, else it's complaint evidence |
| 18 | **Gate failure mode (class D)**: agent notes the breakage as a problem, attempts self-repair (rebuild/install), then **fails open, logged loudly** to complaints.jsonl. Breakage never hard-stops real work | |
| 19 | **No override mechanism.** Designed out instead: approvals in a sidecar (recording never self-invalidates); hash over normalized body; branch cut only after architecture approval so approvals travel with it; gate resolves from current checkout root (per-checkout, v2 lesson); `gate status` names every block's cause and its plain-file fix. Ultimate out: the system is opt-in | threat model: gates guard drift/accident, not adversarial agents |
| 20 | **Re-open flow (gate right, contract wrong)**: deliberately edit the approved doc → hash invalidates → short delta dialogue → re-approve from diff (sanctioned 4th touch) → implement resumes on the same branch | covers wrong spec transitively |
| 21 | **Entry surface**: `/checkpoints [idea or slug]` driver reads disk state, says where things stand, routes; the per-stage skills (spec/architecture/implement/analyze) are also directly invocable | two ways in, zero flags |
| 22 | **Style via standard skill loading, no machinery.** unslop / i-have-adhd / custom style skill are installed normally (repo `.claude/` or user-level) and apply through Claude Code's own loading. Checkpoints never loads styles itself | |
| 23 | **Profile skill** (new, in v3): shows which skills are active and where each is from; installs/configures skills for the repo or the user on request; helps discover skills (via built-in skill search/suggest/marketplaces) to build an effective configuration | setup/discovery assistant, not a runtime loader |
| 24 | **No init ceremony**: the driver scaffolds `.checkpoints/` on first use in a repo | |
| 25 | **Complaints storage**: per-target-repo `.checkpoints/complaints.jsonl`, committed, `merge=union` in `.gitattributes` so branch appends never conflict. Entries carry ts, stage, session id, text; auto-entries for gate fail-opens and re-touches | analyze gathers by Ben naming repo paths; a registry only if evidence shows he forgets |
| 26 | **Analyze flow**: gather (skip ids addressed by past reports) → diagnose (cluster; pull transcripts via session id from ~/.claude/projects) → propose (short written recommendations with evidence; "one-off, no change" is a valid verdict) → Ben picks → record (analysis report committed in the checkpoints repo listing addressed/dismissed ids). complaints.jsonl is never mutated — append-only + reports | run in the checkpoints repo |
| 27 | **Full-loop dogfooding**: every accepted proposal becomes a checkpoint in the checkpoints repo — spec (pre-seeded by the proposal's evidence, so short) → architecture → implement, hard gates included. The 3-touch cost is deliberate: it's the anti-spiral mechanism | bootstrap exception: v3's initial build runs the loop by hand (this dialogue) |

## Kill-risk pass outcomes (2026-08-26)

| # | Decision | Notes |
|---|----------|-------|
| 28 | **Adoption-decay signal**: analyze does a read-only `git log` glance per target repo, reporting the ratio of landed work to checkpoints run as a finding. No tracking state, no hooks; the signal exists only when asked for | counters the opt-in system's silent failure mode |
| 29 | **Complaints are self-contained**: the logging agent adds one line of context (what was happening, what was expected) at write time. Transcripts are bonus evidence, never the backbone — they're machine-local and prunable | |
| 30 | **Doc size discipline is a lint rule**: specs say what Ben checks, concisely; role reviews must not balloon docs | v2 lesson: spec verification is conceptual |
| 31 | **Constraint emission is checked**: architecture skill ships a starter constraint catalog (Rust / TS / Python ecosystems); a role-review checklist item asks "which enforceable constraints does this doc emit?" | keeps emission from staying prose |
| 32 | **Scaffold excludes `.checkpoints/` from formatters** (prettier & co.) so prose rewrapping can't false-invalidate hashes; driver status names the accepted-but-unmerged state and resumes the mechanical tail | |

| 33 | **Design approved by Ben 2026-08-26.** Added at approval: no comments anywhere in this repo's code (rs/toml/sh/yaml), enforced as one of the repo's own tests | v3's first emitted constraint, applied to itself |

Accepted risks: gate erosion / fail-open abuse by agents (threat model is drift, not
adversary; loud logging is the backstop); version skew (self-repair + evidence loop).

## Remaining doc-level details (deferred to the design doc / build)

- Exact role lists per stage and their review prompts
- Constraint-emission starter catalog contents
- Complaint JSONL field list; analysis report template
- Driver routing text; gate binary CLI surface
