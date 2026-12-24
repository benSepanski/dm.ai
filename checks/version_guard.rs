//! The rules-data version guard (spec req 6): older-known pins are
//! detected at load and replayed against current data; every state change
//! is an explicit route; loading and refusals never write a byte.
//!
//! Fixtures fabricate a prior shipped version ("pf2e-pc.0.0.1-test") by
//! pinning files to it on disk and passing the server's hidden test-support
//! flag `--extra-known-versions` so the binary treats it as older-known.
//! Production never passes the flag; nothing here touches shipped data.

use checks::TestServer;
use serde_json::{json, Value};

const TEST_VERSION: &str = "pf2e-pc.0.0.1-test";
const UNRECOGNIZED_VERSION: &str = "pf2e-pc.9.9.9-unrecognized";

/// Write the extra-known-versions file and return the CLI args to use it.
fn extra_versions_file(dir: &std::path::Path) -> std::path::PathBuf {
    let path = dir.join("extra-known-versions.json");
    std::fs::write(
        &path,
        json!({ "pf2e": { "versions": { TEST_VERSION: [] } } }).to_string(),
    )
    .unwrap();
    path
}

fn dir_bytes(dir: &std::path::Path) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| {
            (
                e.file_name().to_string_lossy().to_string(),
                std::fs::read(e.path()).unwrap(),
            )
        })
        .collect();
    files.sort();
    files
}

/// Create a draft with a name and one ancestry decision against current
/// data; returns (character id, current rules version). The server is
/// killed before returning so the file can be doctored.
fn build_fixture(dir: &std::path::Path, name: &str) -> (String, String) {
    let client = reqwest::blocking::Client::new();
    let server = TestServer::spawn(dir);
    let draft: Value = client
        .post(format!("{}/api/characters", server.url))
        .json(&json!({ "name": name }))
        .send()
        .unwrap()
        .json()
        .unwrap();
    let id = draft["id"].as_str().unwrap().to_string();
    let current = draft["rules_version"].as_str().unwrap().to_string();
    let outcome: Value = client
        .post(format!("{}/api/characters/{id}/confirm", server.url))
        .json(&json!({ "version": 1, "decision": {
            "id": format!("{id}-fixture-ancestry"), "slot": "pf2e.ancestry",
            "selection": { "kind": "option", "value": "ancestry.goblin" },
            "source": "player"
        }}))
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(
        outcome["outcome"], "confirmed",
        "fixture confirm: {outcome}"
    );
    (id, current)
}

#[path = "leveling_helpers.rs"]
mod leveling;

/// Like [`build_fixture`], but a character that really was finished.
fn whole_fixture(dir: &std::path::Path, name: &str) -> (String, String) {
    let client = reqwest::blocking::Client::new();
    let server = TestServer::spawn(dir);
    let id = leveling::finalized_fighter(&client, &server.url, name);
    let current = read_doc(dir, &id)["rules_version"].as_str().unwrap().into();
    (id, current)
}

fn character_path(dir: &std::path::Path, id: &str) -> std::path::PathBuf {
    dir.join(format!("characters/{id}.json"))
}

fn edit_doc(dir: &std::path::Path, id: &str, edit: impl FnOnce(&mut Value)) {
    let path = character_path(dir, id);
    let mut doc: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    edit(&mut doc);
    std::fs::write(&path, serde_json::to_string_pretty(&doc).unwrap()).unwrap();
}

fn read_doc(dir: &std::path::Path, id: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(character_path(dir, id)).unwrap()).unwrap()
}

/// Pin the file to the fabricated prior version (and optionally finalize).
fn pin_to_test_version(dir: &std::path::Path, id: &str, finalize: bool) {
    edit_doc(dir, id, |doc| {
        doc["rules_version"] = Value::from(TEST_VERSION);
        if finalize {
            doc["state"] = Value::from("finalized");
            // A finalized file's stored sheet reflects its whole log.
            doc["finalized_through"] = Value::from(doc["log"].as_array().map_or(0, Vec::len));
        }
    });
}

fn post(client: &reqwest::blocking::Client, url: &str, body: Value) -> Value {
    client.post(url).json(&body).send().unwrap().json().unwrap()
}

