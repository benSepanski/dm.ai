//! DM abilities: they change the finished sheet and nothing else, say what
//! they changed, and survive everything else a character goes through.

#[path = "ability_helpers.rs"]
mod ability;
#[path = "leveling_helpers.rs"]
pub(crate) mod leveling;
#[path = "revision_helpers.rs"]
mod revisions;

use ability::*;
use checks::TestServer;
use engine_core::{sheet_diffs, IDENTITY, SUMMARY};
use proptest::prelude::*;
use serde_json::{json, Value};
use types::{SheetView, ABILITY_SECTION};

// ---- The calculation ----------------------------------------------------

#[test]
fn abilities_never_change_steps_options_meters_or_checklist() {
    for (name, rs, log) in builds() {
        let engine = rs.engine();
        let plain = engine.project(&log, &[]).unwrap();
        let targets = engine.ability_targets(&log).unwrap();
        let grants: Vec<&str> = engine
            .grant_options()
            .iter()
            .map(|o| o.content.as_str())
            .collect();
        let mut lists = vec![vec![granting("Everything", &grants)]];
        for amount in [999, -999] {
            lists.push(
                targets
                    .iter()
                    .map(|t| always(&t.label, &t.id, amount))
                    .collect(),
            );
        }
        for abilities in lists {
            let mut with = engine.project(&log, &abilities).unwrap();
            assert_ne!(with.sheet, plain.sheet, "{name}: the sheet moves");
            with.sheet = plain.sheet.clone();
            assert_eq!(with, plain, "{name}: nothing but the sheet moves");
        }
    }
}

/// Every value that changed carries a mark naming the ability.
fn assert_marked(context: &str, before: &SheetView, after: &SheetView, ability: &str) {
    for d in sheet_diffs(&values(before), &values(after)) {
        assert!(
            after.adjustments.iter().any(|a| !a.situational
                && a.section == d.section
                && a.label == d.label
                && a.ability == ability),
            "{context}: {} / {} changed with no mark",
            d.section,
            d.label
        );
    }
}

#[test]
fn every_offered_value_moves_itself_and_marks_everything_it_moved() {
    for (name, rs, log) in builds() {
        let engine = rs.engine();
        let plain = engine.sheet(&log, &[]).unwrap();
        let targets = engine.ability_targets(&log).unwrap();
        assert!(targets.len() > 25, "{name} offers {}", targets.len());
        for t in &targets {
            let context = format!("{name}: {}", t.label);
            let sheet = engine.sheet(&log, &[always("Boon", &t.id, 2)]).unwrap();
            assert_marked(&context, &plain, &sheet, "Boon");
            let own: Vec<_> = sheet
                .adjustments
                .iter()
                .filter(|a| a.text == format!("+2 {}", t.label))
                .collect();
            assert!(!own.is_empty(), "{context}: no mark states the amount");
            // The value itself moves by exactly the amount.
            match t.id.as_str() {
                "damage-rolls" => assert_ne!(values(&sheet), plain, "{context}"),
                "speed" if engine_shows_speed_in_summary(&plain) => {
                    assert!(own
                        .iter()
                        .any(|a| a.section == IDENTITY && a.label == SUMMARY));
                    assert_ne!(sheet.summary, plain.summary, "{context}");
                }
                "attack-rolls" => {
                    let attacks = &plain
                        .sections
                        .iter()
                        .find(|s| s.title == "Attacks")
                        .unwrap();
                    assert!(!attacks.entries.is_empty());
                    for e in &attacks.entries {
                        assert_eq!(
                            leading(value(&sheet, "Attacks", &e.label)),
                            leading(&e.value) + 2,
                            "{context}: {}",
                            e.label
                        );
                    }
                }
                _ => {
                    let label = t.label.trim_end_matches(" saves");
                    assert_eq!(
                        leading(value(&sheet, &t.group, label)),
                        leading(value(&plain, &t.group, label)) + 2,
                        "{context}"
                    );
                }
            }
            assert_eq!(
                engine.sheet(&log, &[]).unwrap(),
                plain,
                "{context}: removal"
            );
        }
    }
}
fn engine_shows_speed_in_summary(sheet: &SheetView) -> bool {
    sheet.entry("Combat", "Speed").is_none()
}

#[test]
fn a_strength_boon_reaches_what_strength_feeds() {
    for (system, fixture, target, section, dependents) in [
        (
            "dnd5e",
            "ysolde-3",
            "score.str",
            "Ability Scores",
            vec![
                ("Ability Scores", "Strength"),
                ("Saving Throws", "Strength"),
                ("Skills", "Athletics"),
            ],
        ),
        (
            "pf2e",
            "torvald",
            "attr.str",
            "Attributes",
            vec![
                ("Attributes", "Strength"),
                ("Skills", "Athletics"),
                ("Attacks", "Fist"),
                ("Defense", "Class DC"),
            ],
        ),
    ] {
        let rs = ruleset(system);
        let log = log(fixture);
        let plain = rs.engine().sheet(&log, &[]).unwrap();
        let boon = rs
            .engine()
            .sheet(&log, &[always("Giant's Blood", target, 4)])
            .unwrap();
        for (section, label) in dependents {
            assert_ne!(
                value(&plain, section, label),
                value(&boon, section, label),
                "{system}: {section} / {label}"
            );
        }
        // Capacity follows Strength in the breakdown, so it is marked too.
        let capacity = if system == "dnd5e" {
            "Total Weight"
        } else {
            "Bulk"
        };
        assert!(boon
            .adjustments
            .iter()
            .any(|a| a.label == capacity && a.ability == "Giant's Blood"));
        assert!(boon.entry(section, "Strength").is_some());
    }
}

