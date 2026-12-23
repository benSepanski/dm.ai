---
slug: fighters-to-20
status: approved
---

# Both Fighters to level 20

## Problem

Characters stop at level 3. A campaign that goes further has to leave the app, and a DM
starting at level 5 or 10 can't use it at all. The level-up flow already works and takes its
cap from the rules data, but levels 1–3 never needed the rules that shape a higher-level
character: attribute boosts, ancestry feats after creation, master and legendary skills,
ability score increases, or proficiency that depends on a chosen weapon group.

This checkpoint takes the D&D Fighter and the Pathfinder Fighter to level 20. It is the
first growth-track slice, chosen by Ben on 2026-12-22 ahead of Starfinder. The Pathfinder
Wizard follows in its own checkpoint and stays capped at level 3 here.

## Requirements

### Levelling

1. A finished Fighter in either game can level up one level at a time to 20. Every level
   keeps today's behaviour: gains summary, checklist, saving at each confirmation, exact
   resume, abandon, and one atomic finish. The Wizard's cap and its note are unchanged.
2. Finishing a level offers the next one on the same screen, beside going to the sheet.
   Declining or closing the page leaves a finished character at the level just completed.
   At the cap, no next level is offered.
3. Each level opens exactly the choices the published advancement table gives it, and
   grants its fixed features automatically. A level with no choices can still be reviewed
   and finished. Features chosen fresh each day, such as Combat Flexibility, appear as text.
4. No combination of legal choices can lead to a level that cannot be finished.

### Pathfinder Fighter

5. Class and skill feats at every even level, general feats and skill increases at the
   published odd levels, and ancestry feats at 5, 9, 13 and 17. A feat slot accepts any feat
   of its kind at or below the character's level, except those published as 1st level only.
   A repeatable feat can be taken again with a different choice.
6. Four attribute boosts at 5, 10, 15 and 20, each to a different attribute. A boost above
   +4 counts as half until a second one completes it, and the sheet shows the pending half.
   Raising Intelligence also opens the extra trained skill and language it grants. When the
   ancestry's own languages run out, other published languages are offered.
7. Skill increases follow the published limits: expert from 3, master from 7, legendary
   from 15.
8. The Fighter's fixed features are calculated where they change a number: weapon
   proficiency by weapon group (chosen at 5 and again at 13), weapon specialization damage, armor, class DC,
   Perception and saves. The breakdown names the feature responsible.
9. Content is every common Player Core feat that a Fighter of our eight ancestries can take
   through these slots, including the Aiuvarin and Dromaar heritages: about 210 new feats (75 Fighter, 80 ancestry, about 55 skill and
   general), including the gaps at levels 2 and 3. The new skill, general and level-3
   feats are also available to the Wizard at the levels it already reaches.
10. A feat is left out only when it needs something the app doesn't have, such as archetypes,
    advanced weapons, or a choice from spells we don't ship. Feats that grant a named spell
    show it as text. Each omission is named with its reason in the report.

### D&D Fighter

11. The full Fighter and Champion progression from the SRD: features at every level,
    proficiency bonus, Second Wind uses, Weapon Mastery count, Action Surge and Indomitable
    uses, extra attacks, and the Champion's second Fighting Style.
12. At 4, 6, 8, 12, 14 and 16 the player takes Ability Score Improvement or another feat
    they qualify for; at 19, an Epic Boon or another feat they qualify for. Repeatable feats can be
    taken again. Score increases respect the published maximum of 20, or 30 for Epic Boons.
    Magic Initiate keeps its existing note that its spells are not handled.
13. A higher Constitution raises Hit Points for every level already gained. Hit dice can be
    fixed, rolled in the app or entered, as they are now.

### Correctness and what already works

14. Every feat is offered only when its prerequisites are met, and shows the reason when they
    are not. Choices already confirmed at the same level count, and changing one rechecks the
    feats that relied on it. If the app cannot judge a prerequisite, the player can still take
    the feat; the card and the sheet say it was not checked.
15. A permanent, unconditional change to a value the sheet already shows is calculated. Anything
    conditional, temporary or decided in play appears as text. A feat that asks for a further
    choice opens it, including a feat that grants another feat with choices of its own.
16. Every new record is checked against the pinned reference data. Feats, heritages, species
    traits and backgrounds we already ship are rechecked for anything that changes by level 20,
    such as Canny Acumen at 17, and corrected. At least one complete
    character per game is checked by hand against the published rules at levels 5, 10, 15
    and 20.
17. Existing characters open unchanged. The new rules version is offered through the existing
    review, and moving to it never changes or removes an earlier choice without showing it.
    Every finished character that is valid today can move to it and keep levelling. If a
    corrected feat now needs a choice it never asked for, the app asks; nobody is stranded.
    A level-up in progress keeps its picks, and any that no longer fit are shown.
18. DM abilities, corrections, history, cloning and recorded dice work at every level. Newly
    shipped feats can be granted by the DM, and a granted copy of a repeatable feat counts
    separately. DM abilities still never affect build choices: limits on boosts and scores use
    the character's own value, and DM changes are added afterwards. This replaces the level 1–3
    limit in the corrections and DM abilities specs.
19. Levelling, the sheet and corrections stay as responsive at level 20 as at level 3 to the
    person using them. The architecture sets the measured limits.
20. Long feat lists stay usable at phone, tablet and desktop widths and by keyboard. Feats
    are grouped by level, highest first, and the existing filter still works. Feats above the
    character's level are not listed.

## User stories & flows

- **Starting at 5.** Ben makes a Pathfinder Fighter and levels to 5 without returning to the
  sheet between levels. At 5 they pick four boosts, an ancestry feat, a skill increase and a
  weapon group. The changes so far then show which weapons improved and why. They finish and
  open the sheet.