#[test]
fn older_known_identical_flags_and_repins_only_via_explicit_action() {
    let dir = tempfile::tempdir().unwrap();
    let (id, current) = whole_fixture(dir.path(), "ident");
    pin_to_test_version(dir.path(), &id, true);
    let extra = extra_versions_file(dir.path());
    let client = reqwest::blocking::Client::new();
    let server = TestServer::spawn_with_args(
        dir.path(),
        &["--extra-known-versions", extra.to_str().unwrap()],
    );

    // Load computes the status; nothing is written.
    let before = dir_bytes(&dir.path().join("characters"));
    let roster: Value = client
        .get(format!("{}/api/roster", server.url))
        .send()
        .unwrap()
        .json()
        .unwrap();
    let entry = &roster["entries"][0];
    assert_eq!(entry["version"]["status"], "older_known");
    assert_eq!(entry["version"]["pinned"], TEST_VERSION);
    assert_eq!(entry["version"]["outcome"]["kind"], "identical");
    let view: Value = client
        .get(format!("{}/api/characters/{id}", server.url))
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(view["state"], "finalized");
    assert_eq!(view["version_status"]["outcome"]["kind"], "identical");
    assert_eq!(
        before,
        dir_bytes(&dir.path().join("characters")),
        "computing the version status must write nothing"
    );

    // Accept is the wrong action for an identical replay — typed refusal,
    // still nothing written.
    let refusal = post(
        &client,
        &format!("{}/api/characters/{id}/version/accept", server.url),
        json!({ "version": view["version"] }),
    );
    assert_eq!(refusal["outcome"], "refused");
    assert_eq!(
        before,
        dir_bytes(&dir.path().join("characters")),
        "a refused action must write nothing"
    );

    // The explicit re-pin writes once and records itself in the file.
    let resolved = post(
        &client,
        &format!("{}/api/characters/{id}/version/repin", server.url),
        json!({ "version": view["version"] }),
    );
    assert_eq!(resolved["outcome"], "resolved", "{resolved}");
    assert_eq!(resolved["character"]["version_status"]["status"], "current");
    let doc = read_doc(dir.path(), &id);
    assert_eq!(doc["rules_version"], current);
    let event = &doc["version_history"][0];
    assert_eq!(event["action"], "re_pin");
    assert_eq!(event["from"], TEST_VERSION);
    assert_eq!(event["to"], current);
    assert_eq!(event["note"], "identical replay");
}

#[test]
fn divergent_flags_with_values_and_accept_records_prior_values() {
    let dir = tempfile::tempdir().unwrap();
    let (id, current) = build_fixture(dir.path(), "Diver");
    // Divergence fixture: the stored sheet holds a value current data does
    // not derive (as if the record changed under the old pin).
    let mut old_value = String::new();
    let mut section = String::new();
    let mut label = String::new();
    edit_doc(dir.path(), &id, |doc| {
        doc["rules_version"] = Value::from(TEST_VERSION);
        doc["state"] = Value::from("finalized");
        section = doc["sheet"]["sections"][0]["title"]
            .as_str()
            .unwrap()
            .to_string();
        let entry = &mut doc["sheet"]["sections"][0]["entries"][0];
        label = entry["label"].as_str().unwrap().to_string();
        old_value = "999 (old derivation)".to_string();
        entry["value"] = Value::from(old_value.clone());
    });
    let extra = extra_versions_file(dir.path());
    let client = reqwest::blocking::Client::new();
    let server = TestServer::spawn_with_args(
        dir.path(),
        &["--extra-known-versions", extra.to_str().unwrap()],
    );

    let before = dir_bytes(&dir.path().join("characters"));
    let view: Value = client
        .get(format!("{}/api/characters/{id}", server.url))
        .send()
        .unwrap()
        .json()
        .unwrap();
    let outcome = &view["version_status"]["outcome"];
    assert_eq!(outcome["kind"], "divergent");
    let diffs = outcome["differences"].as_array().unwrap();
    let diff = diffs
        .iter()
        .find(|d| d["section"] == section.as_str() && d["label"] == label.as_str())
        .unwrap_or_else(|| panic!("flag must name the differing value: {diffs:?}"));
    assert_eq!(diff["old"], old_value);
    let new_value = diff["new"].as_str().unwrap().to_string();
    assert_ne!(new_value, old_value);
    assert_eq!(
        before,
        dir_bytes(&dir.path().join("characters")),
        "the stored sheet must stay untouched until an explicit accept"
    );

    // Re-pin is the wrong action for a divergent replay.
    let refusal = post(
        &client,
        &format!("{}/api/characters/{id}/version/repin", server.url),
        json!({ "version": view["version"] }),
    );
    assert_eq!(refusal["outcome"], "refused");

    // Accept: re-pins, stores the new sheet, records the prior values.
    let resolved = post(
        &client,
        &format!("{}/api/characters/{id}/version/accept", server.url),
        json!({ "version": view["version"] }),
    );
    assert_eq!(resolved["outcome"], "resolved", "{resolved}");
    assert_eq!(resolved["character"]["version_status"]["status"], "current");
    let doc = read_doc(dir.path(), &id);
    assert_eq!(doc["rules_version"], current);
    let event = &doc["version_history"][0];
    assert_eq!(event["action"], "accept");
    let recorded = event["superseded_values"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["label"] == label.as_str())
        .expect("accept must record the superseded value in the file");
    assert_eq!(recorded["old"], old_value);
    assert_eq!(recorded["new"], new_value);
    // The stored sheet now carries the accepted (replayed) value.
    let stored = doc["sheet"]["sections"][0]["entries"][0]["value"]
        .as_str()
        .unwrap();
    assert_eq!(stored, new_value);
}

