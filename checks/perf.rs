//! Asserted perf budget: the derivation fold of a complete level-1 log runs
//! in under 5 ms native (architecture doc, performance budgets). The WASM
//! copy is same-order and hand-checked at review.

use types::Decision;

#[test]
#[allow(clippy::disallowed_methods)] // timing a budget needs a clock
fn fold_of_complete_log_is_under_5ms() {
    let engine = ruleset_pf2e::engine(std::sync::Arc::new(checks::load_rules_data()));
    let log: Vec<Decision> = serde_json::from_str(
        &std::fs::read_to_string(checks::workspace_root().join("checks/fixtures/torvald.log.json"))
            .unwrap(),
    )
    .unwrap();

    // Warm up, then measure the full derivation (fold + sheet) many times.
    for _ in 0..10 {
        let _ = engine.sheet(&log, &[]).unwrap();
    }
    let runs = 100;
    let start = std::time::Instant::now();
    for _ in 0..runs {
        std::hint::black_box(engine.sheet(std::hint::black_box(&log), &[]).unwrap());
    }
    let per_run = start.elapsed() / runs;
    assert!(
        per_run < std::time::Duration::from_millis(5),
        "derivation fold took {per_run:?} per run — budget is 5 ms"
    );
}

/// chargen-wizard: the full Wizard projection — fold + validation + sheet
/// over the full spell catalog — rides the same 5 ms budget.
#[test]
#[allow(clippy::disallowed_methods)] // timing a budget needs a clock
fn wizard_projection_is_under_5ms() {
    use types::{Selection, SlotId};
    let engine = ruleset_pf2e::engine(std::sync::Arc::new(checks::load_rules_data()));
    let mut log: Vec<Decision> = Vec::new();
    let mut n = 0u32;
    let mut confirm = |log: &mut Vec<Decision>, slot: &str, selection: Selection| {
        n += 1;
        let input = types::DecisionInput {
            id: types::DecisionId::new(format!("perf-{n}")),
            slot: SlotId::new(slot),
            selection,
            source: types::DecisionSource::Player,
        };
        match engine.append(log, input) {
            Ok(engine_core::AppendOutcome::Appended(new_log)) => *log = new_log,
            other => panic!("perf fixture confirm on '{slot}' rejected: {other:?}"),
        }
    };
    let one = |id: &str| Selection::Option(types::OptionId::new(id));
    let many =
        |ids: &[&str]| Selection::Options(ids.iter().map(|i| types::OptionId::new(*i)).collect());
    confirm(&mut log, "pf2e.ancestry", one("ancestry.elf"));
    confirm(
        &mut log,
        "pf2e.ancestry.heritage",
        one("heritage.elf.arctic"),
    );
    confirm(&mut log, "pf2e.class", one("class.wizard"));
    confirm(&mut log, "pf2e.class.key-attribute", one("attr.int"));
    confirm(
        &mut log,
        "pf2e.class.thesis",
        one("thesis.spell-substitution"),
    );
    confirm(&mut log, "pf2e.class.school", one("school.battle-magic"));
    confirm(
        &mut log,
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
    confirm(
        &mut log,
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

    for _ in 0..10 {
        let _ = engine.project(&log, &[]).unwrap();
    }
    let runs = 100;
    let start = std::time::Instant::now();
    for _ in 0..runs {
        std::hint::black_box(engine.project(std::hint::black_box(&log), &[]).unwrap());
    }
    let per_run = start.elapsed() / runs;
    assert!(
        per_run < std::time::Duration::from_millis(5),
        "wizard projection took {per_run:?} per run — budget is 5 ms"
    );
}

/// roster-ergonomics: a random mint — request to saved draft, driven
/// through the real server the way the idempotency harness drives it —
/// lands in under 250 ms over shipped data (architecture, performance
/// budgets). Measured across several mints so one warm-up outlier can't
/// pass or fail it alone.
#[test]
#[allow(clippy::disallowed_methods)] // timing a budget needs a clock
fn random_mint_is_under_250ms() {
    let dir = tempfile::tempdir().unwrap();
    let server = checks::TestServer::spawn(dir.path());
    let client = reqwest::blocking::Client::new();
    let mint = |request_id: &str| {
        let response = client
            .post(format!("{}/api/characters/random-mint", server.url))
            .json(&serde_json::json!({
                "request_id": request_id, "class_id": null, "name": null
            }))
            .send()
            .unwrap();
        assert!(response.status().is_success());
    };
    mint("perf-warmup");
    let runs = 3u32;
    let start = std::time::Instant::now();
    for i in 0..runs {
        mint(&format!("perf-mint-{i}"));
    }
    let per_run = start.elapsed() / runs;
    assert!(
        per_run < std::time::Duration::from_millis(250),
        "a random mint took {per_run:?} — budget is 250 ms"
    );
}

/// level-up: the derivation fold of a complete level-3 log rides the same
/// 5 ms budget — the longest logs the slice produces, both classes.
#[test]
#[allow(clippy::disallowed_methods)] // timing a budget needs a clock
fn fold_of_level_3_logs_is_under_5ms() {
    use types::{Selection, SlotId};
    let engine = ruleset_pf2e::engine(std::sync::Arc::new(checks::load_rules_data()));
    let base: Vec<Decision> = serde_json::from_str(
        &std::fs::read_to_string(checks::workspace_root().join("checks/fixtures/torvald.log.json"))
            .unwrap(),
    )
    .unwrap();
    let mut log = base;
    let mut n = 0u32;
    let mut confirm = |log: &mut Vec<Decision>, slot: String, selection: Selection| {
        n += 1;
        let input = types::DecisionInput {
            id: types::DecisionId::new(format!("perf-l{n}")),
            slot: SlotId::new(slot),
            selection,
            source: types::DecisionSource::Player,
        };
        match engine.append(log, input) {
            Ok(engine_core::AppendOutcome::Appended(new_log)) => *log = new_log,
            other => panic!("perf fixture level confirm rejected: {other:?}"),
        }
    };
    let one = |id: &str| Selection::Option(types::OptionId::new(id));
    confirm(
        &mut log,
        ruleset_pf2e::slot_level_advance(2),
        one("advance.2"),
    );
    confirm(
        &mut log,
        "pf2e.level.2.class-feat".into(),
        one("feat.class.fighter.lunge"),
    );
    confirm(
        &mut log,
        "pf2e.level.2.skill-feat".into(),
        one("feat.skill.additional-lore"),
    );
    confirm(
        &mut log,
        ruleset_pf2e::slot_level_advance(3),
        one("advance.3"),
    );
    confirm(
        &mut log,
        "pf2e.level.3.general-feat".into(),
        one("feat.general.toughness"),
    );
    confirm(
        &mut log,
        "pf2e.level.3.skill-increase".into(),
        one("skill.athletics"),
    );
    for _ in 0..10 {
        let _ = engine.sheet(&log, &[]).unwrap();
    }
    let runs = 100;
    let start = std::time::Instant::now();
    for _ in 0..runs {
        std::hint::black_box(engine.sheet(std::hint::black_box(&log), &[]).unwrap());
    }
    let per_run = start.elapsed() / runs;
    assert!(
        per_run < std::time::Duration::from_millis(5),
        "level-3 fold took {per_run:?} per run — budget is 5 ms"
    );
}

#[test]
#[allow(clippy::disallowed_methods)]
fn revision_full_validation_with_thousand_sets_is_under_20ms() {
    let rs = ruleset_dnd5e::embedded();
    let mut log: Vec<Decision> = serde_json::from_str(
        &std::fs::read_to_string(
            checks::workspace_root().join("checks/fixtures/ysolde-3.log.json"),
        )
        .unwrap(),
    )
    .unwrap();
    let roll = log
        .iter_mut()
        .find_map(|d| match &mut d.selection {
            types::Selection::Rolled(sets) => Some(sets),
            _ => None,
        })
        .unwrap();
    let set = roll.last().unwrap().clone();
    roll.resize(1000, set);
    for _ in 0..5 {
        engine_core::revision::validate_levels(rs.as_ref(), &log, &Default::default(), &[])
            .unwrap();
    }
    let start = std::time::Instant::now();
    for _ in 0..100 {
        engine_core::revision::validate_levels(
            rs.as_ref(),
            std::hint::black_box(&log),
            &Default::default(),
            &[],
        )
        .unwrap();
    }
    let mean = start.elapsed() / 100;
    eprintln!("full validation and projection: {mean:?}");
    assert!(
        mean < std::time::Duration::from_millis(20),
        "validation took {mean:?}"
    );
}

#[path = "revision_helpers.rs"]
mod revision_perf;
/// A character with a hundred revisions of ten operations each: over 5 MB.
fn large_archive(dir: &std::path::Path, c: &reqwest::blocking::Client) -> String {
    use revision_perf as r;
    use serde_json::{json, Value};
    let id = r::fixture(dir, "pf2e", "torvald");
    {
        let s = checks::TestServer::spawn(dir);
        let mut v = r::view(c, &s, &id);
        r::apply(
            c,
            &s,
            &id,
            &mut v,
            "large-details",
            json!({"kind":"details","changes":[r::field("pf2e.details.description","A recorded character note.")]}),
        );
    }
    let mut doc = r::lv::read_doc(dir, &id);
    let template = doc["revision_history"][0].clone();
    let mut history = Vec::new();
    for n in 0..100 {
        let mut e = template.clone();
        e["sequence"] = json!(n + 1);
        e["revision"]["session"] = json!(format!("op-{n}-0"));
        let op = e["revision"]["operations"][0].clone();
        let mut operations = Vec::new();
        for i in 0..10 {
            let mut o = op.clone();
            let key = format!("op-{n}-{i}");
            o["id"] = json!(key);
            let mut payload: Value = serde_json::from_str(o["payload"].as_str().unwrap()).unwrap();
            payload["operation_id"] = json!(key);
            if i > 0 {
                payload["session"] = json!(format!("op-{n}-0"));
                payload["action"] = json!({"kind":"confirm","decision":r::field("pf2e.details.description","A recorded character note.")});
                o["action"] = json!("confirm");
            }
            o["payload"] = json!(serde_json::to_string(&payload).unwrap());
            operations.push(o);
        }
        e["revision"]["operations"] = json!(operations);
        history.push(e);
    }
    doc["revision_history"] = json!(history);
    let bytes = serde_json::to_vec_pretty(&doc).unwrap();
    assert!(
        bytes.len() >= 5 * 1024 * 1024,
        "archive fixture has {} bytes",
        bytes.len()
    );
    eprintln!("archive fixture: {} bytes", bytes.len());
    std::fs::write(dir.join(format!("characters/{id}.json")), bytes).unwrap();
    id
}

#[test]
#[ignore = "large archive filesystem budget runs in its own CI step"]
#[allow(clippy::disallowed_methods)]
fn revision_archive_save_budget() {
    use revision_perf as r;
    use serde_json::json;
    let dir = tempfile::tempdir().unwrap();
    let c = reqwest::blocking::Client::new();
    let id = large_archive(dir.path(), &c);
    let s = checks::TestServer::spawn(dir.path());
    let mut v = r::view(&c, &s, &id);
    r::apply(
        &c,
        &s,
        &id,
        &mut v,
        "warm",
        json!({"kind":"details","changes":[r::field("pf2e.details.name","Warm")]}),
    );
    let start = std::time::Instant::now();
    for n in 0..10 {
        r::apply(
            &c,
            &s,
            &id,
            &mut v,
            &format!("measure-{n}"),
            json!({"kind":"details","changes":[r::field("pf2e.details.name",&format!("Measured {n}"))]}),
        );
    }
    let mean = start.elapsed() / 10;
    eprintln!("archive mutation mean: {mean:?}");
    assert!(
        mean < std::time::Duration::from_millis(500),
        "archive save took {mean:?}"
    );
}

#[path = "ability_helpers.rs"]
mod ability_perf;

/// The same archive with a thousand ability entries on top.
#[test]
#[ignore = "large archive filesystem budget runs in its own CI step"]
#[allow(clippy::disallowed_methods)]
fn ability_archive_save_budget() {
    use ability_perf as a;
    use serde_json::{json, Value};
    let dir = tempfile::tempdir().unwrap();
    let c = reqwest::blocking::Client::new();
    let id = large_archive(dir.path(), &c);
    let rs = a::ruleset("pf2e");
    let boon = a::always("Boon", "attr.str", 1);
    {
        let s = checks::TestServer::spawn(dir.path());
        a::save(
            &c,
            &s,
            &rs,
            &id,
            "template",
            a::add(&boon, "Earned at the table"),
        );
    }
    let mut doc = revision_perf::lv::read_doc(dir.path(), &id);
    let history = doc["revision_history"].as_array_mut().unwrap();
    let template = history.last().unwrap().clone();
    let first = template["sequence"].as_u64().unwrap();
    for n in 1..1_000 {
        let mut e = template.clone();
        let key = format!("ability-{n}");
        e["sequence"] = json!(first + n);
        e["ability"]["operation_id"] = json!(key);
        let payload = e["ability"]["payload"].as_str().unwrap();
        let mut payload: Value = serde_json::from_str(payload).unwrap();
        payload["operation_id"] = json!(key);
        e["ability"]["payload"] = json!(payload.to_string());
        history.push(e);
    }
    let bytes = serde_json::to_vec_pretty(&doc).unwrap();
    eprintln!("ability archive fixture: {} bytes", bytes.len());
    std::fs::write(dir.path().join(format!("characters/{id}.json")), bytes).unwrap();
    let s = checks::TestServer::spawn(dir.path());
    a::save(&c, &s, &rs, &id, "warm", a::add(&boon, "r"));
    let requests = (0..10).map(|n| {
        let action = a::add(&a::ability(&format!("Measured {n}")), "r");
        (format!("measure-{n}"), action)
    });
    let mut spent = std::time::Duration::ZERO;
    for (key, action) in requests {
        // Only the save is timed, not the menu read that prepares it.
        let q = a::request(&rs, &a::menu(&c, &s, &id), &key, action);
        let start = std::time::Instant::now();
        let (_, answer) = a::post(&c, &s, &id, &q);
        spent += start.elapsed();
        assert_eq!(answer["outcome"], "saved", "{answer}");
    }
    let mean = spent / 10;
    eprintln!("ability archive save mean: {mean:?}");
    assert!(
        mean < std::time::Duration::from_millis(500),
        "ability save took {mean:?}"
    );
}

/// Fifty abilities of five modifiers and a grant each, on the longest logs.
#[test]
#[allow(clippy::disallowed_methods)] // timing a budget needs a clock
fn projection_with_fifty_abilities_is_within_budget() {
    use ability_perf as a;
    for (name, rs, log) in a::builds() {
        let budget = match name.rsplit(' ').next().unwrap() {
            "3" => 20,
            "20" => 30,
            _ => continue,
        };
        let engine = rs.engine();
        let targets = engine.ability_targets(&log).unwrap();
        let grants = engine.grant_options();
        let abilities: Vec<_> = (0..50)
            .map(|n| {
                let grant = &grants[n * 7 % grants.len()].content;
                let mut ability = a::granting(&format!("Ability {n}"), &[grant]);
                for m in 0..5 {
                    let target = &targets[(n * 5 + m) % targets.len()];
                    ability
                        .modifiers
                        .extend(a::always("", &target.id, 1 + m as i32).modifiers);
                }
                ability
            })
            .collect();
        for _ in 0..3 {
            engine.project(&log, &abilities).unwrap();
        }
        let start = std::time::Instant::now();
        for _ in 0..100 {
            std::hint::black_box(
                engine
                    .project(&log, std::hint::black_box(&abilities))
                    .unwrap(),
            );
        }
        let mean = start.elapsed() / 100;
        eprintln!("{name} with 50 abilities: {mean:?}");
        assert!(
            mean < std::time::Duration::from_millis(budget),
            "{name}: projection with 50 abilities took {mean:?}"
        );
    }
}

/// Mean time of `runs` calls after a short warm-up.
#[allow(clippy::disallowed_methods)] // timing a budget needs a clock
fn mean(runs: u32, mut call: impl FnMut()) -> std::time::Duration {
    for _ in 0..3 {
        call();
    }
    let start = std::time::Instant::now();
    for _ in 0..runs {
        call();
    }
    start.elapsed() / runs
}

/// fighters-to-20: replaying a level-20 character, showing any level on the
/// way there with its options and checklist, and checking every level of a
/// corrected build.
#[test]
fn level_20_characters_are_within_budget() {
    use ability_perf as a;
    use std::hint::black_box;
    use std::time::Duration;
    for (name, rs, log) in a::builds() {
        if !name.ends_with(" 20") {
            continue;
        }
        let engine = rs.engine();
        let replay = mean(50, || drop(black_box(engine.sheet(black_box(&log), &[]))));
        let mut shown = Duration::ZERO;
        for (_, end) in engine_core::revision::stage_ranges(rs.as_ref(), &log) {
            let at = &log[..end];
            // The level as it opens, before its own choices, lists the most.
            shown = shown.max(mean(20, || {
                drop(black_box(engine.project(black_box(at), &[])))
            }));
        }
        let corrected = mean(10, || {
            let all = engine_core::revision::validate_levels(
                rs.as_ref(),
                black_box(&log),
                &Default::default(),
                &[],
            );
            drop(black_box(all.unwrap()));
        });
        eprintln!("{name}: replay {replay:?}, show {shown:?}, corrected {corrected:?}");
        assert!(replay < Duration::from_millis(10), "{name}: {replay:?}");
        assert!(shown < Duration::from_millis(20), "{name}: {shown:?}");
        assert!(
            corrected < Duration::from_millis(100),
            "{name}: {corrected:?}"
        );
    }
}

#[path = "leveling_helpers.rs"]
pub(crate) mod leveling;
