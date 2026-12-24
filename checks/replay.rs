//! Replay determinism: fold(log) equals the stored sheet for all fixture
//! characters, and the golden sheets are hand-verified against Player Core
//! (page references inline). Plus property tests: random wizard sessions
//! never break projection invariants.

use engine_core::AppendOutcome;
use types::{Decision, DecisionId, DecisionInput, DecisionSource, OptionId, Selection, SlotId};

fn engine() -> ruleset_pf2e::Pf2eEngine {
    ruleset_pf2e::engine(std::sync::Arc::new(checks::load_rules_data()))
}

fn confirm(
    engine: &ruleset_pf2e::Pf2eEngine,
    log: &mut Vec<Decision>,
    n: &mut u32,
    slot: &str,
    selection: Selection,
) {
    *n += 1;
    let input = DecisionInput {
        id: DecisionId::new(format!("golden-{n}")),
        slot: SlotId::new(slot),
        selection,
        source: DecisionSource::Player,
    };
    match engine.append(log, input) {
        Ok(AppendOutcome::Appended(new_log)) => *log = new_log,
        other => panic!("golden confirm on '{slot}' rejected: {other:?}"),
    }
}

fn one(id: &str) -> Selection {
    Selection::Option(OptionId::new(id))
}
fn many(ids: &[&str]) -> Selection {
    Selection::Options(ids.iter().map(|i| OptionId::new(*i)).collect())
}

