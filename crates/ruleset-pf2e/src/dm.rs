//! DM abilities in Pathfinder terms: which sheet values a DM may adjust,
//! what shipped content they may grant, and how both are laid over a
//! private copy of the folded state for derivation.

use std::sync::Arc;

use engine_core::{AbilityEffects, AbilityRules, AdjustableValue};
use types::{AbilityTarget, GrantOption};

use crate::build::{Lore, Sourced};
use crate::data::{Effect, RulesData, SpellRecord};
use crate::mechanics::{capitalize, DmOverlay, Pf2eState, ALL_ATTRIBUTES};

pub const TARGET_HP: &str = "hit-points";
pub const TARGET_AC: &str = "armor-class";
pub const TARGET_SPEED: &str = "speed";
pub const TARGET_PERCEPTION: &str = "perception";
pub const TARGET_CLASS_DC: &str = "class-dc";
pub const TARGET_ATTACK: &str = "attack-rolls";
pub const TARGET_DAMAGE: &str = "damage-rolls";
pub const TARGET_SPELL_ATTACK: &str = "spell-attack";
pub const TARGET_SPELL_DC: &str = "spell-dc";
pub const TARGET_FORTITUDE: &str = "save.fortitude";
pub const TARGET_REFLEX: &str = "save.reflex";
pub const TARGET_WILL: &str = "save.will";

/// Whether derivation applies an effect granted by a DM ability, or why it
/// does not. Anything that would open or resize a choice is refused, so a
/// grant can never reopen a finished build. The match is exhaustive on
/// purpose: a new effect kind must be sorted before it compiles.
#[deny(clippy::wildcard_enum_match_arm)]
fn sort_effect(effect: &Effect) -> Result<(), String> {
    match effect {
        Effect::AncestryHpOverride { .. }
        | Effect::HpPerLevel { .. }
        | Effect::SpeedBonus { .. }
        | Effect::IgnoreArmorSpeedPenalty
        | Effect::Sense { .. }
        | Effect::BulkLimit { .. }
        | Effect::MoreLanguagesFrom { .. }
        | Effect::SenseUpgrade { .. }
        | Effect::UnarmedAttack { .. }
        | Effect::GrantSkills { .. }
        | Effect::GrantLore { .. }
        | Effect::GrantFeat { .. }
        | Effect::ProficiencyOverride { .. }
        | Effect::ArmorTraining { .. }
        | Effect::WeaponDamageByRank { .. }
        | Effect::WeaponFamiliarity { .. }
        | Effect::UntrainedSkillBonus { .. }
        | Effect::Movement { .. } => Ok(()),
        Effect::ChooseSkills { count, .. } => Err(format!(
            "training in {count} skill{} of your choice; grant the training separately",
            if *count == 1 { "" } else { "s" }
        )),
        Effect::ChooseLore { .. } => {
            Err("a Lore skill of your choice; write it in the ability's text".into())
        }
        Effect::ChooseFromCatalog { .. } => {
            Err("another feat of your choice; grant that feat separately".into())
        }
        Effect::AdoptAncestry => {
            Err("an ancestry of your choice; grant that ancestry's feats separately".into())
        }
        Effect::InheritHeritage { .. } => {
            Err("a heritage of your choice; write its benefits in the ability's text".into())
        }
        Effect::Specialize { .. } => {
            Err("what it applies to; write that in the ability's text".into())
        }
        Effect::ChooseWeaponGroup { .. } => {
            Err("a weapon group of your choice; add a modifier for it".into())
        }
        Effect::ChooseProficiencyOverride { targets, rank, .. } => Err(format!(
            "{} proficiency in your choice of {}; add a modifier for it",
            rank.at(1).map_or("improved", |r| r.label()),
            targets
                .iter()
                .map(|t| t.name())
                .collect::<Vec<_>>()
                .join(", ")
        )),
        Effect::BonusLanguages { count, .. } => Err(format!(
            "{count} more language{}; write them in the ability's text",
            if *count == 1 { "" } else { "s" }
        )),
    }
}