- **Half a boost.** At 5 Ben boosts Strength from +4. The sheet still says +4, with the
  pending half shown. At 10 a second boost makes it +5, and attacks and Athletics move.
- **A smarter Fighter.** Ben boosts Intelligence. The same level asks for one more trained
  skill and one more language before it can be finished.
- **The D&D milestone.** At 4 Ben takes +2 Strength; at 6, Grappler with +1 Strength. At 8
  Strength is at 20 and can't go higher, and the card says so, so they take another feat. At
  19 an Epic Boon takes Strength to 21.
- **More Constitution.** Raising Constitution to an even number at 12 adds a Hit Point for
  every level, and the breakdown accounts for all twelve.
- **Out of reach.** A feat needing master in Athletics is greyed with that reason. Ben
  raises Athletics at 7, and it is open the next time a slot can hold it.
- **Ask the table.** The app can't judge a feat's prerequisite and says why. Ben checks with
  the DM and takes it. The sheet still says it was not checked.
- **A long list on a phone.** At 12 Ben filters the class feats, picks one, and later takes a
  feat that asks for a further choice. They answer it and find its effect or text on the sheet.
- **A quiet level.** A D&D level asks for nothing but Hit Points. Ben finishes it, declines the
  next, and the roster shows the level just completed.
- **Interrupted.** The server is killed at level 13. Ben resumes with every confirmed choice,
  and the finished sheet still says 12 until 13 is done.
- **An old friend.** A level-3 Torvald is offered the new rules, shows nothing lost, and
  levels on to 4. Another character holds a feat that should always have asked for a skill; the
  app asks for it and they carry on.
- **The Wizard meanwhile.** A level-2 Wizard sees the new general feats at 3, then the usual
  note that higher levels are coming.
- **The curse at 14.** A character with a DM ability levels up. The ability stays, is named
  in changed values, and unlocks nothing. The DM then grants a newly shipped feat.
- **Late regret.** At level 9 Ben corrects a level-8 feat. Level 9 must be chosen again, as
  today, and the preview says so first. Ben picks again, reviews the differences and applies.
  The old level-9 sheet stays playable until then.
- **The top.** At 20 there is no next level. The sheet is complete and readable on a phone.

## Risks

- **Wrong rules data.** Hundreds of records, many affecting numbers. Mitigated by reference
  checks and hand-checked characters. Accepted: wording we shorten can still mislead, so each
  record links its source.
- **Prerequisites.** The new feats use about 95 different prerequisites. Some, such as "at
  least one innate spell", are hard to judge. Mitigated by requirement 14.
- **Dead ends and hidden interactions** across nineteen levels. Mitigated by random legal
  builds carried to 20 in both games.
- **Correcting an early level is expensive at high level.** Reopening level 2 of a level-20
  character means choosing eighteen levels again. Accepted here: the preview says what will be
  removed, the old build stays playable, and a clone or DM ability is the quick way out.
  Keeping later choices during a correction deserves its own checkpoint.
- **High-level numbers look low.** The app has no magic items, so a level-12 Fighter lacks the
  bonuses a table expects. Accepted: the DM can record them as DM abilities.
- **Existing mistakes.** Some shipped feats are incomplete today: Untrained Improvisation
  changes no numbers and has outdated wording. Correcting them can change a character's sheet.
  Mitigated by requirement 17's review.
- **Size.** Mostly content, but a lot of it. Both Fighters' progression to 20 is built first,
  then feats level by level. If it proves too big, the first cut is Pathfinder feats above
  level 10, after asking Ben. Both Fighters still reach 20, choosing from lower-level feats.
- **One rules update flags every existing character.** Mitigated by requirement 17.

## Out of scope

- The Wizard above level 3, new classes, subclasses beyond the SRD's Champion, and archetypes
  or multiclassing.
- Levelling several levels in one draft, creating at a chosen level, and random or quick
  builds above level 1.
- Magic items, runes, wealth by level, and buying equipment after creation.
- Daily choices, such as Combat Flexibility's flexible feat, and tracking uses in play. The
  sheet shows what is available, not what is spent.
- Uncommon and rare content, and any book beyond Player Core and the SRD.
- Swapping an earlier choice as a level-up reward, such as D&D's Fighting Style replacement.
  Corrections already cover it.

## What Ben checks

1. Take a Fighter you know from a real game to its real level. Does the sheet match, apart from
   magic items and content we don't ship? Where it doesn't, can you tell why?
2. Level from 1 to 5 in one sitting in each game. Is it quick enough without losing track of
   what you gained?
3. Boost a +4 attribute in Pathfinder. Is the half boost clear without knowing the rule?
4. Pick a high-level class feat on your phone. Can you find a good one, and does the app
   explain the ones you can't take?
5. Take one Fighter on to 20. Did the pace hold up, and can you find what you need on the
   sheet?
6. Move one of your existing characters to the new rules. Is it clear that nothing was lost?
7. Correct a choice a few levels back. Is the cost clear before you commit?

## Review record

| Role | Verdict | Folded in |
|---|---|---|
| risk-reviewer | advice, folded | Languages running out; second weapon-group choice; repeatable and 1st-level-only feats; existing characters never stranded; shipped feats rechecked; DM changes kept out of limits. |
| user-advocate | advice, folded | Unjudged prerequisites get a defined action and story; unfinished stories completed; checks 1 and 5 corrected and 7 added. |
| scope-warden | advice, one checkpoint | Rules for spell feats, nested feats and daily choices; what is calculated versus text; safer first cut. |
