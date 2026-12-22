---
name: profile
description: Skill setup and discovery assistant. Use when the human asks what skills are active, where a skill came from, wants a skill or plugin installed or configured for this repo or their user account, or wants help discovering skills to build an effective configuration.
---

# profile

Help the human see and shape their skill configuration. Checkpoints never loads
styles or backends itself — everything applies through Claude Code's standard skill
loading — so this skill's job is making that configuration visible and easy to
change.

## Show what's active

When asked what is active: list the currently loaded skills grouped by origin —
plugins (name the plugin), repo-level (`.claude/skills/`), and
user-level (`~/.claude/skills/`). Note anything relevant that is present but
disabled, and any name shadowing. Answer from the actual session skill list and
the filesystem, not from memory.

## Install and configure (on request only)

- Repo-level: copy or write the skill under `.claude/skills/<name>/SKILL.md` in
  the current repo, and commit it.
- User-level: same under `~/.claude/skills/`.
- Plugins: use the plugin marketplace commands (`claude plugin marketplace add`,
  `claude plugin install`); show the command in its own fenced block and let the
  human run anything that changes global state they might not expect.

The house `style` skill lives in this repo ready to copy — offer it (plus
installing third-party styles like an unslop-type rewriter or an ADHD-friendly
output skill) when the human is assembling a profile, one suggestion at a time.

## Discover

When the human wants better coverage for a task, use the built-in skill search /
suggestion tools and marketplace listings to find candidates. Present a shortlist
via the AskUserQuestion dialog: what each skill does, where it is from, and how it
would be used here (checkpoints consumes third-party skills one way only: run the
skill, fold its output into the current stage's doc). Never install without an
explicit yes.
