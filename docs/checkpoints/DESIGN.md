# checkpoints v3 — design

> Moved from the `claude-panski` repo on 2026-12-22, when this workflow came to live in
> dm.ai. The text below is the original record: where it says plugin, checkpoints repo or
> `analyses/`, read `.claude/skills/`, this repo and `.checkpoints/analyses/`.

Status: **approved by Ben, 2026-08-26**. Derived from the 2026-08-26 design dialogue
([DESIGN-NOTES.md](DESIGN-NOTES.md) holds the decision-by-decision record). This document
describes situations and constraints, not implementations.

## 1. Why v3

v2 spiraled structurally, not accidentally:

- **Overfitting** — features were added against individual incidents, never a spec.
- **Feature interaction** — those features then caused their own problems.
- **Change amplification** — a shared-core Rust workspace (20+ crates, everything
  depending on `core`/`seams`) turned small changes into large work.

There was no stable architecture to converge toward, so effort fed the harness instead
of the work the harness exists for.

**Closure goal.** v3 is done when it is stable and closed enough that (a) Ben uses it
in other repos and touches the checkpoints repo only rarely, on evidence, and (b) an
agent could eventually maintain it autonomously. Dogfooding is the closure proof.

## 2. Requirements

1. **Opt-in.** The system governs only work explicitly started as a checkpoint.
   Trivial work is done outside it, on request. A repo with no active checkpoint
   behaves as if checkpoints does not exist.
2. **Three human touches per checkpoint**: approve spec, approve architecture, accept
   report. Everything else is autonomous. No re-prompting loops.
3. **Hard stage ordering inside the system**: implement cannot start without approved
   spec and architecture docs, enforced by a program, not prose.
4. **Never hard-blocked by breakage**: broken machinery self-repairs if it can, then
   fails open with a loud log entry. There is no scenario where Ben must fix the
   harness before continuing real work.
5. **Everything is Markdown unless determinism pays** (the pstack rule). Code exists
   only where a program materially outperforms agent judgment.
6. **Leverage built-ins and third-party skills; never rebuild them.** Plan mode,
   Workflow, hooks, the question dialog, subagents, standard skill loading. A v3
   feature must justify why a built-in doesn't already cover it.
7. **Evidence over intuition.** Harness changes happen only through the analyze loop,
   each backed by recorded complaints. The improvement loop itself pays the full
   checkpoint cost.
8. **State is files in the target repo**, committed. Any session on any machine can
   resume from disk.
9. **No comments in this repo's code.** Rust, TOML, shell, YAML — the code says what
   it does or gets rewritten until it does. Enforced by the repo's own test suite,
   as v3's first emitted constraint applied to itself.

## 3. The loop

```
you: "let's do X"                                   ← opt-in moment
  ▼
[SPEC DIALOGUE]      one question at a time, doc grows in
                     .checkpoints/specs/X.md — risks, requirements,
                     user stories, flows; declared role reviewers
                     pass over the draft; backends (e.g. /mold) optional
  ▼  APPROVE (touch 1, hash-pinned)
[ARCHITECTURE        situations, not implementations: boundaries,
 DIALOGUE]           failure modes, perf budgets — and CONSTRAINTS
                     emitted as target-repo tooling config (lint rules,
                     import bans, CI gates). Checkpoints writes them;
                     the repo's own toolchain runs them forever.
  ▼  APPROVE (touch 2, hash-pinned) — branch is cut only after this
[IMPLEMENT]          gate verifies both approvals; work happens on a
                     branch (worktree when parallel); tickets/progress
                     kept as files; ends in a report of user-story
                     walkthroughs on Ben's own data
  ▼  ACCEPT (touch 3)
[MECHANICAL TAIL]    open PR → CI green → resolve conflicts → merge.
                     Zero further prompts. PRs are plumbing for
                     serialization, never a review surface.

cross-cutting        friction → .checkpoints/complaints.jsonl (append-only)
rarely               [ANALYZE] complaints + transcripts + a read-only
                     git-history glance → evidenced proposals → each
                     accepted one becomes a full checkpoint on the
                     checkpoints repo itself
```

