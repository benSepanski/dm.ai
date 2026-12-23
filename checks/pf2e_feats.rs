//! Every shipped Pathfinder feat is within reach of a legal character, and
//! every effect the data claims to calculate changes a character's sheet.
//! Built through the real engine: no feat is placed by hand.

#[path = "build_helpers.rs"]
mod build;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, OnceLock};

use engine_core::{Ruleset, Sampler, SuggestionContext};
use ruleset_pf2e::{Pf2eRuleset, RulesData};
use serde_json::Value;
use types::{Decision, OptionId, Selection, SlotId};

const FIGHTER: &str = "class.fighter";
const WIZARD: &str = "class.wizard";
const ROUNDS: usize = 12;

/// Offered greyed out with the reason: what they let a character choose
/// from is not in the app yet.
const BLOCKED: [&str; 3] = [
    "feat.ancestry.elf.otherworldly-magic",
    "feat.ancestry.gnome.fey-world-magic",
    "feat.ancestry.human.unconventional-weaponry",
];

/// Effects that only show for a class or with gear the cast may lack.
const SHOWN_BY: [(&str, &str, &str); 8] = [
    (
        "feat.ancestry.dwarf.dwarven-weapon-familiarity",
        WIZARD,
        "weapon.battle-axe",
    ),
    ("feat.ancestry.dwarf.unburdened-iron", FIGHTER, "armor.hide"),
    (
        "feat.ancestry.elf.elven-weapon-familiarity",
        WIZARD,
        "weapon.shortbow",
    ),
    (
        "feat.ancestry.gnome.gnome-weapon-familiarity",
        WIZARD,
        "weapon.glaive",
    ),
    (
        "feat.ancestry.halfling.halfling-weapon-familiarity",
        WIZARD,
        "weapon.shortsword",
    ),
    (
        "feat.ancestry.orc.orc-weapon-familiarity",
        WIZARD,
        "weapon.greataxe",
    ),
    ("feat.general.armor-proficiency", WIZARD, "armor.leather"),
    (
        "feat.general.weapon-proficiency",
        WIZARD,
        "weapon.longsword",
    ),
];

/// Every feat record by ID.
fn feats() -> &'static BTreeMap<String, Value> {
    static FEATS: OnceLock<BTreeMap<String, Value>> = OnceLock::new();
    FEATS.get_or_init(|| {
        ["ancestry-feats", "class-feats", "general-feats"]
            .iter()
            .flat_map(|name| {
                let path = checks::workspace_root().join(format!("rules-data/pf2e/{name}.json"));
                let text = std::fs::read_to_string(path).unwrap();
                serde_json::from_str::<Vec<Value>>(&text).unwrap()
            })
            .map(|r| (r["id"].as_str().unwrap().to_string(), r))
            .collect()
    })
}

/// The IDs with this prefix a prerequisite names, however deeply nested.
fn named(v: &Value, prefix: &str, out: &mut Vec<String>) {
    match v {
        Value::Array(a) => a.iter().for_each(|x| named(x, prefix, out)),
        Value::Object(o) => o.values().for_each(|x| named(x, prefix, out)),
        Value::String(s) if s.starts_with(prefix) => out.push(s.clone()),
        _ => {}
    }
}

fn held(rs: &Pf2eRuleset, log: &[Decision]) -> BTreeSet<String> {
    let state = rs.concrete().fold(log).unwrap();
    state.build.held.iter().map(|h| h.id.clone()).collect()
}

struct Plan {
    class: &'static str,
    ancestry: String,
    /// Which heritage to prefer, if any.
    heritage: Option<String>,
    /// Gear to buy in place of a kit.
    gear: Option<&'static str>,
    /// Feats to take when offered, most wanted first.
    want: Vec<String>,
    /// Skills to raise when offered, most wanted first.
    raise: Vec<String>,
    /// The level to stop at.
    level: u32,
    seed: u64,
}

