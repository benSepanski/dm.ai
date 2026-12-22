---
slug: dm-abilities
status: approved
---

# DM abilities — slice 8b: one place to go beyond the rules

## Problem

The app builds only rules-legal characters. A DM who grants a cursed scar, a bonus
feat, or two extra points of Strength has nowhere to put it, so the sheet is wrong
from that moment on. Pillar 6 promises that the DM can always go beyond the rules
with a recorded exception.

Rather than an override on every rule, this slice adds one thing: a **DM ability**, a
named ability the DM gives a character, with a reason, text, modifiers and granted
content. The wizard's choices keep following the rules; everything outside them lives
in DM abilities, managed from a separate DM menu so the player's own screens stay
simple. The DM and player agree on it at the table; the app records the result. This is
roadmap item 8b. Trust modes and play-state edits still wait for Epoch 2.

## Requirements

### What an ability is

1. A finished character in either game, at levels 1–3, can hold any number of DM
   abilities. Each has a required name, a required reason, optional rules text, and any
   number of modifiers and grants. An ability that is only text is valid.
2. A **modifier** is a whole number, positive or negative, on one value from a fixed
   list the game provides. Both games offer: each ability score (D&D) or attribute
   modifier (Pathfinder), maximum hit points, Armor Class, Speed, initiative (D&D) or
   Perception (Pathfinder), each save, each skill, attack rolls, and damage rolls.
   Pathfinder adds class DC, spell attack and spell DC. The form offers only values this
   character's sheet shows. Numbers and text have generous limits, enforced by the
   server as well as the form.
3. A modifier applies **always** or **in a situation** the DM describes in words.
   - *Always* changes the value and everything calculated from it: +2 Strength also
     moves the attacks and skills that use Strength.
   - *In a situation* never changes a number. It appears beside the value it affects,
     such as "+2 when climbing". The app does not judge whether the situation holds.
4. A **grant** gives something the app already ships for that game: any feat of any
   class, ancestry or category; training in a skill; or, in Pathfinder, a spell. The
   character's level, class and prerequisites do not matter.
   - A granted feat's effects apply wherever the app already calculates them for a
     chosen feat. Everything else shows as text.
   - If a granted feat asks for a further choice, the ability says that part is not
     applied, and the DM can add it as another grant or modifier.
   - A granted spell is listed under the ability. It adds no slots and does not enter
     the spellbook.
   - Something both granted and chosen counts once, whichever came first, and the DM menu
     says so. Removing the ability leaves the player's choice intact.

### How it meets the build

5. Abilities apply on top of the finished build. They never change which choices the
   wizard offers, requires or allows, and never count toward prerequisites. Raising
   Intelligence therefore raises Intelligence skills but opens no new skill choice, and
   +2 Strength does not unlock a feat that requires it; the DM grants that feat directly.
   Any part of a granted feat that would open or resize a choice is listed as not applied.
6. Always-on modifiers are untyped flat amounts. They add to each other and to everything
   already in the value, even where Pathfinder's bonus types would not stack, and may pass
   normal limits such as a score of 20. Maximum hit points and D&D ability scores never go
   below 1, nor Speed below 0. The breakdown shows when such a floor applied.
7. Every changed value is marked on the sheet, wherever it is repeated or combined, and its breakdown names each ability and
   amount. A DM abilities section lists each ability's name, text, modifiers and grants;
   reasons are kept in the DM menu and history. A reader can always tell a rules value
   from a DM-changed one.

### Giving, changing and removing

8. A separate **DM menu**, opened from a finished character, is the only place to add,
   edit or remove abilities. Creation, level-up and build revision gain no new controls,
   steps or checklist items, and the sheet gains only the results and one way into the
   menu. Before saving, the form shows which sheet values will change, old and new.
   Save is one durable step; Cancel changes nothing. Missing or invalid fields are
   explained in place.
9. Editing and removing also need a reason. Removing returns the sheet to exactly what
   it would be had the ability never been given.
10. Every add, edit and remove is a history entry with its reason, server time, the
    ability before and after, and the sheet differences. A removed ability stays
    readable in history. History offers inspection, not one-click undo.
11. Approval happens outside the app, between the DM and the player. There is no request,
    pending or approve step, and the wording says "recorded", never "approved". The app
    has no identities yet, so the DM menu is separate but not locked.

### Lasting

12. Abilities survive restart, crash, level-up and build revision. Level-up and revision
    previews include them, so the preview matches the sheet that results. Abandoning a
    level-up or canceling a revision leaves them untouched. If a revision removes a value a
    modifier applied to, the ability stays, marked as not currently applied, and the
    preview says so.
13. While a level-up or revision is pending, or the rules version is unresolved,
    abilities can be read but not changed, and the DM menu explains why.
14. A clone copies current abilities and starts its own history. Changing the clone
    never affects the original.
15. When a rules update changes granted content, the existing version flow shows the
    difference. If granted content no longer exists, the ability keeps its saved name
    and text, is marked as no longer calculated, and never blocks the character from
    opening or being resolved.
