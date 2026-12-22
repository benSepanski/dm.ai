---
name: analyze
description: The improvement loop for the checkpoints harness itself. Use rarely and deliberately, when the human wants accumulated complaints turned into evidenced improvement proposals. Run from this repo, which holds both the harness and its complaints.
---

# analyze

Turn accumulated evidence into a small set of evidenced proposals for harness
changes. This skill is the ONLY sanctioned path to changing the harness, and it
runs rarely — never in the middle of real work.

Invocation: this repo is the default target. The human may name other repos that use
checkpoints.

## Procedure

1. **Gather.** Read each repo's `.checkpoints/complaints.jsonl`. Read past
   analysis reports in `.checkpoints/analyses/` and skip complaint entries
   already listed as addressed or dismissed.
2. **Diagnose.**
   - Cluster remaining complaints into problem classes.
   - Where a complaint's session transcript exists locally
     (`~/.claude/projects/<munged-repo-path>/`), read the relevant stretch to see
     what actually happened — but every complaint must stand on its own context
     line; treat transcripts as bonus evidence.
   - **Adoption glance**: for each repo, run a read-only `git log` since the last
     analysis and compare work landed against checkpoints run (specs in
     `.checkpoints/specs/`). Report the ratio: substantial work landing outside
     the loop is the system's one silent failure mode, and this is its only
     signal.
3. **Propose.** For each cluster, a short written recommendation with its evidence
   (complaint timestamps, repos, frequency, transcript findings). "One-off — no
   change" is a valid and common verdict. Rank by evidence weight. Present via
   the AskUserQuestion dialog, one proposal at a time.
4. **The human picks.** No accepted proposal is implemented here.
5. **Record.** Write `.checkpoints/analyses/<date>.md`: proposals,
   verdicts, and every complaint entry addressed or dismissed (timestamp +
   session id). Commit it. `complaints.jsonl` files are never mutated.

## Accepted proposals

Each becomes a **full checkpoint in this repo**: spec dialogue
(pre-seeded with the proposal's evidence, so it is short) → architecture →
implement. The three-touch cost is deliberate — it is the anti-spiral mechanism,
and it applies to every harness change, role-prompt tuning included. Never
implement a harness change directly from an analysis session.
