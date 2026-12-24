//! Crash safety: SIGKILL the real server binary at arbitrary moments during
//! a storm of confirms and clears, restart on the same data directory, and
//! assert every file still loads and no acknowledged operation was lost.
//!
//! The durable state after a kill must be exactly the last acknowledged
//! state, or that state plus the single in-flight operation (a write that
//! committed before the response made it back) — never less, never torn.

use checks::TestServer;
use serde_json::{json, Value};

#[path = "leveling_helpers.rs"]
pub(crate) mod leveling;

/// Deterministic pseudo-randomness (no rand dependency, reproducible runs).
struct Lcg(u64);
impl Lcg {
    fn next(&mut self, bound: u64) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) % bound
    }
}

/// How long a live server may take to answer. Generous because a shared CI
/// runner can stall fsync for seconds; a killed server drops its connection
/// at once, so this never delays the crash itself. A real hang still fails.
const REPLY_LIMIT: std::time::Duration = std::time::Duration::from_secs(10);

/// The decision IDs currently occupying slots, per the server's projection.
fn decision_ids(draft: &Value) -> Vec<String> {
    let mut ids: Vec<String> = draft["projection"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|s| s["slots"].as_array().unwrap())
        .filter_map(|slot| slot["decision"]["id"].as_str().map(str::to_string))
        .collect();
    ids.sort();
    ids
}

/// What the storm thread learned before the server died under it.
struct StormReport {
    seq: u64,
    acked_version: u64,
    acked_ids: Vec<String>,
    /// The operation whose response never arrived — it may or may not have
    /// committed before the kill.
    in_flight: InFlight,
}

#[derive(Debug)]
enum InFlight {
    None,
    /// A confirm of this decision ID on the free-boosts slot.
    Confirm(String),
    /// A clear of the free-boosts slot.
    Clear,
}

