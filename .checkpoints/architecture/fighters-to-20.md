---
slug: fighters-to-20
status: approved
---

# Both Fighters to level 20 — architecture

> Delta on the level-up, edits-and-exceptions and dm-abilities architectures: every boundary,
> failure mode and constraint there stays in force unless this document says otherwise.

## Situations

- **A finished choice is never enlarged.** Later levels change facts that earlier choices were
  counted from: more Intelligence means another skill and language, more weapon masteries come
  at set levels, and a feat may grant a skill the character already has, which earns a
  replacement. Each addition is its own choice on the level that grants it. Pickers made
  at creation count only what the character had at creation. What must never happen: a finished
  level becoming incomplete because a later one raised a number.
- **A feat's own choice belongs to the feat.** Today four Pathfinder feats taken at level 2 or
  3 (Additional Lore, Skill Training, Multilingual, Canny Acumen) never ask for their choice
  and so do nothing. That was confirmed in the current build. From now on, every place that can
  hold a feat has a short numbered list of follow-up choices. Each opens when the one before it
  needs it, including when a feat grants another feat, and all clear when the feat changes. The
  longest chain found in the published feats is four; the data must fit the list. This uses the
  existing choice and dependency mechanics. Two copies of a repeatable feat never share a choice.
- **Missed choices are asked for later, without touching history.** This is Pathfinder only. A
  character that already holds one of those feats gets an "Unfinished from earlier levels" step
  in its next level-up, and must answer it to finish that level. Until then the sheet says the
  choice is missing. A character at its cap, such as a level-3 Wizard, answers it by reopening
  the level that holds the feat. A missed choice in a level that isn't being corrected never
  blocks a rename, another correction or its Apply. Reopening a level before a late answer
  removes that answer, as the preview already shows for any later choice, and asks again.
  Answers saved in today's choice slots stay valid there.
- **Eligibility is judged when choosing, not when loading.** Today some prerequisites are
  enforced while a saved character is replayed, so a corrected rule could leave an old character
  stuck on old rules. From now on there is one door: adding a choice to a build refuses any feat
  its card shows as unavailable, for whatever reason. Creation, level-ups, corrections, random
  characters and direct requests all pass through it. Replay stops only for damaged data or an
  unknown choice. This also closes a gap in the current build, where creation offers some
  level 2 and 3 general feats and accepts them.
- **Old picks survive the rules update.** Every published ID stays, and every character that
  could be finished under the old version replays under the new one. An old pick that the
  corrected rules would refuse is kept and named, never removed. It is a notice, not a blocker:
  the character can still be renamed, corrected and levelled. Corrections refuse problems the
  new build adds and tolerate those the old build already had. A follow-up answer that no longer
  has a question is kept, does nothing, and is named too.
- **The rules review tells the whole story.** It lists changed numbers, as now, and also missing
  choices, old picks that would now be refused, and answers that no longer apply. A character
  with any of these is not treated as identical and moved on quietly. A level-up in progress
  keeps its picks, and any that no longer fit appear on its checklist.
- **Limits use the character's own numbers.** Boost halves, score maximums, prerequisites and
  numbers of picks come from the build alone. Skill increases stop at expert before level 7 and
  at master before 15. DM changes are added afterwards, when the sheet is
  calculated. A DM's +1 Strength can neither complete a half boost nor use up D&D's limit of 20.
- **Progression is a table, not code.** Each class record says, per level, which choices open,
  which features arrive and how scaling values change (ranks, uses, dice, number of masteries).
  Feature and feat effects that grow with level carry their own steps, such as Canny Acumen's
  expert, then master at 17. Calculation code compares no level with a number and names no
  feature; the two places that do so today move into data. The cap is the last level in the
  table: 20 for both Fighters, 3 for the Wizard.
- **A feat's effects say what is calculated.** Anything not listed as an effect is text, and the
  existing "not applied" wording says what is left to the table. No separate label can drift from
  that. The reference checker compares effects with the pinned Pathfinder source: a permanent
  change to a sheet value that we don't calculate fails unless a reviewed waiver explains why.
  This would have caught Untrained Improvisation, which changes nothing today. The D&D source is
  plain text and can't be compared this way, so its dozen or so feats are reviewed by hand, each
  with a recorded reason.