### Flow variants

- **Resume**: all state is files; the driver derives "where am I and what's next"
  from disk, including the accepted-but-unmerged state, whose tail it resumes.
- **Rejection**: feedback recorded, the branch iterates. **Failure/abandon**: the
  checkpoint closes, the branch stays unmerged — recoverable, inert. No revert
  machinery; main only ever holds accepted work.
- **Re-open** (the contract is wrong): deliberately edit the approved doc — the hash
  invalidates it — hold a short delta dialogue, re-approve from the diff (the
  sanctioned fourth touch), implement resumes on the same branch.
- **CI exception**: if making CI green forces a behavioral change to what the
  accepted report claims, that re-touches Ben. Expected rare; each occurrence is
  auto-logged as evidence.

## 4. Approvals and gates

**An approval is a content hash.** After an explicit conversational yes, the skill
runs `gate approve <doc>`; the approval record (a sidecar, never inside the hashed
doc) stores a hash of the normalized doc body. The implement gate re-hashes: any
post-approval edit invalidates automatically and re-approval is diff-sized — you see
what changed since your last yes, never a full re-read. Approved docs are frozen by
convention; edits happen only through explicit re-open, so invalidation is always
deliberate, never incidental.

**Wrong blocks are designed out, not overridden.** There is no override mechanism.

| Wrong-block class | Design-out |
|---|---|
| Self-invalidation (recording approval changes the doc) | approvals live in a sidecar |
| Formatter/whitespace churn | hash over a normalized body; scaffold excludes `.checkpoints/` from formatters |
| Branch can't see approvals | branch is cut only after architecture approval |
| Path/cwd confusion | gate resolves from the current checkout's root, per-checkout |
| Stale arming marker | the marker is a plain file; `gate status` names every block's cause and its one-step fix |
| Machinery broken | self-repair, then fail open + loud complaint entry |
| Gate right, contract wrong | the re-open flow |

**Threat model**: gates guard against drift and accident — an agent skipping the
dialogue, a doc changing after approval. They do not defend against an agent that
deliberately dismantles marker files; the complaint log and git history catch that,
and harness complexity is not spent on it.

## 5. Repository shape

```
checkpoints (v3, fresh repo — v2 hard-deleted, plugin version ticked)
├── skills/
│   ├── checkpoints/    driver: /checkpoints [idea|slug] — reads disk,
│   │                   says where things stand, routes; scaffolds
│   │                   .checkpoints/ on first use (no init ceremony)
│   ├── spec/           stage skill + roles file + doc template
│   ├── architecture/   stage skill + roles file + constraint catalog
│   ├── implement/      stage skill + report template
│   ├── analyze/        the improvement loop
│   └── profile/        shows active skills and their origins; installs/
│                       configures skills for repo or user on request;
│                       helps discover skills for an effective setup
└── (per-skill crates live inside the skill dirs that need one)
```

- Stage skills are directly invocable; the driver is the everyday entry. Two ways
  in, zero flags.
