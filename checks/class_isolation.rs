//! Class isolation (architecture: chargen-wizard): class identity never
//! lives in shared code. Two guards over the same must-never:
//! (1) no shipped record's display name appears as a string literal in
//!     ruleset source — class-specific anything is a data lookup;
//! (2) one class's vocabulary never appears in another class's projection
//!     or sheet (sole sanctioned exception: the class-picker catalog).
//! Both grow automatically with every shipped record and class.

use engine_core::AppendOutcome;
use types::{Decision, DecisionId, DecisionInput, DecisionSource, Selection, SlotId, SlotViewKind};

/// Every shipped 5.5e record display name.
fn shipped_names_dnd5e() -> Vec<String> {
    let data = ruleset_dnd5e::embedded_data().expect("5.5e data parses");
    let mut names: Vec<String> = Vec::new();
    names.extend(data.species.iter().map(|r| r.name.clone()));
    names.extend(data.backgrounds.iter().map(|r| r.name.clone()));
    names.extend(data.feats.iter().map(|r| r.name.clone()));
    names.extend(data.classes.iter().map(|r| r.name.clone()));
    names.extend(
        data.classes
            .iter()
            .flat_map(|c| c.advancement.iter())
            .flat_map(|a| a.features.iter())
            .map(|f| f.name.clone()),
    );
    names.extend(data.subclasses.iter().map(|r| r.name.clone()));
    names.extend(
        data.subclasses
            .iter()
            .flat_map(|s| s.features.iter())
            .map(|f| f.name.clone()),
    );
    names.extend(data.equipment.weapons.iter().map(|r| r.name.clone()));
    names.extend(data.equipment.armor.iter().map(|r| r.name.clone()));
    names.sort();
    names.dedup();
    names
}

/// Every shipped PF2e record display name, as a quoted source literal.
fn shipped_names() -> Vec<String> {
    let data = checks::load_rules_data();
    let mut names: Vec<String> = Vec::new();
    names.extend(data.ancestries.iter().map(|r| r.name.clone()));
    names.extend(data.heritages.iter().map(|r| r.name.clone()));
    names.extend(data.ancestry_feats.iter().map(|r| r.name.clone()));
    names.extend(data.backgrounds.iter().map(|r| r.name.clone()));
    names.extend(data.classes.iter().map(|r| r.name.clone()));
    // Fixed features gained at level-up are records too (level-up slice):
    // their names may never be source literals in the ruleset.
    names.extend(
        data.classes
            .iter()
            .flat_map(|c| c.advancement.iter())
            .flat_map(|a| a.features.iter())
            .map(|f| f.name.clone()),
    );
    names.extend(data.class_feats.iter().map(|r| r.name.clone()));
    names.extend(data.general_feats.iter().map(|r| r.name.clone()));
    names.extend(data.spells.spells.iter().map(|r| r.name.clone()));
    names.extend(data.spells.theses.iter().map(|r| r.name.clone()));
    names.extend(data.spells.schools.iter().map(|r| r.name.clone()));
    names.extend(data.skills.iter().map(|r| r.name.clone()));
    names.extend(data.equipment.kits.iter().map(|r| r.name.clone()));
    names.sort();
    names.dedup();
    names
}

#[test]
fn no_shipped_record_name_is_a_ruleset_source_literal() {
    for (krate, names) in [
        ("ruleset-pf2e", shipped_names()),
        ("ruleset-dnd5e", shipped_names_dnd5e()),
    ] {
        no_name_literal_in(krate, &names);
    }
}