/// Torvald, the spec's first-run Dwarf Fighter. Values hand-verified against
/// Pathfinder Player Core: proficiency pg. 11, boosts pg. 17-19, Dwarf
/// pg. 42-44, Warrior pg. 88, Fighter pg. 136-141, armor pg. 273,
/// weapons pg. 277-280, kit pg. 268, Bulk pg. 269-271.
fn torvald_log(engine: &ruleset_pf2e::Pf2eEngine) -> Vec<Decision> {
    let mut log = Vec::new();
    let n = &mut 0;
    confirm(engine, &mut log, n, "pf2e.ancestry", one("ancestry.dwarf"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.heritage",
        one("heritage.dwarf.rock"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.feat",
        one("feat.ancestry.dwarf.rock-runner"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.ancestry-free",
        many(&["attr.str"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.background",
        one("background.warrior"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-choice",
        one("attr.str"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-free",
        one("attr.con"),
    );
    confirm(engine, &mut log, n, "pf2e.class", one("class.fighter"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.key-attribute",
        one("attr.str"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.feat",
        one("feat.class.fighter.sudden-charge"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.class-choice",
        one("skill.athletics"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.trained",
        many(&["skill.survival", "skill.religion", "skill.crafting"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.free",
        many(&["attr.str", "attr.dex", "attr.con", "attr.wis"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.kit",
        one("kit.fighter.sword-and-board"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.details.name",
        Selection::Text("Torvald".into()),
    );
    log
}

/// Elyse, a Human archer exercising Skilled Human's chooser and the
/// armor check/speed penalty for an unmet Strength requirement.
fn elyse_log(engine: &ruleset_pf2e::Pf2eEngine) -> Vec<Decision> {
    let mut log = Vec::new();
    let n = &mut 0;
    confirm(engine, &mut log, n, "pf2e.ancestry", one("ancestry.human"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.heritage",
        one("heritage.human.skilled"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.heritage-choice",
        one("skill.medicine"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.feat",
        one("feat.ancestry.human.cooperative-nature"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.ancestry-free",
        many(&["attr.dex", "attr.wis"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.background",
        one("background.hunter"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-choice",
        one("attr.dex"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-free",
        one("attr.str"),
    );
    confirm(engine, &mut log, n, "pf2e.class", one("class.fighter"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.key-attribute",
        one("attr.dex"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.feat",
        one("feat.class.fighter.point-blank-stance"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.class-choice",
        one("skill.acrobatics"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.trained",
        many(&[
            "skill.stealth",
            "skill.athletics",
            "skill.society",
            "skill.thievery",
        ]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.free",
        many(&["attr.dex", "attr.con", "attr.wis", "attr.int"]),
    );
    // Int +1 grants one bonus language from the human list (chargen-content:
    // the language chooser opened once ancestries carried additional
    // languages; hand-verified addition to the golden).
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.languages",
        many(&["lang.elven"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.kit",
        one("kit.fighter.longbow"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.details.name",
        Selection::Text("Elyse".into()),
    );
    log
}

/// Krivvy, an Unbreakable Goblin street urchin, built out of order so the
/// background's Thievery grant lands on an existing free pick: the grant
/// owns the skill (the sheet says so), the free pick goes illegal in its
/// own slot, and Krivvy fixes it in place by amending the picks.
fn krivvy_log(engine: &ruleset_pf2e::Pf2eEngine) -> Vec<Decision> {
    let mut log = Vec::new();
    let n = &mut 0;
    confirm(engine, &mut log, n, "pf2e.class", one("class.fighter"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.key-attribute",
        one("attr.dex"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.class-choice",
        one("skill.acrobatics"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.trained",
        many(&["skill.thievery", "skill.stealth", "skill.deception"]),
    );
    confirm(engine, &mut log, n, "pf2e.ancestry", one("ancestry.goblin"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.heritage",
        one("heritage.goblin.unbreakable"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.feat",
        one("feat.ancestry.goblin.goblin-song"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.ancestry-free",
        many(&["attr.con"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.background",
        one("background.street-urchin"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-choice",
        one("attr.con"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-free",
        one("attr.str"),
    );
    // The background's grant now owns Thievery, so the earlier free pick
    // is flagged in its own slot; Krivvy swaps it for Society in place.
    let out = engine
        .amend(
            &log,
            DecisionInput {
                id: DecisionId::new("golden-krivvy-skill-fix"),
                slot: SlotId::new("pf2e.skills.trained"),
                selection: many(&["skill.society", "skill.stealth", "skill.deception"]),
                source: DecisionSource::Player,
            },
        )
        .unwrap();
    let AppendOutcome::Appended(amended) = out else {
        panic!("trained-skills amend must append");
    };
    log = amended;
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.feat",
        one("feat.class.fighter.exacting-strike"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.free",
        many(&["attr.dex", "attr.con", "attr.str", "attr.cha"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.kit",
        one("equipment.no-kit"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.extra",
        many(&[
            "armor.leather",
            "weapon.shortsword",
            "weapon.sling",
            "weapon.sling-bullets",
            "gear.adventurers-pack",
        ]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.details.name",
        Selection::Text("Krivvy".into()),
    );
    log
}

/// Caelith, a Whisper Elf Scholar exercising the background skill
/// sub-choice (Scholar trains a chosen skill, and the skill feat follows
/// the choice), Nimble Elf's speed bonus, and the Int-driven language
/// chooser (Int +2 buys two extra trained skills and two languages).
/// Values hand-verified against Pathfinder Player Core: Elf pg. 46-48,
/// Scholar pg. 88, greatsword pg. 280, scale mail pg. 273.
fn caelith_log(engine: &ruleset_pf2e::Pf2eEngine) -> Vec<Decision> {
    let mut log = Vec::new();
    let n = &mut 0;
    confirm(engine, &mut log, n, "pf2e.ancestry", one("ancestry.elf"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.heritage",
        one("heritage.elf.whisper"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.feat",
        one("feat.ancestry.elf.nimble-elf"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.ancestry-free",
        many(&["attr.str"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.background",
        one("background.scholar"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.background.skill",
        one("skill.occultism"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-choice",
        one("attr.int"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-free",
        one("attr.str"),
    );
    confirm(engine, &mut log, n, "pf2e.class", one("class.fighter"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.key-attribute",
        one("attr.str"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.feat",
        one("feat.class.fighter.vicious-swing"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.class-choice",
        one("skill.athletics"),
    );
    // 3 + Int 2 = 5 trained picks (elf Int boost + Scholar's Int boost).
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.trained",
        many(&[
            "skill.survival",
            "skill.arcana",
            "skill.crafting",
            "skill.medicine",
            "skill.religion",
        ]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.free",
        many(&["attr.str", "attr.dex", "attr.con", "attr.wis"]),
    );
    // Int +2 grants two bonus languages from the elf list.
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.languages",
        many(&["lang.draconic", "lang.fey"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.kit",
        one("kit.fighter.greatsword"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.details.name",
        Selection::Text("Caelith".into()),
    );
    log
}

/// Fizzwick, a Sensate Gnome barkeep exercising Gnome Obsession's
/// player-named Lore (the feat-lore text slot) and a Dex build whose
/// Strength -1 fails the studded leather requirement (armor check penalty)
/// and lands negative Strength on damage. Player Core: Gnome pg. 50-52,
/// Barkeep pg. 84, studded leather pg. 273, rapier pg. 278.
fn fizzwick_log(engine: &ruleset_pf2e::Pf2eEngine) -> Vec<Decision> {
    let mut log = Vec::new();
    let n = &mut 0;
    confirm(engine, &mut log, n, "pf2e.ancestry", one("ancestry.gnome"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.heritage",
        one("heritage.gnome.sensate"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.feat",
        one("feat.ancestry.gnome.gnome-obsession"),
    );
    // Gnome Obsession's ChooseLore opens the feat-lore text slot.
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.feat-lore",
        Selection::Text("Clockwork".into()),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.ancestry-free",
        many(&["attr.dex"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.background",
        one("background.barkeep"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-choice",
        one("attr.con"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-free",
        one("attr.dex"),
    );
    confirm(engine, &mut log, n, "pf2e.class", one("class.fighter"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.key-attribute",
        one("attr.dex"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.feat",
        one("feat.class.fighter.combat-assessment"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.class-choice",
        one("skill.acrobatics"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.trained",
        many(&["skill.stealth", "skill.thievery", "skill.deception"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.free",
        many(&["attr.dex", "attr.con", "attr.wis", "attr.cha"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.kit",
        one("equipment.no-kit"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.extra",
        many(&[
            "armor.studded-leather",
            "weapon.rapier",
            "weapon.dagger",
            "gear.adventurers-pack",
            "gear.mug",
        ]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.details.name",
        Selection::Text("Fizzwick".into()),
    );
    log
}

/// Wenna, a Nomadic Halfling nomad exercising the heritage's two bonus
/// languages at Int +0 (the chooser opens on the bonus-language effect
/// alone) and the Nomad background's player-named Lore, slinging with
/// negative Strength through propulsive. Player Core: Halfling pg. 58-60,
/// Nomad pg. 88, sling pg. 279, leather armor pg. 273.
fn wenna_log(engine: &ruleset_pf2e::Pf2eEngine) -> Vec<Decision> {
    let mut log = Vec::new();
    let n = &mut 0;
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry",
        one("ancestry.halfling"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.heritage",
        one("heritage.halfling.nomadic"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.feat",
        one("feat.ancestry.halfling.titan-slinger"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.ancestry-free",
        many(&["attr.con"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.background",
        one("background.nomad"),
    );
    // Nomad's Lore is player-named.
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.background.lore",
        Selection::Text("Steppe".into()),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-choice",
        one("attr.wis"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-free",
        one("attr.dex"),
    );
    confirm(engine, &mut log, n, "pf2e.class", one("class.fighter"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.key-attribute",
        one("attr.dex"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.feat",
        one("feat.class.fighter.snagging-strike"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.class-choice",
        one("skill.acrobatics"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.trained",
        many(&["skill.stealth", "skill.nature", "skill.medicine"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.free",
        many(&["attr.dex", "attr.con", "attr.wis", "attr.cha"]),
    );
    // Int +0: both picks come from Nomadic Halfling's bonus languages.
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.languages",
        many(&["lang.dwarven", "lang.goblin"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.kit",
        one("equipment.no-kit"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.extra",
        many(&[
            "armor.leather",
            "weapon.sling",
            "weapon.sling-bullets",
            "weapon.dagger",
            "gear.adventurers-pack",
            "gear.bedroll",
        ]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.details.name",
        Selection::Text("Wenna".into()),
    );
    log
}

/// Bramble, a Root Leshy field medic exercising the ancestry-HP override
/// (10 instead of 8), Seedpod's ranged unarmed attack, and Int -1
/// shrinking the trained-skill count to 2. Player Core: Leshy pg. 66-68,
/// Field Medic pg. 86, hatchet/light hammer pg. 278.
fn bramble_log(engine: &ruleset_pf2e::Pf2eEngine) -> Vec<Decision> {
    let mut log = Vec::new();
    let n = &mut 0;
    confirm(engine, &mut log, n, "pf2e.ancestry", one("ancestry.leshy"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.heritage",
        one("heritage.leshy.root"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.feat",
        one("feat.ancestry.leshy.seedpod"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.ancestry-free",
        many(&["attr.str"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.background",
        one("background.field-medic"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-choice",
        one("attr.con"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-free",
        one("attr.str"),
    );
    confirm(engine, &mut log, n, "pf2e.class", one("class.fighter"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.key-attribute",
        one("attr.str"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.feat",
        one("feat.class.fighter.double-slice"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.class-choice",
        one("skill.athletics"),
    );
    // 3 + Int (-1) = 2 trained picks.
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.trained",
        many(&["skill.nature", "skill.stealth"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.free",
        many(&["attr.str", "attr.dex", "attr.con", "attr.wis"]),
    );
    // Base kit (no option) plus a purchased twin-weapon set.
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.kit",
        one("kit.fighter"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.extra",
        many(&["weapon.hatchet", "weapon.light-hammer"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.details.name",
        Selection::Text("Bramble".into()),
    );
    log
}

/// Grashk, a Hold-Scarred Orc miner exercising the 12-HP ancestry
/// override and Iron Fists' replaces-fist unarmed attack, in hide armor
/// whose Strength requirement is met (check/speed penalties waived).
/// Player Core: Orc pg. 70-72, Miner pg. 87, hide armor pg. 273,
/// warhammer pg. 278.
fn grashk_log(engine: &ruleset_pf2e::Pf2eEngine) -> Vec<Decision> {
    let mut log = Vec::new();
    let n = &mut 0;
    confirm(engine, &mut log, n, "pf2e.ancestry", one("ancestry.orc"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.heritage",
        one("heritage.orc.hold-scarred"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.feat",
        one("feat.ancestry.orc.iron-fists"),
    );
    // Orc has no fixed boosts: two free ancestry boosts.
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.ancestry-free",
        many(&["attr.str", "attr.con"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.background",
        one("background.miner"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-choice",
        one("attr.str"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-free",
        one("attr.con"),
    );
    confirm(engine, &mut log, n, "pf2e.class", one("class.fighter"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.key-attribute",
        one("attr.str"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.feat",
        one("feat.class.fighter.reactive-shield"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.class-choice",
        one("skill.athletics"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.trained",
        many(&["skill.intimidation", "skill.nature", "skill.religion"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.free",
        many(&["attr.str", "attr.dex", "attr.con", "attr.wis"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.kit",
        one("equipment.no-kit"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.extra",
        many(&[
            "armor.hide",
            "weapon.warhammer",
            "shield.steel",
            "weapon.javelin",
            "gear.adventurers-pack",
            "gear.torch",
        ]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.details.name",
        Selection::Text("Grashk".into()),
    );
    log
}

/// Maera, a Dwarf with the Aiuvarin versatile heritage taking an aiuvarin
/// feat (Earned Glory) through the feat-catalog union, stacking the
/// heritage's low-light vision next to dwarven darkvision. Player Core:
/// Dwarf pg. 42-44, Aiuvarin pg. 82, Bounty Hunter pg. 85.
fn maera_log(engine: &ruleset_pf2e::Pf2eEngine) -> Vec<Decision> {
    let mut log = Vec::new();
    let n = &mut 0;
    confirm(engine, &mut log, n, "pf2e.ancestry", one("ancestry.dwarf"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.heritage",
        one("heritage.versatile.aiuvarin"),
    );
    // An aiuvarin-keyed feat, legal only through the union rule.
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.feat",
        one("feat.ancestry.aiuvarin.earned-glory"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.ancestry-free",
        many(&["attr.str"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.background",
        one("background.bounty-hunter"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-choice",
        one("attr.str"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-free",
        one("attr.con"),
    );
    confirm(engine, &mut log, n, "pf2e.class", one("class.fighter"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.key-attribute",
        one("attr.str"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.feat",
        one("feat.class.fighter.sudden-charge"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.class-choice",
        one("skill.athletics"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.trained",
        many(&["skill.medicine", "skill.society", "skill.intimidation"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.free",
        many(&["attr.str", "attr.dex", "attr.con", "attr.wis"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.kit",
        one("kit.fighter.sword-and-board"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.equipment.extra",
        many(&["weapon.javelin", "gear.rope"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.details.name",
        Selection::Text("Maera".into()),
    );
    log
}

/// Garrek Ironvale, the shipped fighter suggested build, expanded on an
/// empty log through the engine's own planner. This pins the
/// dm.ai-authored suggested_build block: any change to its candidates
/// shows up as a golden/fixture diff.
fn garrek_log(engine: &ruleset_pf2e::Pf2eEngine) -> Vec<Decision> {
    let data = checks::load_rules_data();
    let builds = ruleset_pf2e::suggested_builds(&data);
    let (_, map) = builds
        .into_iter()
        .find(|(id, _)| id == "class.fighter")
        .expect("class.fighter ships a suggested build");
    let plan = engine
        .expand_suggestions(
            &[],
            &mut |ctx: &engine_core::SuggestionContext| map.get(ctx.slot).cloned(),
            &|slot| DecisionId::new(format!("qb.{slot}")),
            types::DecisionSource::Suggested,
        )
        .expect("the shipped suggested build expands on an empty log");
    assert!(
        plan.unresolved.is_empty(),
        "the shipped suggested build left slots unresolved: {:#?}",
        plan.unresolved
    );
    plan.log
}

fn assert_entry(sheet: &types::SheetView, section: &str, label: &str, value: &str) {
    let entry = sheet
        .entry(section, label)
        .unwrap_or_else(|| panic!("sheet is missing {section} / {label}"));
    assert_eq!(
        entry.value, value,
        "{section} / {label}: got '{}' (detail: {:?}), hand calculation says '{value}'",
        entry.value, entry.detail
    );
}

#[test]
fn golden_torvald_dwarf_fighter() {
    let engine = engine();
    let log = torvald_log(&engine);
    let projection = engine.project(&log, &[]).unwrap();
    assert!(
        projection.can_finalize,
        "Torvald should be complete and legal: {:#?}",
        projection.checklist
    );
    let sheet = &projection.sheet;
    assert_eq!(sheet.name, "Torvald");
    assert_eq!(sheet.summary[0], "Dwarf (Rock Dwarf) Fighter 1");

    // Modifiers: Str +4 (ancestry free, background, class key, free boost),
    // Dex +1, Con +3, Int +0, Wis +2, Cha -1 (dwarf flaw).
    assert_entry(sheet, "Attributes", "Strength", "+4");
    assert_entry(sheet, "Attributes", "Dexterity", "+1");
    assert_entry(sheet, "Attributes", "Constitution", "+3");
    assert_entry(sheet, "Attributes", "Intelligence", "+0");
    assert_entry(sheet, "Attributes", "Wisdom", "+2");
    assert_entry(sheet, "Attributes", "Charisma", "-1");

    // HP 23 = 10 ancestry + 10 class + 3 Con (Player Core pg. 42, 136).
    assert_entry(sheet, "Defense", "Hit Points", "23");
    // AC 17 = 10 + 1 Dex (scale mail cap +2) + 3 item + 3 trained.
    assert_entry(sheet, "Defense", "Armor Class", "17");
    // Saves: Fort +8 (expert 5 + Con 3), Ref +6, Will +5; Perception +7.
    assert_entry(sheet, "Defense", "Fortitude", "+8");
    assert_entry(sheet, "Defense", "Reflex", "+6");
    assert_entry(sheet, "Defense", "Will", "+5");
    assert_entry(sheet, "Defense", "Perception", "+7");
    assert_entry(sheet, "Defense", "Class DC", "17");

    // Longsword +9 (martial expert 5 + Str 4), 1d8+4 S.
    assert_entry(sheet, "Attacks", "Longsword", "+9 · 1d8 S+4");
    assert_entry(sheet, "Attacks", "Dagger", "+9 · 1d4 P+4");

    // Skills: Athletics +7 trained (Str 4, no armor penalty — Str meets the
    // scale mail requirement), Intimidation +2 (Warrior), Acrobatics +1
    // untrained.
    assert_entry(sheet, "Skills", "Athletics", "+7");
    assert_entry(sheet, "Skills", "Intimidation", "+2");
    assert_entry(sheet, "Skills", "Acrobatics", "+1");
    assert_entry(sheet, "Skills", "Survival", "+5");
    assert_entry(sheet, "Skills", "Religion", "+5");
    assert_entry(sheet, "Skills", "Crafting", "+3");

    // Coins: 15 gp - 5 gp 8 sp kit - 3 gp option = 6 gp 2 sp.
    assert_entry(sheet, "Equipment", "Coins", "6 gp, 2 sp");
    // Bulk: scale mail 2 (worn) + longsword 1 + shield 1 + pack 1 +
    // dagger L + grappling hook L = 5 Bulk, 2 L.
    assert_entry(sheet, "Equipment", "Bulk", "5 Bulk, 2 L");

    // Speed 20 (dwarf); scale mail penalty waived (Str +4 >= +2 req).
    assert!(
        sheet.summary[1].contains("Speed 20 feet"),
        "summary: {:?}",
        sheet.summary
    );
}

#[test]
fn golden_elyse_human_archer() {
    let engine = engine();
    let log = elyse_log(&engine);
    let projection = engine.project(&log, &[]).unwrap();
    assert!(
        projection.can_finalize,
        "Elyse should be complete and legal: {:#?}",
        projection.checklist
    );
    let sheet = &projection.sheet;
    assert_eq!(sheet.summary[0], "Human (Skilled Human) Fighter 1");
    assert_entry(sheet, "Attributes", "Strength", "+1");
    assert_entry(sheet, "Attributes", "Dexterity", "+4");
    assert_entry(sheet, "Attributes", "Constitution", "+1");
    assert_entry(sheet, "Attributes", "Intelligence", "+1");
    assert_entry(sheet, "Attributes", "Wisdom", "+2");
    assert_entry(sheet, "Attributes", "Charisma", "+0");
    // HP 19 = 8 + 10 + 1.
    assert_entry(sheet, "Defense", "Hit Points", "19");
    // AC 18 = 10 + 2 (Dex capped by scale mail) + 3 + 3.
    assert_entry(sheet, "Defense", "Armor Class", "18");
    // Longbow +9 (martial expert 5 + Dex 4), 1d8 P, no Str to damage.
    assert_entry(sheet, "Attacks", "Longbow", "+9 · 1d8 P");
    // Armor check penalty applies (Str +1 < scale mail's +2 requirement):
    // Acrobatics trained 3 + Dex 4 - 2 armor = +5; Athletics 3 + 1 - 2 = +2.
    assert_entry(sheet, "Skills", "Acrobatics", "+5");
    assert_entry(sheet, "Skills", "Athletics", "+2");
    assert_entry(sheet, "Skills", "Medicine", "+5");
    // Speed 25 - 5 (unmet Str requirement keeps the scale mail penalty).
    assert!(
        sheet.summary[1].contains("Speed 20 feet"),
        "summary: {:?}",
        sheet.summary
    );
    // Coins: 15 gp - 5 gp 8 sp - 6 gp 2 sp = 3 gp.
    assert_entry(sheet, "Equipment", "Coins", "3 gp");
}

#[test]
fn golden_krivvy_goblin_grant_ownership() {
    let engine = engine();
    let log = krivvy_log(&engine);
    let projection = engine.project(&log, &[]).unwrap();
    assert!(
        projection.can_finalize,
        "Krivvy should be complete and legal: {:#?}",
        projection.checklist
    );
    let sheet = &projection.sheet;
    assert_eq!(sheet.summary[0], "Goblin (Unbreakable Goblin) Fighter 1");
    // Unbreakable Goblin: ancestry HP 10 instead of 6 -> 10 + 10 + 3 Con.
    assert_entry(sheet, "Defense", "Hit Points", "23");
    // Small size, darkvision.
    assert!(sheet.summary[1].starts_with("Small"), "{:?}", sheet.summary);
    assert!(sheet.summary[1].contains("darkvision"));
    // AC 17 = 10 + 3 Dex (leather cap +4) + 1 leather + 3 trained.
    assert_entry(sheet, "Defense", "Armor Class", "17");
    // Ownership rule: the background's grant owns Thievery, and the freed
    // pick landed on Society.
    assert_entry(sheet, "Skills", "Thievery", "+6");
    assert_entry(sheet, "Skills", "Society", "+3");
    let state = engine.fold(&log).unwrap();
    let owner = &state.build.skills["skill.thievery"].source;
    assert!(owner.contains("Street Urchin"), "owner: {owner}");
    // Shortsword: finesse, Dex +3 > Str +2 -> +8 to hit, Str to damage.
    assert_entry(sheet, "Attacks", "Shortsword", "+8 · 1d6 P+2");
    // Sling: propulsive, half Str (+1) to damage.
    assert_entry(sheet, "Attacks", "Sling", "+8 · 1d6 B+1");
    // Coins: 15 gp - 4 gp 4 sp 1 cp itemized = 10 gp 5 sp 9 cp.
    assert_entry(sheet, "Equipment", "Coins", "10 gp, 5 sp, 9 cp");
    // Bulk: leather 1 + pack 1 + shortsword L + sling L + bullets L.
    assert_entry(sheet, "Equipment", "Bulk", "2 Bulk, 3 L");
}

#[test]
fn golden_caelith_elf_scholar_sub_choice() {
    let engine = engine();
    let log = caelith_log(&engine);
    let projection = engine.project(&log, &[]).unwrap();
    assert!(
        projection.can_finalize,
        "Caelith should be complete and legal: {:#?}",
        projection.checklist
    );
    let sheet = &projection.sheet;
    assert_eq!(sheet.name, "Caelith");
    assert_eq!(sheet.summary[0], "Elf (Whisper Elf) Fighter 1");

    // Str +4 (ancestry free, background free, class key, free boost),
    // Dex +2 (ancestry fixed, free), Con 0 (elf flaw + free boost),
    // Int +2 (ancestry fixed, background choice), Wis +1 (free), Cha +0.
    assert_entry(sheet, "Attributes", "Strength", "+4");
    assert_entry(sheet, "Attributes", "Dexterity", "+2");
    assert_entry(sheet, "Attributes", "Constitution", "+0");
    assert_entry(sheet, "Attributes", "Intelligence", "+2");
    assert_entry(sheet, "Attributes", "Wisdom", "+1");
    assert_entry(sheet, "Attributes", "Charisma", "+0");

    // HP 16 = 6 elf + 10 class + 0 Con.
    assert_entry(sheet, "Defense", "Hit Points", "16");
    // AC 18 = 10 + 2 Dex (scale mail cap +2) + 3 item + 3 trained.
    assert_entry(sheet, "Defense", "Armor Class", "18");
    // Fort +5 (expert 5 + 0), Ref +7 (5 + 2), Will +4 (trained 3 + 1),
    // Perception +6 (expert 5 + 1).
    assert_entry(sheet, "Defense", "Fortitude", "+5");
    assert_entry(sheet, "Defense", "Reflex", "+7");
    assert_entry(sheet, "Defense", "Will", "+4");
    assert_entry(sheet, "Defense", "Perception", "+6");
    assert_entry(sheet, "Defense", "Class DC", "17");

    // Greatsword +9 (martial expert 5 + Str 4), 1d12 S + 4.
    assert_entry(sheet, "Attacks", "Greatsword", "+9 · 1d12 S+4");
    assert_entry(sheet, "Attacks", "Dagger", "+9 · 1d4 P+4");

    // Str +4 meets scale mail's +2 requirement: no check penalty.
    assert_entry(sheet, "Skills", "Athletics", "+7");
    // Occultism trained by the Scholar sub-choice: 3 + Int 2.
    assert_entry(sheet, "Skills", "Occultism", "+5");
    assert_entry(sheet, "Skills", "Arcana", "+5");
    assert_entry(sheet, "Skills", "Crafting", "+5");
    assert_entry(sheet, "Skills", "Medicine", "+4");
    assert_entry(sheet, "Skills", "Religion", "+4");
    assert_entry(sheet, "Skills", "Survival", "+4");
    // Untrained Acrobatics is bare Dex.
    assert_entry(sheet, "Skills", "Acrobatics", "+2");

    // The skill feat follows the sub-choice pick: Assurance (Occultism).
    assert_entry(
        sheet,
        "Features",
        "Assurance (Occultism)",
        "skill feat — Scholar",
    );
    assert_entry(sheet, "Languages & Lore", "Academia Lore", "trained");
    // Elf defaults first, then the two Int-bought picks in pick order.
    assert_entry(
        sheet,
        "Languages & Lore",
        "Languages",
        "Common, Elven, Draconic, Fey",
    );

    // Coins: 15 gp - 5 gp 8 sp kit - 2 gp greatsword option = 7 gp 2 sp.
    assert_entry(sheet, "Equipment", "Coins", "7 gp, 2 sp");
    // Bulk: scale mail 2 (worn) + greatsword 2 + pack 1 + dagger L +
    // grappling hook L.
    assert_entry(sheet, "Equipment", "Bulk", "5 Bulk, 2 L");

    // Speed 35 = elf 30 + Nimble Elf 5; scale mail penalty waived (Str
    // meets the requirement).
    assert!(
        sheet.summary[1].contains("Speed 35 feet"),
        "summary: {:?}",
        sheet.summary
    );
    assert!(sheet.summary[1].contains("low-light vision"));
}

#[test]
fn golden_fizzwick_gnome_obsession_lore() {
    let engine = engine();
    let log = fizzwick_log(&engine);
    let projection = engine.project(&log, &[]).unwrap();
    assert!(
        projection.can_finalize,
        "Fizzwick should be complete and legal: {:#?}",
        projection.checklist
    );
    let sheet = &projection.sheet;
    assert_eq!(sheet.summary[0], "Gnome (Sensate Gnome) Fighter 1");

    // Str -1 (gnome flaw), Dex +4 (ancestry free, background free, class
    // key, free), Con +3 (ancestry fixed, background choice, free),
    // Int +0, Wis +1 (free), Cha +2 (ancestry fixed, free).
    assert_entry(sheet, "Attributes", "Strength", "-1");
    assert_entry(sheet, "Attributes", "Dexterity", "+4");
    assert_entry(sheet, "Attributes", "Constitution", "+3");
    assert_entry(sheet, "Attributes", "Charisma", "+2");

    // HP 21 = 8 gnome + 10 class + 3 Con.
    assert_entry(sheet, "Defense", "Hit Points", "21");
    // AC 18 = 10 + 3 Dex (studded leather cap +3) + 2 item + 3 trained.
    assert_entry(sheet, "Defense", "Armor Class", "18");
    assert_entry(sheet, "Defense", "Fortitude", "+8");
    assert_entry(sheet, "Defense", "Reflex", "+9");
    assert_entry(sheet, "Defense", "Will", "+4");
    assert_entry(sheet, "Defense", "Perception", "+6");
    assert_entry(sheet, "Defense", "Class DC", "17");

    // Finesse rapier rides Dex to hit (+9 = expert 5 + Dex 4) but Str -1
    // still applies to damage.
    assert_entry(sheet, "Attacks", "Rapier", "+9 · 1d6 P-1");
    assert_entry(sheet, "Attacks", "Dagger", "+9 · 1d4 P-1");

    // Str -1 misses studded leather's +1 requirement: -1 check penalty on
    // Str/Dex skills. Acrobatics 3 trained + 4 Dex - 1 armor.
    assert_entry(sheet, "Skills", "Acrobatics", "+6");
    assert_entry(sheet, "Skills", "Stealth", "+6");
    assert_entry(sheet, "Skills", "Thievery", "+6");
    assert_entry(sheet, "Skills", "Deception", "+5");
    assert_entry(sheet, "Skills", "Diplomacy", "+5");
    // Untrained Athletics: 0 - 1 Str - 1 armor check penalty.
    assert_entry(sheet, "Skills", "Athletics", "-2");

    // Gnome Obsession's Lore carries the player-typed name.
    assert_entry(sheet, "Languages & Lore", "Clockwork Lore", "trained");
    assert_entry(sheet, "Languages & Lore", "Alcohol Lore", "trained");
    assert_entry(
        sheet,
        "Languages & Lore",
        "Languages",
        "Common, Fey, Gnomish",
    );
    assert_entry(sheet, "Features", "Hobnobber", "skill feat — Barkeep");

    // Coins: 15 gp - (3 gp + 2 gp + 2 sp + 1 gp 5 sp + 1 cp itemized)
    // = 8 gp 2 sp 9 cp.
    assert_entry(sheet, "Equipment", "Coins", "8 gp, 2 sp, 9 cp");
    // Bulk: studded leather 1 (worn) + rapier 1 + pack 1 + dagger L
    // (mug is negligible).
    assert_entry(sheet, "Equipment", "Bulk", "3 Bulk, 1 L");

    assert!(sheet.summary[1].starts_with("Small"), "{:?}", sheet.summary);
    assert!(sheet.summary[1].contains("Speed 25 feet"));
    assert!(sheet.summary[1].contains("scent (imprecise) 30 feet"));
}

#[test]
fn golden_wenna_halfling_nomadic_languages() {
    let engine = engine();
    let log = wenna_log(&engine);
    let projection = engine.project(&log, &[]).unwrap();
    assert!(
        projection.can_finalize,
        "Wenna should be complete and legal: {:#?}",
        projection.checklist
    );
    let sheet = &projection.sheet;
    assert_eq!(sheet.summary[0], "Halfling (Nomadic Halfling) Fighter 1");

    // Str -1 (halfling flaw), Dex +4, Con +2, Int +0, Wis +3, Cha +1.
    assert_entry(sheet, "Attributes", "Strength", "-1");
    assert_entry(sheet, "Attributes", "Dexterity", "+4");
    assert_entry(sheet, "Attributes", "Constitution", "+2");
    assert_entry(sheet, "Attributes", "Intelligence", "+0");
    assert_entry(sheet, "Attributes", "Wisdom", "+3");

    // HP 18 = 6 halfling + 10 class + 2 Con.
    assert_entry(sheet, "Defense", "Hit Points", "18");
    // AC 18 = 10 + 4 Dex (leather cap +4) + 1 item + 3 trained.
    assert_entry(sheet, "Defense", "Armor Class", "18");
    assert_entry(sheet, "Defense", "Fortitude", "+7");
    assert_entry(sheet, "Defense", "Reflex", "+9");
    assert_entry(sheet, "Defense", "Will", "+6");
    assert_entry(sheet, "Defense", "Perception", "+8");

    // Sling +9 (simple expert 5 + Dex 4); propulsive adds the full
    // negative Str (-1) to damage.
    assert_entry(sheet, "Attacks", "Sling", "+9 · 1d6 B-1");
    assert_entry(sheet, "Attacks", "Dagger", "+9 · 1d4 P-1");

    // Str -1 misses even leather's +0 requirement: -1 check penalty.
    assert_entry(sheet, "Skills", "Acrobatics", "+6");
    assert_entry(sheet, "Skills", "Stealth", "+6");
    assert_entry(sheet, "Skills", "Nature", "+6");
    assert_entry(sheet, "Skills", "Medicine", "+6");
    assert_entry(sheet, "Skills", "Survival", "+6");
    assert_entry(sheet, "Skills", "Athletics", "-2");

    // Nomadic Halfling: two bonus languages despite Int +0, from the
    // halfling additional-language list; Nomad's Lore is player-named.
    assert_entry(
        sheet,
        "Languages & Lore",
        "Languages",
        "Common, Halfling, Dwarven, Goblin",
    );
    assert_entry(sheet, "Languages & Lore", "Steppe Lore", "trained");
    assert_entry(
        sheet,
        "Features",
        "Assurance (Survival)",
        "skill feat — Nomad",
    );

    // Coins: 15 gp - (2 gp + 1 cp + 2 sp + 1 gp 5 sp + 2 cp itemized;
    // the sling is free) = 11 gp 2 sp 7 cp.
    assert_entry(sheet, "Equipment", "Coins", "11 gp, 2 sp, 7 cp");
    // Bulk: leather 1 (worn) + pack 1 + sling L + bullets L + dagger L +
    // bedroll L.
    assert_entry(sheet, "Equipment", "Bulk", "2 Bulk, 4 L");

    assert!(sheet.summary[1].starts_with("Small"), "{:?}", sheet.summary);
    assert!(sheet.summary[1].contains("Speed 25 feet"));
}

#[test]
fn golden_bramble_leshy_root_hp_override() {
    let engine = engine();
    let log = bramble_log(&engine);
    let projection = engine.project(&log, &[]).unwrap();
    assert!(
        projection.can_finalize,
        "Bramble should be complete and legal: {:#?}",
        projection.checklist
    );
    let sheet = &projection.sheet;
    assert_eq!(sheet.summary[0], "Leshy (Root Leshy) Fighter 1");

    // Str +4, Dex +1, Con +3, Int -1 (leshy flaw), Wis +2, Cha +0.
    assert_entry(sheet, "Attributes", "Strength", "+4");
    assert_entry(sheet, "Attributes", "Constitution", "+3");
    assert_entry(sheet, "Attributes", "Intelligence", "-1");
    assert_entry(sheet, "Attributes", "Wisdom", "+2");

    // Root Leshy: ancestry HP 10 instead of 8 -> 10 + 10 class + 3 Con.
    assert_entry(sheet, "Defense", "Hit Points", "23");
    // AC 17 = 10 + 1 Dex (scale mail cap +2) + 3 item + 3 trained.
    assert_entry(sheet, "Defense", "Armor Class", "17");
    assert_entry(sheet, "Defense", "Fortitude", "+8");
    assert_entry(sheet, "Defense", "Reflex", "+6");
    assert_entry(sheet, "Defense", "Will", "+5");
    assert_entry(sheet, "Defense", "Perception", "+7");

    // Seedpod is a true ranged unarmed attack: Dex to hit (expert 5 + 1),
    // no attribute to damage.
    assert_entry(sheet, "Attacks", "Seedpod", "+6 · 1d4 B");
    // The double-slice pair: both melee on Str.
    assert_entry(sheet, "Attacks", "Hatchet", "+9 · 1d6 S+4");
    assert_entry(sheet, "Attacks", "Light Hammer", "+9 · 1d6 B+4");

    // Int -1 cuts the fighter's additional skills to 2 (3 + Int, min 0).
    assert_entry(sheet, "Skills", "Athletics", "+7");
    assert_entry(sheet, "Skills", "Nature", "+5");
    assert_entry(sheet, "Skills", "Stealth", "+4");
    assert_entry(sheet, "Skills", "Medicine", "+5");
    // Untrained Int skill carries the flaw.
    assert_entry(sheet, "Skills", "Arcana", "-1");

    assert_entry(sheet, "Languages & Lore", "Warfare Lore", "trained");
    // Int -1: no language chooser, ancestry defaults only.
    assert_entry(sheet, "Languages & Lore", "Languages", "Common, Fey");
    assert_entry(
        sheet,
        "Features",
        "Battle Medicine",
        "skill feat — Field Medic",
    );

    // Coins: 15 gp - 5 gp 8 sp kit - 4 sp hatchet - 3 sp light hammer
    // = 8 gp 5 sp.
    assert_entry(sheet, "Equipment", "Coins", "8 gp, 5 sp");
    // Bulk: scale mail 2 (worn) + pack 1 + dagger L + grappling hook L +
    // hatchet L + light hammer L.
    assert_entry(sheet, "Equipment", "Bulk", "3 Bulk, 4 L");

    assert!(sheet.summary[1].starts_with("Small"), "{:?}", sheet.summary);
    assert!(sheet.summary[1].contains("Speed 25 feet"));
    assert!(sheet.summary[1].contains("low-light vision"));
}

#[test]
fn golden_grashk_orc_iron_fists() {
    let engine = engine();
    let log = grashk_log(&engine);
    let projection = engine.project(&log, &[]).unwrap();
    assert!(
        projection.can_finalize,
        "Grashk should be complete and legal: {:#?}",
        projection.checklist
    );
    let sheet = &projection.sheet;
    assert_eq!(sheet.summary[0], "Orc (Hold-Scarred Orc) Fighter 1");

    // Str +4, Dex +1, Con +3, Int +0, Wis +1, Cha +0 (orc: two free
    // ancestry boosts, no fixed, no flaw).
    assert_entry(sheet, "Attributes", "Strength", "+4");
    assert_entry(sheet, "Attributes", "Dexterity", "+1");
    assert_entry(sheet, "Attributes", "Constitution", "+3");
    assert_entry(sheet, "Attributes", "Charisma", "+0");

    // Hold-Scarred Orc: ancestry HP 12 instead of 10 -> 12 + 10 + 3 Con.
    assert_entry(sheet, "Defense", "Hit Points", "25");
    // AC 17 = 10 + 1 Dex (hide cap +2) + 3 item + 3 trained.
    assert_entry(sheet, "Defense", "Armor Class", "17");
    assert_entry(sheet, "Defense", "Fortitude", "+8");
    assert_entry(sheet, "Defense", "Reflex", "+6");
    assert_entry(sheet, "Defense", "Will", "+4");
    assert_entry(sheet, "Defense", "Perception", "+6");
    assert_entry(sheet, "Defense", "Class DC", "17");

    // Iron Fists replaces the default fist: same 1d4 B on Str (finesse but
    // Dex +1 < Str +4), rendered as an effect-granted unarmed attack.
    assert_entry(sheet, "Attacks", "Fist", "+9 · 1d4 B (+4)");
    assert_entry(sheet, "Attacks", "Warhammer", "+9 · 1d8 B+4");
    // The javelin is a ranged weapon: Dex +1 to hit, Str +4 to damage.
    assert_entry(sheet, "Attacks", "Javelin", "+6 · 1d6 P+4");

    // Str +4 meets hide's +2 requirement: no check penalty, and the -5
    // speed penalty is reduced to 0.
    assert_entry(sheet, "Skills", "Athletics", "+7");
    assert_entry(sheet, "Skills", "Intimidation", "+3");
    assert_entry(sheet, "Skills", "Nature", "+4");
    assert_entry(sheet, "Skills", "Religion", "+4");
    assert_entry(sheet, "Skills", "Survival", "+4");

    assert_entry(sheet, "Languages & Lore", "Mining Lore", "trained");
    assert_entry(sheet, "Languages & Lore", "Languages", "Common, Orcish");
    assert_entry(
        sheet,
        "Features",
        "Terrain Expertise (Underground)",
        "skill feat — Miner",
    );

    // Coins: 15 gp - (2 gp + 1 gp + 2 gp + 1 sp + 1 gp 5 sp + 1 cp
    // itemized) = 8 gp 3 sp 9 cp.
    assert_entry(sheet, "Equipment", "Coins", "8 gp, 3 sp, 9 cp");
    // Bulk: hide 2 (worn) + warhammer 1 + steel shield 1 + pack 1 +
    // javelin L + torch L.
    assert_entry(sheet, "Equipment", "Bulk", "5 Bulk, 2 L");

    assert!(
        sheet.summary[1].contains("Speed 25 feet"),
        "hide's speed penalty must be waived at Str +4: {:?}",
        sheet.summary
    );
    assert!(sheet.summary[1].contains("darkvision"));
}

#[test]
fn golden_maera_dwarf_aiuvarin_union() {
    let engine = engine();
    let log = maera_log(&engine);
    let projection = engine.project(&log, &[]).unwrap();
    assert!(
        projection.can_finalize,
        "Maera should be complete and legal: {:#?}",
        projection.checklist
    );
    let sheet = &projection.sheet;
    // The versatile heritage renders in the identity line like any other.
    assert_eq!(sheet.summary[0], "Dwarf (Aiuvarin) Fighter 1");

    // Str +4, Dex +1, Con +3, Int +0, Wis +2, Cha -1 (dwarf flaw).
    assert_entry(sheet, "Attributes", "Strength", "+4");
    assert_entry(sheet, "Attributes", "Constitution", "+3");
    assert_entry(sheet, "Attributes", "Wisdom", "+2");
    assert_entry(sheet, "Attributes", "Charisma", "-1");

    // HP 23 = 10 dwarf + 10 class + 3 Con (versatile heritage: no
    // override, dwarf HP stands).
    assert_entry(sheet, "Defense", "Hit Points", "23");
    assert_entry(sheet, "Defense", "Armor Class", "17");
    assert_entry(sheet, "Defense", "Fortitude", "+8");
    assert_entry(sheet, "Defense", "Reflex", "+6");
    assert_entry(sheet, "Defense", "Will", "+5");
    assert_entry(sheet, "Defense", "Perception", "+7");

    assert_entry(sheet, "Attacks", "Longsword", "+9 · 1d8 S+4");
    assert_entry(sheet, "Attacks", "Javelin", "+6 · 1d6 P+4");

    // Earned Glory (an aiuvarin feat taken through the union) trains
    // Performance: 3 trained + Cha -1.
    assert_entry(sheet, "Skills", "Performance", "+2");
    assert_entry(sheet, "Skills", "Athletics", "+7");
    assert_entry(sheet, "Skills", "Survival", "+5");
    assert_entry(sheet, "Skills", "Medicine", "+5");
    assert_entry(sheet, "Skills", "Society", "+3");
    assert_entry(sheet, "Skills", "Intimidation", "+2");

    assert_entry(sheet, "Languages & Lore", "Legal Lore", "trained");
    assert_entry(sheet, "Languages & Lore", "Languages", "Common, Dwarven");
    assert_entry(
        sheet,
        "Features",
        "Experienced Tracker",
        "skill feat — Bounty Hunter",
    );

    // Coins: 15 gp - 5 gp 8 sp kit - 3 gp option - 1 sp javelin -
    // 5 sp rope = 5 gp 6 sp.
    assert_entry(sheet, "Equipment", "Coins", "5 gp, 6 sp");
    // Bulk: scale mail 2 (worn) + longsword 1 + shield 1 + pack 1 +
    // dagger L + hook L + javelin L + rope L.
    assert_entry(sheet, "Equipment", "Bulk", "5 Bulk, 4 L");

    // Dwarf darkvision stands; the heritage's low-light vision lists
    // alongside it. Speed 20 (dwarf), armor penalty waived.
    assert!(
        sheet.summary[1].contains("Speed 20 feet"),
        "summary: {:?}",
        sheet.summary
    );
    assert!(sheet.summary[1].contains("darkvision"));
    assert!(sheet.summary[1].contains("low-light vision"));
}

#[test]
fn golden_garrek_quick_build() {
    let engine = engine();
    let log = garrek_log(&engine);
    // Every decision carries the suggested provenance.
    assert!(
        log.iter()
            .all(|d| d.source == types::DecisionSource::Suggested),
        "quick-build decisions must carry the Suggested source"
    );
    let projection = engine.project(&log, &[]).unwrap();
    assert!(
        projection.can_finalize,
        "the expanded suggested build must be review-ready: {:#?}",
        projection.checklist
    );
    let sheet = &projection.sheet;
    assert_eq!(sheet.name, "Garrek Ironvale");
    assert_eq!(sheet.summary[0], "Human (Skilled Human) Fighter 1");

    // The planner takes the first legal candidates: ancestry-free
    // [str, con], background choice str + free wis, class key str, free
    // boosts [str, dex, con, wis] -> Str +4, Dex +1, Con +2, Int +0,
    // Wis +2, Cha +0.
    assert_entry(sheet, "Attributes", "Strength", "+4");
    assert_entry(sheet, "Attributes", "Dexterity", "+1");
    assert_entry(sheet, "Attributes", "Constitution", "+2");
    assert_entry(sheet, "Attributes", "Intelligence", "+0");
    assert_entry(sheet, "Attributes", "Wisdom", "+2");
    assert_entry(sheet, "Attributes", "Charisma", "+0");

    // HP 20 = 8 human + 10 class + 2 Con.
    assert_entry(sheet, "Defense", "Hit Points", "20");
    // AC 17 = 10 + 1 Dex (scale mail cap +2) + 3 item + 3 trained.
    assert_entry(sheet, "Defense", "Armor Class", "17");
    assert_entry(sheet, "Defense", "Fortitude", "+7");
    assert_entry(sheet, "Defense", "Reflex", "+6");
    assert_entry(sheet, "Defense", "Will", "+5");
    assert_entry(sheet, "Defense", "Perception", "+7");
    assert_entry(sheet, "Defense", "Class DC", "17");

    // Sword-and-board: longsword +9 (expert 5 + Str 4), 1d8 S + 4.
    assert_entry(sheet, "Attacks", "Longsword", "+9 · 1d8 S+4");
    assert_entry(sheet, "Attacks", "Dagger", "+9 · 1d4 P+4");

    // Class choice Athletics; Skilled Human takes the first legal
    // heritage candidate (Diplomacy); Warrior trains Intimidation; the
    // trained picks resolve to Acrobatics, Medicine, Survival.
    assert_entry(sheet, "Skills", "Athletics", "+7");
    assert_entry(sheet, "Skills", "Diplomacy", "+3");
    assert_entry(sheet, "Skills", "Intimidation", "+3");
    assert_entry(sheet, "Skills", "Acrobatics", "+4");
    assert_entry(sheet, "Skills", "Medicine", "+5");
    assert_entry(sheet, "Skills", "Survival", "+5");

    assert_entry(sheet, "Languages & Lore", "Warfare Lore", "trained");
    // Int +0: the suggested language candidates never fire.
    assert_entry(sheet, "Languages & Lore", "Languages", "Common");

    // Coins: 15 gp - 5 gp 8 sp kit - 3 gp option = 6 gp 2 sp.
    assert_entry(sheet, "Equipment", "Coins", "6 gp, 2 sp");
    assert_entry(sheet, "Equipment", "Bulk", "5 Bulk, 2 L");

    assert!(
        sheet.summary[1].contains("Speed 25 feet"),
        "summary: {:?}",
        sheet.summary
    );
}

/// The committed fixture logs must stay in sync with the golden builders —
/// they are the shared input for the WASM/native parity smoke.
#[test]
fn fixture_logs_match_golden_builders() {
    let engine = engine();
    for (name, log) in [
        ("sylvenne-3", leveling::sylvenne_3(&engine)),
        ("torvald-20", leveling::torvald_to(&engine, 20)),
        ("torvald", torvald_log(&engine)),
        ("elyse", elyse_log(&engine)),
        ("krivvy", krivvy_log(&engine)),
        ("caelith", caelith_log(&engine)),
        ("fizzwick", fizzwick_log(&engine)),
        ("wenna", wenna_log(&engine)),
        ("bramble", bramble_log(&engine)),
        ("grashk", grashk_log(&engine)),
        ("maera", maera_log(&engine)),
        ("garrek", garrek_log(&engine)),
    ] {
        let path = checks::workspace_root().join(format!("checks/fixtures/{name}.log.json"));
        let on_disk = std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("missing fixture {path:?} — run the regen test"));
        let parsed: Vec<Decision> = serde_json::from_str(&on_disk).expect("fixture parses");
        assert_eq!(
            parsed, log,
            "fixture {name} is stale — rerun: cargo test -p checks --test replay regen_fixtures -- --ignored"
        );
        // And replay of the fixture reproduces the same sheet twice.
        assert_eq!(
            engine.sheet(&parsed, &[]).unwrap(),
            engine.sheet(&log, &[]).unwrap()
        );
    }
}

/// Regenerates the committed fixtures. Run manually after a deliberate
/// golden-build change: cargo test -p checks --test replay regen_fixtures -- --ignored
#[test]
#[ignore]
fn regen_fixtures() {
    let engine = engine();
    let dir = checks::workspace_root().join("checks/fixtures");
    std::fs::create_dir_all(&dir).unwrap();
    for (name, log) in [
        ("sylvenne-3", leveling::sylvenne_3(&engine)),
        ("torvald-20", leveling::torvald_to(&engine, 20)),
        ("torvald", torvald_log(&engine)),
        ("elyse", elyse_log(&engine)),
        ("krivvy", krivvy_log(&engine)),
        ("caelith", caelith_log(&engine)),
        ("fizzwick", fizzwick_log(&engine)),
        ("wenna", wenna_log(&engine)),
        ("bramble", bramble_log(&engine)),
        ("grashk", grashk_log(&engine)),
        ("maera", maera_log(&engine)),
        ("garrek", garrek_log(&engine)),
    ] {
        let path = dir.join(format!("{name}.log.json"));
        std::fs::write(&path, serde_json::to_string_pretty(&log).unwrap()).unwrap();
        // Alongside each log, the expected sheet — the parity smoke and the
        // persistence fixtures reuse these.
        let sheet = engine.sheet(&log, &[]).unwrap();
        let sheet_path = dir.join(format!("{name}.sheet.json"));
        std::fs::write(&sheet_path, serde_json::to_string_pretty(&sheet).unwrap()).unwrap();
    }
}

#[test]
fn fixture_sheets_match_replay() {
    let engine = engine();
    for name in [
        "torvald",
        "elyse",
        "krivvy",
        "caelith",
        "fizzwick",
        "wenna",
        "bramble",
        "grashk",
        "maera",
        "garrek",
        "sylvenne-3",
        "torvald-20",
    ] {
        let dir = checks::workspace_root().join("checks/fixtures");
        let log: Vec<Decision> = serde_json::from_str(
            &std::fs::read_to_string(dir.join(format!("{name}.log.json"))).unwrap(),
        )
        .unwrap();
        let stored: types::SheetView = serde_json::from_str(
            &std::fs::read_to_string(dir.join(format!("{name}.sheet.json"))).unwrap(),
        )
        .unwrap();
        assert_eq!(
            engine.sheet(&log, &[]).unwrap(),
            stored,
            "replay of fixture '{name}' diverges from its stored sheet"
        );
    }
}

mod properties {
    use super::*;
    use proptest::prelude::*;

    #[derive(Debug, Clone)]
    enum Op {
        Confirm { slot: usize, pick: usize },
        Clear { slot: usize },
    }

    fn ops() -> impl Strategy<Value = Vec<Op>> {
        proptest::collection::vec(
            prop_oneof![
                (0usize..64, 0usize..8).prop_map(|(slot, pick)| Op::Confirm { slot, pick }),
                (0usize..64).prop_map(|slot| Op::Clear { slot }),
            ],
            0..30,
        )
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(48))]
        /// Random walks over the real PF2e slot graph, driven through the
        /// projection (as a client would be): whatever happens, projection
        /// stays deterministic, orders stay dense, at most one decision per
        /// slot, and can_finalize tracks the checklist.
        ///
        /// This is the fuzz seam's living proof (roster-ergonomics): the
        /// walk consumes the same `Sampler` the mint uses, with the
        /// legality filter OFF — selections are drawn from the full option
        /// list, unavailable options included, so the engine's refusal
        /// paths get hit on purpose.
        #[test]
        fn pf2e_random_walk(ops in ops(), seed in proptest::prelude::any::<u64>()) {
            let engine = engine();
            let mut sampler = engine_core::Sampler::new(seed);
            let mut log: Vec<Decision> = vec![];
            let mut n = 0u32;
            for op in ops {
                let projection = engine.project(&log, &[]).unwrap();
                let open_slots: Vec<_> = projection
                    .steps
                    .iter()
                    .flat_map(|s| &s.slots)
                    .filter(|s| s.locked_reason.is_none())
                    .collect();
                if open_slots.is_empty() {
                    break;
                }
                match op {
                    Op::Confirm { slot, pick } => {
                        let slot_view = open_slots[slot % open_slots.len()];
                        if slot_view.decision.is_some() {
                            continue;
                        }
                        // Filter OFF: every option is a candidate, legal or
                        // not; the sampler orders them.
                        let candidates: Vec<types::OptionId> = sampler
                            .shuffled(&slot_view.options)
                            .into_iter()
                            .map(|o| o.id)
                            .collect();
                        let selection = match &slot_view.kind {
                            types::SlotViewKind::Single => {
                                match sampler.pick(&candidates) {
                                    Some(id) => Selection::Option(id.clone()),
                                    None => continue,
                                }
                            }
                            types::SlotViewKind::Multi { count } => {
                                if candidates.is_empty() { continue; }
                                // Sometimes under- or over-pick on purpose.
                                let take = (pick % (*count as usize + 2)).min(candidates.len());
                                Selection::Options(candidates.into_iter().take(take).collect())
                            }
                            types::SlotViewKind::List => {
                                let take = pick % 3;
                                Selection::Options(candidates.into_iter().take(take).collect())
                            }
                            types::SlotViewKind::Text { .. } => {
                                Selection::Text(format!("text-{pick}"))
                            }
                            // PF2e registers no roll slot; the fuzz driver
                            // would submit one deterministic set if it did.
                            types::SlotViewKind::Roll { sides, dice, groups } => {
                                Selection::Rolled(vec![types::RolledSet {
                                    groups: vec![vec![1u8.max(*sides); *dice as usize]; *groups as usize],
                                    origin: types::RollOrigin::Entered,
                                }])
                            }
                        };
                        n += 1;
                        let input = DecisionInput {
                            id: DecisionId::new(format!("walk-{n}")),
                            slot: slot_view.id.clone(),
                            selection,
                            source: DecisionSource::Player,
                        };
                        if let Ok(AppendOutcome::Appended(new_log)) = engine.append(&log, input) {
                            log = new_log;
                        }
                    }
                    Op::Clear { slot } => {
                        let slot_view = open_slots[slot % open_slots.len()];
                        if slot_view.decision.is_none() {
                            continue;
                        }
                        if let Ok(new_log) = engine.clear(&log, &slot_view.id) {
                            log = new_log;
                        }
                    }
                }

                let orders: Vec<u32> = log.iter().map(|d| d.order).collect();
                prop_assert_eq!(&orders, &(0..log.len() as u32).collect::<Vec<_>>());
                let mut seen = std::collections::BTreeSet::new();
                for d in &log {
                    prop_assert!(seen.insert(d.slot.clone()));
                }
                let p1 = engine.project(&log, &[]).unwrap();
                let p2 = engine.project(&log, &[]).unwrap();
                prop_assert_eq!(&p1, &p2);
                prop_assert_eq!(p1.can_finalize, p1.checklist.is_empty());
                // Coherence: statuses, entries, and explanations agree.
                for slot in p1.steps.iter().flat_map(|s| &s.slots) {
                    match slot.status {
                        types::SlotStatus::Locked => {
                            prop_assert!(slot.locked_reason.is_some());
                        }
                        types::SlotStatus::Partial | types::SlotStatus::Illegal => {
                            prop_assert!(
                                p1.checklist.iter().any(|e| e.slot == slot.id),
                                "{} is {:?} with no checklist entry",
                                slot.id, slot.status
                            );
                        }
                        _ => {}
                    }
                }
                for entry in &p1.checklist {
                    let target = p1
                        .steps
                        .iter()
                        .flat_map(|s| &s.slots)
                        .find(|s| s.id == entry.slot);
                    prop_assert!(target.is_some(), "entry for absent slot {}", entry.slot);
                    prop_assert!(
                        target.unwrap().status != types::SlotStatus::Complete,
                        "entry against Complete slot {}", entry.slot
                    );
                }
            }
        }
    }
}

// ---- chargen-wizard goldens: the PF2e Wizard's build shape ----

/// Sylvenne, an Arctic Elf Artisan Wizard of the School of Battle Magic.
/// Hand-verified against Player Core: Elf pg. 56 (Dex+Int+free, Con flaw),
/// Artisan pg. 84, Wizard pg. 192-199.
fn sylvenne_log(engine: &ruleset_pf2e::Pf2eEngine) -> Vec<Decision> {
    let mut log = Vec::new();
    let n = &mut 0;
    confirm(engine, &mut log, n, "pf2e.ancestry", one("ancestry.elf"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.heritage",
        one("heritage.elf.arctic"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.feat",
        one("feat.ancestry.elf.unwavering-mien"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.ancestry-free",
        many(&["attr.wis"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.background",
        one("background.artisan"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.background.choice.1",
        one("pick:Woodworking"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-choice",
        one("attr.int"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.background-free",
        one("attr.cha"),
    );
    confirm(engine, &mut log, n, "pf2e.class", one("class.wizard"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.key-attribute",
        one("attr.int"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.thesis",
        one("thesis.spell-substitution"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.school",
        one("school.battle-magic"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.spellbook.cantrips",
        many(&[
            "spell.caustic-blast",
            "spell.detect-magic",
            "spell.electric-arc",
            "spell.figment",
            "spell.frostbite",
            "spell.gouging-claw",
            "spell.ignition",
            "spell.light",
            "spell.message",
            "spell.shield",
        ]),
    );
    // One picker: five free picks plus the two curriculum additions the
    // printed spellbook rule grants (Breathe Fire, Force Barrage).
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.class.spellbook.rank1",
        many(&[
            "spell.command",
            "spell.fear",
            "spell.grease",
            "spell.jump",
            "spell.sleep",
            "spell.breathe-fire",
            "spell.force-barrage",
        ]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.class-choice",
        one("skill.arcana"),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.skills.trained",
        many(&[
            "skill.society",
            "skill.occultism",
            "skill.nature",
            "skill.stealth",
            "skill.diplomacy",
            "skill.deception",
        ]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.boosts.free",
        many(&["attr.int", "attr.dex", "attr.con", "attr.wis"]),
    );
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.ancestry.languages",
        many(&["lang.draconic", "lang.empyrean", "lang.fey", "lang.gnomish"]),
    );
    confirm(engine, &mut log, n, "pf2e.equipment.kit", one("kit.wizard"));
    confirm(
        engine,
        &mut log,
        n,
        "pf2e.details.name",
        Selection::Text("Sylvenne".into()),
    );
    log
}

#[test]
fn golden_sylvenne_elf_wizard_battle_magic() {
    let engine = engine();
    let log = sylvenne_log(&engine);
    let projection = engine.project(&log, &[]).unwrap();
    assert!(
        projection.can_finalize,
        "Sylvenne should be complete and legal: {:#?}",
        projection.checklist
    );
    let sheet = &projection.sheet;
    assert_eq!(sheet.name, "Sylvenne");
    assert_eq!(sheet.summary[0], "Elf (Arctic Elf) Wizard 1");

    // Modifiers: Dex +2 (elf, free), Con +0 (flaw + free), Int +4 (elf,
    // background choice, class key, free), Wis +2 (ancestry free, free),
    // Cha +1 (background free).
    assert_entry(sheet, "Attributes", "Strength", "+0");
    assert_entry(sheet, "Attributes", "Dexterity", "+2");
    assert_entry(sheet, "Attributes", "Constitution", "+0");
    assert_entry(sheet, "Attributes", "Intelligence", "+4");
    assert_entry(sheet, "Attributes", "Wisdom", "+2");
    assert_entry(sheet, "Attributes", "Charisma", "+1");

    // HP 12 = 6 elf + 6 class + 0 Con. AC 15 = 10 + 2 Dex + 3 trained
    // unarmored. Saves: Fort +3, Ref +5, Will +7 (expert 5 + Wis 2);
    // Perception +5 (trained 3 + Wis 2); Class DC 17.
    assert_entry(sheet, "Defense", "Hit Points", "12");
    assert_entry(sheet, "Defense", "Armor Class", "15");
    assert_entry(sheet, "Defense", "Fortitude", "+3");
    assert_entry(sheet, "Defense", "Reflex", "+5");
    assert_entry(sheet, "Defense", "Will", "+7");
    assert_entry(sheet, "Defense", "Perception", "+5");
    assert_entry(sheet, "Defense", "Class DC", "17");

    // Spellcasting: attack +7 (trained 3 + Int 4), DC 17; 5+1 cantrips/day,
    // 2+1 rank-1 slots; focus pool from the school; the book holds the
    // curriculum additions inside the one rank-1 line.
    assert_entry(sheet, "Spellcasting", "Tradition", "Arcane");
    assert_entry(sheet, "Spellcasting", "Spell attack", "+7");
    assert_entry(sheet, "Spellcasting", "Spell DC", "17");
    assert_entry(sheet, "Spellcasting", "Cantrips", "6/day");
    assert_entry(sheet, "Spellcasting", "Rank 1 slots", "3");
    assert_entry(sheet, "Spellcasting", "Arcane thesis", "Spell Substitution");
    assert_entry(
        sheet,
        "Spellcasting",
        "Arcane school",
        "School of Battle Magic",
    );
    assert_entry(sheet, "Spellcasting", "Focus pool", "1 Focus Point");
    let focus = sheet.entry("Spellcasting", "Focus pool").unwrap();
    assert!(
        focus.detail.as_deref().unwrap().contains("Force Bolt"),
        "the school grants Force Bolt: {focus:?}"
    );
    let book = sheet.entry("Spellcasting", "Spellbook (rank 1)").unwrap();
    assert!(book.value.contains("Breathe Fire") && book.value.contains("Force Barrage"));

    // Preparation is session play — the sheet says so and carries no
    // prepared-spells section.
    assert_entry(sheet, "Spellcasting", "Preparation", "at the table");
    assert!(!sheet
        .sections
        .iter()
        .any(|s| s.title.to_lowercase().contains("prepared")));

    // Skills: Arcana +7 from the class — the source label names the class
    // whose record granted it (class-isolation: never a literal).
    assert_entry(sheet, "Skills", "Arcana", "+7");
    let arcana = sheet.entry("Skills", "Arcana").unwrap();
    assert!(
        arcana.detail.as_deref().unwrap().contains("from Wizard"),
        "class-skill source names the chosen class: {arcana:?}"
    );
    assert_entry(sheet, "Skills", "Crafting", "+7");

    // A Wizard has no level-1 class feat: the slot must not project.
    assert!(
        !projection
            .steps
            .iter()
            .flat_map(|s| &s.slots)
            .any(|s| s.id.as_str() == "pf2e.class.feat"),
        "no class-feat slot for a class whose table grants none"
    );
}

/// Changing the school destroys nothing: every spellbook decision stands
/// byte-identical, the curriculum constraint re-judges them against the
/// new school (a shortfall is a checklist entry, not a clear), and the
/// focus spell follows the school.
#[test]
fn changing_school_rejudges_instead_of_clearing() {
    let engine = engine();
    let log = sylvenne_log(&engine);

    // The confirmation preview lists only the school itself.
    let preview = engine
        .clear_preview(&log, &SlotId::new("pf2e.class.school"))
        .unwrap();
    let previewed: Vec<&str> = preview.cleared.iter().map(|c| c.slot.as_str()).collect();
    assert_eq!(previewed, vec!["pf2e.class.school"]);

    // Selections must survive verbatim (the log's dense renumbering may
    // shift `order`; identity and content must not move).
    let book_view = |l: &[Decision]| -> Vec<(String, String, String)> {
        l.iter()
            .filter(|d| d.slot.as_str().starts_with("pf2e.class.spellbook"))
            .map(|d| {
                (
                    d.id.to_string(),
                    d.slot.to_string(),
                    serde_json::to_string(&d.selection).unwrap(),
                )
            })
            .collect()
    };
    let before_books = book_view(&log);
    let out = engine
        .amend(
            &log,
            DecisionInput {
                id: DecisionId::new("golden-school-swap"),
                slot: SlotId::new("pf2e.class.school"),
                selection: one("school.protean-form"),
                source: DecisionSource::Player,
            },
        )
        .unwrap();
    let AppendOutcome::Appended(new_log) = out else {
        panic!("school amend must append");
    };
    assert_eq!(
        before_books,
        book_view(&new_log),
        "spellbook selections survive a school change verbatim"
    );

    // The old curriculum picks no longer satisfy the new school: an
    // ordinary Illegal entry on the rank-1 picker, not a dead end.
    let p = engine.project(&new_log, &[]).unwrap();
    assert!(!p.can_finalize);
    assert!(p.checklist.iter().any(|e| {
        e.slot.as_str() == "pf2e.class.spellbook.rank1"
            && e.severity == types::ChecklistSeverity::Illegal
            && e.message.contains("Protean Form")
    }));
    let focus = p.sheet.entry("Spellcasting", "Focus pool").unwrap();
    assert!(
        focus.detail.as_deref().unwrap().contains("Scramble Body"),
        "the focus spell follows the school: {focus:?}"
    );

    // Swapping two picks to the new curriculum makes her legal again.
    let out = engine
        .amend(
            &new_log,
            DecisionInput {
                id: DecisionId::new("golden-book-swap"),
                slot: SlotId::new("pf2e.class.spellbook.rank1"),
                selection: many(&[
                    "spell.command",
                    "spell.fear",
                    "spell.grease",
                    "spell.sleep",
                    "spell.jump",
                    "spell.pest-form",
                    "spell.spider-sting",
                ]),
                source: DecisionSource::Player,
            },
        )
        .unwrap();
    let AppendOutcome::Appended(final_log) = out else {
        panic!("book amend must append");
    };
    let p = engine.project(&final_log, &[]).unwrap();
    assert!(
        p.can_finalize,
        "Protean Sylvenne is legal after swapping picks: {:#?}",
        p.checklist
    );
}

/// Spellbook satisfiability, for every shipped school: a full legal book
/// exists, options are never greyed by the curriculum constraint (no pick
/// order can dead-end), and a full-but-shortfall book flags Illegal.
#[test]
fn every_school_has_a_satisfiable_spellbook_and_no_dead_ends() {
    let engine = engine();
    let data = checks::load_rules_data();
    for school in &data.spells.schools {
        // Build up to the school, then look at the rank-1 catalog.
        let mut log = Vec::new();
        let n = &mut 0;
        confirm(&engine, &mut log, n, "pf2e.class", one("class.wizard"));
        confirm(&engine, &mut log, n, "pf2e.class.school", one(&school.id));
        let p = engine.project(&log, &[]).unwrap();
        let rank1 = p
            .steps
            .iter()
            .flat_map(|s| &s.slots)
            .find(|s| s.id.as_str() == "pf2e.class.spellbook.rank1")
            .expect("rank-1 picker exists");
        assert!(
            rank1.options.iter().all(|o| o.available),
            "{}: the curriculum constraint re-judges, it never greys options",
            school.name
        );
        let types::SlotViewKind::Multi { count } = rank1.kind else {
            panic!("rank-1 picker is a set picker");
        };
        // A full legal book: curriculum spells first (the catalog sorts
        // them first), topped up with the rest.
        let picks: Vec<&str> = rank1.options.iter().map(|o| o.id.as_str()).collect();
        let full: Vec<&str> = picks.iter().take(count as usize).copied().collect();
        let out = engine
            .append(
                &log,
                DecisionInput {
                    id: DecisionId::new("sat-full"),
                    slot: SlotId::new("pf2e.class.spellbook.rank1"),
                    selection: many(&full),
                    source: DecisionSource::Player,
                },
            )
            .unwrap();
        let AppendOutcome::Appended(with_book) = out else {
            panic!("full book appends");
        };
        let p = engine.project(&with_book, &[]).unwrap();
        assert!(
            !p.checklist
                .iter()
                .any(|e| e.slot.as_str() == "pf2e.class.spellbook.rank1"),
            "{}: a curriculum-first full book is clean: {:#?}",
            school.name,
            p.checklist
        );
        // A full book with zero curriculum spells: Illegal, never stuck.
        let non_curriculum: Vec<&str> = rank1
            .options
            .iter()
            .map(|o| o.id.as_str())
            .filter(|id| !school.curriculum_rank1.iter().any(|c| c == id))
            .take(count as usize)
            .collect();
        assert_eq!(non_curriculum.len(), count as usize);
        let out = engine
            .amend(
                &with_book,
                DecisionInput {
                    id: DecisionId::new("sat-shortfall"),
                    slot: SlotId::new("pf2e.class.spellbook.rank1"),
                    selection: many(&non_curriculum),
                    source: DecisionSource::Player,
                },
            )
            .unwrap();
        let AppendOutcome::Appended(shortfall_log) = out else {
            panic!("shortfall book appends");
        };
        let p = engine.project(&shortfall_log, &[]).unwrap();
        assert!(p.checklist.iter().any(|e| {
            e.slot.as_str() == "pf2e.class.spellbook.rank1"
                && e.severity == types::ChecklistSeverity::Illegal
                && e.message.contains(&school.name)
        }));
    }
}

// ---- level-up goldens and properties (level-up architecture) ----
//
// Level is a fact of the log: these builders append advance decisions and
// the level's choices to the existing level-1 goldens through the real
// engine, and the sheets are hand-verified against the Player Core's
// proficiency, HP, and spells-per-day rules.

mod leveling {
    use super::*;

    pub fn append_one(
        engine: &ruleset_pf2e::Pf2eEngine,
        log: &mut Vec<Decision>,
        id: &str,
        slot: String,
        selection: Selection,
    ) {
        let input = DecisionInput {
            id: DecisionId::new(id),
            slot: SlotId::new(slot),
            selection,
            source: DecisionSource::Player,
        };
        match engine.append(log, input) {
            Ok(AppendOutcome::Appended(new_log)) => *log = new_log,
            other => panic!("level-up golden confirm on '{id}' rejected: {other:?}"),
        }
    }

    pub fn advance(engine: &ruleset_pf2e::Pf2eEngine, log: &mut Vec<Decision>, level: u32) {
        append_one(
            engine,
            log,
            &format!("level-{level}-advance"),
            ruleset_pf2e::slot_level_advance(level),
            one(&format!("advance.{level}")),
        );
    }

    /// Torvald through level 3: Lunge + Titan Wrestler (the prerequisite-
    /// bearing level-2 skill feat: trained in Athletics, which the Fighter
    /// gave him) at 2; Toughness + an Athletics increase at 3.
    pub fn torvald_3(engine: &ruleset_pf2e::Pf2eEngine) -> Vec<Decision> {
        let mut log = torvald_log(engine);
        advance(engine, &mut log, 2);
        append_one(
            engine,
            &mut log,
            "t-l2-cf",
            "pf2e.level.2.class-feat".into(),
            one("feat.class.fighter.lunge"),
        );
        append_one(
            engine,
            &mut log,
            "t-l2-sf",
            "pf2e.level.2.skill-feat".into(),
            one("feat.skill.titan-wrestler"),
        );
        advance(engine, &mut log, 3);
        append_one(
            engine,
            &mut log,
            "t-l3-gf",
            "pf2e.level.3.general-feat".into(),
            one("feat.general.toughness"),
        );
        append_one(
            engine,
            &mut log,
            "t-l3-si",
            "pf2e.level.3.skill-increase".into(),
            one("skill.athletics"),
        );
        log
    }

    /// Torvald to any level: a sword-and-board tank who masters swords and
    /// climbs Athletics, Intimidation, Crafting, then Religion.
    pub fn torvald_to(engine: &ruleset_pf2e::Pf2eEngine, level: u32) -> Vec<Decision> {
        let mut log = torvald_3(engine);
        for l in 4..=level {
            advance(engine, &mut log, l);
            let picks: &[(&str, &str)] = match l {
                4 => &[
                    ("class-feat", "feat.class.fighter.slam-down"),
                    ("skill-feat", "feat.skill.quick-jump"),
                ],
                5 => &[
                    ("ancestry-feat", "feat.ancestry.dwarf.boulder-roll"),
                    ("skill-increase", "skill.intimidation"),
                    ("features.choice.1", "group:Sword"),
                ],
                6 => &[
                    ("class-feat", "feat.class.fighter.shield-warden"),
                    ("skill-feat", "feat.skill.powerful-leap"),
                ],
                7 => &[
                    ("general-feat", "feat.general.fleet"),
                    ("skill-increase", "skill.athletics"),
                ],
                8 => &[
                    ("class-feat", "feat.class.fighter.quick-shield-block"),
                    ("skill-feat", "feat.skill.quick-climb"),
                ],
                9 => &[
                    ("ancestry-feat", "feat.ancestry.dwarf.mountains-stoutness"),
                    ("skill-increase", "skill.intimidation"),
                ],
                10 => &[
                    ("class-feat", "feat.class.fighter.crashing-slam"),
                    ("skill-feat", "feat.skill.battle-cry"),
                ],
                11 => &[
                    ("general-feat", "feat.general.canny-acumen"),
                    ("general-feat.choice.1", "prof.will"),
                    ("skill-increase", "skill.crafting"),
                ],
                12 => &[
                    ("class-feat", "feat.class.fighter.lunging-stance"),
                    ("skill-feat", "feat.skill.wall-jump"),
                ],
                13 => &[
                    ("ancestry-feat", "feat.ancestry.dwarf.telluric-power"),
                    ("skill-increase", "skill.religion"),
                    ("features.choice.1", "group:Sword"),
                ],
                14 => &[
                    ("class-feat", "feat.class.fighter.determination"),
                    ("skill-feat", "feat.skill.terrified-retreat"),
                ],
                15 => &[
                    ("general-feat", "feat.general.untrained-improvisation"),
                    ("skill-increase", "skill.athletics"),
                ],
                16 => &[
                    ("class-feat", "feat.class.fighter.overwhelming-blow"),
                    ("skill-feat", "feat.skill.cloud-jump"),
                ],
                17 => &[
                    ("ancestry-feat", "feat.ancestry.dwarf.stonewall"),
                    ("skill-increase", "skill.intimidation"),
                ],
                18 => &[
                    ("class-feat", "feat.class.fighter.savage-critical"),
                    ("skill-feat", "feat.skill.scare-to-death"),
                ],
                19 => &[
                    ("general-feat", "feat.general.incredible-initiative"),
                    ("skill-increase", "skill.crafting"),
                ],
                _ => &[
                    ("class-feat", "feat.class.fighter.weapon-supremacy"),
                    ("skill-feat", "feat.skill.intimidating-prowess"),
                ],
            };
            let mut picks: Vec<(&str, Selection)> =
                picks.iter().map(|(slot, id)| (*slot, one(id))).collect();
            match l {
                5 | 10 | 15 | 20 => picks.push((
                    "boosts",
                    many(&["attr.str", "attr.dex", "attr.con", "attr.wis"]),
                )),
                _ => {}
            }
            for (slot, pick) in picks {
                let id = format!("t-l{l}-{slot}");
                append_one(
                    engine,
                    &mut log,
                    &id,
                    format!("pf2e.level.{l}.{slot}"),
                    pick,
                );
            }
        }
        log
    }

    /// Sylvenne through level 3: Conceal Spell + Arcane Sense (trained in
    /// Arcana) and two more rank-1 spells at 2; Fleet, an Arcana increase,
    /// and two rank-2 spells at 3.
    pub fn sylvenne_3(engine: &ruleset_pf2e::Pf2eEngine) -> Vec<Decision> {
        let mut log = sylvenne_log(engine);
        advance(engine, &mut log, 2);
        append_one(
            engine,
            &mut log,
            "s-l2-cf",
            "pf2e.level.2.class-feat".into(),
            one("feat.class.wizard.conceal-spell"),
        );
        append_one(
            engine,
            &mut log,
            "s-l2-sf",
            "pf2e.level.2.skill-feat".into(),
            one("feat.skill.arcane-sense"),
        );
        // Two rank-1 spells the book does not hold yet.
        let book: Vec<String> = log
            .iter()
            .filter(|d| d.slot.as_str() == "pf2e.class.spellbook.rank1")
            .flat_map(|d| match &d.selection {
                Selection::Options(ids) => ids
                    .iter()
                    .map(|i| i.as_str().to_string())
                    .collect::<Vec<_>>(),
                _ => vec![],
            })
            .collect();
        let data = checks::load_rules_data();
        let fresh: Vec<&str> = data
            .spells
            .spells
            .iter()
            .filter(|s| {
                s.rank == 1
                    && !s.focus
                    && s.traditions.iter().any(|t| t == "arcane")
                    && !book.contains(&s.id)
            })
            .map(|s| s.id.as_str())
            .take(2)
            .collect();
        assert_eq!(fresh.len(), 2, "two unlearned rank-1 arcane spells exist");
        append_one(
            engine,
            &mut log,
            "s-l2-sb",
            "pf2e.level.2.spellbook".into(),
            many(&fresh),
        );
        advance(engine, &mut log, 3);
        append_one(
            engine,
            &mut log,
            "s-l3-gf",
            "pf2e.level.3.general-feat".into(),
            one("feat.general.fleet"),
        );
        append_one(
            engine,
            &mut log,
            "s-l3-si",
            "pf2e.level.3.skill-increase".into(),
            one("skill.arcana"),
        );
        append_one(
            engine,
            &mut log,
            "s-l3-sb",
            "pf2e.level.3.spellbook".into(),
            many(&["spell.acid-grip", "spell.blur"]),
        );
        log
    }
}

/// Golden: Torvald, Dwarf Fighter 3 (Str +4, Dex +1, Con +3, Wis +2,
/// Cha −1). Hand-verified: HP 10 + (10 + 3) × 3 + 3 Toughness = 52;
/// proficiency bonus = rank + level (trained 5, expert 7 at level 3);
/// Bravery lifts Will to expert; the level-3 increase makes Athletics
/// expert (7 + 4 = +11); untrained skills stay at attribute only.
#[test]
fn golden_torvald_fighter_3() {
    let engine = engine();
    let log = leveling::torvald_3(&engine);
    let projection = engine.project(&log, &[]).unwrap();
    assert!(
        projection.checklist.is_empty(),
        "{:#?}",
        projection.checklist
    );
    assert!(projection.can_finalize);
    let sheet = engine.sheet(&log, &[]).unwrap();
    assert_eq!(sheet.summary[0], "Dwarf (Rock Dwarf) Fighter 3");
    assert_entry(&sheet, "Defense", "Hit Points", "52");
    assert_entry(&sheet, "Defense", "Armor Class", "19");
    assert_entry(&sheet, "Defense", "Fortitude", "+10");
    assert_entry(&sheet, "Defense", "Reflex", "+8");
    assert_entry(&sheet, "Defense", "Will", "+9");
    assert_entry(&sheet, "Defense", "Perception", "+9");
    assert_entry(&sheet, "Defense", "Class DC", "19");
    assert_entry(&sheet, "Skills", "Athletics", "+11");
    assert_entry(&sheet, "Skills", "Acrobatics", "+1");
    assert_entry(&sheet, "Skills", "Intimidation", "+4");
    assert_entry(&sheet, "Features", "Bravery", "Fighter feature (level 3)");
    assert_entry(&sheet, "Features", "Lunge", "class feat (level 2)");
    assert_entry(&sheet, "Features", "Titan Wrestler", "skill feat (level 2)");
    assert_entry(&sheet, "Features", "Toughness", "general feat (level 3)");
    // Level is the count of advances plus one — never stored.
    let state = engine.fold(&log).unwrap();
    assert_eq!(state.level(), 3);
    assert_eq!(state.level_advances, 2);
}

/// Torvald at 5, 10, 15 and 20, worked out by hand from Player Core: the
/// Fighter table and features (p. 136-141), attribute boosts past +4 needing
/// two (p. 20), proficiency (level + 2/4/6/8), weapon specialization, scale
/// mail (+3, Dex to +2). Never copied from the app's own output.
#[test]
fn torvald_matches_the_published_rules_at_5_10_15_and_20() {
    let engine = engine();
    type Line = (&'static str, &'static str, &'static str);
    let expect: [(u32, &[Line]); 4] = [
        (
            5,
            &[
                // +4 and half a boost.
                ("Attributes", "Strength", "+4"),
                ("Attributes", "Dexterity", "+2"),
                ("Attributes", "Constitution", "+4"),
                ("Attributes", "Wisdom", "+3"),
                // 10 + 5 x (10 + 4) + 5 from Toughness.
                ("Defense", "Hit Points", "85"),
                // 10 + 3 + 2 + trained 7.
                ("Defense", "Armor Class", "22"),
                ("Defense", "Fortitude", "+13"),
                ("Defense", "Reflex", "+11"),
                ("Defense", "Will", "+12"),
                ("Defense", "Perception", "+12"),
                ("Defense", "Class DC", "21"),
                // Swords are the chosen group: master. Knives stay expert.
                ("Attacks", "Longsword", "+15 · 1d8 S+4"),
                ("Attacks", "Dagger", "+13 · 1d4 P+4"),
                ("Attacks", "Fist", "+13 · 1d4+4 B"),
                ("Skills", "Athletics", "+13"),
                ("Skills", "Intimidation", "+8"),
                ("Skills", "Arcana", "+0"),
            ],
        ),
        (
            10,
            &[
                ("Attributes", "Strength", "+5"),
                ("Attributes", "Dexterity", "+3"),
                ("Attributes", "Constitution", "+4"),
                ("Attributes", "Wisdom", "+4"),
                // 10 + 10 x 14 + 10 Toughness + 10 Mountain's Stoutness.
                ("Defense", "Hit Points", "170"),
                ("Defense", "Armor Class", "27"),
                // Battle Hardened: master.
                ("Defense", "Fortitude", "+20"),
                ("Defense", "Reflex", "+17"),
                ("Defense", "Will", "+18"),
                // Battlefield Surveyor: master.
                ("Defense", "Perception", "+20"),
                ("Defense", "Class DC", "27"),
                // Specialization: 3 as a master, 2 as an expert.
                ("Attacks", "Longsword", "+21 · 1d8 S+8"),
                ("Attacks", "Dagger", "+19 · 1d4 P+7"),
                ("Skills", "Athletics", "+21"),
                ("Skills", "Intimidation", "+15"),
            ],
        ),
        (
            15,
            &[
                ("Attributes", "Strength", "+5"),
                ("Attributes", "Dexterity", "+4"),
                ("Attributes", "Constitution", "+5"),
                ("Attributes", "Wisdom", "+4"),
                // 10 + 15 x 15 + 15 + 15.
                ("Defense", "Hit Points", "265"),
                // Armor Expertise: 10 + 3 + 2 + 19.
                ("Defense", "Armor Class", "34"),
                ("Defense", "Fortitude", "+26"),
                // Tempered Reflexes: master.
                ("Defense", "Reflex", "+25"),
                ("Defense", "Will", "+23"),
                ("Defense", "Perception", "+25"),
                ("Defense", "Class DC", "34"),
                // Legendary with swords, master otherwise; greater
                // specialization doubles to 8 and 6.
                ("Attacks", "Longsword", "+28 · 1d8 S+13"),
                ("Attacks", "Dagger", "+26 · 1d4 P+11"),
                ("Skills", "Athletics", "+28"),
                ("Skills", "Intimidation", "+20"),
                ("Skills", "Religion", "+23"),
                // Untrained Improvisation adds the level.
                ("Skills", "Arcana", "+15"),
            ],
        ),
        (
            20,
            &[
                ("Attributes", "Strength", "+6"),
                ("Attributes", "Dexterity", "+4"),
                ("Attributes", "Constitution", "+5"),
                ("Attributes", "Wisdom", "+5"),
                // 10 + 20 x 15 + 20 + 20.
                ("Defense", "Hit Points", "350"),
                // Armor Mastery: 10 + 3 + 2 + 26.
                ("Defense", "Armor Class", "41"),
                ("Defense", "Fortitude", "+31"),
                ("Defense", "Reflex", "+30"),
                // Canny Acumen makes it master at 17.
                ("Defense", "Will", "+31"),
                ("Defense", "Perception", "+31"),
                // Versatile Legend: master class DC.
                ("Defense", "Class DC", "42"),
                ("Attacks", "Longsword", "+34 · 1d8 S+14"),
                ("Attacks", "Dagger", "+34 · 1d4 P+14"),
                ("Attacks", "Fist", "+34 · 1d4+14 B"),
                ("Skills", "Athletics", "+34"),
                ("Skills", "Intimidation", "+27"),
                ("Skills", "Crafting", "+26"),
                ("Skills", "Arcana", "+20"),
            ],
        ),
    ];
    for (level, lines) in expect {
        let log = leveling::torvald_to(&engine, level);
        let view = engine.project(&log, &[]).unwrap();
        assert!(view.checklist.is_empty(), "{level}: {:#?}", view.checklist);
        let sheet = engine.sheet(&log, &[]).unwrap();
        let wrong: Vec<String> = lines
            .iter()
            .filter_map(|(section, label, value)| {
                let s = sheet.sections.iter().find(|s| s.title == *section)?;
                let got = s.entries.iter().find(|e| e.label == *label)?;
                (got.value != *value).then(|| format!("{label}: rules {value}, app {}", got.value))
            })
            .collect();
        assert!(wrong.is_empty(), "level {level}: {wrong:#?}");
        for (section, label, value) in lines {
            assert_entry(&sheet, section, label, value);
        }
    }
}

/// Golden: Sylvenne, Elf Wizard 3 (Int +4, Dex +2, Con 0, Wis +2). Hand-
/// verified: HP 6 + 6 × 3 = 24; trained 5 / expert 7 at level 3; spell
/// attack trained 5 + 4 = +9, DC 19; cantrips heighten to rank 2 (half
/// level rounded up); slots from the printed table: rank 1 = 3 + 1 school,
/// rank 2 = 2 + 1 school; the book grew by two rank-1 spells at 2 and two
/// rank-2 spells at 3; the Arcana increase makes it expert (7 + 4 = +11);
/// Fleet adds 5 feet of Speed.
#[test]
fn golden_sylvenne_wizard_3() {
    let engine = engine();
    let log = leveling::sylvenne_3(&engine);
    let projection = engine.project(&log, &[]).unwrap();
    assert!(
        projection.checklist.is_empty(),
        "{:#?}",
        projection.checklist
    );
    assert!(projection.can_finalize);
    let sheet = engine.sheet(&log, &[]).unwrap();
    assert!(
        sheet.summary[0].ends_with("Wizard 3"),
        "{}",
        sheet.summary[0]
    );
    assert!(
        sheet.summary[1].contains("Speed 35 feet"),
        "{}",
        sheet.summary[1]
    );
    assert_entry(&sheet, "Defense", "Hit Points", "24");
    assert_entry(&sheet, "Defense", "Fortitude", "+5");
    assert_entry(&sheet, "Defense", "Reflex", "+7");
    assert_entry(&sheet, "Defense", "Will", "+9");
    assert_entry(&sheet, "Defense", "Perception", "+7");
    assert_entry(&sheet, "Spellcasting", "Spell attack", "+9");
    assert_entry(&sheet, "Spellcasting", "Spell DC", "19");
    assert_entry(&sheet, "Spellcasting", "Rank 1 slots", "4");
    assert_entry(&sheet, "Spellcasting", "Rank 2 slots", "3");
    assert_entry(&sheet, "Skills", "Arcana", "+11");
    let cantrips = sheet.entry("Spellcasting", "Cantrips").unwrap();
    assert!(
        cantrips.detail.as_deref().unwrap_or("").contains("rank 2"),
        "{cantrips:?}"
    );
    let rank1 = sheet.entry("Spellcasting", "Spellbook (rank 1)").unwrap();
    assert_eq!(
        rank1.value.split(", ").count(),
        9,
        "7 at creation + 2 at level 2: {}",
        rank1.value
    );
    let rank2 = sheet.entry("Spellcasting", "Spellbook (rank 2)").unwrap();
    assert_eq!(rank2.value, "Acid Grip, Blur");
    assert_entry(&sheet, "Features", "Conceal Spell", "class feat (level 2)");
    assert_entry(&sheet, "Features", "Arcane Sense", "skill feat (level 2)");
}

/// Level is derived, never stored: for every fixture log and every leveled
/// golden, the fold's level equals one plus the advance decisions in the
/// log; and pre-slice logs (no advances) fold to exactly level 1.
#[test]
fn level_equals_one_plus_the_advance_decisions() {
    let engine = engine();
    let mut logs: Vec<Vec<Decision>> =
        vec![leveling::torvald_3(&engine), leveling::sylvenne_3(&engine)];
    for name in ["torvald", "elyse", "garrek", "wenna"] {
        let path = checks::workspace_root().join(format!("checks/fixtures/{name}.log.json"));
        logs.push(serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap());
    }
    for log in &logs {
        let advances = log
            .iter()
            .filter(|d| ruleset_pf2e::advance_level_of(d.slot.as_str()).is_some())
            .count();
        let state = engine.fold(log).unwrap();
        assert_eq!(state.level() as usize, 1 + advances);
        // Every prefix ending at a level boundary is itself a complete,
        // finalizable character — the replay-prefix history seam.
        for (index, d) in log.iter().enumerate() {
            if ruleset_pf2e::advance_level_of(d.slot.as_str()).is_some() {
                let before = &log[..index];
                assert!(
                    engine.project(before, &[]).unwrap().can_finalize,
                    "prefix before advance at {index} is complete"
                );
            }
        }
    }
    // Advances are strictly sequential: skipping from 1 to 3 refuses, and
    // a second advance to 3 on a level-3 log refuses.
    let level_1 = torvald_log(&engine);
    let skip = DecisionInput {
        id: DecisionId::new("skip"),
        slot: SlotId::new(ruleset_pf2e::slot_level_advance(3)),
        selection: one("advance.3"),
        source: DecisionSource::Player,
    };
    assert!(
        engine.append(&level_1, skip).is_err(),
        "level 1 cannot advance straight to 3"
    );
    let leveled = leveling::torvald_3(&engine);
    let again = DecisionInput {
        id: DecisionId::new("again"),
        slot: SlotId::new(ruleset_pf2e::slot_level_advance(3)),
        selection: one("advance.3"),
        source: DecisionSource::Player,
    };
    assert!(
        engine.append(&leveled, again).is_err(),
        "a second advance to 3 cannot fold"
    );
}

/// Gains are derived: the gains panel equals the sheet diff between the
/// finalized sheet and the fold through the advance decision alone; the
/// finalize deltas equal the diff against the whole tail. Asserted here
/// against the checks' own independent diff of the two folds, with the
/// route's numbers read through the real server.
#[path = "leveling_helpers.rs"]
mod leveling_http;

#[test]
fn gains_and_deltas_are_the_sheet_diff_between_folds() {
    use leveling_http::{confirm_option, finalized_fighter, slot_view, start_level};
    let dir = tempfile::tempdir().unwrap();
    let server = checks::TestServer::spawn(dir.path());
    let client = reqwest::blocking::Client::new();
    let url = server.url.as_str();
    let id = finalized_fighter(&client, url, "gains-fixture");
    let pending = start_level(&client, url, &id);
    let engine = engine();
    let doc = leveling_http::read_doc(dir.path(), &id);
    let log: Vec<Decision> = serde_json::from_value(doc["log"].clone()).unwrap();
    let marker = doc["finalized_through"].as_u64().unwrap() as usize;
    let stored: types::SheetView = serde_json::from_value(doc["sheet"].clone()).unwrap();
    let advanced = engine.sheet(&log[..marker + 1], &[]).unwrap();
    let expected_gains = diff_sheets(&stored, &advanced);
    let gains: Vec<types::SheetDiff> =
        serde_json::from_value(pending["level_up"]["gains"].clone()).unwrap();
    assert_eq!(sorted(gains.clone()), sorted(expected_gains));
    assert!(gains.iter().any(|g| g.label == "Hit Points"), "{gains:#?}");
    // After a choice, deltas track the whole tail.
    let feat = slot_view(&pending, "pf2e.level.2.class-feat").unwrap();
    let option = feat["options"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["available"] == true)
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let confirmed = confirm_option(
        &client,
        url,
        &id,
        pending["version"].as_u64().unwrap(),
        "g-cf",
        "pf2e.level.2.class-feat",
        &option,
    );
    let doc = leveling_http::read_doc(dir.path(), &id);
    let log: Vec<Decision> = serde_json::from_value(doc["log"].clone()).unwrap();
    let full = engine.sheet(&log, &[]).unwrap();
    let deltas: Vec<types::SheetDiff> =
        serde_json::from_value(confirmed["draft"]["level_up"]["deltas"].clone()).unwrap();
    assert_eq!(sorted(deltas), sorted(diff_sheets(&stored, &full)));
}

/// The comparable core of a diff — section, label, old, new. The `why`
/// explanation is presentation (the sheet entry's detail line) and not part
/// of the contract these rows judge.
fn sorted(mut diffs: Vec<types::SheetDiff>) -> Vec<(String, String, String, String)> {
    diffs.sort_by(|a, b| (&a.section, &a.label).cmp(&(&b.section, &b.label)));
    diffs
        .into_iter()
        .map(|d| (d.section, d.label, d.old, d.new))
        .collect()
}

/// The checks' own before/after diff — the same contract as the server's
/// (section + label, old vs new, "(absent)" for missing entries), stated
/// independently so the route is judged against it.
fn diff_sheets(old: &types::SheetView, new: &types::SheetView) -> Vec<types::SheetDiff> {
    let mut out = Vec::new();
    if old.name != new.name {
        out.push(types::SheetDiff {
            section: "Identity".into(),
            label: "Name".into(),
            old: old.name.clone(),
            new: new.name.clone(),
            why: None,
        });
    }
    if old.summary != new.summary {
        out.push(types::SheetDiff {
            section: "Identity".into(),
            label: "Summary".into(),
            old: old.summary.join(" · "),
            new: new.summary.join(" · "),
            why: None,
        });
    }
    let mut seen = std::collections::BTreeSet::new();
    for section in &new.sections {
        for entry in &section.entries {
            seen.insert((section.title.clone(), entry.label.clone()));
            let before = old
                .entry(&section.title, &entry.label)
                .map(|e| e.value.clone());
            if before.as_deref() != Some(entry.value.as_str()) {
                out.push(types::SheetDiff {
                    section: section.title.clone(),
                    label: entry.label.clone(),
                    old: before.unwrap_or_else(|| "(absent)".to_string()),
                    new: entry.value.clone(),
                    why: None,
                });
            }
        }
    }
    for section in &old.sections {
        for entry in &section.entries {
            if !seen.contains(&(section.title.clone(), entry.label.clone())) {
                out.push(types::SheetDiff {
                    section: section.title.clone(),
                    label: entry.label.clone(),
                    old: entry.value.clone(),
                    new: "(absent)".to_string(),
                    why: None,
                });
            }
        }
    }
    out
}
