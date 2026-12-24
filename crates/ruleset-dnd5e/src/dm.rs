//! DM abilities in 5.5e terms: which sheet values a DM may adjust, what
//! shipped content they may grant, and how both are laid over a private
//! copy of the folded state for derivation.

use std::sync::Arc;

use engine_core::{AbilityEffects, AbilityRules, AdjustableValue};
use types::{AbilityTarget, GrantOption};

use crate::data::{Effect, RulesData};
use crate::mechanics::{Ability, DmOverlay, Dnd5eState};

pub const TARGET_HP: &str = "hit-points";
pub const TARGET_AC: &str = "armor-class";
pub const TARGET_SPEED: &str = "speed";
pub const TARGET_INITIATIVE: &str = "initiative";
pub const TARGET_ATTACK: &str = "attack-rolls";
pub const TARGET_DAMAGE: &str = "damage-rolls";

pub fn score_target(ability: Ability) -> String {
    format!("score.{}", ability.key())
}

pub fn save_target(ability: Ability) -> String {
    format!("save.{}", ability.key())
}

/// Whether derivation applies an effect granted by a DM ability, or why it
/// does not. The match is exhaustive on purpose: a new effect kind must be
/// sorted before it compiles.
#[deny(clippy::wildcard_enum_match_arm)]
pub(crate) fn sort_effect(effect: &Effect) -> Result<(), String> {
    match effect {
        Effect::InitiativeProficiency
        | Effect::RangedAttackBonus { .. }
        | Effect::Truesight { .. }
        | Effect::ArmorClassBonusArmored { .. } => Ok(()),
        Effect::ChooseSkillsOrTools { count } => Err(format!(
            "proficiency in {count} skills or tools of your choice; grant skill training separately"
        )),
        Effect::SpellChoicesUnsupported => {
            Err("spells of your choice; write them in the ability's text".into())
        }
        Effect::AbilityIncrease { .. } => {
            Err("a score increase of your choice; adjust the score separately".into())
        }
    }
}

/// Whether the build holds this content by its own choices.
fn held(state: &Dnd5eState, data: &RulesData, id: &str) -> bool {
    // Another copy of a repeatable feat is never the one the build holds.
    let once = data.feat(id).is_some_and(|f| !f.repeatable);
    (once && state.feats(data).iter().any(|f| f.id == id)) || state.is_proficient_in_skill(id, data)
}

/// A copy of the state with the abilities' effects laid over it.
pub(crate) fn overlay(
    state: &Dnd5eState,
    data: &RulesData,
    effects: &AbilityEffects,
) -> Dnd5eState {
    let mut out = state.clone();
    let mut dm = DmOverlay {
        effects: effects.clone(),
        ..DmOverlay::default()
    };
    for ability in Ability::ALL {
        let amount = effects.amount(&score_target(ability));
        if amount != 0 {
            dm.scores.insert(ability, amount);
        }
    }
    // What the build holds is worked out once, not once per grant.
    let proficient = state.skill_proficiencies(data);
    let feats = state.feats(data);
    for id in effects.grants() {
        if data.skill(id).is_some() {
            if !proficient.iter().any(|p| p.id == id) {
                dm.trained.push(id.to_string());
            }
        } else if data.feat(id).is_some() && !feats.iter().any(|f| f.id == id) {
            dm.feats.push(id.to_string());
        }
    }
    out.dm = dm;
    out
}

fn grant_options(data: &RulesData) -> Vec<GrantOption> {
    let mut out = Vec::new();
    for f in &data.feats {
        let sorted: Vec<_> = f.effects.iter().map(sort_effect).collect();
        out.push(GrantOption {
            content: f.id.clone(),
            name: f.name.clone(),
            kind: f.category_name().into(),
            text: f.text.clone(),
            calculated: sorted.iter().any(Result::is_ok),
            not_applied: sorted.into_iter().filter_map(Result::err).collect(),
        });
    }
    for s in &data.skills {
        out.push(GrantOption {
            content: s.id.clone(),
            name: format!("{} proficiency", s.name),
            kind: "Skill training".into(),
            text: String::new(),
            calculated: true,
            not_applied: Vec::new(),
        });
    }
    out
}

fn values(data: &RulesData) -> Vec<AdjustableValue> {
    let value =
        |id: &str, label: &str, group: &str, section: &str, entry: Option<&str>| AdjustableValue {
            target: AbilityTarget {
                id: id.to_string(),
                label: label.to_string(),
                group: group.to_string(),
            },
            shown_at: vec![(section.to_string(), entry.map(str::to_string))],
        };
    let mut out: Vec<AdjustableValue> = Ability::ALL
        .into_iter()
        .map(|a| {
            let section = "Ability Scores";
            value(&score_target(a), a.name(), section, section, Some(a.name()))
        })
        .collect();
    for (id, label) in [
        (TARGET_HP, "Hit Points"),
        (TARGET_AC, "Armor Class"),
        (TARGET_INITIATIVE, "Initiative"),
        (TARGET_SPEED, "Speed"),
    ] {
        out.push(value(id, label, "Combat", "Combat", Some(label)));
    }
    out.push(value(
        TARGET_ATTACK,
        "Attack rolls",
        "Attacks",
        "Attacks",
        None,
    ));
    out.push(value(
        TARGET_DAMAGE,
        "Damage rolls",
        "Attacks",
        "Attacks",
        None,
    ));
    for a in Ability::ALL {
        // Named in full: "Strength" alone would read as the score.
        out.push(value(
            &save_target(a),
            &format!("{} saves", a.name()),
            "Saving Throws",
            "Saving Throws",
            Some(a.name()),
        ));
    }
    for s in &data.skills {
        out.push(value(&s.id, &s.name, "Skills", "Skills", Some(&s.name)));
    }
    out
}

pub(crate) fn rules(data: &Arc<RulesData>) -> AbilityRules<Dnd5eState> {
    let d = data.clone();
    AbilityRules {
        values: values(data),
        grants: grant_options(data),
        held: Box::new(move |state, id| held(state, &d, id)),
    }
}