fn no_name_literal_in(krate: &str, names: &[String]) {
    let src_dir = checks::workspace_root()
        .join("crates")
        .join(krate)
        .join("src");
    let mut violations = Vec::new();
    for entry in std::fs::read_dir(&src_dir).unwrap().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        // Tests may name records (goldens do); shipped code may not.
        if path.file_name().is_some_and(|n| n == "tests.rs") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for name in names {
            let literal = format!("\"{name}\"");
            if text.contains(&literal) {
                violations.push(format!(
                    "{}: contains the shipped record name {literal} as a source \
                     literal — resolve it from the record instead",
                    path.file_name().unwrap().to_string_lossy()
                ));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "{krate}: class-specific identity must be a data lookup, never a literal:\n  {}",
        violations.join("\n  ")
    );
}

/// What a level gives is in the class tables and the feats: calculation code
/// that compares a level with a number of its own would be a second table.
#[test]
fn no_ruleset_code_compares_a_level_with_a_number() {
    let compares = |code: &str| -> bool {
        let words: Vec<&str> = code
            .split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '{' | '}'))
            .filter(|w| !w.is_empty())
            .collect();
        let level = |w: &str| {
            let w = w.trim_matches(|c: char| !c.is_alphanumeric());
            w == "level" || w.ends_with(".level") || w.ends_with("level(")
        };
        let number = |w: &str| {
            let w = w.trim_matches(|c: char| !c.is_alphanumeric());
            w.trim_end_matches("u32")
                .parse::<u32>()
                .is_ok_and(|n| n > 1)
        };
        words.windows(3).any(|w| {
            matches!(w[1], "==" | "!=" | "<" | "<=" | ">" | ">=")
                && ((level(w[0]) && number(w[2])) || (number(w[0]) && level(w[2])))
        })
    };
    assert!(compares("if state.level() >= 5 {") && compares("7 <= held.level"));
    assert!(!compares("if state.level() == 1 {") && !compares("level >= needed"));
    let mut found = Vec::new();
    for krate in ["ruleset-pf2e", "ruleset-dnd5e"] {
        let dir = checks::workspace_root().join(format!("crates/{krate}/src"));
        for path in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
            let file = path.file_name().unwrap().to_string_lossy().into_owned();
            if file == "tests.rs" {
                continue;
            }
            for (n, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
                let code = line.split("//").next().unwrap_or_default();
                if compares(code) {
                    found.push(format!("{krate}/{file}:{}: {}", n + 1, code.trim()));
                }
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

fn engine() -> ruleset_pf2e::Pf2eEngine {
    ruleset_pf2e::engine(std::sync::Arc::new(checks::load_rules_data()))
}

/// Build a complete, legal character of the given class through the real
/// engine: the class's suggested build when it ships one, else a
/// first-fit walk over the open required slots (catalog order — the
/// rank-1 spell catalog sorts curriculum spells first, so the walk stays
/// legal).
fn complete_character(engine: &ruleset_pf2e::Pf2eEngine, class_id: &str) -> Vec<Decision> {
    let data = checks::load_rules_data();
    let mut log: Vec<Decision> = Vec::new();
    let mut n = 0u32;
    let mut append = |log: &mut Vec<Decision>, slot: &str, selection: Selection| {
        n += 1;
        let input = DecisionInput {
            id: DecisionId::new(format!("iso-{n}")),
            slot: SlotId::new(slot),
            selection,
            source: DecisionSource::Player,
        };
        // Amend covers both fresh confirms and re-fills of partial slots
        // (dynamic counts grow as the walk raises Int).
        match engine.amend(log, input) {
            Ok(AppendOutcome::Appended(new_log)) => *log = new_log,
            other => panic!("isolation walk confirm on '{slot}' rejected: {other:?}"),
        }
    };
    append(
        &mut log,
        "pf2e.class",
        Selection::Option(types::OptionId::new(class_id)),
    );

    if let Some((_, map)) = ruleset_pf2e::suggested_builds(&data)
        .into_iter()
        .find(|(id, _)| id == class_id)
    {
        let plan = engine
            .expand_suggestions(
                &log,
                &mut |ctx: &engine_core::SuggestionContext| map.get(ctx.slot).cloned(),
                &|slot| DecisionId::new(format!("iso-qb.{slot}")),
                DecisionSource::Suggested,
            )
            .expect("suggested build expands");
        assert!(plan.unresolved.is_empty(), "{:#?}", plan.unresolved);
        return plan.log;
    }

    // First-fit walk until every required slot resolves.
    loop {
        let p = engine.project(&log, &[]).expect("walk log projects");
        if p.can_finalize {
            return log;
        }
        let mut progressed = false;
        for slot in p.steps.iter().flat_map(|s| &s.slots) {
            let open = slot.locked_reason.is_none()
                && slot.required
                && matches!(
                    slot.status,
                    types::SlotStatus::Empty | types::SlotStatus::Partial
                );
            if !open {
                continue;
            }
            let selection = match &slot.kind {
                SlotViewKind::Single => slot
                    .options
                    .iter()
                    .find(|o| o.available)
                    .map(|o| Selection::Option(o.id.clone())),
                SlotViewKind::Multi { count } => {
                    let picks: Vec<types::OptionId> = slot
                        .options
                        .iter()
                        .filter(|o| o.available)
                        .take(*count as usize)
                        .map(|o| o.id.clone())
                        .collect();
                    (picks.len() == *count as usize).then_some(Selection::Options(picks))
                }
                SlotViewKind::List => Some(Selection::Options(vec![])),
                SlotViewKind::Text { .. } => Some(Selection::Text("T".into())),
                // A roll slot takes one entered set of the smallest faces.
                SlotViewKind::Roll { dice, groups, .. } => {
                    Some(Selection::Rolled(vec![types::RolledSet {
                        groups: vec![vec![1u8; *dice as usize]; *groups as usize],
                        origin: types::RollOrigin::Entered,
                    }]))
                }
            };
            if let Some(selection) = selection {
                append(&mut log, slot.id.as_str(), selection);
                progressed = true;
                break;
            }
        }
        assert!(
            progressed,
            "isolation walk stuck for {class_id}: {:#?}",
            engine.project(&log, &[]).unwrap().checklist
        );
    }
}

/// One class's vocabulary never leaks into another's projection or sheet.
#[test]
fn no_cross_class_vocabulary_in_projections() {
    let engine = engine();
    let data = checks::load_rules_data();
    let classes: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    for (class_id, class_name) in &classes {
        let log = complete_character(&engine, class_id);
        let mut projection = engine
            .project(&log, &[])
            .expect("complete character projects");
        assert!(projection.can_finalize, "{class_name} walk is complete");
        // The class-picker catalog legitimately lists every class.
        for step in &mut projection.steps {
            for slot in &mut step.slots {
                if slot.id.as_str() == "pf2e.class" {
                    slot.options.clear();
                }
            }
        }
        let rendered = serde_json::to_string(&projection).unwrap();
        for (other_id, other_name) in &classes {
            if other_id == class_id {
                continue;
            }
            assert!(
                !rendered.contains(other_name.as_str()),
                "a {class_name}'s projection mentions '{other_name}'"
            );
            assert!(
                !rendered.contains(other_id.as_str()),
                "a {class_name}'s projection references '{other_id}'"
            );
        }
    }
}

/// Meter semantics live in the `MeterView` constructors (requirement /
/// exact / budget) so a meter's displayed numbers and its state can never
/// disagree — "3 of 2" on a satisfied minimum was a real bug. No code
/// outside the types crate may build a `MeterView` literal.
#[test]
fn meters_are_built_only_through_their_constructors() {
    let root = checks::workspace_root();
    let mut violations = Vec::new();
    for dir in [
        "crates/engine-core",
        "crates/ruleset-pf2e",
        "crates/ruleset-dnd5e",
        "crates/server",
        "crates/wasm",
    ] {
        let mut stack = vec![root.join(dir)];
        while let Some(d) = stack.pop() {
            for entry in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    if path.file_name().is_some_and(|n| n == "target") {
                        continue;
                    }
                    stack.push(path);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    let src = std::fs::read_to_string(&path).unwrap();
                    if src.contains("MeterView {") {
                        violations.push(path.display().to_string());
                    }
                }
            }
        }
    }
    assert!(
        violations.is_empty(),
        "raw MeterView literal outside crates/types (use MeterView::requirement / \
         ::exact / ::budget so display and state stay coherent): {violations:?}"
    );
}

