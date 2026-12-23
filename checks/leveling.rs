//! Levelling rules that hold at every level in both games.

use engine_core::{Ruleset, Sampler};
use serde_json::json;
use types::{Decision, OptionId, Selection};

#[path = "ability_helpers.rs"]
mod ah;
#[path = "build_helpers.rs"]
mod build;

/// Save characters as the current rules make them, to be opened by the next
/// rules. Run before changing any rule; never rerun for a shipped version.
#[test]
#[ignore = "writes fixtures for the next rules version"]
fn capture_characters_of_this_release() {
    for system in ["pf2e", "dnd5e"] {
        let rs = ah::ruleset(system);
        let rs = rs.as_ref();
        let dir = checks::workspace_root()
            .join("checks/fixtures/compat")
            .join(rs.rules_version());
        let path = dir.join("builds.json");
        assert!(!path.exists(), "{} is already recorded", path.display());
        let mut builds = Vec::new();
        let mut record = |name: String, log: Vec<types::Decision>| {
            let sheet = rs.engine().sheet(&log, &[]).unwrap();
            builds.push(json!({"name": name, "log": log, "sheet": sheet}));
        };
        for class in build::class_ids(rs) {
            for seed in 0..12 {
                let mut s = Sampler::new(seed);
                let class_pick = types::Selection::Option(class.clone());
                let log = build::append(rs, &[], &rs.class_slot(), class_pick).unwrap();
                let Ok(log) = build::try_fill(rs, &log, &mut s, &build::unforced) else {
                    println!("{class} seed {seed} is a dead end in this release");
                    continue;
                };
                let log = build::level_to(rs, &log, 3, &mut s, &build::unforced);
                record(format!("{class} seed {seed}"), log);
            }
            // Picks whose own choice this release never asks for, and picks
            // it allows below their level.
            for (slot, option) in [
                ("pf2e.level.2.skill-feat", "feat.skill.additional-lore"),
                ("pf2e.level.2.skill-feat", "feat.skill.skill-training"),
                ("pf2e.level.2.skill-feat", "feat.skill.multilingual"),
                ("pf2e.level.3.general-feat", "feat.general.canny-acumen"),
                ("pf2e.level.3.general-feat", "feat.skill.additional-lore"),
                ("pf2e.level.3.general-feat", "feat.skill.skill-training"),
                ("pf2e.level.3.general-feat", "feat.skill.multilingual"),
                (
                    "pf2e.feats.general.heritage",
                    "feat.general.untrained-improvisation",
                ),
            ] {
                if system != "pf2e" {
                    continue;
                }
                let forced = |ctx: &engine_core::SuggestionContext| {
                    let want = match ctx.slot.as_str() {
                        "pf2e.ancestry" if slot.contains("heritage") => "ancestry.human",
                        "pf2e.ancestry.heritage" if slot.contains("heritage") => {
                            "heritage.human.versatile"
                        }
                        s if s == slot => option,
                        _ => return None,
                    };
                    Some(OptionId::new(want))
                };
                let log = (0..200)
                    .find_map(|seed| {
                        let mut s = Sampler::new(1000 + seed);
                        let class_pick = types::Selection::Option(class.clone());
                        let log = build::append(rs, &[], &rs.class_slot(), class_pick).unwrap();
                        let log = build::try_fill(rs, &log, &mut s, &forced).ok()?;
                        let log = build::level_to(rs, &log, 3, &mut s, &forced);
                        log.iter()
                            .any(|d| {
                                d.slot.as_str() == slot
                                    && d.selection
                                        == types::Selection::Option(OptionId::new(option))
                            })
                            .then_some(log)
                    })
                    .unwrap_or_else(|| panic!("no {class} takes {option} in {slot}"));
                record(format!("{class} with {option} in {slot}"), log);
            }
        }
        std::fs::create_dir_all(&dir).unwrap();
        let body = json!({"rules_version": rs.rules_version(), "builds": builds});
        std::fs::write(path, serde_json::to_string(&body).unwrap() + "\n").unwrap();
    }
}