#[test]
fn keep_old_is_recorded_and_suppresses_reflagging() {
    let dir = tempfile::tempdir().unwrap();
    let (id, current) = build_fixture(dir.path(), "Keeper");
    edit_doc(dir.path(), &id, |doc| {
        doc["rules_version"] = Value::from(TEST_VERSION);
        doc["state"] = Value::from("finalized");
        doc["sheet"]["sections"][0]["entries"][0]["value"] = Value::from("999 (old derivation)");
    });
    let extra = extra_versions_file(dir.path());
    let client = reqwest::blocking::Client::new();
    let server = TestServer::spawn_with_args(
        dir.path(),
        &["--extra-known-versions", extra.to_str().unwrap()],
    );

    let view: Value = client
        .get(format!("{}/api/characters/{id}", server.url))
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(view["version_status"]["status"], "older_known");
    let resolved = post(
        &client,
        &format!("{}/api/characters/{id}/version/keep-old", server.url),
        json!({ "version": view["version"] }),
    );
    assert_eq!(resolved["outcome"], "resolved", "{resolved}");
    let status = &resolved["character"]["version_status"];
    assert_eq!(status["status"], "kept_old");
    assert_eq!(status["pinned"], TEST_VERSION);
    assert_eq!(status["evaluated_against"], current);

    // Recorded in the file: the pin is unchanged, the decision is not.
    let doc = read_doc(dir.path(), &id);
    assert_eq!(doc["rules_version"], TEST_VERSION);
    assert_eq!(doc["keep_old"]["pinned"], TEST_VERSION);
    assert_eq!(doc["keep_old"]["evaluated_against"], current);
    assert_eq!(doc["version_history"][0]["action"], "keep_old");

    // A fresh load stays unflagged (suppressed until the version changes).
    drop(server);
    let server = TestServer::spawn_with_args(
        dir.path(),
        &["--extra-known-versions", extra.to_str().unwrap()],
    );
    let roster: Value = client
        .get(format!("{}/api/roster", server.url))
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(roster["entries"][0]["version"]["status"], "kept_old");
}

#[test]
fn replay_error_flags_name_the_decision_and_accept_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (id, _) = build_fixture(dir.path(), "Broken");
    edit_doc(dir.path(), &id, |doc| {
        doc["rules_version"] = Value::from(TEST_VERSION);
        doc["state"] = Value::from("finalized");
        // The ancestry decision names a record current data does not ship.
        let log = doc["log"].as_array_mut().unwrap();
        let ancestry = log
            .iter_mut()
            .find(|d| d["slot"] == "pf2e.ancestry")
            .expect("fixture has an ancestry decision");
        ancestry["selection"]["value"] = Value::from("ancestry.withdrawn-record");
    });
    let extra = extra_versions_file(dir.path());
    let client = reqwest::blocking::Client::new();
    let server = TestServer::spawn_with_args(
        dir.path(),
        &["--extra-known-versions", extra.to_str().unwrap()],
    );

    let before = dir_bytes(&dir.path().join("characters"));
    let view: Value = client
        .get(format!("{}/api/characters/{id}", server.url))
        .send()
        .unwrap()
        .json()
        .unwrap();
    let outcome = &view["version_status"]["outcome"];
    assert_eq!(outcome["kind"], "replay_error");
    assert_eq!(
        outcome["failing_decision"],
        format!("{id}-fixture-ancestry"),
        "the flag must name the failing decision"
    );
    assert_eq!(outcome["slot"], "pf2e.ancestry");

    // Accept is unavailable; the refusal names the failing decision.
    let refusal = post(
        &client,
        &format!("{}/api/characters/{id}/version/accept", server.url),
        json!({ "version": view["version"] }),
    );
    assert_eq!(refusal["outcome"], "refused");
    assert!(refusal["message"]
        .as_str()
        .unwrap()
        .contains(&format!("{id}-fixture-ancestry")));
    assert_eq!(
        before,
        dir_bytes(&dir.path().join("characters")),
        "flagging and refusing must write nothing"
    );

    // Keep-old remains available for the finalized character.
    let resolved = post(
        &client,
        &format!("{}/api/characters/{id}/version/keep-old", server.url),
        json!({ "version": view["version"] }),
    );
    assert_eq!(resolved["outcome"], "resolved", "{resolved}");
    assert_eq!(
        resolved["character"]["version_status"]["status"],
        "kept_old"
    );
}