#[test]
fn situational_modifiers_only_sit_beside_a_value() {
    for (name, rs, log) in builds() {
        let plain = rs.engine().sheet(&log, &[]).unwrap();
        for t in rs.engine().ability_targets(&log).unwrap() {
            let sheet = rs
                .engine()
                .sheet(&log, &[sometimes("Cliffborn", &t.id, 2, "when climbing")])
                .unwrap();
            assert_eq!(values(&sheet), plain, "{name}: {}", t.label);
            assert!(!sheet.adjustments.is_empty(), "{name}: {}", t.label);
            assert!(sheet.adjustments.iter().all(|a| a.situational
                && a.text == "+2 when climbing"
                && a.ability == "Cliffborn"));
        }
    }
}

#[test]
fn floors_hold_and_the_breakdown_says_so() {
    for (name, rs, log) in builds() {
        let engine = rs.engine();
        let sink = |target: &str| {
            engine
                .sheet(&log, &[always("Curse", target, -999)])
                .unwrap()
        };
        let dnd = rs.system() == "dnd5e";
        let vitals = if dnd { "Combat" } else { "Defense" };
        let floored = |sheet: &SheetView, section: &str, label: &str, at: &str| {
            let e = sheet.entry(section, label).unwrap();
            assert_eq!(e.value, at, "{name}: {label}");
            let detail = e.detail.as_deref().unwrap_or_default();
            assert!(detail.contains("never below"), "{name}: {label}: {detail}");
        };
        floored(&sink("hit-points"), vitals, "Hit Points", "1");
        let slow = sink("speed");
        if dnd {
            floored(&slow, "Combat", "Speed", "0 ft.");
            for t in engine.ability_targets(&log).unwrap() {
                if t.group == "Ability Scores" {
                    floored(&sink(&t.id), "Ability Scores", &t.label, "1 (-5)");
                }
            }
        } else {
            assert!(
                slow.summary
                    .iter()
                    .any(|l| l.contains("Speed 0 feet (never below 0)")),
                "{:?}",
                slow.summary
            );
        }
    }
}

#[test]
fn extreme_stored_amounts_never_overflow() {
    // The server refuses these; a hand-edited file may still hold them.
    for (_, rs, log) in builds() {
        for amount in [i32::MAX, i32::MIN] {
            let mut abilities = Vec::new();
            for t in rs.engine().ability_targets(&log).unwrap() {
                abilities.push(always(&format!("{} a", t.label), &t.id, amount));
                abilities.push(always(&format!("{} b", t.label), &t.id, amount));
                abilities.push(sometimes(
                    &format!("{} c", t.label),
                    &t.id,
                    amount,
                    "always",
                ));
            }
            rs.engine().sheet(&log, &abilities).unwrap();
        }
    }
}

#[test]
fn granted_training_never_lowers_a_rank_and_raises_only_the_untrained() {
    for (name, rs, log) in builds() {
        let engine = rs.engine();
        let plain = engine.sheet(&log, &[]).unwrap();
        for o in engine
            .grant_options()
            .iter()
            .filter(|o| o.kind == "Skill training")
        {
            let sheet = engine
                .sheet(&log, &[granting("Tutor", &[&o.content])])
                .unwrap();
            let skill = o.name.rsplit_once(' ').unwrap().0;
            let (before, after) = (
                plain.entry("Skills", skill).unwrap(),
                sheet.entry("Skills", skill).unwrap(),
            );
            let status = value(&sheet, ABILITY_SECTION, "Tutor");
            if status.contains("already chosen") {
                assert_eq!(before, after, "{name}: {skill}");
            } else {
                assert!(
                    leading(&after.value) > leading(&before.value),
                    "{name}: {skill}"
                );
                assert!(after.detail.as_ref().unwrap().contains("a DM ability"));
            }
            // Every other skill is untouched: no replacement pick appears.
            for d in sheet_diffs(&plain, &values(&sheet)) {
                assert!(
                    d.label.contains(skill),
                    "{name}: {skill} also moved {} / {}",
                    d.section,
                    d.label
                );
            }
        }
    }
}

#[test]
fn granted_spells_touch_neither_slots_nor_spellbook() {
    for (name, rs, log) in builds() {
        let engine = rs.engine();
        let plain = engine.sheet(&log, &[]).unwrap();
        let spells: Vec<&str> = engine
            .grant_options()
            .iter()
            .filter(|o| o.content.starts_with("spell."))
            .map(|o| o.content.as_str())
            .collect();
        assert_eq!(spells.is_empty(), rs.system() == "dnd5e");
        for spell in spells {
            let sheet = engine
                .sheet(&log, &[granting("Borrowed magic", &[spell])])
                .unwrap();
            assert_eq!(values(&sheet), plain, "{name}: {spell}");
        }
    }
}

