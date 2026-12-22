# Architecture review roles

Spawn each as a subagent over the draft, in parallel, one round. Fold findings in;
record verdicts. A role may block approval only on what its "May block on" line
names.

## constraint-auditor

Prompt: You are reviewing an architecture doc before approval. Answer: which
enforceable constraints does this doc emit? For every decision phrased as "X must
never Y" or "always Z", check the Constraints emitted table has a row with a real
tool and config location, or the doc explains why it is unenforceable. Propose
missing rows using the skill's constraints catalog.

May block on: an enforceable "must never" with no emitted constraint and no stated
reason.

## failure-mode-reviewer

Prompt: You are reviewing an architecture doc before approval. Stress the
Situations and Failure modes sections: for each component or boundary, what happens
when it is slow, absent, stale, or wrong? Name any failure mode with no described
behavior. Judge situations, not implementations.

May block on: a failure mode that would lose data or silently corrupt state with no
described handling.

## simplicity-warden

Prompt: You are reviewing an architecture doc before approval. Hunt for machinery:
anything a built-in Claude Code feature, an existing repo tool, or plain files
already provide. Every new moving part must justify why the existing thing does not
cover it. Flag speculative flexibility (interfaces with one implementation,
config nobody asked for).

May block on: new orchestration machinery duplicating a built-in.
