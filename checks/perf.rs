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
        engine_core::revision::validate_levels(rs.as_ref(), &log, &[]).unwrap();
    }
    let start = std::time::Instant::now();
    for _ in 0..100 {
        engine_core::revision::validate_levels(rs.as_ref(), std::hint::black_box(&log), &[])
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
#[test]
#[ignore = "large archive filesystem budget runs in its own CI step"]
#[allow(clippy::disallowed_methods)]
fn revision_archive_save_budget() {
    use revision_perf as r;
    use serde_json::{json, Value};
    let dir = tempfile::tempdir().unwrap();
    let id = r::fixture(dir.path(), "pf2e", "torvald");
    let c = reqwest::blocking::Client::new();
    {
        let s = checks::TestServer::spawn(dir.path());
        let mut v = r::view(&c, &s, &id);
        r::apply(
            &c,
            &s,
            &id,
            &mut v,
            "large-details",
            json!({"kind":"details","changes":[r::field("pf2e.details.description","A recorded character note.")]}),
        );
    }
    let mut doc = r::lv::read_doc(dir.path(), &id);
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
    std::fs::write(dir.path().join(format!("characters/{id}.json")), bytes).unwrap();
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

#[path = "leveling_helpers.rs"]
pub(crate) mod leveling;
