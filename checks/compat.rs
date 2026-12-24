//! Compatibility with files an earlier build wrote (dnd-dice, after two
//! defects only real data showed): `checks/fixtures/compat/<version>/` is
//! a campaign directory captured from the build that shipped that
//! rules-data version — finalized characters, a leveled one, drafts parked
//! mid-wizard — and this check opens it with today's build and walks what a
//! DM would: the flags, the values, the explicit re-pin, a level-up with a
//! rolled die, `verify`. Every future slice that changes wording or adds a
//! slot runs against these files without anyone remembering to.

use checks::TestServer;
use engine_core::Ruleset;
use serde_json::{json, Value};

#[path = "leveling_helpers.rs"]
mod leveling;
#[path = "revision_helpers.rs"]
mod rev;
use leveling as lv;

const COMPAT: &str = "checks/fixtures/compat";
const FIXTURE: &str = "checks/fixtures/compat/dnd5e-srd.0.1.0";

fn copy_fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let src = checks::workspace_root().join(FIXTURE);
    std::fs::copy(src.join("campaign.json"), dir.path().join("campaign.json")).unwrap();
    std::fs::create_dir_all(dir.path().join("characters")).unwrap();
    for entry in std::fs::read_dir(src.join("characters")).unwrap().flatten() {
        std::fs::copy(
            entry.path(),
            dir.path().join("characters").join(entry.file_name()),
        )
        .unwrap();
    }
    dir
}

fn value(sheet: &Value, section: &str, label: &str) -> Value {
    sheet["sections"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["title"] == section)
        .unwrap()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["label"] == label)
        .unwrap()
        .clone()
}