/// Whether the build holds this content by its own choices.
fn held(state: &Pf2eState, data: &RulesData, id: &str) -> bool {
    let within = |v: &[String]| v.iter().any(|x| x == id);
    let focus_spell = || {
        state
            .school
            .as_ref()
            .and_then(|s| data.school(s))
            .is_some_and(|s| s.focus_spell == id)
    };
    // A repeatable feat the DM grants is another copy, not the same one.
    (state.build.held.iter().any(|h| h.id == id) && !data.repeatable(id))
        || within(&state.spellbook_cantrips)
        || within(&state.spellbook_rank1)
        || state.spellbook_added.iter().any(|(_, x)| x == id)
        || (data.skill(id).is_some() && state.is_trained(id))
        || focus_spell()
}

/// Lay one granted feat's effects over the copy, following the feats it
/// grants in turn. What it would ask the player is left out and named on
/// the ability instead.
fn lay(out: &mut Pf2eState, dm: &mut DmOverlay, data: &RulesData, id: &str) {
    let Some((name, _, effects)) = data.any_feat(id) else {
        return;
    };
    for effect in effects.iter().filter(|e| sort_effect(e).is_ok()) {
        match effect {
            // Fixed training is "at least trained", never a second grant
            // that would earn a replacement pick.
            Effect::GrantSkills { skills, .. } => dm
                .trained
                .extend(skills.iter().filter(|s| !out.is_trained(s)).cloned()),
            Effect::GrantLore {
                name: lore,
                increases_at,
            } => {
                let rank = crate::build::lore_rank(increases_at, out.level() as u32);
                match out.build.lores.iter_mut().find(|l| l.name == *lore) {
                    Some(l) => l.rank = l.rank.max(rank),
                    None => out.build.lores.push(Lore {
                        name: lore.clone(),
                        source: name.to_string(),
                        rank,
                        increases: 0,
                    }),
                }
            }
            Effect::GrantFeat { feat, .. } if !held(out, data, feat) => lay(out, dm, data, feat),
            Effect::GrantFeat { .. } => {}
            other => out.build.effects.push(Sourced {
                effect: other.clone(),
                source: name.to_string(),
            }),
        }
    }
}

/// A copy of the state with the abilities' effects laid over it.
pub(crate) fn overlay(state: &Pf2eState, data: &RulesData, effects: &AbilityEffects) -> Pf2eState {
    let mut out = state.clone();
    let mut dm = DmOverlay {
        effects: effects.clone(),
        ..DmOverlay::default()
    };
    for attr in ALL_ATTRIBUTES {
        let amount = effects.amount(attr.option_id().as_str());
        if amount != 0 {
            dm.attributes.insert(attr, amount);
        }
    }
    for id in effects.grants() {
        if held(state, data, id) {
            continue;
        }
        if data.skill(id).is_some() {
            dm.trained.push(id.to_string());
        }
        lay(&mut out, &mut dm, data, id);
    }
    out.dm = dm;
    out
}

fn spell_kind(s: &SpellRecord) -> String {
    let rank = if s.focus {
        "Focus spell".to_string()
    } else if s.rank == 0 {
        "Cantrip".to_string()
    } else {
        format!("Spell · rank {}", s.rank)
    };
    if s.traditions.is_empty() {
        rank
    } else {
        format!("{rank} · {}", s.traditions.join(", "))
    }
}

fn spell_text(s: &SpellRecord) -> String {
    let mut facts = vec![format!("Actions: {}", s.actions)];
    for (label, value) in [
        ("Range", &s.range),
        ("Area", &s.area),
        ("Targets", &s.targets),
        ("Defense", &s.defense),
        ("Duration", &s.duration),
    ] {
        if let Some(value) = value {
            facts.push(format!("{label}: {value}"));
        }
    }
    format!("{}. {}", facts.join("; "), s.text)
}

