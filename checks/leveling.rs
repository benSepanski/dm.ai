//! Levelling rules that hold at every level in both games.

use engine_core::Sampler;
use serde_json::json;
use types::OptionId;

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