#[test]
fn files_from_the_previous_build_open_flag_identical_repin_and_level() {
    let dir = copy_fixture();
    let server = TestServer::spawn(dir.path());
    let client = reqwest::blocking::Client::new();
    let url = server.url.as_str();

    // Every character is flagged as an older known version with an
    // identical replay — a wording change is not a divergence — and
    // nothing is quarantined or refused.
    let roster = lv::get_json(&client, url, "/api/roster");
    assert!(
        roster["problems"].as_array().unwrap().is_empty(),
        "{roster}"
    );
    let entries = roster["entries"].as_array().unwrap();
    assert_eq!(entries.len(), 4, "{roster}");
    for e in entries {
        assert_eq!(e["version"]["status"], "older_known", "{e}");
        assert_eq!(e["version"]["pinned"], "dnd5e-srd.0.1.0", "{e}");
        assert_eq!(
            e["version"]["outcome"]["kind"], "identical",
            "a breakdown reworded is not a divergence: {e}"
        );
    }
    let by_name = |name: &str| -> String {
        entries
            .iter()
            .find(|e| e["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {roster}"))["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let brannock = by_name("Brannock");
    let sylvenne = by_name("Sylvenne");
    let parked = by_name("Parked");

    // Values as the earlier build derived them; the stored breakdown is
    // still the earlier build's wording until re-pin.
    let view = lv::character(&client, url, &brannock);
    assert_eq!(view["state"], "finalized");
    assert_eq!(value(&view["sheet"], "Combat", "Hit Points")["value"], "12");
    assert_eq!(
        value(&view["sheet"], "Combat", "Hit Points")["detail"],
        "10 + 2 Con"
    );
    let view2 = lv::character(&client, url, &sylvenne);
    assert_eq!(
        value(&view2["sheet"], "Combat", "Hit Points")["value"],
        "20"
    );

    // The explicit re-pin stores today's wording with the same values.
    let (status, resolved) = lv::post_json(
        &client,
        url,
        &format!("/api/characters/{brannock}/version/repin"),
        json!({"version": view["version"]}),
    );
    assert_eq!(status, 200, "{resolved}");
    assert_eq!(resolved["outcome"], "resolved", "{resolved}");
    let hp = value(&resolved["character"]["sheet"], "Combat", "Hit Points");
    assert_eq!(hp["value"], "12");
    assert!(
        hp["detail"]
            .as_str()
            .unwrap()
            .starts_with("Fighter: 10 hit points at level 1"),
        "{hp}"
    );
    let (_, resolved) = lv::post_json(
        &client,
        url,
        &format!("/api/characters/{sylvenne}/version/repin"),
        json!({"version": view2["version"]}),
    );
    assert_eq!(resolved["outcome"], "resolved", "{resolved}");
    assert_eq!(
        value(&resolved["character"]["sheet"], "Combat", "Hit Points")["value"],
        "20"
    );

    // Level the earlier build's level-2 character to 3 with a rolled die:
    // the gains explanation names this level only, never the ones before.
    let draft = lv::start_level(&client, url, &sylvenne);
    let hp_row = |d: &Value| -> Value {
        d["level_up"]["gains"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["label"] == "Hit Points")
            .cloned()
            .unwrap_or(Value::Null)
    };
    let why = hp_row(&draft)["why"].as_str().unwrap_or("").to_string();
    assert!(why.starts_with("Fighter:"), "{why}");
    assert!(
        !why.contains("Level 1") && !why.contains("Level 2"),
        "{why}"
    );
    let chosen = lv::confirm_option(
        &client,
        url,
        &sylvenne,
        draft["version"].as_u64().unwrap(),
        "compat-choose",
        "dnd5e.level.3.hit-points",
        "hp.roll",
    );
    assert_eq!(chosen["outcome"], "confirmed", "{chosen}");
    let (status, rolled) = lv::post_json(
        &client,
        url,
        &format!("/api/characters/{sylvenne}/roll"),
        json!({"slot": "dnd5e.level.3.hit-die", "version": chosen["draft"]["version"], "decision_id": "compat-roll"}),
    );
    assert_eq!(status, 200, "{rolled}");
    let why = hp_row(&rolled["draft"])["why"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(why.contains("Level 3: rolled"), "{why}");
    assert!(
        !why.contains("Level 1") && !why.contains("Level 2"),
        "{why}"
    );
    let sub = lv::confirm_option(
        &client,
        url,
        &sylvenne,
        rolled["draft"]["version"].as_u64().unwrap(),
        "compat-subclass",
        "dnd5e.level.3.subclass",
        "subclass.fighter.champion",
    );
    assert_eq!(sub["outcome"], "confirmed", "{sub}");
    let (_, fin) = lv::post_json(
        &client,
        url,
        &format!("/api/characters/{sylvenne}/finalize"),
        json!({"version": sub["draft"]["version"]}),
    );
    assert_eq!(fin["outcome"], "finalized", "{fin}");
    let hp3 = value(&fin["sheet"], "Combat", "Hit Points");
    let total: i64 = hp3["value"].as_str().unwrap().parse().unwrap();
    assert!((23..=32).contains(&total), "20 + roll + 2: {hp3}");
    assert!(hp3["detail"].as_str().unwrap().contains("Level 3: rolled"));

    // A draft parked at the ability-score step by the earlier build
    // resumes after re-pin, and the rolling method is now offered.
    let flagged = lv::character(&client, url, &parked);
    assert_eq!(flagged["state"], "flagged_draft", "{flagged}");
    let (_, resolved) = lv::post_json(
        &client,
        url,
        &format!("/api/characters/{parked}/version/repin"),
        json!({"version": flagged["version"]}),
    );
    assert_eq!(resolved["outcome"], "resolved", "{resolved}");
    let draft = lv::character(&client, url, &parked);
    assert_eq!(draft["state"], "draft", "{draft}");
    let method = lv::slot_view(&draft, "dnd5e.scores.method").expect("method card");
    assert!(method["options"]
        .as_array()
        .unwrap()
        .iter()
        .any(|o| o["id"] == "method.roll"));

    // verify: nothing broken, nothing diverged.
    drop(server);
    let (code, out) = TestServer::run_verify(dir.path(), &[]);
    assert_eq!(code, 0, "{out}");
}

/// Fill whatever the reopened level still asks for.
fn fill_revision(
    c: &reqwest::blocking::Client,
    s: &TestServer,
    id: &str,
    v: &mut Value,
    key: &str,
) {
    for n in 0.. {
        assert!(n < 12, "{id} keeps asking");
        let open = v["draft"]["projection"]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|s| s["slots"].as_array().unwrap())
            .find(|sl| sl["decision"].is_null() && sl["required"] == true)
            .cloned();
        let Some(slot) = open else { break };
        let decision = json!({"id": format!("{key}-{n}"), "slot": slot["id"],
            "selection": lv::first_selection(&slot), "source": "player"});
        let action = json!({"kind": "confirm", "decision": decision});
        rev::apply(c, s, id, v, &format!("{key}-op-{n}"), action);
    }
}

/// Where the last release kept these answers when a creation feat asked.
const EARLY_ANSWERS: [&str; 2] = ["pf2e.feats.proficiency-choice", "pf2e.skills.feat-lore"];

fn has_early_answer(b: &Value) -> bool {
    let log = b["log"].as_array().unwrap();
    log.iter()
        .any(|d| EARLY_ANSWERS.contains(&d["slot"].as_str().unwrap()))
}

/// The last release's characters, picks and all, move to today's rules and
/// carry on: renamed, corrected at their newest level, and levelled. What
/// today's rules would not have allowed is named, and blocks none of it.
#[test]
fn characters_of_the_last_release_move_on_with_their_picks() {
    let old = "pf2e-pc.0.4.0";
    let path = checks::workspace_root().join(format!("{COMPAT}/{old}/builds.json"));
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    // Every hand-made holder, and one ordinary build of each class.
    let mut cases: Vec<(String, Value, &str)> = saved["builds"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|b| {
            let name = b["name"].as_str().unwrap();
            let held = [
                ("untrained-improvisation", "Untrained Improvisation"),
                ("additional-lore", "Additional Lore"),
                ("skill-training", "Skill Training"),
                ("multilingual", "Multilingual"),
                ("canny-acumen", "Canny Acumen"),
            ];
            let expect = match held.iter().find(|(id, _)| name.contains(id)) {
                Some((_, feat)) => feat,
                None if name.ends_with("seed 0") => "",
                None => return None,
            };
            let answered = has_early_answer(b);
            let name = format!("{name}{}", if answered { " (answered)" } else { "" });
            Some((name, b.clone(), expect))
        })
        .collect();
    // The app itself never asked: the same holders without their answers.
    for (name, mut b, expect) in cases.clone() {
        if let Some(name) = name.strip_suffix(" (answered)") {
            let log = b["log"].as_array_mut().unwrap();
            log.retain(|d| !EARLY_ANSWERS.contains(&d["slot"].as_str().unwrap()));
            for (i, d) in log.iter_mut().enumerate() {
                d["order"] = json!(i);
            }
            cases.push((name.to_string(), b, expect));
        }
    }
    // An answer whose question is gone.
    let mut stray = cases
        .iter()
        .find(|(n, ..)| n == "class.fighter seed 0")
        .unwrap()
        .1
        .clone();
    let log = stray["log"].as_array_mut().unwrap();
    let mut extra = log[0].clone();
    extra["id"] = json!("stray");
    extra["slot"] = json!("pf2e.skills.heritage-choice");
    extra["selection"] = json!({"kind": "options", "value": ["skill.arcana"]});
    let end_of_creation = log
        .iter()
        .position(|d| d["slot"] == "pf2e.level.2.advance")
        .unwrap();
    log.insert(end_of_creation, extra);
    for (i, d) in log.iter_mut().enumerate() {
        d["order"] = json!(i);
    }
    cases.push(("an answer with no question".into(), stray, "Unused answer"));

    let dir = tempfile::tempdir().unwrap();
    checks::declare_campaign(dir.path(), "pf2e");
    std::fs::create_dir_all(dir.path().join("characters")).unwrap();
    let write = |id: &str, b: &Value, through: usize| {
        let doc = json!({"schema_version": 6, "id": id, "system": "pf2e", "rules_version": old,
            "state": "finalized", "current_step": "details", "draft_version": 1,
            "sheet": b["sheet"], "finalized_through": through, "log": b["log"]});
        let path = dir.path().join(format!("characters/{id}.json"));
        std::fs::write(path, serde_json::to_vec(&doc).unwrap()).unwrap();
    };
    for (i, (_, b, _)) in cases.iter().enumerate() {
        write(&format!("old-{i}"), b, b["log"].as_array().unwrap().len());
    }
    // One caught halfway through level 3.
    let mut half = cases[0].1.clone();
    let log = half["log"].as_array_mut().unwrap();
    let third = log
        .iter()
        .position(|d| d["slot"] == "pf2e.level.3.advance")
        .unwrap();
    log.truncate(third + 2);
    let picks = log.clone();
    let rs = ruleset_pf2e::embedded();
    let before: Vec<types::Decision> =
        serde_json::from_value(Value::from(log[..third].to_vec())).unwrap();
    half["sheet"] = json!(rs.engine().sheet(&before, &[]).unwrap());
    write("half", &half, third);

    let s = TestServer::spawn(dir.path());
    let c = reqwest::blocking::Client::new();
    let url = s.url.as_str();
    let resolve = |id: &str| -> Value {
        let view = lv::character(&c, url, id);
        let status = if view["state"] == "flagged_draft" {
            view["status"].clone()
        } else {
            view["version_status"].clone()
        };
        assert_eq!(status["status"], "older_known", "{id}: {view}");
        let kind = status["outcome"]["kind"].as_str().unwrap().to_string();
        let action = match kind.as_str() {
            "identical" => "repin",
            "divergent" => "accept",
            other => panic!("{id}: {other}: {status}"),
        };
        let path = format!("/api/characters/{id}/version/{action}");
        let (code, out) = lv::post_json(&c, url, &path, json!({"version": view["version"]}));
        assert_eq!((code, &out["outcome"]), (200, &json!("resolved")), "{out}");
        status
    };
    // Each case is its own character, so several can move on at once.
    let move_on = |i: usize, (name, b, expect): &(String, Value, &str)| {
        let id = format!("old-{i}");
        let status = resolve(&id);
        if !expect.is_empty() {
            let notices = status["outcome"]["notices"].to_string();
            let answered = name.ends_with("(answered)");
            assert_eq!(notices.contains(expect), !answered, "{name}: {status}");
        }
        let doc = lv::read_doc(dir.path(), &id);
        assert_eq!(doc["log"], b["log"], "{name}: a pick changed");

        let mut v = rev::view(&c, &s, &id);
        let rename = json!({"kind": "details",
            "changes": [rev::field("pf2e.details.name", "Moved On")]});
        rev::apply(&c, &s, &id, &mut v, "rename", rename);
        assert_eq!(v["baseline"]["name"], "Moved On", "{name}");

        let start = json!({"kind": "start", "level": 3});
        rev::apply(&c, &s, &id, &mut v, "start", start);
        fill_revision(&c, &s, &id, &mut v, &format!("{id}-fix"));
        assert_eq!(
            v["draft"]["projection"]["can_finalize"], true,
            "{name}: {}",
            v["draft"]["projection"]["checklist"]
        );
        let done = json!({"kind": "apply", "reason": "checked"});
        rev::apply(&c, &s, &id, &mut v, "apply", done);

        if name.contains("fighter") {
            let up = lv::complete_level(&c, url, &id);
            assert_eq!(up["next_level"], 5, "{name}: {up}");
        }
    };
    let numbered: Vec<_> = cases.iter().enumerate().collect();
    std::thread::scope(|scope| {
        for part in numbered.chunks(numbered.len().div_ceil(4)) {
            let move_on = &move_on;
            scope.spawn(move || part.iter().for_each(|(i, case)| move_on(*i, case)));
        }
    });

    resolve("half");
    let view = lv::character(&c, url, "half");
    assert_eq!(view["state"], "leveling", "{view}");
    assert_eq!(view["draft"]["log"].as_array().unwrap().len(), picks.len());
    for d in &picks {
        assert!(
            view["draft"]["log"].as_array().unwrap().contains(d),
            "{d} went missing"
        );
    }
    assert_eq!(lv::complete_level(&c, url, "half")["next_level"], 4);
}
