//! Finalized revision invariants, exercised through the same pure boundary
//! used by the server and WASM. Real-server cases accompany the routes.
use engine_core::revision;

#[test]
fn incomplete_creation_cannot_pass_full_build_validation() {
    let rs = ruleset_pf2e::embedded();
    assert!(revision::validate_levels(rs.as_ref(), &[], &Default::default(), &[]).is_err());
}

#[path = "revision_helpers.rs"]
mod rev;
use checks::TestServer;
use rev::*;
use serde_json::json;

#[test]
fn every_fixture_validates_at_each_level_and_reopening_preserves_exact_prefix() {
    for (system, name) in [
        ("pf2e", "sylvenne-3"),
        ("pf2e", "torvald"),
        ("pf2e", "elyse"),
        ("pf2e", "krivvy"),
        ("pf2e", "torvald-20"),
        ("dnd5e", "brannock-3"),
        ("dnd5e", "brannock-20"),
        ("dnd5e", "ysolde-3"),
    ] {
        let rs: std::sync::Arc<dyn engine_core::Ruleset> = if system == "pf2e" {
            ruleset_pf2e::embedded()
        } else {
            ruleset_dnd5e::embedded()
        };
        let log: Vec<types::Decision> = serde_json::from_str(
            &std::fs::read_to_string(
                checks::workspace_root().join(format!("checks/fixtures/{name}.log.json")),
            )
            .unwrap(),
        )
        .unwrap();
        revision::validate_levels(rs.as_ref(), &log, &Default::default(), &[])
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        for (i, (_, end)) in revision::stage_ranges(rs.as_ref(), &log).iter().enumerate() {
            let (cut, boundary) = revision::reopen(rs.as_ref(), &log, i as u32 + 1).unwrap();
            assert_eq!(cut, log[..*end]);
            assert!(boundary <= cut.len());
        }
        let mut bad = log.clone();
        bad.retain(|d| d.slot != rs.name_slot());
        for (i, d) in bad.iter_mut().enumerate() {
            d.order = i as u32;
        }
        assert!(
            revision::validate_levels(rs.as_ref(), &bad, &Default::default(), &[]).is_err(),
            "name hidden at final level: {name}"
        );
    }
}