#[test]
fn wizard_writes_on_a_flagged_draft_are_rejected_with_the_flag() {
    let dir = tempfile::tempdir().unwrap();
    let (id, _) = build_fixture(dir.path(), "Stalled");
    pin_to_test_version(dir.path(), &id, false);
    let extra = extra_versions_file(dir.path());
    let client = reqwest::blocking::Client::new();
    let server = TestServer::spawn_with_args(
        dir.path(),
        &["--extra-known-versions", extra.to_str().unwrap()],
    );

    // The draft opens blocked: no projection, stored sheet plus the flag.
    let view: Value = client
        .get(format!("{}/api/characters/{id}", server.url))
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(view["state"], "flagged_draft");
    assert_eq!(view["status"]["status"], "older_known");
    let version = view["version"].as_u64().unwrap();

    let before = dir_bytes(&dir.path().join("characters"));
    // Every wizard write is refused with the flag attached (409).
    let confirm = client
        .post(format!("{}/api/characters/{id}/confirm", server.url))
        .json(&json!({ "version": version, "decision": {
            "id": "vg-blocked", "slot": "pf2e.background",
            "selection": { "kind": "option", "value": "background.warrior" },
            "source": "player"
        }}))
        .send()
        .unwrap();
    assert_eq!(confirm.status().as_u16(), 409);
    let body: Value = confirm.json().unwrap();
    assert_eq!(body["status"]["status"], "older_known");
    let step = client
        .post(format!("{}/api/characters/{id}/step", server.url))
        .json(&json!({ "version": version, "step": "ancestry" }))
        .send()
        .unwrap();
    assert_eq!(step.status().as_u16(), 409);
    let finalize = client
        .post(format!("{}/api/characters/{id}/finalize", server.url))
        .json(&json!({ "version": version }))
        .send()
        .unwrap();
    assert_eq!(finalize.status().as_u16(), 409);
    assert_eq!(
        before,
        dir_bytes(&dir.path().join("characters")),
        "rejected wizard writes must append nothing"
    );

    // Resolution (identical replay: re-pin) unblocks the wizard.
    let resolved = post(
        &client,
        &format!("{}/api/characters/{id}/version/repin", server.url),
        json!({ "version": version }),
    );
    assert_eq!(resolved["outcome"], "resolved", "{resolved}");
    assert_eq!(resolved["character"]["state"], "draft");
    let new_version = resolved["character"]["version"].as_u64().unwrap();
    let confirm: Value = client
        .post(format!("{}/api/characters/{id}/confirm", server.url))
        .json(&json!({ "version": new_version, "decision": {
            "id": "vg-unblocked", "slot": "pf2e.background",
            "selection": { "kind": "option", "value": "background.warrior" },
            "source": "player"
        }}))
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(confirm["outcome"], "confirmed", "{confirm}");
}

#[test]
fn draft_replay_error_resolves_by_reopening_the_failing_cascade() {
    let dir = tempfile::tempdir().unwrap();
    let (id, current) = build_fixture(dir.path(), "Reopen");
    edit_doc(dir.path(), &id, |doc| {
        doc["rules_version"] = Value::from(TEST_VERSION);
        let log = doc["log"].as_array_mut().unwrap();
        let ancestry = log
            .iter_mut()
            .find(|d| d["slot"] == "pf2e.ancestry")
            .unwrap();
        ancestry["selection"]["value"] = Value::from("ancestry.withdrawn-record");
    });
    let extra = extra_versions_file(dir.path());
    let client = reqwest::blocking::Client::new();
    let server = TestServer::spawn_with_args(
        dir.path(),
        &["--extra-known-versions", extra.to_str().unwrap()],
    );

    // The flag lists exactly what resolving would reopen.
    let view: Value = client
        .get(format!("{}/api/characters/{id}", server.url))
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(view["state"], "flagged_draft");
    let outcome = &view["status"]["outcome"];
    assert_eq!(outcome["kind"], "replay_error");
    let would_reopen = outcome["would_reopen"].as_array().unwrap();
    assert!(
        would_reopen.iter().any(|c| c["slot"] == "pf2e.ancestry"),
        "the flag must list the reopened slots: {would_reopen:?}"
    );

    // Accept is refused; resolve-errors clears the cascade, re-pins, and
    // records the cleared decisions verbatim.
    let refusal = post(
        &client,
        &format!("{}/api/characters/{id}/version/accept", server.url),
        json!({ "version": view["version"] }),
    );
    assert_eq!(refusal["outcome"], "refused");
    let resolved = post(
        &client,
        &format!("{}/api/characters/{id}/version/resolve-errors", server.url),
        json!({ "version": view["version"] }),
    );
    assert_eq!(resolved["outcome"], "resolved", "{resolved}");
    let character = &resolved["character"];
    assert_eq!(character["state"], "draft");
    assert_eq!(character["version_status"]["status"], "current");
    // The name decision survived; the broken ancestry decision is gone and
    // its slot is open again on the checklist.
    let doc = read_doc(dir.path(), &id);
    assert_eq!(doc["rules_version"], current);
    assert!(doc["log"]
        .as_array()
        .unwrap()
        .iter()
        .all(|d| d["slot"] != "pf2e.ancestry"));
    let event = &doc["version_history"][0];
    assert_eq!(event["action"], "resolve_replay_error");
    assert!(event["cleared_decisions"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["slot"] == "pf2e.ancestry"
            && d["selection"]["value"] == "ancestry.withdrawn-record"));
}