/// The 5.5e run of the cross-class check: with one shipped class the loop
/// is trivially satisfied, and it grows with every class added — the guard
/// stands per system, never across systems.
#[test]
fn no_cross_class_vocabulary_in_5e_projections() {
    let data = ruleset_dnd5e::embedded_data().expect("5.5e data parses");
    let engine = ruleset_dnd5e::engine(std::sync::Arc::new(
        ruleset_dnd5e::embedded_data().expect("5.5e data parses"),
    ));
    let classes: Vec<(String, String)> = data
        .classes
        .iter()
        .map(|c| (c.id.clone(), c.name.clone()))
        .collect();
    assert!(!classes.is_empty());
    for (class_id, class_name) in &classes {
        let mut log = Vec::new();
        let input = DecisionInput {
            id: DecisionId::new("iso-5e-class"),
            slot: SlotId::new(ruleset_dnd5e::CLASS_SLOT_ID),
            selection: Selection::Option(types::OptionId::new(class_id)),
            source: DecisionSource::Player,
        };
        if let Ok(AppendOutcome::Appended(new_log)) = engine.append(&log, input) {
            log = new_log;
        }
        let mut projection = engine.project(&log, &[]).expect("projects");
        for step in &mut projection.steps {
            for slot in &mut step.slots {
                if slot.id.as_str() == ruleset_dnd5e::CLASS_SLOT_ID {
                    slot.options.clear();
                }
            }
        }
        let rendered = serde_json::to_string(&projection).unwrap();
        for (other_id, other_name) in &classes {
            if other_id == class_id {
                continue;
            }
            assert!(
                !rendered.contains(other_name.as_str()),
                "a {class_name}'s projection mentions '{other_name}'"
            );
            assert!(!rendered.contains(other_id.as_str()));
        }
    }
}