fn build_one(plan: &Plan) -> Vec<Decision> {
    let rs = ruleset_pf2e::embedded();
    let forced = |ctx: &SuggestionContext| {
        let offered = |id: &str| {
            let hit = |o: &&types::OptionView| o.available && o.id.as_str() == id;
            ctx.options.iter().find(hit).map(|o| o.id.clone())
        };
        match ctx.slot.as_str() {
            "pf2e.ancestry" => offered(&plan.ancestry),
            "pf2e.ancestry.heritage" => plan.heritage.as_deref().and_then(offered),
            "pf2e.equipment.kit" if plan.gear.is_some() => offered("equipment.no-kit"),
            s if s.ends_with("skill-increase") => plan.raise.iter().find_map(|id| offered(id)),
            _ => plan.want.iter().find_map(|id| offered(id)),
        }
    };
    let mut sampler = Sampler::new(plan.seed);
    let class = OptionId::new(plan.class);
    let mut log = build::create(rs.as_ref(), &class, &mut sampler, &forced);
    if let Some(item) = plan.gear {
        let slot = SlotId::new("pf2e.equipment.extra");
        let bought = Selection::Options(vec![OptionId::new(item)]);
        log = build::append(rs.as_ref(), &log, &slot, bought).unwrap();
    }
    build::level_to(rs.as_ref(), &log, plan.level, &mut sampler, &forced)
}

/// The `i`th character of a round: a Fighter of the `i`th ancestry, or a
/// Wizard last, each starting on a different part of what is missing.
fn plan(round: usize, i: usize, missing: &BTreeSet<String>) -> Plan {
    let data = ruleset_pf2e::embedded().data().clone();
    let count = data.ancestries.len();
    let mut want: Vec<String> = missing.iter().cloned().collect();
    let start = want.len() * i / (count + 1);
    want.rotate_left(start);
    // The highest first, so a late slot is not spent on what an early one
    // could hold.
    want.sort_by_key(|id| Reverse(feats()[id]["level"].as_u64()));
    // What they ask for comes next, then anything.
    let (mut needs, mut raise) = (Vec::new(), Vec::new());
    for id in &want {
        named(&feats()[id]["prerequisites"], "feat.", &mut needs);
        named(&feats()[id]["prerequisites"], "skill.", &mut raise);
    }
    want.extend(needs);
    let mut any: Vec<String> = data.skills.iter().map(|s| s.id.clone()).collect();
    let start = (round * 9 + i * 2) % any.len();
    any.rotate_left(start);
    raise.extend(any);
    let wizard = i == count;
    Plan {
        class: if wizard { WIZARD } else { FIGHTER },
        ancestry: data.ancestries[if wizard { round % count } else { i }]
            .id
            .clone(),
        heritage: match round % 3 {
            1 => Some("heritage.versatile.aiuvarin".into()),
            2 => Some("heritage.versatile.dromaar".into()),
            _ => None,
        },
        gear: None,
        want,
        raise,
        level: u32::MAX,
        seed: (round * 100 + i) as u64 + 1,
    }
}

/// Characters that between them hold every feat they could reach.
fn cast() -> &'static Vec<Vec<Decision>> {
    static CAST: OnceLock<Vec<Vec<Decision>>> = OnceLock::new();
    CAST.get_or_init(|| {
        let rs = ruleset_pf2e::embedded();
        let blocked = |id: &String| BLOCKED.contains(&id.as_str());
        let mut missing: BTreeSet<String> = feats().keys().cloned().collect();
        let mut out = Vec::new();
        for round in 0..ROUNDS {
            if missing.iter().all(blocked) {
                break;
            }
            let plans: Vec<Plan> = (0..=rs.data().ancestries.len())
                .map(|i| plan(round, i, &missing))
                .collect();
            let logs: Vec<Vec<Decision>> = std::thread::scope(|scope| {
                let spawn = |p| scope.spawn(move || build_one(p));
                let jobs: Vec<_> = plans.iter().map(spawn).collect();
                jobs.into_iter().map(|j| j.join().unwrap()).collect()
            });
            for log in logs {
                let before = missing.len();
                for id in held(&rs, &log) {
                    missing.remove(&id);
                }
                if missing.len() < before {
                    out.push(log);
                }
            }
        }
        out
    })
}

