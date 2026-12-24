//! Builds and requests shared by the DM ability checks.
#![allow(dead_code)]
use std::sync::Arc;

use engine_core::{sheet_diffs, AppendOutcome, Ruleset};
use serde_json::{json, Value};
use types::{
    AbilityGrant, AbilityModifier, Decision, DecisionInput, DmAbility, OptionId, Selection,
    SheetDiff, SheetView, SlotId,
};

pub type Rs = Arc<dyn Ruleset>;

pub fn ruleset(system: &str) -> Rs {
    match system {
        "pf2e" => ruleset_pf2e::embedded(),
        _ => ruleset_dnd5e::embedded(),
    }
}

pub fn log(name: &str) -> Vec<Decision> {
    let path = checks::workspace_root().join(format!("checks/fixtures/{name}.log.json"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

pub fn choose(rs: &Rs, log: &[Decision], slot: &str, option: &str) -> Vec<Decision> {
    let input = DecisionInput {
        id: types::DecisionId::new(format!("choose-{slot}")),
        slot: SlotId::new(slot),
        selection: Selection::Option(OptionId::new(option)),
        source: types::DecisionSource::Player,
    };
    match rs.engine().append(log, input) {
        Ok(AppendOutcome::Appended(log)) => log,
        other => panic!("'{slot}' rejected: {other:?}"),
    }
}

/// The first option on offer that leaves nothing else to choose.
fn choose_completing(rs: &Rs, log: &[Decision], slot: &str) -> Vec<Decision> {
    let view = rs.engine().project(log, &[]).unwrap();
    view.steps
        .iter()
        .flat_map(|s| &s.slots)
        .find(|s| s.id.as_str() == slot)
        .unwrap()
        .options
        .iter()
        .filter(|o| o.available)
        .map(|o| choose(rs, log, slot, o.id.as_str()))
        .find(|log| rs.engine().project(log, &[]).unwrap().can_finalize)
        .unwrap()
}

/// Complete characters of every class in both games at levels 1–3, and both
/// Fighters at 20.
pub fn builds() -> Vec<(String, Rs, Vec<Decision>)> {
    let mut out = Vec::new();
    for (system, name) in [("dnd5e", "ysolde-3"), ("pf2e", "sylvenne-3")] {
        let rs = ruleset(system);
        let full = log(name);
        for (i, (_, end)) in engine_core::revision::stage_ranges(rs.as_ref(), &full)
            .iter()
            .enumerate()
        {
            out.push((
                format!("{name} at level {}", i + 1),
                rs.clone(),
                full[..*end].to_vec(),
            ));
        }
    }
    let rs = ruleset("pf2e");
    let mut fighter = log("torvald");
    out.push(("torvald at level 1".into(), rs.clone(), fighter.clone()));
    fighter = choose(
        &rs,
        &fighter,
        &ruleset_pf2e::slot_level_advance(2),
        "advance.2",
    );
    fighter = choose(
        &rs,
        &fighter,
        "pf2e.level.2.class-feat",
        "feat.class.fighter.lunge",
    );
    fighter = choose_completing(&rs, &fighter, "pf2e.level.2.skill-feat");
    out.push(("torvald at level 2".into(), rs.clone(), fighter.clone()));
    for (slot, option) in [
        (ruleset_pf2e::slot_level_advance(3).as_str(), "advance.3"),
        ("pf2e.level.3.general-feat", "feat.general.toughness"),
        ("pf2e.level.3.skill-increase", "skill.athletics"),
    ] {
        fighter = choose(&rs, &fighter, slot, option);
    }
    out.push(("torvald at level 3".into(), rs, fighter));
    for (system, name) in [("pf2e", "torvald"), ("dnd5e", "brannock")] {
        let full = log(&format!("{name}-20"));
        out.push((format!("{name} at level 20"), ruleset(system), full));
    }
    for (name, rs, log) in &out {
        let view = rs.engine().project(log, &[]).unwrap();
        assert!(view.can_finalize, "{name}: {:?}", view.checklist);
    }
    out
}

pub fn ability(name: &str) -> DmAbility {
    DmAbility {
        id: format!("id-{name}"),
        name: name.into(),
        text: String::new(),
        modifiers: Vec::new(),
        grants: Vec::new(),
    }
}
pub fn always(name: &str, target: &str, amount: i32) -> DmAbility {
    let mut a = ability(name);
    a.modifiers.push(AbilityModifier {
        target: target.into(),
        amount,
        situation: None,
    });
    a
}
pub fn sometimes(name: &str, target: &str, amount: i32, situation: &str) -> DmAbility {
    let mut a = always(name, target, amount);
    a.modifiers[0].situation = Some(situation.into());
    a
}
pub fn granting(name: &str, content: &[&str]) -> DmAbility {
    let mut a = ability(name);
    a.grants = content
        .iter()
        .map(|c| AbilityGrant {
            content: (*c).into(),
            name: format!("{c} as granted"),
            text: format!("{c} text as granted"),
        })
        .collect();
    a
}

/// The sheet's values and breakdowns, without what abilities add around
/// them: their own section and the marks.
pub fn values(sheet: &SheetView) -> SheetView {
    let mut out = sheet.clone();
    out.adjustments.clear();
    out.sections.retain(|s| s.title != types::ABILITY_SECTION);
    out
}
pub fn value<'a>(sheet: &'a SheetView, section: &str, label: &str) -> &'a str {
    &sheet
        .entry(section, label)
        .unwrap_or_else(|| panic!("no {section} / {label}"))
        .value
}
/// The number a value opens with: "+7 · 1d8+4" is 7, "18 (+4)" is 18.
pub fn leading(value: &str) -> i32 {
    let digits: String = value
        .chars()
        .enumerate()
        .take_while(|(i, c)| c.is_ascii_digit() || (*i == 0 && (*c == '+' || *c == '-')))
        .map(|(_, c)| c)
        .collect();
    digits
        .parse()
        .unwrap_or_else(|_| panic!("'{value}' opens with no number"))
}

// ---- Through the real server --------------------------------------------

pub fn menu(c: &reqwest::blocking::Client, s: &checks::TestServer, id: &str) -> Value {
    let r = c
        .get(format!("{}/api/characters/{id}/abilities", s.url))
        .send()
        .unwrap();
    assert!(r.status().is_success());
    r.json().unwrap()
}
pub fn post(
    c: &reqwest::blocking::Client,
    s: &checks::TestServer,
    id: &str,
    q: &Value,
) -> (u16, Value) {
    let r = c
        .post(format!("{}/api/characters/{id}/abilities", s.url))
        .json(q)
        .send()
        .unwrap();
    (r.status().as_u16(), r.json().unwrap())
}
pub fn input(a: &DmAbility, reason: &str) -> Value {
    json!({
        "name": a.name, "reason": reason, "text": a.text, "modifiers": a.modifiers,
        "grants": a.grants.iter().map(|g| &g.content).collect::<Vec<_>>(),
    })
}
fn current(menu: &Value) -> Vec<DmAbility> {
    menu["abilities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| serde_json::from_value(a["ability"].clone()).unwrap())
        .collect()
}
/// A request carrying the differences the browser engine would have shown.
pub fn request(rs: &Rs, menu: &Value, key: &str, action: Value) -> Value {
    let log: Vec<Decision> = serde_json::from_value(menu["log"].clone()).unwrap();
    let before = current(menu);
    let mut after = before.clone();
    let typed = |id: &str| {
        let a = &action["ability"];
        DmAbility {
            id: id.into(),
            name: a["name"].as_str().unwrap().into(),
            text: a["text"].as_str().unwrap().into(),
            modifiers: serde_json::from_value(a["modifiers"].clone()).unwrap(),
            grants: a["grants"]
                .as_array()
                .unwrap()
                .iter()
                .map(|g| AbilityGrant {
                    content: g.as_str().unwrap().into(),
                    name: String::new(),
                    text: String::new(),
                })
                .collect(),
        }
    };
    match action["kind"].as_str().unwrap() {
        "add" => after.push(typed(key)),
        "edit" => {
            let id = action["id"].as_str().unwrap();
            let at = after.iter().position(|a| a.id == id).unwrap();
            after[at] = typed(id);
        }
        _ => after.retain(|a| a.id != action["id"].as_str().unwrap()),
    }
    let seen: Vec<SheetDiff> = sheet_diffs(
        &rs.engine().sheet(&log, &before).unwrap(),
        &rs.engine().sheet(&log, &after).unwrap(),
    );
    json!({"operation_id": key, "version": menu["version"], "action": action, "seen": seen})
}
/// Save against the current menu and require that it took effect.
pub fn save(
    c: &reqwest::blocking::Client,
    s: &checks::TestServer,
    rs: &Rs,
    id: &str,
    key: &str,
    action: Value,
) -> Value {
    let q = request(rs, &menu(c, s, id), key, action);
    let (code, result) = post(c, s, id, &q);
    assert_eq!(code, 200, "{result}");
    assert_eq!(result["outcome"], "saved", "{result}");
    q
}
pub fn add(a: &DmAbility, reason: &str) -> Value {
    json!({"kind": "add", "ability": input(a, reason)})
}