/// Every character the last release made still opens at its level. No number
/// on its sheet drops, and nothing it lists by name goes missing.
#[test]
fn characters_of_the_last_release_open() {
    let mut problems = Vec::new();
    let mut opened = 0;
    for (system, version) in [("pf2e", "pf2e-pc.0.4.0"), ("dnd5e", "dnd5e-srd.0.2.0")] {
        let rs = ah::ruleset(system);
        let path = checks::workspace_root()
            .join("checks/fixtures/compat")
            .join(version)
            .join("builds.json");
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for b in saved["builds"].as_array().unwrap() {
            let log: Vec<types::Decision> = serde_json::from_value(b["log"].clone()).unwrap();
            let old: types::SheetView = serde_json::from_value(b["sheet"].clone()).unwrap();
            let new = match rs.engine().sheet(&log, &[]) {
                Ok(s) => s,
                Err(e) => {
                    problems.push(format!("{} does not open: {e}", b["name"]));
                    continue;
                }
            };
            opened += 1;
            for section in &old.sections {
                let now = new.sections.iter().find(|s| s.title == section.title);
                for was in &section.entries {
                    // A label may gain what was chosen: "Canny Acumen (Reflex)".
                    let is = now.and_then(|s| {
                        s.entries.iter().find(|e| {
                            e.label
                                .strip_prefix(&was.label)
                                .is_some_and(|rest| rest.is_empty() || rest.starts_with(" ("))
                        })
                    });
                    let place = format!("{} · {} · {}", b["name"], section.title, was.label);
                    match is {
                        None => problems.push(format!("{place}: gone (was {})", was.value)),
                        Some(is) => {
                            if let (Some(a), Some(z)) = (number(&was.value), number(&is.value)) {
                                if z < a {
                                    problems
                                        .push(format!("{place}: {} -> {}", was.value, is.value));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(opened >= 50, "only {opened} saved characters were read");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// The number a sheet value starts with: "+7 · 1d8+4" is 7.
fn number(value: &str) -> Option<i64> {
    let digits: String = value
        .chars()
        .enumerate()
        .take_while(|(i, c)| c.is_ascii_digit() || (*i == 0 && matches!(c, '+' | '-')))
        .map(|(_, c)| c)
        .collect();
    digits.parse().ok()
}

/// A checked-in level-20 character, cut back to the end of `level`.
fn cut(system: &str, name: &str, level: u32) -> (std::sync::Arc<dyn Ruleset>, Vec<Decision>) {
    let rs = ah::ruleset(system);
    let path = checks::workspace_root().join(format!("checks/fixtures/{name}.log.json"));
    let log: Vec<Decision> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let next = rs.advance_slot(level + 1);
    let end = log.iter().position(|d| d.slot == next).unwrap_or(log.len());
    (rs, log[..end].to_vec())
}

fn slot_at(rs: &dyn Ruleset, log: &[Decision], slot: &str) -> Option<types::SlotView> {
    let p = rs.engine().project(log, &[]).unwrap();
    p.steps
        .into_iter()
        .flat_map(|s| s.slots)
        .find(|s| s.id.as_str() == slot)
}

/// Replace a confirmed choice, as the change dialog does: what hung on it
/// goes with it.
fn change(rs: &dyn Ruleset, log: &[Decision], slot: &str, to: &[&str]) -> Vec<Decision> {
    let id = types::SlotId::new(slot);
    let log = match log.iter().any(|d| d.slot == id) {
        true => rs.engine().clear(log, &id).unwrap(),
        false => log.to_vec(),
    };
    take(rs, &log, slot, to).unwrap_or_else(|e| panic!("{slot} {to:?}: {e}"))
}

fn take(
    rs: &dyn Ruleset,
    log: &[Decision],
    slot: &str,
    ids: &[&str],
) -> Result<Vec<Decision>, String> {
    let many = matches!(
        slot_at(rs, log, slot).ok_or("the choice is not open")?.kind,
        types::SlotViewKind::Multi { .. }
    );
    let selection = match many {
        true => Selection::Options(ids.iter().map(|i| OptionId::new(*i)).collect()),
        false => Selection::Option(OptionId::new(ids[0])),
    };
    build::append(rs, log, &types::SlotId::new(slot), selection)
}

fn entry(rs: &dyn Ruleset, log: &[Decision], label: &str) -> String {
    let sheet = rs.engine().sheet(log, &[]).unwrap();
    let found = sheet
        .sections
        .iter()
        .flat_map(|s| &s.entries)
        .find(|e| e.label == label)
        .unwrap_or_else(|| panic!("no {label}"));
    format!(
        "{} | {}",
        found.value,
        found.detail.clone().unwrap_or_default()
    )
}

fn open_problems(rs: &dyn Ruleset, log: &[Decision]) -> Vec<String> {
    let entries = rs.engine().revalidate(log).unwrap();
    entries.into_iter().map(|e| e.slot.to_string()).collect()
}

/// Whatever a card shows as unavailable is refused when asked for anyway,
/// at every level of both Fighters.
#[test]
fn nothing_shown_as_unavailable_can_be_taken() {
    let mut refused = 0;
    for (system, name) in [("pf2e", "torvald-20"), ("dnd5e", "brannock-20")] {
        for level in 1..=20 {
            let (rs, log) = cut(system, name, level);
            let rs = rs.as_ref();
            // Each card in turn, emptied with everything that hangs on it.
            let p = rs.engine().project(&log, &[]).unwrap();
            for slot in p.steps.iter().flat_map(|s| &s.slots) {
                if slot.decision.is_none() || !matches!(slot.kind, types::SlotViewKind::Single) {
                    continue;
                }
                let bare = rs.engine().clear(&log, &slot.id).unwrap();
                let Some(card) = slot_at(rs, &bare, slot.id.as_str()) else {
                    continue;
                };
                for o in card.options.iter().filter(|o| !o.available).take(12) {
                    assert!(o.unavailable_reason.is_some(), "{}: no reason", o.id);
                    let got = take(rs, &bare, slot.id.as_str(), &[o.id.as_str()]);
                    assert!(got.is_err(), "level {level} {} took {}", slot.id, o.id);
                    refused += 1;
                }
            }
        }
    }
    assert!(refused > 200, "only {refused} refusals were tried");
}

#[test]
fn a_boost_past_four_takes_two_and_can_be_moved() {
    let (rs, log) = cut("pf2e", "torvald-20", 5);
    let rs = rs.as_ref();
    let strength = entry(rs, &log, "Strength");
    assert!(
        strength.starts_with("+4") && strength.contains("halfway to +5"),
        "{strength}"
    );
    let (_, ten) = cut("pf2e", "torvald-20", 10);
    let strength = entry(rs, &ten, "Strength");
    assert!(
        strength.starts_with("+5") && !strength.contains("halfway"),
        "{strength}"
    );
    // Moved off Strength at 10, the half stays a half.
    let boosts = "pf2e.level.10.boosts";
    let moved = change(
        rs,
        &ten,
        boosts,
        &["attr.cha", "attr.dex", "attr.con", "attr.wis"],
    );
    assert!(entry(rs, &moved, "Strength").contains("halfway to +5"));
    // The same attribute twice at one level is against the rules.
    let twice = rs
        .engine()
        .clear(&ten, &types::SlotId::new(boosts))
        .unwrap();
    let twice = take(
        rs,
        &twice,
        boosts,
        &["attr.str", "attr.str", "attr.dex", "attr.con"],
    );
    assert!(twice.is_err() || !open_problems(rs, &twice.unwrap()).is_empty());
}

#[test]
fn more_intelligence_asks_for_a_skill_and_a_language_at_that_level() {
    let (rs, log) = cut("pf2e", "torvald-20", 5);
    let rs = rs.as_ref();
    let boosts = "pf2e.level.5.boosts";
    let (skill, language) = ("pf2e.level.5.skills", "pf2e.level.5.languages");
    assert!(slot_at(rs, &log, skill).is_none() && slot_at(rs, &log, language).is_none());
    let smart = change(
        rs,
        &log,
        boosts,
        &["attr.int", "attr.dex", "attr.con", "attr.wis"],
    );
    let open = open_problems(rs, &smart);
    assert!(
        open.contains(&skill.to_string()) && open.contains(&language.to_string()),
        "{open:?}"
    );
    let done = take(rs, &smart, skill, &["skill.arcana"]).unwrap();
    assert!(entry(rs, &done, "Arcana").contains("trained"));
    // Taking the boost back leaves the answer flagged, never silently
    // dropped; removing it finishes the level.
    let old = ["attr.str", "attr.dex", "attr.con", "attr.wis"];
    let back = change(rs, &done, boosts, &old);
    assert_eq!(open_problems(rs, &back), [skill]);
    let clean = rs.engine().clear(&back, &types::SlotId::new(skill));
    assert!(open_problems(rs, &clean.unwrap()).is_empty());
}

#[test]
fn skill_ranks_open_at_seven_and_fifteen() {
    // Athletics is expert from 3 and master from 7.
    for (level, may) in [(5, false), (7, true), (13, false), (15, true)] {
        let (rs, log) = cut("pf2e", "torvald-20", level);
        let slot = format!("pf2e.level.{level}.skill-increase");
        let bare = rs.engine().clear(&log, &types::SlotId::new(&slot)).unwrap();
        let card = slot_at(rs.as_ref(), &bare, &slot).unwrap();
        let athletics = card
            .options
            .iter()
            .find(|o| o.id.as_str() == "skill.athletics")
            .unwrap();
        assert_eq!(athletics.available, may, "level {level}: {athletics:?}");
        assert_eq!(
            take(rs.as_ref(), &bare, &slot, &["skill.athletics"]).is_ok(),
            may
        );
    }
}

#[test]
fn the_weapon_group_is_chosen_twice_and_may_differ() {
    let (rs, log) = cut("pf2e", "torvald-20", 13);
    let rs = rs.as_ref();
    let slot = "pf2e.level.13.features.choice.1";
    let sword = entry(rs, &log, "Longsword");
    let dagger = entry(rs, &log, "Dagger");
    let knives = change(rs, &log, slot, &["group:Knife"]);
    let (worse, better) = (
        entry(rs, &knives, "Longsword"),
        entry(rs, &knives, "Dagger"),
    );
    assert!(
        sword.contains("legendary") && !worse.contains("legendary"),
        "{worse}"
    );
    assert!(
        !dagger.contains("legendary") && better.contains("legendary"),
        "{better}"
    );
}

#[test]
fn a_feats_question_clears_with_the_feat_and_copies_never_share_it() {
    let (rs, log) = cut("pf2e", "torvald-20", 4);
    let rs = rs.as_ref();
    let (two, four) = ("pf2e.level.2.skill-feat", "pf2e.level.4.skill-feat");
    let assurance = "feat.skill.assurance";
    let four_only = change(rs, &log, four, &[assurance]);
    let ask = format!("{four}.choice.1");
    let first = slot_at(rs, &four_only, &ask).unwrap().options[0].id.clone();
    let answered = take(rs, &four_only, &ask, &[first.as_str()]).unwrap();
    assert!(open_problems(rs, &answered).is_empty());
    let preview = rs
        .engine()
        .clear_preview(&answered, &types::SlotId::new(four))
        .unwrap();
    assert!(preview.cleared.iter().any(|c| c.slot.as_str() == ask));
    // The same feat at 2 asks separately, never sharing the answer.
    let early = &answered[..answered
        .iter()
        .position(|d| d.slot.as_str() == two)
        .unwrap()];
    let both = change(rs, early, two, &[assurance]);
    let card = slot_at(rs, &both, &format!("{two}.choice.1")).unwrap();
    assert!(card.decision.is_none() && card.options.iter().all(|o| o.available));
}

/// The app never stands in for the table: a prerequisite it cannot judge
/// leaves the feat open, and both the card and the sheet say so.
#[test]
fn feats_the_table_must_judge_can_be_taken_and_say_so() {
    let rs = ah::ruleset("pf2e");
    let rs = rs.as_ref();
    let plans: [(&str, &[(&str, &str)]); 4] = [
        (
            "elf",
            &[(
                "pf2e.ancestry.feat",
                "feat.ancestry.elf.ancestral-longevity",
            )],
        ),
        (
            "gnome",
            &[
                (
                    "pf2e.level.5.ancestry-feat",
                    "feat.ancestry.gnome.energized-font",
                ),
                (
                    "pf2e.level.9.ancestry-feat",
                    "feat.ancestry.gnome.cautious-curiosity",
                ),
                (
                    "pf2e.level.13.ancestry-feat",
                    "feat.ancestry.gnome.instinctive-obfuscation",
                ),
            ],
        ),
        (
            "gnome",
            &[(
                "pf2e.level.9.ancestry-feat",
                "feat.ancestry.gnome.fey-world-adept",
            )],
        ),
        (
            "orc",
            &[
                ("pf2e.ancestry.feat", "feat.ancestry.orc.orc-ferocity"),
                (
                    "pf2e.level.13.ancestry-feat",
                    "feat.ancestry.orc.ferocious-beasts",
                ),
            ],
        ),
    ];
    let mut seen = std::collections::BTreeSet::new();
    for (n, (ancestry, picks)) in plans.iter().enumerate() {
        let forced = |ctx: &engine_core::SuggestionContext| -> Option<OptionId> {
            match ctx.slot.as_str() {
                "pf2e.class" => Some(OptionId::new("class.fighter")),
                "pf2e.ancestry" => Some(OptionId::new(format!("ancestry.{ancestry}"))),
                slot => (picks.iter().find(|(s, _)| *s == slot)).map(|(_, id)| OptionId::new(*id)),
            }
        };
        let mut sampler = Sampler::new(40 + n as u64);
        let mut log = build::fill(rs, &[], &mut sampler, &forced);
        let last = picks.last().unwrap().0;
        while !log.iter().any(|d| d.slot.as_str() == last) {
            let level = rs.next_level(&log).unwrap().unwrap();
            let advance = Selection::Option(rs.advance_option(level));
            log = build::append(rs, &log, &rs.advance_slot(level), advance).unwrap();
            log = build::fill(rs, &log, &mut sampler, &forced);
        }
        let sheet = serde_json::to_value(rs.engine().sheet(&log, &[]).unwrap()).unwrap();
        for (_, id) in picks.iter().filter(|(_, id)| !id.ends_with("orc-ferocity")) {
            let name = id.rsplit('.').next().unwrap().replace('-', " ");
            let said = sheet["sections"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|s| s["entries"].as_array().unwrap())
                .any(|e| {
                    let label = e["label"].as_str().unwrap().to_lowercase();
                    let detail = e["detail"].as_str().unwrap_or("");
                    label.starts_with(&name) && detail.contains("not checked by the app")
                });
            assert!(said, "{id} does not say it was not checked");
            seen.insert(id.to_string());
        }
    }
    // Every shipped feat of the kind was tried.
    let mut shipped = std::collections::BTreeSet::new();
    for file in ["class-feats", "ancestry-feats", "general-feats"] {
        let path = checks::workspace_root().join(format!("rules-data/pf2e/{file}.json"));
        let feats: Vec<serde_json::Value> =
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        for f in feats {
            if f["prerequisites"].to_string().contains("ask_table") {
                shipped.insert(f["id"].as_str().unwrap().to_string());
            }
        }
    }
    assert_eq!(seen, shipped);
}

fn summary(rs: &dyn Ruleset, log: &[Decision]) -> String {
    rs.engine().sheet(log, &[]).unwrap().summary.join(" | ")
}

#[test]
fn hefty_hauler_raises_both_bulk_limits() {
    let (rs, log) = cut("pf2e", "torvald-20", 2);
    let rs = rs.as_ref();
    let before = entry(rs, &log, "Bulk");
    assert!(before.contains("above 9 Bulk, maximum 14 Bulk"), "{before}");
    let hauler = ["feat.skill.hefty-hauler"];
    let after = entry(
        rs,
        &change(rs, &log, "pf2e.level.2.skill-feat", &hauler),
        "Bulk",
    );
    assert!(
        after.contains("above 11 Bulk, maximum 16 Bulk · +2 Hefty Hauler"),
        "{after}"
    );
}

/// The better sense is shown alone, and still counts as the lesser one, or
/// the feat would rule itself out.
#[test]
fn defy_the_darkness_replaces_darkvision_and_stays_valid() {
    let (rs, log) = cut("pf2e", "torvald-20", 5);
    let rs = rs.as_ref();
    let defy = ["feat.ancestry.dwarf.defy-the-darkness"];
    let log = change(rs, &log, "pf2e.level.5.ancestry-feat", &defy);
    let shown = summary(rs, &log);
    assert!(shown.contains("greater darkvision"), "{shown}");
    assert_eq!(shown.matches("darkvision").count(), 1, "{shown}");
    assert!(open_problems(rs, &log).is_empty());
}

#[test]
fn a_nomadic_halfling_learns_one_more_language_from_multilingual() {
    let rs = ah::ruleset("pf2e");
    let rs = rs.as_ref();
    let asked = |heritage: &str| {
        let heritage = format!("heritage.halfling.{heritage}");
        let forced = |ctx: &engine_core::SuggestionContext| {
            let id = match ctx.slot.as_str() {
                "pf2e.ancestry" => "ancestry.halfling",
                "pf2e.ancestry.heritage" => &heritage,
                "pf2e.background" => "background.detective",
                _ => return None,
            };
            Some(OptionId::new(id))
        };
        let mut sampler = Sampler::new(7);
        let fighter = OptionId::new("class.fighter");
        let log = build::create(rs, &fighter, &mut sampler, &forced);
        let log = build::advance(rs, &log, 2);
        let feat = "pf2e.level.2.skill-feat";
        let log = take(rs, &log, feat, &["feat.skill.multilingual"]).unwrap();
        match slot_at(rs, &log, &format!("{feat}.choice.1")).unwrap().kind {
            types::SlotViewKind::Multi { count } => count,
            other => panic!("{other:?}"),
        }
    };
    assert_eq!((asked("gutsy"), asked("nomadic")), (2, 3));
}

/// A skill increase can go into a Lore, under the same rank limits, and is
/// flagged rather than lost when the Lore itself goes.
#[test]
fn a_skill_increase_can_raise_a_lore() {
    let (rs, log) = cut("pf2e", "torvald-20", 5);
    let rs = rs.as_ref();
    let (three, five) = ("pf2e.level.3.skill-increase", "pf2e.level.5.skill-increase");
    let card = slot_at(rs, &log, five).unwrap();
    let lore = card
        .options
        .iter()
        .find(|o| o.id.as_str().starts_with("lore:"))
        .unwrap();
    let (id, name) = (lore.id.as_str().to_string(), lore.label.clone());
    assert!(lore.available && entry(rs, &log, &name).starts_with("trained"));
    let raised = change(rs, &log, five, &[&id]);
    let shown = entry(rs, &raised, &name);
    assert!(
        shown.starts_with("expert") && shown.ends_with("1 skill increase"),
        "{shown}"
    );
    assert!(open_problems(rs, &raised).is_empty());
    // Expert is the ceiling before level 7, and a Lore nobody has is refused.
    let early = rs
        .engine()
        .clear(&raised, &types::SlotId::new(three))
        .unwrap();
    assert!(take(rs, &early, three, &[&id]).is_err());
    let bare = rs
        .engine()
        .clear(&raised, &types::SlotId::new(five))
        .unwrap();
    assert!(take(rs, &bare, five, &["lore:Nonsense Lore"]).is_err());
    // Without the background its Lore is gone, and the increase says so.
    let gone = rs
        .engine()
        .clear(&raised, &types::SlotId::new("pf2e.background"))
        .unwrap();
    if gone.iter().any(|d| d.slot.as_str() == five) {
        let entries = rs.engine().revalidate(&gone).unwrap();
        let said = entries.iter().find(|e| e.slot.as_str() == five).unwrap();
        assert!(
            said.message.contains("no longer have it"),
            "{}",
            said.message
        );
    }
}

#[test]
fn truesight_is_listed_with_the_other_senses() {
    let (rs, log) = cut("dnd5e", "brannock-20", 19);
    let rs = rs.as_ref();
    assert!(!summary(rs, &log).contains("Truesight"));
    let log = change(rs, &log, "dnd5e.level.19.feat", &["feat.boon.truesight"]);
    assert!(summary(rs, &log).contains("Truesight 60 ft."));
}

/// A saved log with one choice replaced behind the door's back, as an old
/// or hand-made file could hold it.
fn forged(log: &[Decision], slot: &str, selection: Selection) -> Vec<Decision> {
    let mut log = log.to_vec();
    let own = log.iter_mut().find(|d| d.slot.as_str() == slot);
    own.unwrap().selection = selection;
    log
}

fn attrs(ids: &[&str]) -> Selection {
    Selection::Options(ids.iter().map(|i| OptionId::new(*i)).collect())
}

#[test]
fn no_one_takes_more_boosts_than_a_level_gives() {
    let all = [
        "attr.str", "attr.dex", "attr.con", "attr.int", "attr.wis", "attr.cha",
    ];
    for slot in [
        "pf2e.level.5.boosts",
        "pf2e.boosts.free",
        "pf2e.boosts.ancestry-free",
    ] {
        // Each judged while its own level is the current one.
        let level = if slot.contains("level.5") { 5 } else { 1 };
        let (rs, log) = cut("pf2e", "torvald-20", level);
        let greedy = match slot.ends_with("ancestry-free") {
            // Dwarves already boost Constitution and Wisdom.
            true => forged(&log, slot, attrs(&["attr.str", "attr.dex"])),
            false => forged(&log, slot, attrs(&all)),
        };
        let found = rs.engine().revalidate(&greedy).unwrap();
        let said = found.iter().find(|e| e.slot.as_str() == slot);
        assert!(
            said.is_some_and(|e| e.message.contains("allowed")),
            "{slot}: {found:?}"
        );
    }
}

#[test]
fn two_copies_of_a_feat_never_apply_to_the_same_thing() {
    let (rs, log) = cut("pf2e", "torvald-20", 2);
    let rs = rs.as_ref();
    let (two, four) = ("pf2e.level.2.skill-feat", "pf2e.level.4.skill-feat");
    let assurance = "feat.skill.assurance";
    let (ask_two, ask_four) = (format!("{two}.choice.1"), format!("{four}.choice.1"));
    let log = change(rs, &log, two, &[assurance]);
    let first = slot_at(rs, &log, &ask_two).unwrap().options;
    let (a, b) = (first[0].id.to_string(), first[1].id.to_string());
    let log = take(rs, &log, &ask_two, &[&a]).unwrap();
    let log = build::level_to(rs, &log, 3, &mut Sampler::new(5), &|_| None);
    let log = take(rs, &build::advance(rs, &log, 4), four, &[assurance]).unwrap();
    let card = slot_at(rs, &log, &ask_four).unwrap();
    let same = card.options.iter().find(|o| o.id.as_str() == a).unwrap();
    assert!(!same.available && take(rs, &log, &ask_four, &[&a]).is_err());
    let log = take(rs, &log, &ask_four, &[&b]).unwrap();
    assert!(!open_problems(rs, &log).contains(&ask_four));
    let twice = forged(&log, &ask_four, Selection::Option(OptionId::new(&a)));
    assert!(open_problems(rs, &twice).contains(&ask_four));
}

/// Level 3, with a level-2 feat whose question was never asked.
fn never_asked() -> (std::sync::Arc<dyn Ruleset>, Vec<Decision>) {
    let (rs, log) = cut("pf2e", "torvald-20", 3);
    let slot = "pf2e.level.2.skill-feat";
    let log = forged(
        &log,
        slot,
        Selection::Option(OptionId::new("feat.skill.additional-lore")),
    );
    (rs, log)
}

#[test]
fn a_correction_keeps_old_problems_and_adds_none() {
    use engine_core::revision::{validate_levels, Tolerated};
    let (rs, log) = never_asked();
    let rs = rs.as_ref();
    let check = |baseline: &[Decision], log: &[Decision], from: u32| {
        let tolerated = Tolerated::of(rs, baseline, from).unwrap();
        validate_levels(rs, log, &tolerated, &[]).map(|_| ())
    };
    // Untouched, the gap is carried; reopening its level means making it.
    assert_eq!(check(&log, &log, 3), Ok(()));
    assert!(check(&log, &log, 2).unwrap_err().contains("Name the Lore"));
    // A refused pick may stay, but not turn into a different refused pick.
    let slot = "pf2e.level.3.general-feat";
    let pick = |id: &str| forged(&log, slot, Selection::Option(OptionId::new(id)));
    let (old, new) = (
        pick("feat.skill.legendary-medic"),
        pick("feat.skill.legendary-thief"),
    );
    assert_eq!(check(&old, &old, 3), Ok(()));
    assert!(check(&old, &new, 3).is_err());
}

#[test]
fn notices_name_each_missed_choice_once_and_drop_it_when_answered() {
    use engine_core::revision::notices;
    let (rs, log) = never_asked();
    let rs = rs.as_ref();
    let lore = |log: &[Decision]| -> Vec<String> {
        let all = notices(rs, log).unwrap();
        let missing = all.asked_next.into_iter().chain(all.reopen);
        missing.filter(|n| n.contains("name the Lore")).collect()
    };
    assert_eq!(lore(&log).len(), 1, "{:?}", lore(&log));
    // The same feat missed at two levels is two gaps.
    let again = Selection::Option(OptionId::new("feat.skill.additional-lore"));
    let both = lore(&forged(&log, "pf2e.level.3.general-feat", again));
    assert_eq!(both.len(), 2, "{both:?}");
    assert!(both[0].starts_with("Level 2") && both[1].starts_with("Level 3"));
    // Answered at level 4, it is no longer missing, then or later.
    let four = build::advance(rs, &log, 4);
    assert_eq!(lore(&four).len(), 1);
    let ask = types::SlotId::new("pf2e.level.2.skill-feat.choice.1.late");
    let four = build::append(rs, &four, &ask, Selection::Text("Sailing".into())).unwrap();
    assert!(lore(&four).is_empty(), "{:?}", lore(&four));
}

/// The notice tells the player where to answer, so it must be right about
/// which choices the next level-up really asks for.
#[test]
fn notices_say_where_a_missed_choice_can_be_made() {
    use engine_core::revision::notices;
    let slot = "pf2e.level.2.skill-feat";
    let held = |level, slot: &str, feat: &str| {
        let (rs, log) = cut("pf2e", "torvald-20", level);
        let log = forged(&log, slot, Selection::Option(OptionId::new(feat)));
        let found = notices(rs.as_ref(), &log).unwrap();
        (rs, log, found)
    };
    let words = vec!["Level 2, Skill Training: choose 1 skill".to_string()];

    let (rs, log, found) = held(3, slot, "feat.skill.skill-training");
    assert_eq!(found.asked_next, words);
    assert!(found.reopen.is_empty(), "{found:?}");
    let next = build::advance(rs.as_ref(), &log, 4);
    let ask = format!("{slot}.choice.1.late");
    let entries = rs.engine().revalidate(&next).unwrap();
    assert!(entries.iter().any(|e| e.slot.as_str() == ask));

    // At the top there is no next level-up: only reopening helps.
    let (_, _, found) = held(20, slot, "feat.skill.skill-training");
    assert_eq!(found.reopen, words);
    assert!(found.asked_next.is_empty(), "{found:?}");

    // A refused pick is kept, and is not a choice to make.
    let (_, _, found) = held(3, "pf2e.level.3.general-feat", "feat.skill.legendary-medic");
    assert!(found.asked_next.is_empty() && found.reopen.is_empty());
    assert!(found.kept[0].contains("Legendary Medic"), "{found:?}");
}

#[test]
fn a_lore_feat_the_dm_grants_improves_as_a_chosen_one_would() {
    for (level, rank) in [
        (2, "trained"),
        (3, "expert"),
        (7, "master"),
        (20, "legendary"),
    ] {
        let (rs, log) = cut("pf2e", "torvald-20", level);
        let gift = ah::granting("Elf-friend", &["feat.ancestry.elf.elven-lore"]);
        let sheet = rs.engine().sheet(&log, &[gift]).unwrap();
        let shown = ah::value(&sheet, "Languages & Lore", "Elven Lore");
        assert!(shown.starts_with(rank), "level {level}: {shown}");
    }
}
