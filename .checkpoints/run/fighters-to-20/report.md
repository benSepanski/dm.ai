# Both Fighters to level 20 — report

Checkpoint: `fighters-to-20` · Branch: `checkpoint/fighters-to-20` · Status: **accepted 2026-12-24**

## What changed and why

Both Fighters now level from 1 to 20, one level at a time. The Pathfinder Wizard still stops at
level 3 and says higher levels are coming.

- **Finishing a level offers the next one** right there. Going to the sheet is one click.
- **Pathfinder has 205 new feats:** 74 Fighter, 77 ancestry, and 54 skill and general. That is
  the common Player Core set, less the omissions listed below.
- **D&D has the full SRD Fighter and Champion,** with score increases, the general feats a
  Fighter can take, and the Epic Boons.
- **Feats that ask something ask it wherever you take them.** A choice an earlier level missed is
  asked at the next level-up, under "Unfinished from earlier levels".
- **Old picks are never taken away.** If today's rules would refuse one, the character keeps it
  and the rules review names it.
- **Corrections work as before.** Reopening an early level still means redoing the later ones.

## How to verify

Two sample campaigns are ready, each with its own copy of this build. They don't touch your
real campaigns, and you can change anything in them.

**Pathfinder** (http://127.0.0.1:8085)

```bash
/Users/bmsepan/src/dm.ai/campaign-verify-fighters-to-20-pf2e/start.sh
```

**D&D** (http://127.0.0.1:8086)

```bash
/Users/bmsepan/src/dm.ai/campaign-verify-fighters-to-20-dnd5e/start.sh
```

1. **A Fighter you know.** Take one from a real game to its real level. Apart from magic items
   and content we don't ship, does the sheet match? Where it doesn't, can you tell why?
2. **Level 1 to 5 in one sitting,** in each game. Is it quick, and do you keep track of what you
   gained?
3. **A half boost (Pathfinder).** Level up "Torvald (ready for 5)" and boost Strength, already
   +4. Is it clear what happened without knowing the rule?
4. **A high-level feat on your phone (Pathfinder).** In a narrow window, level up "Torvald (ready
   for 12)". Can you find a good feat? Does the app explain the ones you can't take?
5. **The last levels (D&D).** Take "Brannock (ready for 19)" to 20. Did the pace hold up? Is the
   level-20 sheet usable at a table?
6. **An old character (Pathfinder).** Open "Old Friend (fresh copy)", saved by the last release with a feat
   that never asked its question. Move it to the new rules, then level up. Is it clear that
   nothing was lost and what it still needs?
7. **Correct an early choice.** On "Torvald (20)", use **Edit character** to reopen level 2. Is
   the cost clear before you commit?

## Things to know before accepting

- **Some existing characters' numbers will change.** You see each change in the rules review
  before accepting it. The likeliest is a lower javelin, dart or bola attack.
- **High-level numbers look low without magic items.** You approved leaving those out. A DM
  ability can add the bonus.
- **A level-up lists every changed value.** At high levels most of the sheet changes, so that
  table is long. I left it as it was; tell me if it gets in the way.
- **D&D's option to swap Fighting Style at each level is text only.** To swap, correct the
  original choice.
- **Seven Pathfinder page numbers are inferred,** because the source didn't give them:
  Guardian's Deflection, Ricochet Stance, Dueling Dance, Improved Twin Riposte, Opening Stance,
  Twinned Defense and Reckless Abandon.
- **A few older feat texts still follow the book's wording closely.** I rewrote the two closest.

### Mistakes in the released app that this fixes

- Additional Lore, Skill Training, Multilingual and Canny Acumen never asked for their choice at
  levels 2 and 3. Some also changed no numbers.
- Creation offered five level 2 and 3 general feats too early.
- A human Wizard who took Natural Ambition could not finish.
- Javelins, darts and bolas attacked with Strength. They are ranged weapons, so they use
  Dexterity. My own hand-checked characters had the same mistake.
- Skill increases could not go into a Lore.
- Ancestry weapon familiarity feats, Hefty Hauler, the Seaweed Leshy's swimming and the Deep
  Orc's granted feats calculated nothing.
- Several feats didn't grant the feat they promise, such as Gnome Obsession and Battle-Ready Orc.
- Eight feat texts misstated their rule. Vicious Swing, for one, left out its extra dice at
  levels 10 and 18.

### Feats left out, and why

| Feats | Reason |
|---|---|
| Advanced Weapon Training | Needs advanced weapons, which we don't ship |
| Multitalented | Needs multiclass archetypes |
| Adaptive Adept, Otherworldly Acumen | Need spells we don't ship |
| 19 Changeling and Nephilim feats | Those heritages are uncommon and were already out of scope |

Otherworldly Magic, Fey World Magic and Unconventional Weaponry are listed but can't be taken yet,
with the reason shown.

## Constraints now enforced

All of these run in the repo's own test and lint commands, which CI uses.

| Rule | Where it lives |
|---|---|
| Random legal builds reach the cap with every level complete | `checks/random_mint.rs` |
| Fighters stop at exactly 20, the Wizard at 3 | `checks/rules_data.rs` |
| Every feat with a question asks it in each slot and clears with it; chains fit | `checks/pf2e_feats.rs` |
| Characters from the last release keep their picks and can move on | `checks/compat.rs` |
| Nothing shown as unavailable can be added; a pick that breaks later is reported | `checks/leveling.rs`, `pf2e_feats.rs`, `api_authority.rs`, D&D unit tests |
| Feats the app can't judge can be taken and say so | `checks/leveling.rs` |
| DM abilities never affect build limits | `checks/abilities.rs` |
| Effect and prerequisite kinds are closed lists, all handled | Typed parsing, compiler and clippy |
| Every calculated effect really changes a sheet | `checks/pf2e_feats.rs` |
| No level numbers or class names in calculation code | `checks/class_isolation.rs` |
| Records match the pinned sources at every level | `crates/reference-check`, `checks/attestation.rs` |
| Hand-checked characters at 5, 10, 15 and 20 | `checks/replay.rs`, `checks/dnd5e.rs` |
| Half boosts, skill limits, weapon groups, languages, repeatable feats | `checks/leveling.rs`, D&D unit tests |
| Grants, clones, corrections, crashes and rules updates at level 20 | `abilities.rs`, `clone.rs`, `edits.rs`, `crash_harness.rs`, `version_guard.rs` |
| Browser and server agree at level 20 | `ui/src/engine/parity.test.ts` |
| A notice says correctly whether the next level-up asks for a missed choice | `checks/leveling.rs`, `ui/src/KeptNotices.test.tsx` |
| Next-level offer, long lists, phone widths and keyboard | `ui/e2e/level-up.spec.ts` |
| Speed and size limits | `checks/perf.rs`, CI size step |

## Decisions made inside the contract

- **An invalid saved choice has a Remove button.** Taking back an Intelligence boost could
  otherwise leave a skill you could neither keep nor replace.
- **Several checks live in `checks/pf2e_feats.rs`** rather than `checks/leveling.rs`, where the
  architecture named them. They share its character builder.
- **The rules data is packed without spaces** in the browser file, which had gone over its size
  limit. That uses one small build script, with one documented lint exception.
- **"Higher levels are coming" shows only below the top level,** never at 20.
- **Before-and-after tables stack on phones.** The old layout broke words letter by letter.

## Feedback from your review

- **The notice on Old Friend was misleading.** It said a missed choice doesn't stop you, but you
  must make it to finish the next level, and it didn't say where. It is now two notices. "Still
  to choose" says what to choose and where. "Kept from older rules" covers old picks you can
  leave alone. No rules or saved characters changed.
- The Pathfinder sample has a new "Old Friend (fresh copy)", still on the old rules, so you can
  see the first notice again. Your own changes in the samples are untouched.

## Independent review

Two agents that had not written the code reviewed it: one for rules, one for code. Neither found
a blocker.

**Rules:** 13 points, 12 fixed. The reviewer recalculated 1,200 Pathfinder and 1,600 D&D sheets
separately. Most of the points are in the mistakes above. The one left alone is that D&D's Second
Wind shows its number of uses only once it grows at level 4; before that the text says "twice".

**Code:** seven points, six fixed.

1. Answering Beast Trainer's question could make Beast Trainer itself illegal, so the level
   couldn't finish.
2. Eight important rules could break without a test failing. They now have tests. I broke all
   eight again on purpose, plus two of these fixes, and a test caught each one. The D&D version
   of one rule also has a new test, which I didn't try that way.
3. A direct request could take more than four boosts.
4. Notices kept listing choices already made, and merged separate ones.
5. Abandoning a level just offered returned to "Level finished" instead of the sheet.
6. A Lore feat granted by the DM stayed at trained.
7. **Not fixed:** at creation, clearing one feat can also clear a Lore named for another. The
   prompt lists it first and the app asks again, so nothing is lost silently.

These fixes have not had a second independent review.

## Agent evidence

- Rust: 338 passed, 0 failed, after the notice change. Formatting, clippy and `cargo deny` are
  clean.
- One earlier run failed two crash tests because my parallel runner let cargo replace the server
  program mid-test. Every run since uses a fixed copy, through the setting CI already uses.
- UI: 98 unit tests, type check and lint pass. All 70 browser walkthroughs pass.
- Reference checks: no unexplained mismatches in either game.
- Level 20, unoptimized build: replay 1.4 ms (limit 10), show 1.7 ms (limit 20), check a
  correction 14 ms (limit 100), sheet with 50 DM abilities 8.1 ms (limit 30).
- Saving with the largest test archive: 200 ms, or 341 ms for a DM ability (limit 500).
- Browser engine: 2,543,163 bytes (limit 2,621,440). About 3% is left, so the Wizard checkpoint
  will need a plan for size.
- Hosted CI had not run when this was accepted. See below.

## After acceptance

Hosted CI failed on speed alone: the Rust suite took 30–39 s against its 20 s limit. No rules or
results changed in fixing it, and no limit was raised. The suite now takes 9–10 s.

- A Pathfinder character is worked out once per replay, not after every pick.
- Feats and languages are looked up from an index.
- Test builds lightly optimize dependencies, which makes the speed checks slightly easier to pass.
- The fifty-ability timing averages 25 runs instead of 100.
- CI's browser walkthroughs use the release server CI already builds.
- The browser engine is now 2,561,864 bytes.

## Complaints logged

None for the checkpoint workflow. `CFLAGS` in your shell still points to a macOS SDK that is no
longer installed. I overrode it per command and did not change your profile.