fn feat_option(
    id: &str,
    name: &str,
    kind: String,
    text: String,
    effects: &[Effect],
) -> GrantOption {
    let sorted: Vec<_> = effects.iter().map(sort_effect).collect();
    GrantOption {
        content: id.to_string(),
        name: name.to_string(),
        kind,
        text,
        calculated: sorted.iter().any(Result::is_ok),
        not_applied: sorted.into_iter().filter_map(Result::err).collect(),
    }
}

fn grant_options(data: &RulesData) -> Vec<GrantOption> {
    let mut out = Vec::new();
    for f in &data.class_feats {
        let class = data.class(&f.class).map_or("", |c| c.name.as_str());
        let mut text = format!("{} · {}", f.actions, f.text);
        if let Some(req) = &f.requirements {
            text.push_str(&format!(" Requirements: {req}"));
        }
        out.push(feat_option(
            &f.id,
            &f.name,
            format!("Class feat · {class} · level {}", f.level),
            text,
            &f.effects,
        ));
    }
    for f in &data.ancestry_feats {
        // The catalog key is an ancestry ID or a versatile heritage's key.
        let from = data.ancestry(&f.ancestry).map_or_else(
            || capitalize(f.ancestry.rsplit('.').next().unwrap_or(&f.ancestry)),
            |a| a.name.clone(),
        );
        out.push(feat_option(
            &f.id,
            &f.name,
            format!("Ancestry feat · {from} · level {}", f.level),
            f.text.clone(),
            &f.effects,
        ));
    }
    for f in &data.general_feats {
        let kind = if f.id.starts_with("feat.skill.") {
            "Skill feat"
        } else {
            "General feat"
        };
        out.push(feat_option(
            &f.id,
            &f.name,
            format!("{kind} · level {}", f.level),
            f.text.clone(),
            &f.effects,
        ));
    }
    for s in &data.skills {
        out.push(GrantOption {
            content: s.id.clone(),
            name: format!("{} training", s.name),
            kind: "Skill training".into(),
            text: String::new(),
            calculated: true,
            not_applied: Vec::new(),
        });
    }
    for s in &data.spells.spells {
        out.push(GrantOption {
            content: s.id.clone(),
            name: s.name.clone(),
            kind: spell_kind(s),
            text: spell_text(s),
            calculated: false,
            not_applied: vec![
                "it adds no spell slot and is not in the spellbook; say in the text how often it can be cast"
                    .into(),
            ],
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
    let mut out: Vec<AdjustableValue> = ALL_ATTRIBUTES
        .iter()
        .map(|a| {
            let id = a.option_id();
            value(
                id.as_str(),
                a.name(),
                "Attributes",
                "Attributes",
                Some(a.name()),
            )
        })
        .collect();
    for (id, label) in [
        (TARGET_HP, "Hit Points"),
        (TARGET_AC, "Armor Class"),
        (TARGET_FORTITUDE, "Fortitude"),
        (TARGET_REFLEX, "Reflex"),
        (TARGET_WILL, "Will"),
        (TARGET_PERCEPTION, "Perception"),
        (TARGET_CLASS_DC, "Class DC"),
    ] {
        out.push(value(id, label, "Defense", "Defense", Some(label)));
    }
    // Pathfinder sheets show Speed only in the identity line.
    out.push(value(
        TARGET_SPEED,
        "Speed",
        "Defense",
        engine_core::IDENTITY,
        Some(engine_core::SUMMARY),
    ));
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
    for (id, label) in [
        (TARGET_SPELL_ATTACK, "Spell attack"),
        (TARGET_SPELL_DC, "Spell DC"),
    ] {
        out.push(value(
            id,
            label,
            "Spellcasting",
            "Spellcasting",
            Some(label),
        ));
    }
    for s in &data.skills {
        out.push(value(&s.id, &s.name, "Skills", "Skills", Some(&s.name)));
    }
    out
}

pub(crate) fn rules(data: &Arc<RulesData>) -> AbilityRules<Pf2eState> {
    let d = data.clone();
    AbilityRules {
        values: values(data),
        grants: grant_options(data),
        held: Box::new(move |state, id| held(state, &d, id)),
    }
}