#[test]
fn stale_resolution_requests_conflict() {
    let dir = tempfile::tempdir().unwrap();
    let (id, _) = build_fixture(dir.path(), "Stale");
    pin_to_test_version(dir.path(), &id, true);
    let extra = extra_versions_file(dir.path());
    let client = reqwest::blocking::Client::new();
    let server = TestServer::spawn_with_args(
        dir.path(),
        &["--extra-known-versions", extra.to_str().unwrap()],
    );
    let outcome = post(
        &client,
        &format!("{}/api/characters/{id}/version/repin", server.url),
        json!({ "version": 999 }),
    );
    assert_eq!(outcome["outcome"], "conflict");
}

#[test]
fn verify_distinguishes_older_known_from_unknown() {
    let dir = tempfile::tempdir().unwrap();
    let (ident_id, _) = whole_fixture(dir.path(), "verify-ident");
    pin_to_test_version(dir.path(), &ident_id, true);
    let extra = extra_versions_file(dir.path());
    let args = ["--extra-known-versions", extra.to_str().unwrap()];

    // Older-known + identical alone must not fail verify.
    let (code, out) = TestServer::run_verify(dir.path(), &args);
    assert!(
        out.contains("OLD-IDENT") && out.contains(TEST_VERSION),
        "verify must name the older known pin: {out}"
    );
    assert_eq!(
        code, 0,
        "older-known + identical must not fail verify: {out}"
    );

    // An unknown pin is distinguished and fails.
    edit_doc(dir.path(), &ident_id, |doc| {
        doc["rules_version"] = Value::from(UNRECOGNIZED_VERSION);
    });
    let (code, out) = TestServer::run_verify(dir.path(), &args);
    assert_eq!(code, 1);
    assert!(
        out.contains("UNKNOWN") && out.contains("replay impossible"),
        "unknown version must say replay is impossible: {out}"
    );
    assert!(!out.contains("OLD-IDENT"), "{out}");

    // Older-known + divergent reports the values and fails.
    edit_doc(dir.path(), &ident_id, |doc| {
        doc["rules_version"] = Value::from(TEST_VERSION);
        doc["sheet"]["sections"][0]["entries"][0]["value"] = Value::from("999 (old derivation)");
    });
    let (code, out) = TestServer::run_verify(dir.path(), &args);
    assert_eq!(code, 1);
    assert!(
        out.contains("OLD-DIVER") && out.contains("999 (old derivation)"),
        "divergent replay must report per-value diffs: {out}"
    );

    // Older-known + replay-error names the failing decision and fails.
    let broken = read_doc(dir.path(), &ident_id)["log"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["slot"] == "pf2e.ancestry")
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    edit_doc(dir.path(), &ident_id, |doc| {
        doc["sheet"]["sections"][0]["entries"][0]["value"] = Value::from("999 (old derivation)");
        let log = doc["log"].as_array_mut().unwrap();
        let ancestry = log
            .iter_mut()
            .find(|d| d["slot"] == "pf2e.ancestry")
            .unwrap();
        ancestry["selection"]["value"] = Value::from("ancestry.withdrawn-record");
    });
    let (code, out) = TestServer::run_verify(dir.path(), &args);
    assert_eq!(code, 1);
    assert!(
        out.contains("OLD-BROKE") && out.contains(&broken),
        "replay error must name the failing decision: {out}"
    );
}

// ---- level-up under the version guard (level-up architecture) ----