#[test]
fn narrative_batch_is_atomic_validates_level_one_and_preserves_mechanics() {
    for (system, name) in [("pf2e", "elyse"), ("dnd5e", "brannock-3")] {
        let dir = tempfile::tempdir().unwrap();
        let id = fixture(dir.path(), system, name);
        let s = TestServer::spawn(dir.path());
        let c = reqwest::blocking::Client::new();
        let mut v = view(&c, &s, &id);
        let fields = v["narrative"].as_array().unwrap();
        let name_slot = fields.iter().find(|f| f["label"] == "Name").unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let before = lv::read_doc(dir.path(), &id);
        for changes in [
            json!([field(&name_slot, "")]),
            json!([
                field(&name_slot, "Corrected"),
                field("not.narrative", "anything")
            ]),
        ] {
            let (code, _) = post(
                &c,
                &s,
                &id,
                body(&v, "invalid", json!({"kind":"details","changes":changes})),
            );
            assert_eq!(code, 422);
            assert_eq!(lv::read_doc(dir.path(), &id), before);
        }
        let q = apply(
            &c,
            &s,
            &id,
            &mut v,
            "details-1",
            json!({"kind":"details","changes":[field(&name_slot,"Corrected")]}),
        );
        assert_eq!(v["baseline"]["name"], "Corrected");
        let after = lv::read_doc(dir.path(), &id);
        for d in before["log"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["slot"] != name_slot)
        {
            assert!(after["log"].as_array().unwrap().contains(d));
        }
        let (code, retry) = post(&c, &s, &id, q);
        assert_eq!(code, 200);
        assert_eq!(retry["outcome"], "already_applied");
        assert_eq!(history(&c, &s, &id)["entries"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn partial_work_keeps_baseline_and_terminal_receipts_survive_removed_decisions() {
    let dir = tempfile::tempdir().unwrap();
    let id = fixture(dir.path(), "dnd5e", "brannock-3");
    let s = TestServer::spawn(dir.path());
    let c = reqwest::blocking::Client::new();
    let mut v = view(&c, &s, &id);
    let baseline = v["baseline"].clone();
    let start = apply(
        &c,
        &s,
        &id,
        &mut v,
        "start",
        json!({"kind":"start","level":1}),
    );
    assert_eq!(v["current_level"], 1);
    assert_eq!(v["target_level"], 3);
    let confirm = apply(
        &c,
        &s,
        &id,
        &mut v,
        "new-name",
        json!({"kind":"confirm","decision":field("dnd5e.details.name","New Name")}),
    );
    let clear = apply(
        &c,
        &s,
        &id,
        &mut v,
        "clear-name",
        json!({"kind":"clear","slot":"dnd5e.details.name"}),
    );
    assert_eq!(lv::character(&c, &s.url, &id)["sheet"], baseline);
    let (code, _) = post(
        &c,
        &s,
        &id,
        body(&v, "premature", json!({"kind":"continue"})),
    );
    assert_eq!(code, 422);
    let (_, retry) = post(&c, &s, &id, confirm.clone());
    assert_eq!(retry["outcome"], "already_applied");
    assert!(!retry["view"]["draft"]["log"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["id"] == "new-name"));
    let cancel = apply(&c, &s, &id, &mut v, "cancel", json!({"kind":"cancel"}));
    assert!(v["session"].is_null());
    assert_eq!(v["baseline"], baseline);
    let d = detail(&c, &s, &id, 1);
    assert_eq!(d["summary"]["outcome"], "canceled");
    assert!(d["operations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|o| o["removed"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"] == "new-name")));
    apply(
        &c,
        &s,
        &id,
        &mut v,
        "start-again",
        json!({"kind":"start","level":3}),
    );
    for q in [start, confirm, clear, cancel] {
        let (_, r) = post(&c, &s, &id, q);
        assert_eq!(r["outcome"], "already_applied");
        assert_eq!(r["view"]["session"], "start-again");
    }
}

#[test]
fn full_rebuild_retains_level_and_applies_only_after_complete() {
    let dir = tempfile::tempdir().unwrap();
    let id = fixture(dir.path(), "dnd5e", "brannock-3");
    let s = TestServer::spawn(dir.path());
    let c = reqwest::blocking::Client::new();
    let original = lv::read_doc(dir.path(), &id);
    let mut v = view(&c, &s, &id);
    apply(
        &c,
        &s,
        &id,
        &mut v,
        "start",
        json!({"kind":"start","level":1}),
    );
    apply(
        &c,
        &s,
        &id,
        &mut v,
        "rename",
        json!({"kind":"confirm","decision":field("dnd5e.details.name","Rebuilt")}),
    );
    for level in 2..=3 {
        apply(
            &c,
            &s,
            &id,
            &mut v,
            &format!("continue-{level}"),
            json!({"kind":"continue"}),
        );
        for (i, d) in original["log"].as_array().unwrap().iter().enumerate() {
            let slot = d["slot"].as_str().unwrap();
            if v["draft"]["projection"]["steps"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|s| s["slots"].as_array().unwrap())
                .any(|s| s["id"] == slot && s["decision"].is_null())
            {
                apply(
                    &c,
                    &s,
                    &id,
                    &mut v,
                    &format!("pick-{level}-{i}"),
                    json!({"kind":"confirm","decision":d}),
                );
            }
        }
    }
    assert_eq!(v["current_level"], 3);
    let (code, _) = post(
        &c,
        &s,
        &id,
        body(&v, "blank-reason", json!({"kind":"apply","reason":" "})),
    );
    assert_eq!(code, 422);
    apply(
        &c,
        &s,
        &id,
        &mut v,
        "apply",
        json!({"kind":"apply","reason":"Correct the recorded name"}),
    );
    assert!(v["session"].is_null());
    assert_eq!(v["baseline"]["name"], "Rebuilt");
    assert_eq!(lv::read_doc(dir.path(), &id)["schema_version"], 8);
    assert_eq!(TestServer::run_verify(dir.path(), &[]).0, 0);
}

#[test]
fn recorded_dice_reuse_is_server_referenced_and_preserves_full_history() {
    let dir = tempfile::tempdir().unwrap();
    let id = fixture(dir.path(), "dnd5e", "ysolde-3");
    let s = TestServer::spawn_with_args(dir.path(), &["--dice-seed", "42"]);
    let c = reqwest::blocking::Client::new();
    let mut v = view(&c, &s, &id);
    apply(
        &c,
        &s,
        &id,
        &mut v,
        "start",
        json!({"kind":"start","level":2}),
    );
    let rolls = lv::get_json(&c, &s.url, &format!("/api/characters/{id}/edits/rolls"));
    let record = rolls["rolls"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| {
            v["draft"]["log"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["slot"] == r["choice"]["slot"] && d["selection"]["kind"] == "rolled")
                && r["choice"]["slot"].as_str().unwrap().contains("level-2")
        })
        .or_else(|| {
            rolls["rolls"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["choice"]["slot"].as_str().unwrap().contains("2"))
        })
        .expect("level-two recorded die");
    let slot = record["choice"]["slot"].clone();
    let selection = record["choice"]["selection"].clone();
    apply(
        &c,
        &s,
        &id,
        &mut v,
        "clear",
        json!({"kind":"clear","slot":slot}),
    );
    let (code, _) = post(
        &c,
        &s,
        &id,
        body(
            &v,
            "forge",
            json!({"kind":"reuse","slot":slot,"record":"invented"}),
        ),
    );
    assert_eq!(code, 422);
    apply(
        &c,
        &s,
        &id,
        &mut v,
        "reuse",
        json!({"kind":"reuse","slot":slot,"record":record["record"]}),
    );
    assert_eq!(
        v["draft"]["log"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["slot"] == slot)
            .unwrap()["selection"],
        selection
    );
    let roll = apply(
        &c,
        &s,
        &id,
        &mut v,
        "new-roll",
        json!({"kind":"roll","slot":slot}),
    );
    apply(&c, &s, &id, &mut v, "cancel", json!({"kind":"cancel"}));
    let (_, r) = post(&c, &s, &id, roll);
    assert_eq!(r["outcome"], "already_applied");
    let history = lv::read_doc(dir.path(), &id);
    assert!(history["revision_history"][0]["revision"]["operations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|o| o["action"] == "roll"));
}

#[test]
fn old_routes_stale_requests_and_reused_payloads_cannot_cross_revision() {
    let dir = tempfile::tempdir().unwrap();
    let id = fixture(dir.path(), "pf2e", "elyse");
    let s = TestServer::spawn(dir.path());
    let c = reqwest::blocking::Client::new();
    let mut v = view(&c, &s, &id);
    let start = apply(
        &c,
        &s,
        &id,
        &mut v,
        "start",
        json!({"kind":"start","level":1}),
    );
    let before = lv::read_doc(dir.path(), &id);
    for route in [
        "confirm",
        "amend",
        "clear",
        "step",
        "finalize",
        "level-up",
        "level-up/abandon",
        "fill-remaining",
        "version/repin",
        "version/accept",
        "version/keep-old",
        "version/resolve-errors",
    ] {
        let body = json!({"version":v["version"],"decision":field("pf2e.details.name","Bad"),"slot":"pf2e.details.name","step":"details","request_id":"bad"});
        let (code, _) = lv::post_json(&c, &s.url, &format!("/api/characters/{id}/{route}"), body);
        assert!(code >= 400, "{route} accepted");
        assert_eq!(lv::read_doc(dir.path(), &id), before, "{route}");
    }
    let mut bad = start;
    bad["action"]["level"] = json!(2);
    assert_eq!(post(&c, &s, &id, bad).0, 422);
    let stale =
        json!({"operation_id":"stale","version":1,"session":null,"action":{"kind":"cancel"}});
    assert_eq!(post(&c, &s, &id, stale).1["outcome"], "conflict");
    assert_eq!(lv::read_doc(dir.path(), &id), before);
}

#[test]
fn rules_update_preserves_incomplete_saved_views_and_allows_replay_free_cancel() {
    let dir = tempfile::tempdir().unwrap();
    let id = fixture(dir.path(), "dnd5e", "brannock-3");
    let c = reqwest::blocking::Client::new();
    let candidate;
    {
        let s = TestServer::spawn(dir.path());
        let mut v = view(&c, &s, &id);
        apply(
            &c,
            &s,
            &id,
            &mut v,
            "start",
            json!({"kind":"start","level":1}),
        );
        apply(
            &c,
            &s,
            &id,
            &mut v,
            "clear",
            json!({"kind":"clear","slot":"dnd5e.details.name"}),
        );
        candidate = v["candidate"].clone();
    }
    let mut doc = lv::read_doc(dir.path(), &id);
    doc["rules_version"] = json!("dnd5e-srd.0.1.0");
    doc["revision"]["rules_version"] = doc["rules_version"].clone();
    std::fs::write(
        dir.path().join(format!("characters/{id}.json")),
        serde_json::to_vec_pretty(&doc).unwrap(),
    )
    .unwrap();
    let s = TestServer::spawn(dir.path());
    let mut v = view(&c, &s, &id);
    assert!(v["blocked"].is_string());
    assert!(v["draft"].is_null());
    assert_eq!(v["candidate"], candidate);
    apply(&c, &s, &id, &mut v, "cancel", json!({"kind":"cancel"}));
    assert!(v["session"].is_null());
    assert_eq!(detail(&c, &s, &id, 1)["candidate"], candidate);
}

#[test]
fn clone_and_trash_preserve_the_right_state() {
    let dir = tempfile::tempdir().unwrap();
    let id = fixture(dir.path(), "pf2e", "torvald");
    let s = TestServer::spawn(dir.path());
    let c = reqwest::blocking::Client::new();
    let mut v = view(&c, &s, &id);
    let original = v["baseline"].clone();
    apply(
        &c,
        &s,
        &id,
        &mut v,
        "start",
        json!({"kind":"start","level":1}),
    );
    apply(
        &c,
        &s,
        &id,
        &mut v,
        "rename",
        json!({"kind":"confirm","decision":field("pf2e.details.name","Unapplied Name")}),
    );
    let (code, cloned) = lv::post_json(
        &c,
        &s.url,
        "/api/characters/clone",
        json!({"request_id":"copy","source_id":id,"name":"Copy"}),
    );
    assert_eq!(code, 200, "{cloned}");
    let clone_id = cloned["id"].as_str().unwrap();
    let copy = lv::read_doc(dir.path(), clone_id);
    assert!(copy["revision"].is_null());
    assert!(copy["revision_history"].is_null());
    assert_eq!(copy["cloned_from"], id);
    assert_eq!(copy["sheet"]["sections"], original["sections"]);
    let path = dir.path().join(format!("characters/{id}.json"));
    let before = std::fs::read(&path).unwrap();
    assert_eq!(
        c.delete(format!("{}/api/characters/{id}", s.url))
            .send()
            .unwrap()
            .status(),
        204
    );
    assert!(std::fs::read_dir(dir.path().join("trash"))
        .unwrap()
        .flatten()
        .any(|e| std::fs::read(e.path()).ok().as_ref() == Some(&before)));
}

#[path = "leveling_helpers.rs"]
pub(crate) mod leveling;

#[test]
fn history_pages_remain_bounded_and_stable_when_new_entries_arrive() {
    let dir = tempfile::tempdir().unwrap();
    let id = fixture(dir.path(), "pf2e", "torvald");
    let s = TestServer::spawn(dir.path());
    let c = reqwest::blocking::Client::new();
    let mut v = view(&c, &s, &id);
    apply(
        &c,
        &s,
        &id,
        &mut v,
        "start",
        json!({"kind":"start","level":1}),
    );
    for i in 0..51 {
        apply(
            &c,
            &s,
            &id,
            &mut v,
            &format!("rename-{i}"),
            json!({"kind":"confirm","decision":field("pf2e.details.name", &format!("Name {i}"))}),
        );
    }
    apply(&c, &s, &id, &mut v, "cancel", json!({"kind":"cancel"}));
    for i in 0..22 {
        apply(
            &c,
            &s,
            &id,
            &mut v,
            &format!("details-{i}"),
            json!({"kind":"details","changes":[field("pf2e.details.name",&format!("Published {i}"))]}),
        );
    }
    let first = history(&c, &s, &id);
    assert_eq!(first["entries"].as_array().unwrap().len(), 20);
    let cursor = first["next"].as_u64().unwrap();
    for entry in first["entries"].as_array().unwrap() {
        assert_eq!(entry.as_object().unwrap().len(), 5);
        for omitted in ["operations", "log", "revision", "baseline", "candidate"] {
            assert!(entry.get(omitted).is_none());
        }
    }
    apply(
        &c,
        &s,
        &id,
        &mut v,
        "newer",
        json!({"kind":"details","changes":[field("pf2e.details.name","Newer")]}),
    );
    let rest = lv::get_json(
        &c,
        &s.url,
        &format!("/api/characters/{id}/history?before={cursor}"),
    );
    assert_eq!(
        rest["entries"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| e["sequence"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        vec![3, 2, 1]
    );
    assert!(rest["next"].is_null());
    let ops = detail(&c, &s, &id, 1);
    assert_eq!(ops["operations"].as_array().unwrap().len(), 50);
    assert_eq!(ops["next"], 50);
    let tail = lv::get_json(
        &c,
        &s.url,
        &format!("/api/characters/{id}/history/1?offset=50"),
    );
    assert_eq!(tail["operations"].as_array().unwrap().len(), 3);
    assert_eq!(tail["operations"][0]["id"], "rename-49");
    assert!(tail["next"].is_null());
    for ordinary in [
        lv::character(&c, &s.url, &id),
        lv::get_json(&c, &s.url, "/api/roster"),
        view(&c, &s, &id),
    ] {
        let encoded = serde_json::to_string(&ordinary).unwrap();
        for omitted in [
            "revision_history",
            "baseline_log",
            "operations",
            "payload",
            "rename-49",
        ] {
            assert!(
                !encoded.contains(omitted),
                "archive escaped ordinary view: {omitted}"
            );
        }
    }
}

#[test]
fn corrupted_receipt_baseline_and_in_range_markers_are_detected() {
    let dir = tempfile::tempdir().unwrap();
    let id = fixture(dir.path(), "dnd5e", "brannock-3");
    let c = reqwest::blocking::Client::new();
    {
        let s = TestServer::spawn(dir.path());
        let mut v = view(&c, &s, &id);
        apply(
            &c,
            &s,
            &id,
            &mut v,
            "start",
            json!({"kind":"start","level":2}),
        );
    }
    let original = lv::read_doc(dir.path(), &id);
    for (pointer, value) in [
        ("/revision/operations/0/id", json!("different-id")),
        ("/revision/operations/0/action", json!("cancel")),
        ("/revision/baseline_sheet/name", json!("different baseline")),
        ("/revision/rules_version", json!("different-pin")),
        ("/revision/boundary", json!(0)),
        ("/revision/current_level", json!(1)),
        ("/revision/target_level", json!(2)),
    ] {
        let case = tempfile::tempdir().unwrap();
        fixture(case.path(), "dnd5e", "brannock-3");
        let mut doc = original.clone();
        *doc.pointer_mut(pointer).unwrap() = value;
        std::fs::write(
            case.path().join(format!("characters/{id}.json")),
            serde_json::to_vec_pretty(&doc).unwrap(),
        )
        .unwrap();
        assert_ne!(
            TestServer::run_verify(case.path(), &[]).0,
            0,
            "accepted {pointer}"
        );
    }
}

#[test]
fn native_revision_preview_matches_server_confirm_and_dependent_clear() {
    for (system, name, slot, option) in [
        ("pf2e", "sylvenne-3", "pf2e.ancestry", "ancestry.dwarf"),
        ("dnd5e", "brannock-3", "dnd5e.background", "background.sage"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let id = fixture(dir.path(), system, name);
        let s = TestServer::spawn(dir.path());
        let c = reqwest::blocking::Client::new();
        let mut v = view(&c, &s, &id);
        let rs: std::sync::Arc<dyn engine_core::Ruleset> = if system == "pf2e" {
            ruleset_pf2e::embedded()
        } else {
            ruleset_dnd5e::embedded()
        };
        apply(
            &c,
            &s,
            &id,
            &mut v,
            "start",
            json!({"kind":"start","level":1}),
        );
        let log: Vec<types::Decision> = serde_json::from_value(v["draft"]["log"].clone()).unwrap();
        let candidate = json!({"id":"parent-change","slot":slot,"selection":{"kind":"option","value":option},"source":"player"});
        let expected = revision::edit_preview(
            rs.as_ref(),
            &log,
            vec![serde_json::from_value(candidate.clone()).unwrap()],
            &[],
        )
        .unwrap();
        let clearing = rs
            .engine()
            .clear_preview(&log, &types::SlotId::new(slot))
            .unwrap();
        assert!(!clearing.cleared.is_empty());
        apply(
            &c,
            &s,
            &id,
            &mut v,
            "parent-change",
            json!({"kind":"confirm","decision":candidate}),
        );
        assert_eq!(
            v["draft"]["projection"],
            serde_json::to_value(expected).unwrap()
        );
        let changed: Vec<types::Decision> =
            serde_json::from_value(v["draft"]["log"].clone()).unwrap();
        let cleared = rs
            .engine()
            .clear(&changed, &types::SlotId::new(slot))
            .unwrap();
        apply(
            &c,
            &s,
            &id,
            &mut v,
            "clear-parent",
            json!({"kind":"clear","slot":slot}),
        );
        assert_eq!(v["draft"]["log"], serde_json::to_value(cleared).unwrap());
    }
}