#[test]
fn granted_feats_apply_what_is_calculated_and_name_what_is_not() {
    let sheet = |system: &str, fixture: &str, feat: &str| {
        let rs = ruleset(system);
        let log = log(fixture);
        (
            rs.engine().sheet(&log, &[]).unwrap(),
            rs.engine()
                .sheet(&log, &[granting("Gift", &[feat])])
                .unwrap(),
        )
    };
    let hp = |s: &SheetView| leading(value(s, "Defense", "Hit Points"));
    let (before, after) = sheet("pf2e", "torvald", "feat.general.toughness");
    assert_eq!(hp(&after), hp(&before) + 1);
    assert_marked("Toughness", &before, &after, "Gift");
    assert_eq!(
        value(&after, ABILITY_SECTION, "Gift"),
        "Toughness (applied)"
    );

    let (before, after) = sheet("pf2e", "torvald", "feat.general.canny-acumen");
    assert_eq!(values(&after), before);
    let gift = after.entry(ABILITY_SECTION, "Gift").unwrap();
    assert_eq!(gift.value, "Canny Acumen (as text)");
    assert!(gift
        .detail
        .as_ref()
        .unwrap()
        .contains("not applied: expert proficiency"));

    // Every shipped feat, on every build, marks what it moves and says
    // which of the possible statuses it has.
    for (name, rs, log) in builds() {
        let engine = rs.engine();
        let plain = engine.sheet(&log, &[]).unwrap();
        for o in engine
            .grant_options()
            .iter()
            .filter(|o| o.content.starts_with("feat."))
        {
            let context = format!("{name}: {}", o.name);
            let with = engine
                .sheet(&log, &[granting("Gift", &[&o.content])])
                .unwrap();
            assert_marked(&context, &plain, &with, "Gift");
            let moved = values(&with) != plain;
            let status = value(&with, ABILITY_SECTION, "Gift");
            if moved {
                assert!(status.ends_with("applied)"), "{context}: {status}");
            }
            if status.contains("already chosen") || status.contains("as text") {
                assert!(!moved, "{context}: {status}");
            }
        }
    }
    let (before, after) = sheet("dnd5e", "ysolde-3", "feat.origin.alert");
    let init = |s: &SheetView| leading(value(s, "Combat", "Initiative"));
    if !value(&after, ABILITY_SECTION, "Gift").contains("already chosen") {
        assert_eq!(init(&after), init(&before) + 2);
    }
}

#[test]
fn chosen_and_granted_content_counts_once() {
    // Granting what the build already chose changes no value, so removing
    // the ability leaves the choice exactly as it was. The same sheet
    // results when the choice came after the grant: the list and the log
    // are independent inputs.
    let mut seen = std::collections::BTreeSet::new();
    for (name, rs, log) in builds() {
        let engine = rs.engine();
        let plain = engine.sheet(&log, &[]).unwrap();
        for o in engine.grant_options() {
            let sheet = engine
                .sheet(&log, &[granting("Twice", &[&o.content])])
                .unwrap();
            if value(&sheet, ABILITY_SECTION, "Twice").contains("already chosen, counts once") {
                assert_eq!(values(&sheet), plain, "{name}: {}", o.name);
                seen.insert((rs.system().to_string(), o.content.starts_with("feat.")));
            }
        }
        // Two abilities granting the same thing count once as well.
        for o in engine.grant_options().iter().filter(|o| o.calculated) {
            let one = granting("One", &[&o.content]);
            let two = granting("Two", &[&o.content]);
            assert_eq!(
                values(&engine.sheet(&log, &[one.clone(), two]).unwrap()),
                values(&engine.sheet(&log, &[one]).unwrap()),
                "{name}: {}",
                o.name
            );
        }
    }
    assert_eq!(seen.len(), 4, "feats and training in both games: {seen:?}");
}

#[test]
fn missing_content_and_targets_are_kept_and_marked() {
    let rs = ruleset("pf2e");
    let log = log("torvald");
    let mut gone = granting("Relic", &["feat.gone"]);
    gone.modifiers = always("", "spell-dc", 2).modifiers;
    let plain = rs.engine().sheet(&log, &[]).unwrap();
    let sheet = rs.engine().sheet(&log, &[gone]).unwrap();
    assert_eq!(values(&sheet), plain);
    let e = sheet.entry(ABILITY_SECTION, "Relic").unwrap();
    assert_eq!(
        e.value,
        "+2 Spell DC (not applied: this sheet does not show it) · feat.gone as granted (no longer calculated)"
    );
    assert!(e
        .detail
        .as_ref()
        .unwrap()
        .contains("feat.gone text as granted"));
}

#[test]
fn abilities_with_one_name_stay_distinguishable() {
    let rs = ruleset("dnd5e");
    let log = log("ysolde-3");
    let one = always("Boon", "speed", 5);
    let mut two = always("Boon", "armor-class", 1);
    two.id = "second".into();
    let before = rs.engine().sheet(&log, std::slice::from_ref(&one)).unwrap();
    let after = rs.engine().sheet(&log, &[one, two]).unwrap();
    assert!(sheet_diffs(&before, &after)
        .iter()
        .any(|d| d.label == "Boon (2)"));
    assert!(after
        .adjustments
        .iter()
        .any(|a| a.label == "Armor Class" && a.ability == "Boon (2)"));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn the_order_abilities_were_added_never_matters(
        picks in proptest::collection::vec((0usize..64, -40i32..40, any::<bool>()), 1..8),
        dnd in any::<bool>(),
    ) {
        let (rs, log) = if dnd {
            (ruleset("dnd5e"), log("ysolde-3"))
        } else {
            (ruleset("pf2e"), log("sylvenne-3"))
        };
        let targets = rs.engine().ability_targets(&log).unwrap();
        let grants = rs.engine().grant_options();
        let mut list: Vec<_> = picks
            .iter()
            .enumerate()
            .map(|(i, (at, amount, grant))| {
                let name = format!("Ability {i}");
                if *grant {
                    granting(&name, &[&grants[at * 7 % grants.len()].content])
                } else {
                    always(&name, &targets[at % targets.len()].id, *amount)
                }
            })
            .collect();
        let forward = rs.engine().sheet(&log, &list).unwrap();
        list.reverse();
        let backward = rs.engine().sheet(&log, &list).unwrap();
        prop_assert_eq!(values(&forward), values(&backward));
        let sorted = |s: &SheetView| {
            let mut marks: Vec<_> = s
                .adjustments
                .iter()
                .map(|a| (a.section.clone(), a.label.clone(), a.ability.clone(), a.text.clone()))
                .collect();
            marks.sort();
            marks
        };
        prop_assert_eq!(sorted(&forward), sorted(&backward));
    }
}

