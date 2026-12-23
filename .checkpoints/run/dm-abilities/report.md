# DM abilities — report

Checkpoint: `dm-abilities` (8b) · Branch: `checkpoint/dm-abilities` · Status: delivered, waiting for your review

## What changed and why

You can now give a finished character something the rules don't, from one place. A
**DM ability** has a name, a reason, optional text, changes to numbers, and granted feats,
spells or skill training. It works in both games.

- The finished sheet has one new button, **DM menu**. Creating, levelling and correcting a
  character gained no controls.
- Changing a number moves everything that depends on it. +2 Strength in D&D also moves the
  Strength save, Athletics, Strength attacks and carrying capacity.
- Each changed value has a small **DM** mark. Its breakdown names the ability and the amount.
- A situational modifier, such as "+2 when climbing", sits beside the number and never
  changes it.
- The form shows what will change as you type. If the server works out something different,
  it saves nothing and shows you the corrected version.
- Edits and removals ask why. History shows them in one list with character corrections.

Approval stays at the table. The app says "recorded", never "approved".

## How to verify

Two sample campaigns are ready, each with its own copy of this build. They don't touch your
real campaigns, and you can change anything in them.

**D&D** (normally http://127.0.0.1:8084)

```bash
/Users/bmsepan/src/dm.ai/campaign-verify-dm-abilities-dnd5e/start.sh
```

**Pathfinder** (normally http://127.0.0.1:8083)

```bash
/Users/bmsepan/src/dm.ai/campaign-verify-dm-abilities-pf2e/start.sh
```

1. **A boon (D&D).** Open Ysolde, then **DM menu → Add DM ability**. Give +2 Strength,
   always. Did every number you expected move? Back on the sheet, can you tell why from the
   sheet alone?
2. **A situational trick (Pathfinder).** Open Torvald (gifted) and find Athletics. Is
   "+2 when climbing" easy to spot, without looking like part of the total?
3. **Borrowed magic (Pathfinder).** On the same sheet, read **Borrowed magic**. It grants
   this Fighter the Wizard feat Conceal Spell, the Shield spell and Arcana training. Is it
   clear what the app calculated and what you handle yourself?
4. **A ruling of your own.** Recreate one from a real game. Could you express it? If not,
   what was missing?
5. **Level up (Pathfinder).** Level up Torvald (gifted), then remove Borrowed magic. Did it
   stay out of the level-up choices? Did the sheet return to normal?
6. **The player's view.** Create or level a character without opening the DM menu. Does it
   feel exactly as simple as before?
7. **History on a phone.** Open Ysolde (curse lifted) in a narrow window, then **Change
   history**. A curse was mistyped, corrected, then lifted. Does it tell that story?

## Things to know before accepting

- **This build upgrades a character file when it saves it.** Older builds refuse upgraded
  files. Opening a character without saving doesn't change its file.
- **Anyone who can open the campaign can read the reasons.** The menu warns about this.
- **A character kept on old rules can't have abilities changed** until it moves to the
  current rules. You approved this in the architecture.
- **"DM" can mark a value that looks unchanged.** D&D's Total Weight is marked after a
  Strength boon because the carrying capacity in its breakdown changed.

## Constraints now enforced

All of these run in the repo's own CI.

| Rule | Where it lives |
|---|---|
| No sheet calculation omits abilities; choice code never receives them | Compiler, through function signatures in `engine-core` |
| Abilities never change steps, options, meters or checklist | `checks/abilities.rs`, every class at levels 1–3 |
| Every feat effect is sorted as applied or not | Compiler and a clippy rule in each ruleset's `dm.rs` |
| Every offered value moves, marks and names what it changed, and returns on removal | `checks/abilities.rs` |
| Marks survive floors and joint effects | `engine-core/src/abilities.rs` unit tests |
| Situational modifiers change nothing; order is irrelevant; floors hold; no overflow | `checks/abilities.rs` |
| No abilities means identical output; opening never rewrites a file | `checks/replay.rs`, `dnd5e.rs`, `no_rewrite_on_load.rs`, `persistence.rs` |
| Saves survive a crash, happen once and stop on conflict | `checks/crash_harness.rs`, `abilities.rs`, server unit tests |
| Every blocked state and bad input is refused | `checks/abilities.rs`, `api_authority.rs` |
| Clone, level-up, revision and rules updates keep abilities | `checks/clone.rs`, `version_guard.rs`, `abilities.rs` |
| No grant lowers a rank or raises it past trained; granted spells change no slots | `checks/abilities.rs` |
| Forged differences save nothing; reasons stay in the menu and history | `checks/api_authority.rs` |
| Older drift is never credited to an ability | `checks/abilities.rs` |
| A changed grant status counts as a rules difference | `checks/version_guard.rs` |
| Operation IDs are unique, including on clones | `checks/abilities.rs` |
| Chosen and granted content counts once, and removal keeps the choice | `checks/abilities.rs` |
| Mixed history is newest first with stable pages | `checks/abilities.rs` |
| Browser and server agree | `ui/src/engine/parity.test.ts` |
| Layering and privacy | `checks/crate_layering.rs`, `ui/eslint.config.js` |
| No new player controls; works by keyboard and at three widths | `ui/e2e/abilities.spec.ts` |

## Decisions made inside the contract

- **Explanations name the DM's part everywhere**, including level-up and correction tables.
  Otherwise "Hit Points 73 → 86" was explained by arithmetic that added up to 36.
- **The form locks while a save is unsettled**, so a retry can't discard something newer.
- **Test builds of the calculation code are lightly optimized** in `Cargo.toml`, with
  overflow checks still on. Unoptimized, a sheet with 50 abilities took 17 ms.
- **`docs/VISION.md` now matches what you decided:** abilities sit beside the decision log,
  and there is no in-app request or approve step.

## Independent code review

A separate agent that had not written the code reviewed it. It found no blocker. All seven
behaviour findings are fixed:

1. A granted Pathfinder feat could lift a skill to expert when the build had already spent
   an increase on it. This was a wrong number.
2. Reusing an operation ID on a clone could write a file that would not load. The app's own
   pages never do this.
3. Retrying an uncertain save could discard a newer form.
4. "Show what was saved" left the form open, inviting a duplicate.
5. Editing an ability that another tab had removed previewed it as new.
6. Level-up and correction tables did not mention the DM's part of a value.
7. A feat the player had chosen could be described as "not applied".

It also broke four rules on purpose and the tests didn't notice. New tests now fail for all
four, and for the clone problem. I fixed one of its two simplification notes and left the
other: a revision helper returns a value its callers ignore, which is harmless.

The fixes have not had a second independent review.

## Agent evidence

- Rust: 299 passed, 0 failed, 13.5 s once built (limit 20 s). Formatting, clippy and
  `cargo deny` are clean.
- UI: 92 unit tests, type check and lint pass. All 65 browser walkthroughs pass on the final build.
- Sheet with 50 abilities at level 3: 4.5 to 6.6 ms (limit 20 ms).
- Ability save on the largest test archive: 332 ms (limit 500 ms).
- Browser engine: 1,955,504 bytes (limit 2,621,440).
- Hosted CI has not run; nothing has been pushed.

## Complaints logged

None for the checkpoint workflow. One machine problem: `CFLAGS` in your shell points to a
macOS SDK that is no longer installed, so Rust builds fail until it is overridden. I
overrode it per command and did not change your profile.
