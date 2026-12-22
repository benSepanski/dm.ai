---
name: spec
description: The spec dialogue. Use when a checkpoint is being started or a spec doc needs drafting or revision - converges an idea into an approved spec through discussion of risks, requirements, user stories, and flows.
---

# spec

Converge the human's idea into `.checkpoints/specs/<slug>.md` through dialogue, then
get it approved. The doc is the deliverable; the conversation is how it gets good.

## Procedure

1. Pick a short kebab-case slug with the human. Start the doc from
   [template.md](template.md) with `status: draft`.
2. **Dialogue.** One question at a time, via the AskUserQuestion dialog when there
   are options — never a batch of prose forks. Recommend a default in the first
   option. Cover, scaled to the size of the change: the problem, requirements,
   user stories, user flows, risks (including possible-but-unconfirmed ones), and
   what is explicitly out of scope. Small change → few questions; do not
   interrogate a 20-line fix.
3. Keep the doc current as answers land — the human can read it at any moment.
4. **What Ben checks**: write conceptually what the human will verify on their own
   data — user-story walkthroughs, intent checks. Never "run the tests and see
   them pass"; test runs are agent evidence and belong to the report, not the spec.
5. **Role review.** Spawn each role in [roles.md](roles.md) as a subagent over the
   draft, in parallel, one round. Fold real findings into the doc; record each
   role's verdict in the doc's Review record section. Do not let reviews balloon
   the doc — fold, don't append.
6. **Lint**, then fix anything it raises:

```bash
".claude/skills/checkpoints/crates/gate/target/release/gate" lint .checkpoints/specs/<slug>.md
```

7. **Approval.** Show the human the final doc (link it, with line jumps for the
   sections that changed last). On an explicit yes — never inferred:

```bash
".claude/skills/checkpoints/crates/gate/target/release/gate" approve .checkpoints/specs/<slug>.md
```

   Set `status: approved` in the frontmatter BEFORE running approve (the hash must
   cover the final text). Commit the doc and the approval record together.
8. Route onward to the `architecture` skill.

## Frozen after approval

Never edit an approved spec in passing. If it needs to change, say so, edit it
deliberately (the hash invalidates automatically), run the short delta dialogue on
what changed, and get a diff-sized re-approval.

## Backends

If a design-dialogue skill (e.g. a mold/shape-style skill) is installed, offer it —
run it, then fold its output into this doc. The doc and the approval flow above stay
the same regardless of backend.