- **Prerequisites are a closed list of five kinds**, combined with "all of" or "any of":
  attribute, rank (skills and Perception), something the character has (feat, feature, heritage
  or spellcasting), sense, and "ask the table". An unknown kind fails the build of the data;
  today it silently passes. "Ask the table" never blocks, and is shown on the card and beside
  the feat on the sheet. Feats published as 1st level only are marked, and later levels don't
  offer them.
- **Weapon groups are chosen twice.** The group chosen at 5 sets that level's proficiency. At 13
  every weapon improves and a group is chosen again, which may differ. Each weapon takes its
  best applicable rank, and the breakdown names the feature that gave it.
- **The next level is an offer, not a state.** Finishing a level saves exactly as today. The page
  then offers the next level through the existing start action. Closing the page at any moment
  leaves a finished character or a normal level in progress.
- **A long list stays quick to use.** A card lists only feats the character's level allows,
  highest level first. Feats that can't be taken stay visible with a reason. The browser shows
  what the engine sends and decides nothing about eligibility.

## Boundaries

```
rules-data/  class tables · feats (effects by level, prerequisites, handling)
   │   ▲ checked offline by reference-check against the pinned sources
   ▼
ruleset-pf2e / ruleset-dnd5e
   per-level choices ─ follow-up choices ─ build limits (no DM values)
   Pathfinder only: "unfinished from earlier levels"
   derive sheet = build + level steps ── then DM abilities
   ▼
engine-core   replay (never judges eligibility)
              adding a choice (refuses what its card shows as unavailable)
              checklist (reports it)
   ▼
server        same routes and storage · review and corrections report old picks
   ▼
ui            finish screen offers the next level; grouped feat list
```

- No new route, document state or file format. Existing character files need no upgrade.
- Engine and server still name no game, level or feature.
- DM abilities keep their contract. New feats become grantable from the same records. A granted
  repeatable feat counts separately from a chosen one; anything else still counts once.

## Failure modes

| What goes wrong | What the system does | What the player sees |
|---|---|---|
| Server or browser stops mid-level or between levels | Existing saves apply | The finished level, or the level in progress to resume |
| Next level pressed twice or from two tabs | The existing start action lands on the one pending level | The same level in both |
| A boost or skill is changed after a feat relied on it | The feat stays and is reported as not allowed | A checklist entry naming the feat; the level can't finish until fixed |
| The feat behind a follow-up is changed | Its follow-ups are cleared together | The existing "this will clear" prompt |
| A character holds a feat that was never asked about | Asked in the next level, or by reopening the feat's level | "Choice not made" on the sheet until then |
| An old pick breaks a corrected prerequisite | The pick is kept; nothing is blocked | The rules review names it; level-ups show a notice |
| A corrected feat no longer asks its question | The old answer is kept and does nothing | The rules review names it |
| An older build opens a character on the new rules | The existing version guard refuses changes; the file is untouched | The saved sheet, with changes unavailable |
| A saved character has an unknown choice or damaged data | Refused as today; the file is untouched | The existing problem message |
| Every option for a required choice is used up | The choice opens a wider published list, or is not opened | Never a level that can't be finished |
| A prerequisite can't be judged | The feat can be taken | "Not checked" on the card and the sheet |
| Class table, feat or prerequisite data is wrong in shape | The app refuses to build with it | Nothing; it never ships |
| A record disagrees with the pinned source | The reference check fails unless a reviewed reason exists | Nothing; it never ships |
| Browser and server were built from different rules | The existing version guard applies | The existing reload or review message |

## Performance budgets

Asserted in `checks/perf.rs` in the repo's normal test build.

- Replaying a level-20 character: under 10 ms, in either game.
- Showing any level up to 20, options and checklist included: under 20 ms.
- Checking a corrected level-20 build, every level: under 100 ms.
- A level-20 sheet with 50 DM abilities: under 30 ms. The level-3 limit of 20 ms stays.
- Existing limits stay: archive saves under 500 ms, browser engine at most 2,621,440 bytes, and
  Rust tests under 20 s including random builds to 20.

## Constraints emitted

`checks/leveling.rs` is one new test target, registered in `checks/Cargo.toml`. Existing checks
for published IDs, crate layering, one ruleset not using another, and licences still apply.