// ---- Saves, history and lifecycle, through the real server ---------------

fn client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::new()
}
fn doc(dir: &std::path::Path, id: &str) -> Value {
    leveling::read_doc(dir, id)
}
fn write_doc(dir: &std::path::Path, id: &str, doc: &Value) {
    std::fs::write(
        dir.join(format!("characters/{id}.json")),
        serde_json::to_vec_pretty(doc).unwrap(),
    )
    .unwrap();
}
fn verify(dir: &std::path::Path) {
    let (code, out) = TestServer::run_verify(dir, &[]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn add_edit_and_remove_are_saved_once_and_recorded() {
    let dir = tempfile::tempdir().unwrap();
    let id = revisions::fixture(dir.path(), "dnd5e", "ysolde-3");
    let rs = ruleset("dnd5e");
    let c = client();
    let s = TestServer::spawn(dir.path());
    let original = doc(dir.path(), &id)["sheet"].clone();

    let boon = always("Giant's Blood", "score.str", 20);
    let added = save(
        &c,
        &s,
        &rs,
        &id,
        "op-add",
        add(&boon, "Drank from the horn"),
    );
    let saved = doc(dir.path(), &id);
    assert_eq!(saved["schema_version"], 8);
    assert_eq!(saved["abilities"][0]["reason"], "Drank from the horn");
    assert_ne!(saved["sheet"], original);
    verify(dir.path());

    let fixed = always("Giant's Blood", "score.str", 2);
    let edited = save(
        &c,
        &s,
        &rs,
        &id,
        "op-edit",
        json!({"kind":"edit","id":"op-add","ability":input(&fixed,"Drank from the horn"),"change_reason":"typo"}),
    );
    // A retry after later changes is acknowledged, not repeated.
    let (code, again) = post(&c, &s, &id, &added);
    assert_eq!(
        (code, again["outcome"].as_str()),
        (200, Some("already_applied"))
    );
    // The same ID with other content is refused.
    let mut reused = edited.clone();
    reused["action"]["change_reason"] = json!("something else");
    assert_eq!(post(&c, &s, &id, &reused).0, 422);

    save(
        &c,
        &s,
        &rs,
        &id,
        "op-remove",
        json!({"kind":"remove","id":"op-add","change_reason":"The horn cracked"}),
    );
    let end = doc(dir.path(), &id);
    assert_eq!(end["sheet"], original, "removal returns the sheet exactly");
    assert!(end.get("abilities").is_none());
    verify(dir.path());

    let history = revisions::history(&c, &s, &id);
    let rows: Vec<_> = history["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["outcome"].as_str().unwrap().to_string(),
                e["reason"].as_str().unwrap().to_string(),
                e["ability"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let row = |o: &str, r: &str| (o.to_string(), r.to_string(), "Giant's Blood".to_string());
    assert_eq!(
        rows,
        [
            row("ability_removed", "The horn cracked"),
            row("ability_edited", "typo"),
            row("ability_added", "Drank from the horn"),
        ]
    );
    // The removed ability stays readable, with what its removal changed.
    let detail = revisions::detail(&c, &s, &id, 3);
    assert_eq!(
        detail["ability"]["before"]["ability"]["modifiers"][0]["amount"],
        2
    );
    assert!(detail["ability"]["after"].is_null());
    assert!(!detail["deltas"].as_array().unwrap().is_empty());
}

#[test]
fn a_stale_tab_and_a_removed_ability_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let id = revisions::fixture(dir.path(), "pf2e", "torvald");
    let rs = ruleset("pf2e");
    let c = client();
    let s = TestServer::spawn(dir.path());
    let old = menu(&c, &s, &id);
    let late = request(&rs, &old, "op-late", add(&always("Late", "speed", 5), "r"));
    save(
        &c,
        &s,
        &rs,
        &id,
        "op-first",
        add(&always("First", "armor-class", 1), "r"),
    );
    let before = std::fs::read(dir.path().join(format!("characters/{id}.json"))).unwrap();
    let (code, conflict) = post(&c, &s, &id, &late);
    assert_eq!(
        (code, conflict["outcome"].as_str()),
        (200, Some("conflict"))
    );
    assert_eq!(conflict["view"]["abilities"][0]["ability"]["name"], "First");
    assert_eq!(
        std::fs::read(dir.path().join(format!("characters/{id}.json"))).unwrap(),
        before
    );
    // Saving again on purpose keeps both.
    save(
        &c,
        &s,
        &rs,
        &id,
        "op-late-2",
        add(&always("Late", "speed", 5), "r"),
    );
    assert_eq!(menu(&c, &s, &id)["abilities"].as_array().unwrap().len(), 2);

    let seen = menu(&c, &s, &id);
    let remove = |key: &str| {
        request(
            &rs,
            &seen,
            key,
            json!({"kind":"remove","id":"op-first","change_reason":"r"}),
        )
    };
    assert_eq!(post(&c, &s, &id, &remove("op-r1")).1["outcome"], "saved");
    assert_eq!(post(&c, &s, &id, &remove("op-r2")).1["outcome"], "conflict");
}

#[test]
fn invalid_input_is_refused_with_the_field_named() {
    let dir = tempfile::tempdir().unwrap();
    let id = revisions::fixture(dir.path(), "pf2e", "torvald");
    let c = client();
    let s = TestServer::spawn(dir.path());
    let before = std::fs::read(dir.path().join(format!("characters/{id}.json"))).unwrap();
    let good = input(&ability("Fine"), "because");
    let modifier = |target: &str, amount: i64, situation: Value| json!([{"target":target,"amount":amount,"situation":situation}]);
    let cases = [
        ("name", json!(" "), "Name"),
        ("name", json!("x".repeat(121)), "Name"),
        ("reason", json!(""), "Reason"),
        ("reason", json!("x".repeat(1_001)), "Reason"),
        ("text", json!("x".repeat(10_001)), "Rules text"),
        (
            "modifiers",
            modifier("armor-class", 0, Value::Null),
            "Modifier",
        ),
        (
            "modifiers",
            modifier("armor-class", 1_000, Value::Null),
            "Modifier",
        ),
        (
            "modifiers",
            modifier("armor-class", -1_000, Value::Null),
            "Modifier",
        ),
        (
            "modifiers",
            modifier("armor-class", i32::MIN as i64, Value::Null),
            "Modifier",
        ),
        (
            "modifiers",
            modifier("no-such-value", 1, Value::Null),
            "Modifier",
        ),
        // A Fighter's sheet shows no spell DC.
        (
            "modifiers",
            modifier("spell-dc", 1, Value::Null),
            "Modifier",
        ),
        (
            "modifiers",
            modifier("armor-class", 1, json!(" ")),
            "Situation",
        ),
        (
            "modifiers",
            modifier("armor-class", 1, json!("x".repeat(121))),
            "Situation",
        ),
        ("grants", json!(["feat.no-such"]), "Grant"),
        (
            "grants",
            json!(["feat.general.fleet", "feat.general.fleet"]),
            "Grant",
        ),
    ];
    for (i, (field, bad, named)) in cases.into_iter().enumerate() {
        let mut ability = good.clone();
        ability[field] = bad;
        let q = json!({"operation_id":format!("op-{i}"),"version":1,"seen":[],
            "action":{"kind":"add","ability":ability}});
        let (code, answer) = post(&c, &s, &id, &q);
        assert_eq!(code, 422, "{field}: {answer}");
        assert!(
            answer["message"].as_str().unwrap().starts_with(named),
            "{answer}"
        );
    }
    let blank =
        json!({"operation_id":" ","version":1,"seen":[],"action":{"kind":"add","ability":good}});
    assert_eq!(post(&c, &s, &id, &blank).0, 422);
    assert_eq!(
        std::fs::read(dir.path().join(format!("characters/{id}.json"))).unwrap(),
        before,
        "nothing was saved"
    );
}

#[test]
fn drift_that_predates_an_ability_is_never_credited_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let id = revisions::fixture(dir.path(), "pf2e", "torvald");
    let mut stored = doc(dir.path(), &id);
    let defense = stored["sheet"]["sections"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|s| s["title"] == "Defense")
        .unwrap();
    defense["entries"][0]["value"] = json!("777");
    write_doc(dir.path(), &id, &stored);
    let rs = ruleset("pf2e");
    let c = client();
    let s = TestServer::spawn(dir.path());
    let shown = menu(&c, &s, &id);
    assert_eq!(shown["recalculated"][0]["label"], "Hit Points");
    assert_eq!(shown["recalculated"][0]["old"], "777");
    save(
        &c,
        &s,
        &rs,
        &id,
        "op",
        add(&always("Boots", "speed", 5), "Found them"),
    );
    let detail = revisions::detail(&c, &s, &id, 1);
    assert_eq!(detail["ability"]["recalculated"], shown["recalculated"]);
    assert!(detail["deltas"]
        .as_array()
        .unwrap()
        .iter()
        .all(|d| d["label"] != "Hit Points"));
    verify(dir.path());
}

#[test]
fn level_up_and_abandon_keep_abilities_and_preview_them() {
    let dir = tempfile::tempdir().unwrap();
    let id = revisions::fixture(dir.path(), "pf2e", "torvald");
    let rs = ruleset("pf2e");
    let c = client();
    let s = TestServer::spawn(dir.path());
    let hp = |sheet: &Value| {
        let sheet: SheetView = serde_json::from_value(sheet.clone()).unwrap();
        leading(value(&sheet, "Defense", "Hit Points"))
    };
    let plain = hp(&doc(dir.path(), &id)["sheet"]);
    save(
        &c,
        &s,
        &rs,
        &id,
        "op",
        add(&always("Hearty", "attr.con", 3), "Feast"),
    );
    let kept = doc(dir.path(), &id)["abilities"].clone();

    let draft = leveling::start_level(&c, &s.url, &id);
    // The level's own preview is calculated with the ability…
    assert!(hp(&draft["projection"]["sheet"]) > plain + 3 + 10);
    // …the browser is handed what it needs to agree…
    assert_eq!(draft["abilities"][0]["name"], "Hearty");
    // …and the ability itself is never reported as a gain.
    for list in ["gains", "deltas"] {
        for d in draft["level_up"][list].as_array().unwrap() {
            assert_ne!(d["section"], ABILITY_SECTION, "{list}: {d}");
        }
    }
    // While it is pending, abilities read but do not change.
    let shown = menu(&c, &s, &id);
    assert!(shown["blocked"].as_str().unwrap().contains("level-up"));
    assert_eq!(shown["abilities"][0]["ability"]["name"], "Hearty");
    let q = json!({"operation_id":"no","version":shown["version"],"seen":[],
        "action":{"kind":"remove","id":"op","change_reason":"r"}});
    assert_eq!(post(&c, &s, &id, &q).0, 422);

    let (code, out) = leveling::post_json(
        &c,
        &s.url,
        &format!("/api/characters/{id}/level-up/abandon"),
        json!({"version": draft["version"]}),
    );
    assert_eq!(code, 200, "{out}");
    assert_eq!(doc(dir.path(), &id)["abilities"], kept);
    verify(dir.path());

    leveling::complete_level(&c, &s.url, &id);
    let leveled = doc(dir.path(), &id);
    assert_eq!(leveled["abilities"], kept);
    assert!(leveled["sheet"]["sections"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["title"] == ABILITY_SECTION));
    verify(dir.path());
}

#[test]
fn revisions_and_detail_edits_keep_abilities() {
    let dir = tempfile::tempdir().unwrap();
    let id = revisions::fixture(dir.path(), "dnd5e", "ysolde-3");
    let rs = ruleset("dnd5e");
    let c = client();
    let s = TestServer::spawn(dir.path());
    save(
        &c,
        &s,
        &rs,
        &id,
        "op",
        add(&always("Swift", "speed", 15), "Boots"),
    );
    let kept = doc(dir.path(), &id)["abilities"].clone();

    let mut v = revisions::view(&c, &s, &id);
    revisions::apply(
        &c,
        &s,
        &id,
        &mut v,
        "rename",
        json!({"kind":"details","changes":[revisions::field("dnd5e.details.name","Renamed")]}),
    );
    verify(dir.path());
    revisions::apply(
        &c,
        &s,
        &id,
        &mut v,
        "start",
        json!({"kind":"start","level":3}),
    );
    assert_eq!(v["draft"]["abilities"][0]["name"], "Swift");
    assert_eq!(v["deltas"], json!([]), "opening a revision changes nothing");
    assert!(menu(&c, &s, &id)["blocked"]
        .as_str()
        .unwrap()
        .contains("revision"));
    let q = json!({"operation_id":"no","version":v["version"],"seen":[],
        "action":{"kind":"remove","id":"op","change_reason":"r"}});
    assert_eq!(post(&c, &s, &id, &q).0, 422);
    verify(dir.path());
    revisions::apply(
        &c,
        &s,
        &id,
        &mut v,
        "apply",
        json!({"kind":"apply","reason":"checked"}),
    );
    assert_eq!(doc(dir.path(), &id)["abilities"], kept);
    revisions::apply(
        &c,
        &s,
        &id,
        &mut v,
        "again",
        json!({"kind":"start","level":1}),
    );
    revisions::apply(&c, &s, &id, &mut v, "cancel", json!({"kind":"cancel"}));
    assert_eq!(doc(dir.path(), &id)["abilities"], kept);
    verify(dir.path());
}

#[test]
fn history_mixes_both_kinds_newest_first_in_stable_pages() {
    let dir = tempfile::tempdir().unwrap();
    let id = revisions::fixture(dir.path(), "dnd5e", "ysolde-3");
    let rs = ruleset("dnd5e");
    let c = client();
    let s = TestServer::spawn(dir.path());
    for n in 0..12 {
        save(
            &c,
            &s,
            &rs,
            &id,
            &format!("a-{n}"),
            add(&ability(&format!("A{n}")), "r"),
        );
        let mut v = revisions::view(&c, &s, &id);
        revisions::apply(
            &c,
            &s,
            &id,
            &mut v,
            &format!("d-{n}"),
            json!({"kind":"details","changes":[revisions::field("dnd5e.details.name",&format!("N{n}"))]}),
        );
    }
    let sequences = |page: &Value| -> Vec<u64> {
        page["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["sequence"].as_u64().unwrap())
            .collect()
    };
    let first = revisions::history(&c, &s, &id);
    assert_eq!(sequences(&first), (5..=24).rev().collect::<Vec<_>>());
    save(&c, &s, &rs, &id, "newer", add(&ability("Newer"), "r"));
    let next = first["next"].as_u64().unwrap();
    let rest = leveling::get_json(
        &c,
        &s.url,
        &format!("/api/characters/{id}/history?before={next}"),
    );
    assert_eq!(sequences(&rest), [4, 3, 2, 1]);

    // One receipt namespace: an ID used by either kind is taken for both.
    let m = menu(&c, &s, &id);
    let (code, answer) = post(
        &c,
        &s,
        &id,
        &request(&rs, &m, "d-0", add(&ability("X"), "r")),
    );
    assert_eq!(code, 422, "{answer}");
    let v = revisions::view(&c, &s, &id);
    let q = revisions::body(&v, "a-0", json!({"kind":"start","level":1}));
    assert_eq!(revisions::post(&c, &s, &id, q).0, 422);
    // The file still loads, both kinds intact.
    drop(s);
    let s = TestServer::spawn(dir.path());
    assert_eq!(menu(&c, &s, &id)["abilities"].as_array().unwrap().len(), 13);
}

#[test]
fn malformed_ability_data_is_reported_and_limits_are_not_judged_on_load() {
    type Damage = fn(&mut Value);
    let cases: [(Damage, bool); 6] = [
        (
            |d| d["abilities"][0]["ability"]["modifiers"][0]["amount"] = json!(5_000),
            true,
        ),
        (
            |d| d["abilities"][0]["ability"]["modifiers"][0]["target"] = json!("gone"),
            true,
        ),
        (|d| d["abilities"][0]["ability"]["id"] = json!(""), false),
        (
            |d| d["abilities"] = json!([d["abilities"][0], d["abilities"][0]]),
            false,
        ),
        (|d| d["state"] = json!("draft"), false),
        (
            |d| d["revision_history"][0]["outcome"] = json!("applied"),
            false,
        ),
    ];
    let dir = tempfile::tempdir().unwrap();
    let id = revisions::fixture(dir.path(), "pf2e", "torvald");
    let rs = ruleset("pf2e");
    let c = client();
    {
        let s = TestServer::spawn(dir.path());
        save(
            &c,
            &s,
            &rs,
            &id,
            "op",
            add(&always("Boots", "speed", 5), "r"),
        );
    }
    let good = doc(dir.path(), &id);
    for (i, (damage, _)) in cases.iter().enumerate() {
        let mut d = good.clone();
        let copy = format!("case-{i}");
        d["id"] = json!(copy);
        damage(&mut d);
        write_doc(dir.path(), &copy, &d);
    }
    let s = TestServer::spawn(dir.path());
    let roster = leveling::get_json(&c, &s.url, "/api/roster");
    let listed: Vec<&str> = roster["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap())
        .collect();
    assert!(listed.contains(&id.as_str()));
    for (i, (_, loads)) in cases.iter().enumerate() {
        assert_eq!(
            listed.contains(&format!("case-{i}").as_str()),
            *loads,
            "case {i}"
        );
    }
}

// ---- Found by the independent review -------------------------------------

/// A build may be trained in a skill only because it spent an increase
/// there. Training from the DM, by any route, leaves that at trained.
#[test]
fn no_grant_ever_raises_a_skill_past_trained() {
    let rs = ruleset("pf2e");
    let (_, _, base) = builds()
        .into_iter()
        .find(|(name, ..)| name == "torvald at level 3")
        .unwrap();
    let slot = "pf2e.level.3.skill-increase";
    let engine = rs.engine();
    let mut open = base.clone();
    let spent = open.iter().position(|d| d.slot.as_str() == slot).unwrap();
    open.truncate(spent);
    let mut tried = 0;
    let view = engine.project(&open, &[]).unwrap();
    let options: Vec<String> = view
        .steps
        .iter()
        .flat_map(|s| &s.slots)
        .find(|s| s.id.as_str() == slot)
        .unwrap()
        .options
        .iter()
        .filter(|o| o.available)
        .map(|o| o.id.to_string())
        .collect();
    for skill in options {
        let log = choose(&rs, &open, slot, &skill);
        let plain = engine.sheet(&log, &[]).unwrap();
        for o in engine.grant_options().iter().filter(|o| o.calculated) {
            let with = engine
                .sheet(&log, &[granting("Gift", &[&o.content])])
                .unwrap();
            for e in &with
                .sections
                .iter()
                .find(|s| s.title == "Skills")
                .unwrap()
                .entries
            {
                let before = plain.entry("Skills", &e.label).unwrap();
                let detail = e.detail.as_deref().unwrap_or_default();
                let was = before.detail.as_deref().unwrap_or_default();
                assert!(
                    !detail.contains("expert") || was.contains("expert"),
                    "{} raised {} from '{was}' to '{detail}'",
                    o.name,
                    e.label
                );
                if !was.contains("untrained") {
                    assert_eq!(before, e, "{}: already trained, so nothing moves", o.name);
                }
                tried += 1;
            }
        }
    }
    assert!(tried > 1_000, "only {tried} combinations");
}

#[test]
fn a_feat_the_build_chose_is_never_called_unapplied() {
    let mut seen = 0;
    for (name, rs, log) in builds() {
        let engine = rs.engine();
        for o in engine
            .grant_options()
            .iter()
            .filter(|o| !o.not_applied.is_empty())
        {
            let sheet = engine
                .sheet(&log, &[granting("Gift", &[&o.content])])
                .unwrap();
            let e = sheet.entry(ABILITY_SECTION, "Gift").unwrap();
            let own = e.value.contains("already chosen");
            let told = e
                .detail
                .as_deref()
                .unwrap_or_default()
                .contains("not applied:");
            assert_eq!(told, !own, "{name}: {}", o.name);
            seen += usize::from(own);
        }
    }
    assert!(seen > 0, "no build holds a feat with an unapplied part");
}

/// The rules part of an explanation does not add up to a changed value on
/// its own, so every comparison table names the DM's part too.
#[test]
fn explanations_name_the_dm_part_in_every_comparison() {
    let dir = tempfile::tempdir().unwrap();
    let id = revisions::fixture(dir.path(), "pf2e", "torvald");
    let rs = ruleset("pf2e");
    let c = client();
    let s = TestServer::spawn(dir.path());
    save(
        &c,
        &s,
        &rs,
        &id,
        "op",
        add(&always("Hearty", "hit-points", 50), "Feast"),
    );
    let row = |rows: &Value| -> String {
        rows.as_array()
            .unwrap()
            .iter()
            .find(|d| d["label"] == "Hit Points")
            .unwrap_or_else(|| panic!("{rows}"))["why"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let part = "DM: +50 Hit Points (Hearty)";
    assert!(row(&revisions::detail(&c, &s, &id, 1)["deltas"]).contains(part));
    let draft = leveling::start_level(&c, &s.url, &id);
    let why = row(&draft["level_up"]["gains"]);
    assert!(why.contains(part) && why.contains("class"), "{why}");
}

/// A clone holds its original's abilities but not their receipts.
#[test]
fn an_operation_id_reused_on_a_clone_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let id = revisions::fixture(dir.path(), "dnd5e", "ysolde-3");
    let rs = ruleset("dnd5e");
    let c = client();
    let s = TestServer::spawn(dir.path());
    save(&c, &s, &rs, &id, "op", add(&ability("Scar"), "r"));
    let (code, clone) = leveling::post_json(
        &c,
        &s.url,
        "/api/characters/clone",
        json!({"request_id":"twin","source_id":id,"name":"Twin"}),
    );
    assert_eq!(code, 200, "{clone}");
    let twin = clone["id"].as_str().unwrap();
    let before = doc(dir.path(), twin);
    let q = request(&rs, &menu(&c, &s, twin), "op", add(&ability("Other"), "r"));
    let (code, answer) = post(&c, &s, twin, &q);
    assert_eq!(code, 422, "{answer}");
    assert_eq!(doc(dir.path(), twin), before);
    drop(s);
    let s = TestServer::spawn(dir.path());
    let roster = leveling::get_json(&c, &s.url, "/api/roster");
    assert_eq!(roster["problems"], json!([]));
}

#[test]
fn an_unfinished_character_refuses_abilities() {
    let dir = tempfile::tempdir().unwrap();
    checks::declare_campaign(dir.path(), "pf2e");
    let c = client();
    let s = TestServer::spawn(dir.path());
    let (_, draft) = leveling::post_json(&c, &s.url, "/api/characters", json!({"name":"Half"}));
    let id = draft["id"].as_str().unwrap();
    let before = doc(dir.path(), id);
    let shown = menu(&c, &s, id);
    assert!(shown["blocked"]
        .as_str()
        .unwrap()
        .contains("isn't finished"));
    let q = json!({"operation_id":"op","version":shown["version"],"seen":[],
        "action":add(&ability("Early"), "r")});
    let (code, answer) = post(&c, &s, id, &q);
    assert_eq!(code, 422, "{answer}");
    assert_eq!(doc(dir.path(), id), before);
}

/// A correction can take away the value a modifier applied to. The DM sees
/// that before applying it, and the ability is kept.
#[test]
fn a_revision_shows_a_lost_modifier_target_before_apply() {
    let dir = tempfile::tempdir().unwrap();
    let id = revisions::fixture(dir.path(), "pf2e", "sylvenne-3");
    let rs = ruleset("pf2e");
    let c = client();
    let s = TestServer::spawn(dir.path());
    save(
        &c,
        &s,
        &rs,
        &id,
        "op",
        add(&always("Focus", "spell-dc", 2), "Relic"),
    );
    let mut v = revisions::view(&c, &s, &id);
    revisions::apply(
        &c,
        &s,
        &id,
        &mut v,
        "start",
        json!({"kind":"start","level":1}),
    );
    revisions::apply(
        &c,
        &s,
        &id,
        &mut v,
        "class",
        json!({"kind":"confirm","decision":{"id":"class","slot":"pf2e.class",
            "selection":{"kind":"option","value":"class.fighter"},"source":"player"}}),
    );
    let row = v["deltas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["section"] == ABILITY_SECTION)
        .unwrap_or_else(|| panic!("{}", v["deltas"]));
    assert_eq!(row["old"], "+2 Spell DC");
    assert!(
        row["new"].as_str().unwrap().contains("not applied"),
        "{row}"
    );
    assert_eq!(
        doc(dir.path(), &id)["abilities"][0]["ability"]["name"],
        "Focus"
    );
}

/// Granted first, then picked at level-up: it counts once throughout, and
/// removing the ability leaves the player's pick.
#[test]
fn granted_then_chosen_counts_once_and_the_choice_outlives_the_grant() {
    let dir = tempfile::tempdir().unwrap();
    let id = revisions::fixture(dir.path(), "pf2e", "torvald");
    let rs = ruleset("pf2e");
    let c = client();
    let s = TestServer::spawn(dir.path());
    leveling::complete_level(&c, &s.url, &id);
    let status = |of: &str| {
        let sheet: SheetView =
            serde_json::from_value(doc(dir.path(), &id)["sheet"].clone()).unwrap();
        value(&sheet, ABILITY_SECTION, of).to_string()
    };
    // Whatever the next level will pick, granted beforehand.
    let twin = tempfile::tempdir().unwrap();
    checks::declare_campaign(twin.path(), "pf2e");
    std::fs::create_dir_all(twin.path().join("characters")).unwrap();
    let file = format!("characters/{id}.json");
    std::fs::copy(dir.path().join(&file), twin.path().join(&file)).unwrap();
    let ahead = TestServer::spawn(twin.path());
    leveling::complete_level(&c, &ahead.url, &id);
    let after = doc(twin.path(), &id);
    let feat = after["log"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["slot"] == "pf2e.level.3.general-feat")
        .unwrap()["selection"]["value"]
        .as_str()
        .unwrap()
        .to_string();

    save(
        &c,
        &s,
        &rs,
        &id,
        "op",
        add(&granting("Gift", &[&feat]), "r"),
    );
    assert!(!status("Gift").contains("already chosen"));
    leveling::complete_level(&c, &s.url, &id);
    assert!(status("Gift").contains("already chosen, counts once"));
    let remove = json!({"kind":"remove","id":"op","change_reason":"r"});
    save(&c, &s, &rs, &id, "gone", remove);
    assert_eq!(doc(dir.path(), &id)["sheet"], after["sheet"]);
    verify(dir.path());
}