/// A leveling file pinned to an older known version flags on load,
/// byte-identical; start / tail confirms / finalize-pending on a flagged
/// character return 409 with the flag and write nothing; abandon succeeds
/// on a flagged character and the guard re-judges the prefix; re-pin over
/// a pending tail moves only the pin (never marker or log) and preserves
/// the prefix invariant; a character on a pre-slice pin (kept old) cannot
/// level — the refusal carries the flag.
#[test]
fn leveling_is_a_wizard_write_under_the_version_guard() {
    let dir = tempfile::tempdir().unwrap();
    let client = reqwest::blocking::Client::new();
    let (id, current) = {
        let server = TestServer::spawn(dir.path());
        let id = leveling::finalized_fighter(&client, &server.url, "guard-lvl");
        let pending = leveling::start_level(&client, &server.url, &id);
        let feat = leveling::slot_view(&pending, "pf2e.level.2.class-feat").unwrap();
        let option = feat["options"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["available"] == true)
            .unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
        let c = leveling::confirm_option(
            &client,
            &server.url,
            &id,
            pending["version"].as_u64().unwrap(),
            "g-cf",
            "pf2e.level.2.class-feat",
            &option,
        );
        assert_eq!(c["outcome"], "confirmed", "{c}");
        let current = pending["rules_version"].as_str().unwrap().to_string();
        (id, current)
    };
    // Pin the leveling file to the fabricated prior version (its log
    // replays identically under current data).
    edit_doc(dir.path(), &id, |doc| {
        doc["rules_version"] = Value::from(TEST_VERSION);
    });
    let extra = extra_versions_file(dir.path());
    let server = TestServer::spawn_with_args(
        dir.path(),
        &["--extra-known-versions", extra.to_str().unwrap()],
    );
    let url = server.url.as_str();
    let before = dir_bytes(&dir.path().join("characters"));

    // Load: flagged, byte-identical; the view is the finalized sheet (a
    // flagged pin never projects the pending tail).
    let roster: Value = client
        .get(format!("{url}/api/roster"))
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert_eq!(roster["entries"][0]["version"]["status"], "older_known");
    let view = leveling::character(&client, url, &id);
    assert_eq!(view["state"], "finalized", "{view}");
    assert_eq!(view["version_status"]["status"], "older_known");
    assert!(view["next_level"].is_null(), "no level-up while flagged");
    assert_eq!(
        before,
        dir_bytes(&dir.path().join("characters")),
        "load wrote nothing"
    );
    let version = view["version"].as_u64().unwrap();

    // Start, a tail confirm, finalize-pending: all 409 with the flag.
    let (status, body) = leveling::post_json(
        &client,
        url,
        &format!("/api/characters/{id}/level-up"),
        json!({"version": version}),
    );
    assert_eq!(status, 409, "{body}");
    assert_eq!(body["status"]["status"], "older_known");
    let c = leveling::confirm_option(
        &client,
        url,
        &id,
        version,
        "flag-cf",
        "pf2e.level.2.skill-feat",
        "feat.skill.additional-lore",
    );
    assert!(
        c["outcome"].is_null(),
        "a tail confirm on a flagged character is refused: {c}"
    );
    let (status, body) = leveling::post_json(
        &client,
        url,
        &format!("/api/characters/{id}/finalize"),
        json!({"version": version}),
    );
    assert_eq!(status, 409, "{body}");
    assert_eq!(
        before,
        dir_bytes(&dir.path().join("characters")),
        "refusals wrote nothing"
    );

    // Re-pin over the pending tail: pin moves, marker and log do not, the
    // prefix invariant holds, and the tail resumes.
    let before_doc = read_doc(dir.path(), &id);
    let resolved = post(
        &client,
        &format!("{url}/api/characters/{id}/version/repin"),
        json!({ "version": version }),
    );
    assert_eq!(resolved["outcome"], "resolved", "{resolved}");
    let after_doc = read_doc(dir.path(), &id);
    assert_eq!(after_doc["rules_version"], current);
    assert_eq!(
        after_doc["finalized_through"],
        before_doc["finalized_through"]
    );
    assert_eq!(after_doc["log"], before_doc["log"]);
    assert_eq!(after_doc["sheet"], before_doc["sheet"]);
    let view = leveling::character(&client, url, &id);
    assert_eq!(
        view["state"], "leveling",
        "the tail resumes once the pin is current"
    );

    // Abandon on a flagged character always succeeds (the exit): re-pin
    // the file back to the old version, abandon, and the guard judges the
    // prefix alone afterwards.
    drop(server);
    edit_doc(dir.path(), &id, |doc| {
        doc["rules_version"] = Value::from(TEST_VERSION);
    });
    let server = TestServer::spawn_with_args(
        dir.path(),
        &["--extra-known-versions", extra.to_str().unwrap()],
    );
    let url = server.url.as_str();
    let view = leveling::character(&client, url, &id);
    let (status, body) = leveling::post_json(
        &client,
        url,
        &format!("/api/characters/{id}/level-up/abandon"),
        json!({"version": view["version"]}),
    );
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["outcome"], "abandoned");
    let doc = read_doc(dir.path(), &id);
    assert_eq!(
        doc["finalized_through"].as_u64().unwrap() as usize,
        doc["log"].as_array().unwrap().len()
    );
    assert_eq!(
        doc["version_history"].as_array().map(Vec::len).unwrap_or(0),
        1,
        "abandon recorded no version event"
    );
    let view = leveling::character(&client, url, &id);
    assert_eq!(
        view["version_status"]["status"], "older_known",
        "the guard judges the prefix"
    );

    // Keep-old: the character stays on its old pin and cannot level.
    let kept = post(
        &client,
        &format!("{url}/api/characters/{id}/version/keep-old"),
        json!({ "version": view["version"] }),
    );
    assert_eq!(kept["outcome"], "resolved", "{kept}");
    let view = leveling::character(&client, url, &id);
    assert_eq!(view["version_status"]["status"], "kept_old");
    assert!(view["next_level"].is_null());
    let (status, body) = leveling::post_json(
        &client,
        url,
        &format!("/api/characters/{id}/level-up"),
        json!({"version": view["version"]}),
    );
    assert_eq!(status, 409, "{body}");
    assert_eq!(body["status"]["status"], "kept_old");
    let (code, output) = TestServer::run_verify(
        dir.path(),
        &["--extra-known-versions", extra.to_str().unwrap()],
    );
    assert_eq!(code, 0, "{output}");
}