/// A quick-build cycle under SIGKILL: the expansion is one engine
/// transaction and one durable write, so after a kill the character file
/// contains either none or ALL of what the planner committed — never a
/// torn half-expansion. A re-tap with the same request ID then returns the
/// saved (or freshly rebuilt) result and appends nothing beyond it.
#[test]
fn quick_build_under_sigkill_is_none_or_all() {
    let dir = tempfile::tempdir().unwrap();
    let client = reqwest::blocking::Client::builder()
        .timeout(REPLY_LIMIT)
        .build()
        .unwrap();

    for (cycle, delay_ms) in [0u64, 2, 5, 12].into_iter().enumerate() {
        let request_id = format!("qb-crash-{cycle}");
        let mut server = TestServer::spawn(dir.path());
        let fire = std::thread::spawn({
            let client = client.clone();
            let url = format!("{}/api/characters/quick-build", server.url);
            let request_id = request_id.clone();
            move || {
                let _ = client
                    .post(&url)
                    .json(&json!({ "request_id": request_id, "name": null }))
                    .send();
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        server.kill(); // SIGKILL, possibly mid-expansion or mid-write
        fire.join().unwrap();

        // Restart: no torn files; if the quick-build character exists it
        // holds the complete expansion (the fighter build fully completes,
        // so "all of what the planner committed" means review-ready).
        let server = TestServer::spawn(dir.path());
        let roster: Value = client
            .get(format!("{}/api/roster", server.url))
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert!(
            roster["problems"].as_array().unwrap().is_empty(),
            "no torn or corrupt files after a quick-build kill: {:?}",
            roster["problems"]
        );
        let id = format!("c-qb-{request_id}");
        let committed = roster["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["id"] == id.as_str());
        if committed {
            let view: Value = client
                .get(format!("{}/api/characters/{id}", server.url))
                .send()
                .unwrap()
                .json()
                .unwrap();
            assert_eq!(view["state"], "draft");
            assert!(
                view["projection"]["can_finalize"].as_bool().unwrap(),
                "a committed quick build is all-or-nothing: the file must \
                 hold the complete expansion"
            );
        }

        // Re-tap after the crash: same request ID, saved (or rebuilt)
        // result, and a second tap appends nothing on top of it.
        let rebuilt: Value = client
            .post(format!("{}/api/characters/quick-build", server.url))
            .json(&json!({ "request_id": request_id, "name": null }))
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert_eq!(rebuilt["draft"]["id"].as_str().unwrap(), id);
        assert!(rebuilt["draft"]["projection"]["can_finalize"]
            .as_bool()
            .unwrap());
        let version = rebuilt["draft"]["version"].as_u64().unwrap();
        let ids = decision_ids(&rebuilt["draft"]);
        let again: Value = client
            .post(format!("{}/api/characters/quick-build", server.url))
            .json(&json!({ "request_id": request_id, "name": null }))
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert_eq!(again["draft"]["version"].as_u64().unwrap(), version);
        assert_eq!(decision_ids(&again["draft"]), ids, "re-tap appends nothing");
    }
}

/// The two roster-ergonomics write paths under SIGKILL: a random mint and
/// a clone are each one durable write, so a kill leaves either nothing or
/// the complete character — never a torn file — and the retried request
/// converges on exactly one character.
#[test]
fn random_mint_and_clone_under_sigkill_are_none_or_all() {
    let dir = tempfile::tempdir().unwrap();
    let client = reqwest::blocking::Client::builder()
        .timeout(REPLY_LIMIT)
        .build()
        .unwrap();

    // A stable clone source, created before any killing starts.
    let source_id;
    {
        let server = TestServer::spawn(dir.path());
        let build: Value = client
            .post(format!("{}/api/characters/quick-build", server.url))
            .json(&json!({ "request_id": "crash-clone-src", "name": "Crash Source" }))
            .send()
            .unwrap()
            .json()
            .unwrap();
        source_id = build["draft"]["id"].as_str().unwrap().to_string();
    }

    for (cycle, delay_ms) in [0u64, 6].into_iter().enumerate() {
        let mint_request = format!("mint-crash-{cycle}");
        let clone_request = format!("clone-crash-{cycle}");
        let mut server = TestServer::spawn(dir.path());
        let fire = std::thread::spawn({
            let client = client.clone();
            let mint_url = format!("{}/api/characters/random-mint", server.url);
            let clone_url = format!("{}/api/characters/clone", server.url);
            let mint_request = mint_request.clone();
            let clone_request = clone_request.clone();
            let source_id = source_id.clone();
            move || {
                let _ = client
                    .post(&mint_url)
                    .json(&json!({ "request_id": mint_request, "class_id": null, "name": null }))
                    .send();
                let _ = client
                    .post(&clone_url)
                    .json(
                        &json!({ "request_id": clone_request, "source_id": source_id,
                                   "name": "Crash Copy" }),
                    )
                    .send();
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        server.kill(); // SIGKILL, possibly mid-expansion or mid-write
        fire.join().unwrap();

        let server = TestServer::spawn(dir.path());
        let roster: Value = client
            .get(format!("{}/api/roster", server.url))
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert!(
            roster["problems"].as_array().unwrap().is_empty(),
            "no torn or corrupt files after a mint/clone kill: {:?}",
            roster["problems"]
        );

        // Retry both; each must converge on exactly one character.
        let mint: Value = client
            .post(format!("{}/api/characters/random-mint", server.url))
            .json(&json!({ "request_id": mint_request, "class_id": null, "name": null }))
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert_eq!(
            mint["draft"]["id"].as_str().unwrap(),
            format!("c-rn-{mint_request}")
        );
        assert!(mint["draft"]["projection"]["can_finalize"]
            .as_bool()
            .unwrap());
        let clone: Value = client
            .post(format!("{}/api/characters/clone", server.url))
            .json(
                &json!({ "request_id": clone_request, "source_id": source_id,
                           "name": "Crash Copy" }),
            )
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert_eq!(
            clone["id"].as_str().unwrap(),
            format!("c-cl-{clone_request}")
        );
        let expected = 1 /* source */ + 2 * (cycle as u64 + 1);
        let roster: Value = client
            .get(format!("{}/api/roster", server.url))
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert_eq!(
            roster["entries"].as_array().unwrap().len() as u64,
            expected,
            "each cycle nets exactly one mint and one clone"
        );
    }
}

#[test]
fn kill_dash_nine_loses_no_acknowledged_confirm() {
    let dir = tempfile::tempdir().unwrap();
    let client = reqwest::blocking::Client::builder()
        .timeout(REPLY_LIMIT)
        .build()
        .unwrap();
    let mut rng = Lcg(0xD1CE_D1CE);

    // Create the draft in a first, clean server run.
    let id;
    {
        let server = TestServer::spawn(dir.path());
        let draft: Value = client
            .post(format!("{}/api/characters", server.url))
            .json(&json!({"name": "Crashproof"}))
            .send()
            .unwrap()
            .json()
            .unwrap();
        id = draft["id"].as_str().unwrap().to_string();
    }

    let mut seq = 0u64;
    for _cycle in 0..4 {
        let mut server = TestServer::spawn(dir.path());
        let get_url = format!("{}/api/characters/{id}", server.url);

        // Ground truth after restart is whatever the disk says now.
        let current: Value = client.get(&get_url).send().unwrap().json().unwrap();
        let version = current["version"].as_u64().unwrap();

        let deadline = rng.next(120) + 40; // 40-160 ms of storm before the kill
        let storm = std::thread::spawn({
            let client = client.clone();
            let confirm_url = format!("{}/api/characters/{id}/confirm", server.url);
            let clear_url = format!("{}/api/characters/{id}/clear", server.url);
            let start_ids = decision_ids(&current);
            let mut seq = seq;
            move || {
                let mut report = StormReport {
                    seq,
                    acked_version: version,
                    acked_ids: start_ids,
                    in_flight: InFlight::None,
                };
                let mut version = version;
                loop {
                    seq += 1;
                    report.seq = seq;
                    let decision_id = format!("storm-{seq}");
                    let outcome: Result<Value, ()> = client
                        .post(&confirm_url)
                        .json(&json!({"version": version, "decision": {
                            "id": decision_id,
                            "slot": "pf2e.boosts.free",
                            "selection": {"kind": "options", "value": ["attr.str", "attr.dex", "attr.con", "attr.int"]},
                            "source": "player"
                        }}))
                        .send()
                        .map_err(drop)
                        .and_then(|r| r.json().map_err(drop));
                    match outcome {
                        Ok(o) if o["outcome"] == "confirmed" => {
                            version = o["draft"]["version"].as_u64().unwrap();
                            report.acked_version = version;
                            report.acked_ids = decision_ids(&o["draft"]);
                        }
                        Ok(_) => {}
                        Err(()) => {
                            report.in_flight = InFlight::Confirm(decision_id);
                            break;
                        }
                    }
                    let outcome: Result<Value, ()> = client
                        .post(&clear_url)
                        .json(&json!({"version": version, "slot": "pf2e.boosts.free"}))
                        .send()
                        .map_err(drop)
                        .and_then(|r| r.json().map_err(drop));
                    match outcome {
                        Ok(o) if o["outcome"] == "cleared" => {
                            version = o["draft"]["version"].as_u64().unwrap();
                            report.acked_version = version;
                            report.acked_ids = decision_ids(&o["draft"]);
                        }
                        Ok(_) => {}
                        Err(()) => {
                            report.in_flight = InFlight::Clear;
                            break;
                        }
                    }
                }
                report
            }
        });

        std::thread::sleep(std::time::Duration::from_millis(deadline));
        server.kill(); // SIGKILL, mid-storm

        let report = storm.join().unwrap();
        seq = report.seq;

        // Restart and compare the durable state against the contract.
        let server = TestServer::spawn(dir.path());
        let roster: Value = client
            .get(format!("{}/api/roster", server.url))
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert!(
            roster["problems"].as_array().unwrap().is_empty(),
            "no torn or corrupt files after a kill: {:?}",
            roster["problems"]
        );
        let current: Value = client
            .get(format!("{}/api/characters/{id}", server.url))
            .send()
            .unwrap()
            .json()
            .unwrap();
        let observed_version = current["version"].as_u64().unwrap();
        let observed_ids = decision_ids(&current);

        let acked = (report.acked_version, report.acked_ids.clone());
        let with_in_flight = match &report.in_flight {
            InFlight::None => None,
            InFlight::Confirm(did) => {
                let mut ids = report.acked_ids.clone();
                ids.push(did.clone());
                ids.sort();
                Some((report.acked_version + 1, ids))
            }
            InFlight::Clear => {
                let ids = report
                    .acked_ids
                    .iter()
                    .filter(|i| !i.starts_with("storm-"))
                    .cloned()
                    .collect();
                Some((report.acked_version + 1, ids))
            }
        };
        let observed = (observed_version, observed_ids);
        assert!(
            observed == acked || Some(&observed) == with_in_flight.as_ref(),
            "durable state after kill is neither the acked state nor \
             acked+in-flight:\n observed {observed:?}\n acked {acked:?}\n \
             in-flight {:?} -> {with_in_flight:?}",
            report.in_flight
        );
    }
}

/// level-up: the four transitions under SIGKILL — start-level, a confirm
/// into the tail, finalize-pending, abandon — each leave a loadable file
/// in exactly the prior or the next state: the marker and stored sheet
/// move only together (finalize), or not at all.
#[test]
fn level_transitions_under_sigkill_are_prior_or_next_state() {
    let dir = tempfile::tempdir().unwrap();
    let client = reqwest::blocking::Client::builder()
        .timeout(REPLY_LIMIT)
        .build()
        .unwrap();
    let id;
    {
        let server = TestServer::spawn(dir.path());
        id = leveling::finalized_fighter(&client, &server.url, "crash-lvl");
    }
    let invariant = |doc: &Value| {
        let marker = doc["finalized_through"].as_u64().unwrap() as usize;
        let len = doc["log"].as_array().unwrap().len();
        assert!(marker <= len);
        (marker, len, serde_json::to_string(&doc["sheet"]).unwrap())
    };
    let baseline = invariant(&leveling::read_doc(dir.path(), &id));

    for (cycle, delay_ms) in [0u64, 5].into_iter().enumerate() {
        let mut server = TestServer::spawn(dir.path());
        let fire = std::thread::spawn({
            let client = client.clone();
            let url = server.url.clone();
            let id = id.clone();
            move || {
                // Start (idempotent), then a confirm, then abandon: whatever
                // the kill interrupts, the file is one of the states. Every
                // call may die under the kill — none may panic this thread.
                let get = |path: &str| -> Option<Value> {
                    client.get(format!("{url}{path}")).send().ok()?.json().ok()
                };
                let post = |path: &str, body: Value| -> Option<Value> {
                    client
                        .post(format!("{url}{path}"))
                        .json(&body)
                        .send()
                        .ok()?
                        .json()
                        .ok()
                };
                let Some(view) = get(&format!("/api/characters/{id}")) else {
                    return;
                };
                let version = view["version"]
                    .as_u64()
                    .or_else(|| view["draft"]["version"].as_u64())
                    .unwrap_or(1);
                let _ = post(
                    &format!("/api/characters/{id}/level-up"),
                    json!({"version": version}),
                );
                let Some(view) = get(&format!("/api/characters/{id}")) else {
                    return;
                };
                if let Some(draft) = view.get("draft") {
                    if let Some(feat) = leveling::slot_view(draft, "pf2e.level.2.class-feat") {
                        if let Some(o) = feat["options"]
                            .as_array()
                            .and_then(|a| a.iter().find(|o| o["available"] == true))
                        {
                            let _ = post(
                                &format!("/api/characters/{id}/confirm"),
                                json!({"version": draft["version"], "decision": {
                                    "id": format!("crash-cf-{cycle}"), "slot": "pf2e.level.2.class-feat",
                                    "selection": {"kind": "option", "value": o["id"]}, "source": "player"
                                }}),
                            );
                        }
                    }
                    let Some(view) = get(&format!("/api/characters/{id}")) else {
                        return;
                    };
                    let v = view["draft"]["version"].as_u64().unwrap_or(1);
                    let _ = post(
                        &format!("/api/characters/{id}/level-up/abandon"),
                        json!({"version": v}),
                    );
                }
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        server.kill();
        fire.join().unwrap();

        let doc = leveling::read_doc(dir.path(), &id);
        let (marker, len, sheet) = invariant(&doc);
        // Never a moved marker with the old sheet, never a pending tail
        // with a re-derived sheet: the stored sheet is always the
        // baseline's (only finalize-pending would move it, and none ran).
        assert_eq!(
            marker, baseline.0,
            "start/confirm/abandon never move the marker"
        );
        assert_eq!(
            sheet, baseline.2,
            "the stored sheet never moves outside finalize"
        );
        assert!(len >= marker);
        let server = TestServer::spawn(dir.path());
        let roster: Value = client
            .get(format!("{}/api/roster", server.url))
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert!(
            roster["problems"].as_array().unwrap().is_empty(),
            "{roster}"
        );
        // Leave the character clean for the next cycle.
        let view = leveling::character(&client, &server.url, &id);
        if view["state"] == "leveling" {
            let v = view["draft"]["version"].as_u64().unwrap();
            let (status, _) = leveling::post_json(
                &client,
                &server.url,
                &format!("/api/characters/{id}/level-up/abandon"),
                json!({"version": v}),
            );
            assert_eq!(status, 200);
        }
    }

    // Finalize-pending under SIGKILL, once per remaining level (2 and 3):
    // either the prior file (marker + sheet as before) or the leveled file
    // (marker at the log's end and a re-derived sheet) — never a hybrid.
    // A cycle that did not land is finished by an ordinary retry, so each
    // cycle ends one level higher.
    for (cycle, delay_ms) in [0u64, 4].into_iter().enumerate() {
        let level = cycle as u64 + 2;
        let mut server = TestServer::spawn(dir.path());
        let before = invariant(&leveling::read_doc(dir.path(), &id));
        let pending = leveling::start_level(&client, &server.url, &id);
        let mut draft = pending;
        let mut n = 0;
        loop {
            let open: Vec<Value> = draft["projection"]["steps"]
                .as_array()
                .unwrap()
                .iter()
                .flat_map(|s| s["slots"].as_array().cloned().unwrap_or_default())
                .filter(|sl| sl["decision"].is_null() && sl["required"] == true)
                .collect();
            let Some(slot) = open.first() else { break };
            let slot_id = slot["id"].as_str().unwrap().to_string();
            let selection = leveling::first_selection(slot);
            n += 1;
            let (_, c) = leveling::post_json(
                &client,
                &server.url,
                &format!("/api/characters/{id}/confirm"),
                json!({ "version": draft["version"], "decision": {
                    "id": format!("fin-{cycle}-{n}"), "slot": slot_id,
                    "selection": selection, "source": "player"
                }}),
            );
            assert_eq!(c["outcome"], "confirmed", "{c}");
            draft = c["draft"].clone();
        }
        let version = draft["version"].as_u64().unwrap();
        let fire = std::thread::spawn({
            let client = client.clone();
            let url = server.url.clone();
            let id = id.clone();
            move || {
                // May die under the kill — must not panic this thread.
                let _ = client
                    .post(format!("{url}/api/characters/{id}/finalize"))
                    .json(&json!({"version": version}))
                    .send();
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        server.kill();
        fire.join().unwrap();
        let doc = leveling::read_doc(dir.path(), &id);
        let (marker, len, sheet) = invariant(&doc);
        let server = TestServer::spawn(dir.path());
        if marker == len {
            assert_ne!(
                sheet, before.2,
                "finalized: marker and sheet moved together"
            );
        } else {
            assert_eq!(
                sheet, before.2,
                "not finalized: the stored sheet is untouched"
            );
            assert_eq!(marker, before.0);
            let view = leveling::character(&client, &server.url, &id);
            let v = view["draft"]["version"].as_u64().unwrap();
            let (status, out) = leveling::post_json(
                &client,
                &server.url,
                &format!("/api/characters/{id}/finalize"),
                json!({"version": v}),
            );
            assert_eq!(status, 200, "{out}");
            assert_eq!(out["outcome"], "finalized");
        }
        let view = leveling::character(&client, &server.url, &id);
        assert!(
            view["sheet"]["summary"][0]
                .as_str()
                .unwrap()
                .contains(&format!("Fighter {level}")),
            "{}",
            view["sheet"]["summary"][0]
        );
    }
    let (code, output) = TestServer::run_verify(dir.path(), &[]);
    assert_eq!(code, 0, "{output}");
}

/// dnd-dice: a roll under SIGKILL — the app's roll route, an entered-dice
/// amend, and a hit-die roll on a pending level — leaves the file in the
/// prior or the next state: the history is exactly the acknowledged sets,
/// or one more, never torn, never a duplicate.
#[test]
fn rolls_under_sigkill_are_prior_or_next_state() {
    let dir = tempfile::tempdir().unwrap();
    checks::declare_campaign(dir.path(), "dnd5e");
    let client = reqwest::blocking::Client::builder()
        .timeout(REPLY_LIMIT)
        .build()
        .unwrap();
    let id;
    {
        let server = TestServer::spawn(dir.path());
        let draft: Value = client
            .post(format!("{}/api/characters", server.url))
            .json(&json!({"name": "Crash Roller"}))
            .send()
            .unwrap()
            .json()
            .unwrap();
        id = draft["id"].as_str().unwrap().to_string();
        let (status, outcome) = leveling::post_json(
            &client,
            &server.url,
            &format!("/api/characters/{id}/confirm"),
            json!({"version": 1, "decision": {
                "id": "m", "slot": "dnd5e.scores.method",
                "selection": {"kind": "option", "value": "method.roll"}, "source": "player"
            }}),
        );
        assert_eq!(status, 200, "{outcome}");
    }
    let sets_in = |doc: &Value| -> Vec<Value> {
        doc["log"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["slot"] == "dnd5e.scores.roll")
            .map(|d| d["selection"]["value"].as_array().unwrap().clone())
            .unwrap_or_default()
    };
    let mut expected = 0usize;
    for (cycle, delay_ms) in [0u64, 5].into_iter().enumerate() {
        let mut server = TestServer::spawn(dir.path());
        let before = sets_in(&leveling::read_doc(dir.path(), &id));
        assert_eq!(before.len(), expected);
        let acked = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let fire = std::thread::spawn({
            let client = client.clone();
            let url = server.url.clone();
            let id = id.clone();
            let acked = acked.clone();
            move || {
                let get = |path: &str| -> Option<Value> {
                    client.get(format!("{url}{path}")).send().ok()?.json().ok()
                };
                let Some(view) = get(&format!("/api/characters/{id}")) else {
                    return;
                };
                let version = view["version"].as_u64().unwrap_or(1);
                // Even cycles roll through the route; odd cycles enter dice.
                let (path, body) = if cycle % 2 == 0 {
                    (
                        format!("/api/characters/{id}/roll"),
                        json!({"slot": "dnd5e.scores.roll", "version": version,
                               "decision_id": format!("crash-roll-{cycle}")}),
                    )
                } else {
                    (
                        format!("/api/characters/{id}/amend"),
                        json!({"version": version, "decision": {
                            "id": format!("crash-enter-{cycle}"), "slot": "dnd5e.scores.roll",
                            "selection": {"kind": "rolled", "value": [{
                                "groups": [[1,2,3,4],[2,3,4,5],[3,4,5,6],[6,5,4,3],[5,4,3,2],[4,3,2,1]],
                                "origin": "entered"}]},
                            "source": "player"
                        }}),
                    )
                };
                let outcome: Option<Value> = client
                    .post(format!("{url}{path}"))
                    .json(&body)
                    .send()
                    .ok()
                    .and_then(|r| r.json().ok());
                if outcome.is_some_and(|o| o["outcome"] == "confirmed") {
                    acked.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
        server.kill();
        fire.join().unwrap();
        let after = sets_in(&leveling::read_doc(dir.path(), &id));
        assert!(
            after.len() == expected || after.len() == expected + 1,
            "cycle {cycle}: {} sets before, {} after",
            expected,
            after.len()
        );
        assert_eq!(&after[..expected], &before[..], "earlier sets never move");
        if acked.load(std::sync::atomic::Ordering::SeqCst) {
            assert_eq!(after.len(), expected + 1, "an acknowledged roll is durable");
        }
        expected = after.len();
        // The file loads clean on the next start.
        let server = TestServer::spawn(dir.path());
        let roster: Value = client
            .get(format!("{}/api/roster", server.url))
            .send()
            .unwrap()
            .json()
            .unwrap();
        assert!(
            roster["problems"].as_array().unwrap().is_empty(),
            "{roster}"
        );
    }

    // A hit-die roll on a pending level, once: a minted 5.5e character
    // finalized and leveled, the roll fired under the kill.
    let leveler;
    {
        let server = TestServer::spawn(dir.path());
        // Brannock from the committed fixture through the API (confirms
        // are cheap; a mint samples).
        let (status, created) = leveling::post_json(
            &client,
            &server.url,
            "/api/characters",
            json!({"name": "Hit Die"}),
        );
        assert_eq!(status, 200, "{created}");
        leveler = created["id"].as_str().unwrap().to_string();
        let mut v = created["version"].as_u64().unwrap();
        let fixture: Value = serde_json::from_str(
            &std::fs::read_to_string(
                checks::workspace_root().join("checks/fixtures/brannock.log.json"),
            )
            .unwrap(),
        )
        .unwrap();
        for (n, d) in fixture.as_array().unwrap().iter().enumerate() {
            if d["slot"] == "dnd5e.details.name" {
                continue;
            }
            let (status, outcome) = leveling::post_json(
                &client,
                &server.url,
                &format!("/api/characters/{leveler}/confirm"),
                json!({"version": v, "decision": {
                    "id": format!("hd-fixture-{n}"), "slot": d["slot"],
                    "selection": d["selection"], "source": "player"
                }}),
            );
            assert_eq!(status, 200, "{outcome}");
            assert_eq!(outcome["outcome"], "confirmed", "{outcome}");
            v = outcome["draft"]["version"].as_u64().unwrap();
        }
        let (status, fin) = leveling::post_json(
            &client,
            &server.url,
            &format!("/api/characters/{leveler}/finalize"),
            json!({"version": v}),
        );
        assert_eq!(status, 200, "{fin}");
        let pending = leveling::start_level(&client, &server.url, &leveler);
        // Choose to roll, so the die is open for the kill cycle.
        let chosen = leveling::confirm_option(
            &client,
            &server.url,
            &leveler,
            pending["version"].as_u64().unwrap(),
            "crash-hd-choose",
            "dnd5e.level.2.hit-points",
            "hp.roll",
        );
        assert_eq!(chosen["outcome"], "confirmed", "{chosen}");
    }
    let hit_die_sets = |doc: &Value| -> usize {
        doc["log"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["slot"] == "dnd5e.level.2.hit-die")
            .map(|d| d["selection"]["value"].as_array().unwrap().len())
            .unwrap_or(0)
    };
    let mut server = TestServer::spawn(dir.path());
    let fire = std::thread::spawn({
        let client = client.clone();
        let url = server.url.clone();
        let id = leveler.clone();
        move || {
            let Some(view) = client
                .get(format!("{url}/api/characters/{id}"))
                .send()
                .ok()
                .and_then(|r| r.json::<Value>().ok())
            else {
                return;
            };
            let version = view["draft"]["version"].as_u64().unwrap_or(1);
            let _ = client
                .post(format!("{url}/api/characters/{id}/roll"))
                .json(&json!({"slot": "dnd5e.level.2.hit-die", "version": version,
                              "decision_id": "crash-hd-1"}))
                .send();
        }
    });
    std::thread::sleep(std::time::Duration::from_millis(4));
    server.kill();
    fire.join().unwrap();
    let doc = leveling::read_doc(dir.path(), &leveler);
    assert!(hit_die_sets(&doc) <= 1);
    let marker = doc["finalized_through"].as_u64().unwrap() as usize;
    assert!(marker <= doc["log"].as_array().unwrap().len());
    let server = TestServer::spawn(dir.path());
    let roster: Value = client
        .get(format!("{}/api/roster", server.url))
        .send()
        .unwrap()
        .json()
        .unwrap();
    assert!(
        roster["problems"].as_array().unwrap().is_empty(),
        "{roster}"
    );
}

#[path = "revision_helpers.rs"]
mod revision_checks;

/// Every new lifecycle write is one complete document, including its receipt.
/// Killing before acknowledgment may leave either version; a retry reconciles
/// both possibilities and preserves the baseline until publication.
fn revision_lifecycle_under_sigkill(kind: &str) {
    use revision_checks as r;
    let c = reqwest::blocking::Client::builder()
        .timeout(REPLY_LIMIT)
        .build()
        .unwrap();
    // Only a character who rolled can re-roll; everything else is tried on
    // the longest build there is.
    let (name, top) = match kind {
        "roll" => ("ysolde-3", 3),
        // Level 20 itself asks for nothing.
        "confirm" => ("brannock-20", 19),
        _ => ("brannock-20", 20),
    };
    for delay in [0, 3, 10] {
        let dir = tempfile::tempdir().unwrap();
        let id = r::fixture(dir.path(), "dnd5e", name);
        let mut s = TestServer::spawn(dir.path());
        let mut v = r::view(&c, &s, &id);
        if kind != "start" && kind != "details" {
            r::apply(
                &c,
                &s,
                &id,
                &mut v,
                "setup",
                json!({"kind":"start","level":if kind=="continue"{top-1}else{top}}),
            );
        }
        if kind == "roll" {
            r::apply(
                &c,
                &s,
                &id,
                &mut v,
                "choose-roll",
                json!({"kind":"confirm","decision":{"id":"choose-roll","slot":"dnd5e.level.3.hit-points","selection":{"kind":"option","value":"hp.roll"},"source":"player"}}),
            );
        }
        let action = match kind {
            "start" => json!({"kind":"start","level":2}),
            "confirm" => {
                let sl = v["draft"]["projection"]["steps"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|s| s["slots"].as_array().unwrap())
                    .find(|s| s["decision"]["selection"]["kind"] == "option")
                    .unwrap();
                json!({"kind":"confirm","decision":sl["decision"]})
            }
            "roll" => {
                let sl = v["draft"]["projection"]["steps"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .flat_map(|s| s["slots"].as_array().unwrap())
                    .find(|s| s["kind"]["kind"] == "roll")
                    .unwrap();
                json!({"kind":"roll","slot":sl["id"]})
            }
            "reopen" => json!({"kind":"reopen","level":1}),
            "apply" => json!({"kind":"apply","reason":"crash recovery"}),
            "details" => {
                json!({"kind":"details","changes":[r::field("dnd5e.details.name","Crash-safe name")]})
            }
            _ => json!({"kind":kind}),
        };
        let q = r::body(&v, "in-flight", action);
        let previous = r::lv::read_doc(dir.path(), &id);
        let fire = std::thread::spawn({
            let c = c.clone();
            let url = format!("{}/api/characters/{id}/edits", s.url);
            let q = q.clone();
            move || {
                c.post(url)
                    .json(&q)
                    .send()
                    .ok()
                    .map(|r| r.status().as_u16())
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(delay));
        s.kill();
        let ack = fire.join().unwrap();
        let s = TestServer::spawn(dir.path());
        let saved = r::lv::read_doc(dir.path(), &id);
        let old = previous["draft_version"].as_u64().unwrap();
        let now = saved["draft_version"].as_u64().unwrap();
        assert!(now == old || now == old + 1, "{kind}");
        if ack == Some(200) {
            assert_eq!(now, old + 1, "acknowledged {kind} lost");
        }
        if now == old {
            assert_eq!(saved, previous);
        }
        let (code, result) = r::post(&c, &s, &id, q.clone());
        assert_eq!(code, 200, "{kind}: {result}");
        let (code, retry) = r::post(&c, &s, &id, q);
        assert_eq!(code, 200, "{kind}: {retry}");
        assert_eq!(retry["outcome"], "already_applied");
        assert_eq!(retry["view"]["version"], old + 1);
        assert_eq!(TestServer::run_verify(dir.path(), &[]).0, 0, "{kind}");
    }
}

// Independent lifecycle cases let the standard test runner schedule them,
// while each still exercises all three interrupt delays and exact receipts.
#[test]
fn revision_start_under_sigkill_is_old_or_complete_next_state() {
    revision_lifecycle_under_sigkill("start");
}

#[test]
fn revision_confirm_under_sigkill_is_old_or_complete_next_state() {
    revision_lifecycle_under_sigkill("confirm");
}

#[test]
fn revision_roll_under_sigkill_is_old_or_complete_next_state() {
    revision_lifecycle_under_sigkill("roll");
}

#[test]
fn revision_continue_under_sigkill_is_old_or_complete_next_state() {
    revision_lifecycle_under_sigkill("continue");
}

#[test]
fn revision_reopen_under_sigkill_is_old_or_complete_next_state() {
    revision_lifecycle_under_sigkill("reopen");
}

#[test]
fn revision_apply_under_sigkill_is_old_or_complete_next_state() {
    revision_lifecycle_under_sigkill("apply");
}

#[test]
fn revision_cancel_under_sigkill_is_old_or_complete_next_state() {
    revision_lifecycle_under_sigkill("cancel");
}

#[test]
fn revision_details_under_sigkill_is_old_or_complete_next_state() {
    revision_lifecycle_under_sigkill("details");
}

#[path = "ability_helpers.rs"]
mod ability_checks;

/// A DM ability save is one complete document: list, sheet and history
/// entry together, or none of them. The entry is its own receipt.
fn ability_change_under_sigkill(kind: &str) {
    use ability_checks as a;
    use revision_checks as r;
    let c = reqwest::blocking::Client::builder()
        .timeout(REPLY_LIMIT)
        .build()
        .unwrap();
    let rs = a::ruleset("dnd5e");
    for delay in [0, 3, 10] {
        let dir = tempfile::tempdir().unwrap();
        let id = r::fixture(dir.path(), "dnd5e", "brannock-20");
        let mut s = TestServer::spawn(dir.path());
        let boon = a::always("Boon", "score.str", 2);
        if kind != "add" {
            a::save(&c, &s, &rs, &id, "setup", a::add(&boon, "Earned"));
        }
        let action = match kind {
            "add" => a::add(&boon, "Earned"),
            "edit" => json!({"kind":"edit","id":"setup","change_reason":"typo",
                "ability":a::input(&a::always("Boon", "score.str", 4), "Earned")}),
            _ => json!({"kind":"remove","id":"setup","change_reason":"lifted"}),
        };
        let q = a::request(&rs, &a::menu(&c, &s, &id), "in-flight", action);
        let previous = r::lv::read_doc(dir.path(), &id);
        let fire = std::thread::spawn({
            let c = c.clone();
            let url = format!("{}/api/characters/{id}/abilities", s.url);
            let q = q.clone();
            move || {
                c.post(url)
                    .json(&q)
                    .send()
                    .ok()
                    .map(|r| r.status().as_u16())
            }
        });
        std::thread::sleep(std::time::Duration::from_millis(delay));
        s.kill();
        let ack = fire.join().unwrap();
        assert_eq!(TestServer::run_verify(dir.path(), &[]).0, 0, "{kind}");
        let s = TestServer::spawn(dir.path());
        let saved = r::lv::read_doc(dir.path(), &id);
        let old = previous["draft_version"].as_u64().unwrap();
        let now = saved["draft_version"].as_u64().unwrap();
        assert!(now == old || now == old + 1, "{kind}");
        if ack == Some(200) {
            assert_eq!(now, old + 1, "acknowledged {kind} lost");
        }
        if now == old {
            assert_eq!(saved, previous);
        }
        let (code, result) = a::post(&c, &s, &id, &q);
        assert_eq!(code, 200, "{kind}: {result}");
        let (code, retry) = a::post(&c, &s, &id, &q);
        assert_eq!(code, 200, "{kind}: {retry}");
        assert_eq!(retry["outcome"], "already_applied");
        assert_eq!(retry["view"]["version"], old + 1);
        assert_eq!(TestServer::run_verify(dir.path(), &[]).0, 0, "{kind}");
    }
}

#[test]
fn ability_add_under_sigkill_is_old_or_complete_next_state() {
    ability_change_under_sigkill("add");
}

#[test]
fn ability_edit_under_sigkill_is_old_or_complete_next_state() {
    ability_change_under_sigkill("edit");
}

#[test]
fn ability_removal_under_sigkill_is_old_or_complete_next_state() {
    ability_change_under_sigkill("remove");
}