16. A stale tab cannot overwrite newer work; it shows the current character and keeps what
    the DM typed. A retried add, edit or remove takes effect once, and an uncertain save
    is reported and reconciled as in 8a. Characters without abilities look and calculate exactly as they do today,
    and merely opening one never rewrites its file.
17. The flows work by keyboard and at the existing phone, tablet and desktop layouts.
    The browser does no game arithmetic.

## User stories & flows

1. **A boon.** A D&D Fighter earns Giant's Blood: +2 Strength, always. The DM opens the
   character's DM menu, chooses Add DM ability, fills in the name, reason and modifier, and sees that
   attacks, Athletics and Strength saves will change. After saving, each changed value
   is marked and its breakdown names Giant's Blood.
2. **A situational trick.** The DM adds Cliffborn: Athletics, +2, in a situation, "when
   climbing". The form shows that no total will change. After saving, Athletics keeps its
   total and "+2 when climbing (Cliffborn)" appears beside it.
3. **Borrowed magic.** A Pathfinder Fighter is granted a Wizard feat, one spell and training
   in Arcana. Arcana rises to trained, the feat and spell appear as text, and the ability
   says which parts the app does not calculate. The DM adds a modifier for one of them.
4. **A curse, later lifted.** Withered Hand gives −1 to attack rolls. Three sessions on,
   the DM removes it with a reason. The sheet returns to its old numbers, and history
   shows when the curse came and went.
5. **Level up with a boon.** The character levels up. The preview already includes the
   boon, no extra choices appear because of it, and the new sheet keeps it.
6. **A mistake.** The DM saves +20 instead of +2, edits the ability, gives "typo" as the
   reason, and sees the corrected sheet.
7. **Mid-revision.** The DM tries to add an ability while a build revision is open. The
   DM menu explains that the revision must be applied or canceled first. The DM
   cancels it, returns to the DM menu, and adds the ability.
8. **Two tabs.** An ability is added in one tab. Saving a different one from the other tab
   stops, shows the current character and keeps the typed form. The DM saves again, and
   the sheet shows both.
9. **Granted, then chosen.** The DM grants a feat, and at level-up the player picks the same
   one. It counts once. The DM later removes the ability, and the player's feat stays.

## Risks

- **Applying modifiers in the wrong place.** A change to Strength must reach everything
  Strength feeds, but not the choices behind the build. This is the main technical risk
  and needs a check over every adjustable value in both games.
- **Partly calculated feats look broken.** Many shipped feats are text only. Mitigated by
  saying plainly which parts are applied.
- **The general tool becomes a rules engine.** Conditions stay as words, and there are no
  formulas, durations or triggers in this slice.
- **Unwanted additions.** With no identities, a player could open the DM menu. Accepted
  until Epoch 2; the marks and history make it visible.
- **No legality claim.** A character with abilities may be far outside the rules. That is
  the point, so the app marks it rather than warning about it.
- **A path that forgets abilities.** Cloning, verification, version resolution, level-up
  and revision each recompute or compare a sheet. One that ignores abilities could call a
  healthy character damaged, so each needs checking with an ability present.
- **Secrets.** Names, reasons and text are visible to anyone with campaign access and stay
  in history after removal. Accepted until Epoch 2; the form says not to put secrets here.
- **If the work proves too big**, granted content moves to a second checkpoint. That cut
  would come back to Ben; it is not made quietly.

## Out of scope

Allowing a rule-breaking choice in the wizard; adding abilities to an unfinished
character; granting equipment, money, extra levels, class features or subclasses;
formulas, per-level scaling, durations, uses per day and automatic conditions; a reusable
library of homebrew abilities; AI-written abilities; any request or approval flow in the
app; DM identity or a lock on the DM menu; trust modes and play-state edits; Starfinder.

## What Ben checks

1. Give a D&D character a Strength boon. Do all the numbers you would expect move, and
   can you tell why from the sheet alone?
2. Add a situational modifier. Is it easy to spot at the table without being mistaken for
   part of the total?
3. Grant a feat the character could never take. Is it clear what the app calculated and
   what you still have to handle yourself?
4. Recreate a real ruling from one of your own games. Could you express it, and if not,
   what was missing?
5. Level that character up, then remove the ability. Did it stay out of the way of the
   level-up choices, and did the sheet return to normal?
6. Build or level a character without opening the DM menu. Do the player's screens feel
   exactly as simple as before?
7. Read the history a few changes later, on your phone-sized layout. Does it tell the
   story of what you granted and why?

## Review record

| Role | Verdict | Folded in |
|---|---|---|
| risk-reviewer | advice, folded | Limits, lost modifier targets, granted-then-chosen content, visible secrets, recompute paths and uncertain saves. |
| user-advocate | advice, folded | Stories 2, 3, 7 and 8 completed; prerequisites and stacking stated plainly. |
| scope-warden | advice, folded | One checkpoint; the fallback now cuts grants, not recalculation; grants cannot open choices; floors and marking completed. |

The DM menu and approval outside the app are Ben's changes, folded while reviews ran.