| Rule | Enforced by | Config lives at |
|---|---|---|
| Random legal builds reach the cap in both games with an empty checklist at each level, and every earlier level is still complete at the end | Seeded random levelling to the cap | `checks/random_mint.rs` |
| Both Fighters' tables reach exactly 20 and the Wizard's exactly 3, with every level present | Per-class table check, replacing today's single cap | `checks/rules_data.rs` |
| Every feat that needs a choice asks for it in every place that can hold it, and clears with it; chains fit the list | Table test over every feat and holder; data check | `checks/leveling.rs`, `checks/rules_data.rs` |
| Every character finished under the previous rules replays with its picks unchanged, can be accepted, renamed, corrected and levelled; missing, refused and unused choices are named | Characters saved from the current release (random builds, one mid-level), plus hand-made holders of the four unasked feats, a pick a corrected rule refuses, and an answer with no question | `checks/fixtures/compat/`, `checks/compat.rs` |
| Nothing a card shows as unavailable can be added; replay never refuses for eligibility | Every prerequisite kind, wrong level, 1st-level-only and already-taken feats, tried directly against the real server and then broken after the pick | `checks/leveling.rs`, `checks/api_authority.rs` |
| "Ask the table" feats can be taken and are marked on card and sheet | Test over every such record | `checks/leveling.rs` |
| Boost halves, score limits, prerequisites and pick counts ignore DM abilities | Existing no-effect-on-choices test, extended to level 20 and near every limit | `checks/abilities.rs` |
| Effect and prerequisite kinds are closed lists, and every kind is handled | Typed parsing that rejects unknown values; exhaustive matches with `clippy::wildcard_enum_match_arm` denied on the effect and prerequisite functions | each ruleset's source |
| Every calculated effect really changes the sheet | Table test: grant or choose each feat with an effect at each of its steps and require the change | `checks/leveling.rs` |
| Calculation code compares no level with a number above 1 and names no class, feature or feat | Source scan, extending the existing one; test files excluded | `checks/class_isolation.rs` |
| Records match the pinned source at every level: level, prerequisites, repeatability and permanent effects; omissions are listed with reasons | Reference checker extended to all levels and to D&D's general and Epic Boon feats; CI requires those fields in the committed attestation | `crates/reference-check/`, `checks/attestation.rs` |
| Progression matches the published tables | Hand-checked characters at 5, 10, 15 and 20 in both games, with a source noted per value | `checks/fixtures/`, `checks/replay.rs`, `checks/dnd5e.rs` |
| Weapon groups, half boosts, skill limits at 6/7 and 14/15, extra skills, replacement skills, languages running out, retroactive Constitution, score limits and repeatable feats behave as published | A forced case for each, including changing the choice afterwards | ruleset unit tests |
| DM grants, clones, corrections, crashes and older builds work at high level | Existing suites with a level-20 character added | `checks/abilities.rs`, `clone.rs`, `edits.rs`, `crash_harness.rs`, `version_guard.rs` |
| Browser and server agree at level 20 | Parity test | `ui/src/engine/parity.test.ts` |
| The next level is offered, declined and resumed correctly; lists show the highest level first, omit feats above the character's level, and work by keyboard at 375, 768 and 1440 | Browser walkthroughs | `ui/e2e/level-up.spec.ts` |
| Speed and size limits above | Asserting tests and the CI size step | `checks/perf.rs`, `.github/workflows/ci.yml` |

That the browser decides nothing about eligibility is left to code review: it has no rules data
to decide with, which the existing layering check enforces, and the server refuses regardless.
The engine's own use of the word "level" stays left to review, as `level-up.md` records.

Left to Ben's review: whether shortened feat text reads correctly, whether nineteen levels feel
quick, and whether a level-20 sheet is easy to use at the table.

## Build order

1. Save old characters from the current release, before any rule changes.
2. Eligibility, follow-up choices and unfinished choices, proven at levels 1–3.
3. Both class tables to 20, with only the feats already shipped.
4. Feats by level, checked against the source as they land.

After step 3 both Fighters reach 20, so the spec's fallback (Pathfinder feats above 10 move out)
is available at any point after it, on Ben's say.

## Review record

| Role | Verdict | Folded in |
|---|---|---|
| constraint-auditor | block, resolved | Level numbers in code now have a scan; caps pinned per class; reference checks extended past level 1; forced cases for skill limits, 1st-level feats and languages. |
| failure-mode-reviewer | advice, folded | Missed choices and old picks never block renames or corrections; one door refuses bad picks; the review names them; unused answers and replacement skills covered. |
| simplicity-warden | advice, folded | No handling label; numbered follow-up list; unfinished choices kept to Pathfinder; five prerequisite kinds; existing compatibility fixtures reused; checks merged. |