- **Per-skill standalone Rust crates**, compiled at install. No shared workspace-
  internal crates, no path dependencies between skill crates — enforced by a
  programmatic check over the `Cargo.toml`s (v3's own medicine applied to itself).
  If two skills ever need shared code, that is an architecture-dialogue event.
- Script inventory: `gate` (approve/check/status), `complain` (well-formed append),
  doc-lint (template + size conformance; may fold into `gate`). Everything else is
  Markdown.
- **Role reviews are data, not machinery**: each dialogue stage ships a roles file
  (role name, review prompt, what it may block on). The stage skill runs the roles
  as subagents, one round by default, folds feedback in; the gate checks only that
  a review record is attached. The architecture roles include the checklist item
  "which enforceable constraints does this doc emit?"
- **Backends**: the stage skills suggest imported skills (or use them on request)
  by one pattern only — run the skill, fold its output into the current stage's
  doc. No bindings registry.
- **Style comes from standard skill loading**: unslop, i-have-adhd, and a custom
  one-question-at-a-time style skill are installed normally (repo `.claude/` or
  user-level). Checkpoints ships zero style-loading machinery; the profile skill
  helps set this up.

## 6. Target-repo footprint

```
.checkpoints/
├── specs/<slug>.md            committed; contract + what Ben checks
├── architecture/<slug>.md     committed; situations + emitted constraints
├── approvals/                 sidecar hash records
├── run/<slug>/                tickets, progress — resumable from disk
└── complaints.jsonl           committed; append-only; merge=union
```

Emitted constraints live in the *repo's own config* (ESLint/ruff/clippy rules,
import-linter/cargo-deny/dependency-cruiser, CI gates, perf assertions in tests) —
they keep enforcing with checkpoints absent.

## 7. The improvement loop

Complaint entries carry timestamp, stage, session id, the gripe, and one line of
self-contained context added at write time (transcripts are bonus evidence — they
are machine-local and prunable). Auto-entries: gate fail-opens, CI re-touches.

`analyze <repo paths...>`, run rarely, in the checkpoints repo:

1. **Gather** each repo's complaints, skipping ids addressed by past reports.
2. **Diagnose** — cluster; pull linked transcripts where available; glance
   read-only at each repo's git history to report the ratio of landed work to
   checkpoints run (the adoption-decay signal — the opt-in system's only failure
   mode that produces no complaints).
3. **Propose** — short written recommendations, each with its evidence; "one-off,
   no change" is a valid verdict.
4. **Ben picks.**
5. **Record** — an analysis report committed in the checkpoints repo listing
   addressed and dismissed ids. `complaints.jsonl` is never mutated.

Every accepted proposal becomes a **full checkpoint on the checkpoints repo** —
spec (pre-seeded by the proposal's evidence, so short) → architecture → implement.
The three-touch cost is deliberate: it is the anti-spiral mechanism, and it applies
to every harness change, role-prompt tuning included. Bootstrap exception: v3's
initial build runs the loop by hand (the design dialogue this document came from).

## 8. Non-goals (dropped from v2)

Time budgets and the monitor, the phasegraph scheduler, the tracker store, the
seams/bindings registry, the dashboard, trace/casefile/metrics crates, revert-on-fail
machinery, purity drills, stop guards, per-worktree override switches, and the
delivered-not-closed serialization rule. Where a need survives (serialization,
failure recovery, status), git and the mechanical tail provide it.

## 9. Kill risks, standing

| Risk | Counter |
|---|---|
| Adoption decay (silent, since opt-in) | analyze's git-history glance |
| Dialogue fatigue → rubber-stamp approvals | one-question style, scaled question depth, doc-size lint, role reviewers carry the reading load |
| Evidence rot | self-contained complaints; committed per-repo |
| Constraint emission stays prose | starter catalog + role checklist item |
| Delivered-but-unmerged hangs | driver status names it and resumes the tail |
| Doom loop re-entry | full-loop dogfooding for every harness change; complaint schema frozen at MVP |

## 10. MVP acceptance

v3 is accepted when, in a real other repo (not this one):

1. A real feature goes idea → spec dialogue → architecture (with at least one
   emitted, running constraint) → implement → report → auto-merged, with exactly
   three touches.
2. A trivial fix is done outside the system with zero checkpoint overhead.
3. A deliberate post-approval doc edit is caught by the gate, and re-approval takes
   one diff-sized yes.
4. Killing the session mid-implement, then resuming in a fresh session, continues
   from disk without re-prompting.
5. A complaint logged during the above appears, self-contained, in an analyze run's
   proposals.

And in this repo itself: `cargo test` in `checks/` fails on any code comment and on
any shared/path-linked crate between skills — both constraints running from day one.
