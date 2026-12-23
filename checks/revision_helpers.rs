//! Test fixtures and HTTP helpers for revision invariants.
#![allow(dead_code)]
pub(crate) use super::leveling as lv;
use serde_json::{json, Value};

pub fn fixture(dir: &std::path::Path, system: &str, name: &str) -> String {
    let rs: std::sync::Arc<dyn engine_core::Ruleset> = match system {
        "pf2e" => ruleset_pf2e::embedded(),
        _ => ruleset_dnd5e::embedded(),
    };
    let log: Vec<types::Decision> = serde_json::from_str(
        &std::fs::read_to_string(
            checks::workspace_root().join(format!("checks/fixtures/{name}.log.json")),
        )
        .unwrap(),
    )
    .unwrap();
    checks::declare_campaign(dir, system);
    std::fs::create_dir_all(dir.join("characters")).unwrap();
    let id = "revision-fixture";
    let doc = json!({"schema_version":6,"id":id,"system":system,"rules_version":rs.rules_version(),"state":"finalized","current_step":"details","draft_version":1,"sheet":rs.engine().sheet(&log, &[]).unwrap(),"finalized_through":log.len(),"log":log});
    std::fs::write(
        dir.join(format!("characters/{id}.json")),
        serde_json::to_vec_pretty(&doc).unwrap(),
    )
    .unwrap();
    id.into()
}
pub fn view(c: &reqwest::blocking::Client, s: &checks::TestServer, id: &str) -> Value {
    lv::get_json(c, &s.url, &format!("/api/characters/{id}/edits"))
}
pub fn body(view: &Value, id: &str, action: Value) -> Value {
    json!({"operation_id":id,"version":view["version"],"session":view["session"],"action":action})
}
pub fn post(
    c: &reqwest::blocking::Client,
    s: &checks::TestServer,
    id: &str,
    q: Value,
) -> (u16, Value) {
    lv::post_json(c, &s.url, &format!("/api/characters/{id}/edits"), q)
}
pub fn apply(
    c: &reqwest::blocking::Client,
    s: &checks::TestServer,
    id: &str,
    v: &mut Value,
    key: &str,
    action: Value,
) -> Value {
    let q = body(v, key, action);
    let (code, result) = post(c, s, id, q.clone());
    assert_eq!(code, 200, "{result}");
    assert_eq!(result["outcome"], "saved", "{result}");
    *v = result["view"].clone();
    q
}
pub fn history(c: &reqwest::blocking::Client, s: &checks::TestServer, id: &str) -> Value {
    lv::get_json(c, &s.url, &format!("/api/characters/{id}/history"))
}
pub fn detail(c: &reqwest::blocking::Client, s: &checks::TestServer, id: &str, n: u64) -> Value {
    lv::get_json(c, &s.url, &format!("/api/characters/{id}/history/{n}"))
}
pub fn field(slot: &str, text: &str) -> Value {
    json!({"id":"client-choice","slot":slot,"selection":{"kind":"text","value":text},"source":"player"})
}