// ---- chargen-dnd: known versions are per ruleset ----

/// A 5.5e campaign's guard never names a PF2e version and vice versa: the
/// current version a character is judged against is its own game's, a
/// fabricated prior version listed only under the other game's key in the
/// extras file is NOT older-known here, and an extras key naming an
/// unshipped system is a startup error.
#[test]
fn known_versions_are_per_ruleset() {
    let client = reqwest::blocking::Client::new();
    let dir = tempfile::tempdir().unwrap();
    checks::declare_campaign(dir.path(), "dnd5e");
    let extra = dir.path().join("extra-known-versions.json");
    // The fabricated version lives under the PF2e key only.
    std::fs::write(
        &extra,
        json!({ "pf2e": { "versions": { "dnd5e-srd.0.0.1-test": [] } } }).to_string(),
    )
    .unwrap();
    let id;
    let current;
    {
        let server = TestServer::spawn_with_args(
            dir.path(),
            &["--extra-known-versions", extra.to_str().unwrap()],
        );
        let draft: Value = client
            .post(format!("{}/api/characters", server.url))
            .json(&json!({ "name": "Brannock" }))
            .send()
            .unwrap()
            .json()
            .unwrap();
        id = draft["id"].as_str().unwrap().to_string();
        current = draft["rules_version"].as_str().unwrap().to_string();
        assert!(
            current.starts_with("dnd5e-"),
            "a 5.5e character pins a 5.5e version, got {current}"
        );
    }
    edit_doc(dir.path(), &id, |doc| {
        doc["rules_version"] = Value::from("dnd5e-srd.0.0.1-test");
    });
    {
        let server = TestServer::spawn_with_args(
            dir.path(),
            &["--extra-known-versions", extra.to_str().unwrap()],
        );
        let roster: Value = client
            .get(format!("{}/api/roster", server.url))
            .send()
            .unwrap()
            .json()
            .unwrap();
        let entry = &roster["entries"][0];
        assert_eq!(
            entry["version"]["status"], "unknown",
            "a version listed only under another game's key is not older-known here: {entry}"
        );
        assert_eq!(entry["version"]["current"], current.as_str());
    }
    // Under its own key the same version IS older-known.
    std::fs::write(
        &extra,
        json!({ "dnd5e": { "versions": { "dnd5e-srd.0.0.1-test": [] } } }).to_string(),
    )
    .unwrap();
    {
        let server = TestServer::spawn_with_args(
            dir.path(),
            &["--extra-known-versions", extra.to_str().unwrap()],
        );
        let roster: Value = client
            .get(format!("{}/api/roster", server.url))
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert_eq!(roster["entries"][0]["version"]["status"], "older_known");
    }
    // An extras key naming an unshipped system refuses to start.
    std::fs::write(
        &extra,
        json!({ "nonesuch": { "versions": { "nonesuch-x.0.0.1": [] } } }).to_string(),
    )
    .unwrap();
    let output = std::process::Command::new(checks::server_binary())
        .args(["--data-dir"])
        .arg(dir.path())
        .args(["--port", "0", "--extra-known-versions"])
        .arg(&extra)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("nonesuch"),
        "names the offending key"
    );
}

// ---- DM abilities under the version guard ----

#[path = "ability_helpers.rs"]
mod ability_checks;
#[path = "revision_helpers.rs"]
mod revision_checks;

/// A finished character holding abilities, with the server stopped.
fn with_ability(dir: &std::path::Path, hero: &str, ability: &types::DmAbility) -> String {
    let id = revision_checks::fixture(dir, "pf2e", hero);
    let c = reqwest::blocking::Client::new();
    let s = TestServer::spawn(dir);
    let rs = ability_checks::ruleset("pf2e");
    ability_checks::save(
        &c,
        &s,
        &rs,
        &id,
        "op",
        ability_checks::add(ability, "Earned"),
    );
    id
}

fn flagged_server(dir: &std::path::Path) -> TestServer {
    let extra = extra_versions_file(dir);
    TestServer::spawn_with_args(dir, &["--extra-known-versions", extra.to_str().unwrap()])
}