#[test]
fn every_shipped_feat_is_within_reach() {
    let rs = ruleset_pf2e::embedded();
    let reached: BTreeSet<String> = cast().iter().flat_map(|log| held(&rs, log)).collect();
    let missing: Vec<&String> = feats().keys().filter(|id| !reached.contains(*id)).collect();
    assert_eq!(missing, BLOCKED, "feats no character reached");
}

/// The shipped ruleset with one feat's effects taken away.
fn without(id: &str) -> Pf2eRuleset {
    let strip = |text: &str| {
        let mut records: Vec<Value> = serde_json::from_str(text).unwrap();
        for r in records.iter_mut().filter(|r| r["id"] == id) {
            r["effects"] = Value::Array(Vec::new());
        }
        serde_json::to_string(&records).unwrap()
    };
    let mut files = ruleset_pf2e::embedded_files();
    let (ancestry, class, general) = (
        strip(files.ancestry_feats),
        strip(files.class_feats),
        strip(files.general_feats),
    );
    files.ancestry_feats = &ancestry;
    files.class_feats = &class;
    files.general_feats = &general;
    let data = RulesData::parse(&files).unwrap();
    Pf2eRuleset::new(Arc::new(data), "[]".into())
}

fn shows(rs: &Pf2eRuleset, bare: &Pf2eRuleset, log: &[Decision]) -> bool {
    let with = rs.engine().sheet(log, &[]).unwrap();
    bare.engine().sheet(log, &[]).map_or(true, |s| s != with)
}

/// Build characters around one feat until its effect shows.
fn shows_for_someone(rs: &Pf2eRuleset, bare: &Pf2eRuleset, id: &str) -> bool {
    let record = &feats()[id];
    let with = SHOWN_BY.iter().find(|(feat, ..)| *feat == id);
    // An ancestry, or a versatile heritage any ancestry can have.
    let key = record["ancestry"].as_str().unwrap_or("ancestry.human");
    let own = key.starts_with("ancestry.");
    let ancestries = &rs.data().ancestries;
    (0..24).any(|seed| {
        let plan = Plan {
            class: with.map_or(FIGHTER, |(_, class, _)| *class),
            ancestry: match own {
                true => key.to_string(),
                false => ancestries[seed % ancestries.len()].id.clone(),
            },
            heritage: (!own).then(|| format!("heritage.versatile.{key}")),
            gear: with.map(|(.., item)| *item),
            want: vec![id.to_string()],
            raise: Vec::new(),
            level: (record["level"].as_u64().unwrap() as u32).max(3),
            seed: 9000 + seed as u64,
        };
        let log = build_one(&plan);
        held(rs, &log).contains(id) && shows(rs, bare, &log)
    })
}

#[test]
fn every_calculated_effect_changes_a_sheet() {
    let rs = ruleset_pf2e::embedded();
    let cast: Vec<_> = cast().iter().map(|log| (log, held(&rs, log))).collect();
    let calculated: Vec<&String> = feats()
        .iter()
        .filter(|(_, r)| r["effects"].as_array().is_some_and(|e| !e.is_empty()))
        .map(|(id, _)| id)
        .collect();
    assert!(calculated.len() > 50);
    let idle = |id: &String| {
        let bare = without(id);
        let mut holders = cast.iter().filter(|(_, h)| h.contains(id));
        !holders.any(|(log, _)| shows(&rs, &bare, log)) && !shows_for_someone(&rs, &bare, id)
    };
    let idle: Vec<&String> = std::thread::scope(|scope| {
        let jobs: Vec<_> = calculated
            .chunks(calculated.len().div_ceil(8))
            .map(|ids| {
                scope.spawn(|| {
                    ids.iter()
                        .copied()
                        .filter(|id| idle(id))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
    });
    assert_eq!(idle, BLOCKED, "feats whose effects never show");
}
