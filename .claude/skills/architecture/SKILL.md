---
name: architecture
description: The architecture dialogue. Use after a spec is approved - discusses situations (boundaries, failure modes, performance budgets), decides constraints, and produces an approved architecture doc whose constraints the implement stage will emit as the repo's own tooling config.
---

# architecture

Converge an approved spec into `.checkpoints/architecture/<slug>.md` through
dialogue, then get it approved. **Situations, not implementations**: discuss what
must hold and what must never happen — boundaries, failure modes, load and
performance budgets — not function names or file layouts.

## Procedure

1. Read the approved spec. Start the doc from [template.md](template.md) with
   `status: draft`.
2. **Dialogue.** One question at a time, via the AskUserQuestion dialog when there
   are options, recommendation first. Scale depth to the change. For each design
   fork, present the situation it decides, not the code it produces. ASCII
   diagrams over prose for structure.
3. **Constraints.** For every architectural decision that a tool can enforce,
   write a Constraints emitted entry: the rule, the enforcing tool from
   [constraints.md](constraints.md) (or a small script in the repo's own `checks/`
   only when no native tool fits), and where its config lives. These are specified
   here and applied by the implement stage as its first ticket — the repo's own
   toolchain runs them forever, with checkpoints absent.
4. **Role review** per [roles.md](roles.md): parallel subagents, one round, fold
   findings in, record verdicts. The constraint-auditor's question — "which
   enforceable constraints does this doc emit?" — must have a real answer or an
   explicit "none are enforceable here, because …".
5. **Lint**, fix, then on an explicit yes set `status: approved` and approve —
   same commands as the spec skill, pointed at this doc:

```bash
".claude/skills/checkpoints/crates/gate/target/release/gate" lint .checkpoints/architecture/<slug>.md
```

```bash
".claude/skills/checkpoints/crates/gate/target/release/gate" approve .checkpoints/architecture/<slug>.md
```

   Commit doc and approval record together. **The implementation branch is cut only
   after this approval** — approvals must travel with the branch.
6. Route onward to the `implement` skill.

## Frozen after approval

Same rule as specs: deliberate edits only, hash invalidates, delta dialogue,
diff-sized re-approval. If implementation discovers the architecture is wrong,
that is the sanctioned re-open flow — never silently diverge from the doc.