/// The replay includes abilities, so an unchanged character is identical;
/// wording alone never flags; and every resolution keeps the list.
#[test]
fn version_resolutions_include_and_preserve_abilities() {
    use ability_checks as a;
    let c = reqwest::blocking::Client::new();
    let ways = [("repin", false), ("accept", true), ("keep-old", true)];
    let cases = ["torvald", "torvald-20"]
        .iter()
        .flat_map(|hero| ways.map(|(action, diverge)| (*hero, action, diverge)));
    for (hero, action, diverge) in cases {
        let dir = tempfile::tempdir().unwrap();
        let id = with_ability(dir.path(), hero, &a::always("Boon", "attr.str", 2));
        pin_to_test_version(dir.path(), &id, true);
        edit_doc(dir.path(), &id, |doc| {
            let entries = &mut doc["sheet"]["sections"][0]["entries"];
            if diverge {
                entries[1]["value"] = Value::from("+9");
            } else {
                entries[1]["detail"] = Value::from("worded differently");
            }
        });
        let before = read_doc(dir.path(), &id);
        let s = flagged_server(dir.path());
        // Unresolved: readable, not changeable.
        let menu = a::menu(&c, &s, &id);
        assert_eq!(menu["abilities"][0]["reason"], "Earned");
        assert!(menu["blocked"].as_str().unwrap().contains("rules"));
        let q = json!({"operation_id":"no","version":menu["version"],"seen":[],
            "action":{"kind":"remove","id":"op","change_reason":"r"}});
        assert_eq!(a::post(&c, &s, &id, &q).0, 422);

        let view = leveling::character(&c, &s.url, &id);
        let kind = &view["version_status"]["outcome"]["kind"];
        assert_eq!(
            kind,
            if diverge { "divergent" } else { "identical" },
            "{view}"
        );
        let resolved = post(
            &c,
            &format!("{}/api/characters/{id}/version/{action}", s.url),
            json!({"version": view["version"]}),
        );
        assert_eq!(resolved["outcome"], "resolved", "{action}: {resolved}");
        let after = read_doc(dir.path(), &id);
        assert_eq!(after["abilities"], before["abilities"], "{action}");
        assert_eq!(
            after["revision_history"], before["revision_history"],
            "{action}"
        );
        // A kept-old character still cannot change: that would replace the
        // very sheet that was kept. Its clone carries the abilities too.
        let blocked = !a::menu(&c, &s, &id)["blocked"].is_null();
        assert_eq!(blocked, action == "keep-old", "{action}");
        let clone = post(
            &c,
            &format!("{}/api/characters/clone", s.url),
            json!({"request_id": format!("c-{action}"), "source_id": id, "name": "Twin"}),
        );
        let twin = read_doc(dir.path(), clone["id"].as_str().unwrap());
        assert_eq!(twin["abilities"], before["abilities"], "{action}");
        if action == "keep-old" {
            assert_eq!(twin["sheet"]["sections"], before["sheet"]["sections"]);
        } else {
            let (code, out) = TestServer::run_verify(dir.path(), &[]);
            assert_eq!(code, 0, "{action}: {out}");
        }
    }
}

/// Granted content can vanish in a rules update without moving a single
/// number. The sheet's claim still changed, so it is a difference to
/// review; and it never blocks opening or resolving the character.
#[test]
fn a_grant_that_stops_being_calculated_is_a_rules_difference() {
    use ability_checks as a;
    let dir = tempfile::tempdir().unwrap();
    // A text-only feat: granting it moves no value.
    let id = with_ability(
        dir.path(),
        "torvald",
        &a::granting("Gift", &["feat.class.fighter.double-slice"]),
    );
    pin_to_test_version(dir.path(), &id, true);
    edit_doc(dir.path(), &id, |doc| {
        doc["abilities"][0]["ability"]["grants"][0]["content"] = Value::from("feat.withdrawn");
    });
    let c = reqwest::blocking::Client::new();
    let s = flagged_server(dir.path());
    let view = leveling::character(&c, &s.url, &id);
    let differences = view["version_status"]["outcome"]["differences"]
        .as_array()
        .unwrap_or_else(|| panic!("{view}"));
    assert_eq!(differences.len(), 1, "{view}");
    assert_eq!(differences[0]["section"], types::ABILITY_SECTION);
    assert_eq!(differences[0]["new"], "Double Slice (no longer calculated)");
    let resolved = post(
        &c,
        &format!("{}/api/characters/{id}/version/accept", s.url),
        json!({"version": view["version"]}),
    );
    assert_eq!(resolved["outcome"], "resolved", "{resolved}");
    // Resolved, the DM can still edit an ability around the lost content.
    let menu = a::menu(&c, &s, &id);
    assert!(menu["blocked"].is_null());
    let mut kept = a::granting("Gift, renamed", &["feat.withdrawn"]);
    kept.grants[0].name = "Double Slice".into();
    let mut q = a::request(
        &a::ruleset("pf2e"),
        &menu,
        "edit",
        json!({"kind":"edit","id":"op","ability":a::input(&kept,"Earned"),"change_reason":"r"}),
    );
    let (_, corrected) = a::post(&c, &s, &id, &q);
    if corrected["outcome"] == "preview_changed" {
        // The helper cannot know the stored name; the menu page does.
        q["seen"] = corrected["differences"].clone();
        assert_eq!(a::post(&c, &s, &id, &q).1["outcome"], "saved");
    }
    assert_eq!(
        read_doc(dir.path(), &id)["abilities"][0]["ability"]["grants"][0]["name"],
        "Double Slice"
    );
}
