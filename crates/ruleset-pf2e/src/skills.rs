//! Skills kind: the class skill choice, the additional trained skills,
//! and each level's skill increase and earned picks. Who owns a skill is
//! settled in `build`: a grant or the class skill landing on a trained
//! skill earns another pick; a player's pick landing on one is theirs to
//! change.

use std::sync::Arc;

use engine_core::{ApplyError, Availability, SlotRegistration};
use types::{OptionId, OptionView, SlotId, SlotViewKind, StepId};

use crate::build::LORE;
use crate::catalog::skill_options;
use crate::data::{LevelChoice, RulesData};
use crate::mechanics::{
    count_entries, describe_selection, display_name, illegal, incomplete, sel_multi, sel_single,
    slot_level_skill_increase, slot_level_skills, step_level, Attribute, Pf2eState, Proficiency,
    SLOT_CLASS_SKILL, SLOT_TRAINED_SKILLS,
};

const STEP: &str = crate::mechanics::STEP_CLASS;

/// The class's additional trained skills: its base count plus Int, plus
/// one per redundant grant/class-skill (the "select another skill
/// instead" rule).
fn additional_skill_count(data: &RulesData, state: &Pf2eState) -> Option<u32> {
    let class = data.class(state.class.as_ref()?)?;
    let int = state.build_modifier(Attribute::Int, 1);
    let extra = state.build.creation_extra.len() as i32;
    Some((class.additional_skills_base as i32 + int + extra).max(0) as u32)
}

pub fn registrations(data: &Arc<RulesData>) -> Vec<SlotRegistration<Pf2eState>> {
    let mut regs = Vec::new();
    regs.extend(level_registrations(data));

    // --- Class skill choice (Acrobatics or Athletics) ---
    let d = data.clone();
    let d_apply = data.clone();
    let d_desc = data.clone();
    regs.push(SlotRegistration::<Pf2eState> {
        id: SlotId::new(SLOT_CLASS_SKILL),
        step: StepId::new(STEP),
        label: "Class skill".into(),
        required: true,
        presentation_hint: Box::new(|_| None),
        kind: Box::new(|_| SlotViewKind::Single),
        unlock: Box::new(|state| match state.class {
            Some(_) => Availability::Open,
            None => Availability::Locked {
                reason: "choose a class first".into(),
            },
        }),
        dependents: vec![],
        options: Box::new(move |state| {
            let Some(c) = state.class.as_ref().and_then(|id| d.class(id)) else {
                return vec![];
            };
            c.class_skill_choice
                .iter()
                .filter_map(|id| d.skill(id))
                .map(|s| OptionView {
                    id: OptionId::new(&s.id),
                    label: s.name.clone(),
                    summary: format!("Trained ({})", s.attribute.abbrev()),
                    details: vec![],
                    available: true,
                    unavailable_reason: None,
                    group: None,
                    badge: None,
                })
                .collect()
        }),
        apply: Box::new(move |state, decision| {
            let id = sel_single(&decision.selection)?;
            let Some(c) = state.class.as_ref().and_then(|cid| d_apply.class(cid)) else {
                return Err(ApplyError::new("choose a class first"));
            };
            if !c.class_skill_choice.iter().any(|s| s == id.as_str()) {
                return Err(ApplyError::new(format!(
                    "'{id}' is not one of the class's skill options"
                )));
            }
            state.class_skill_choice = Some(id.as_str().to_string());
            Ok(())
        }),
        validate: Box::new(|state, decision| {
            if state.class.is_some() && decision.is_none() {
                vec![incomplete(
                    SLOT_CLASS_SKILL,
                    STEP,
                    "Skills",
                    "Choose your class skill",
                    "from Class",
                )]
            } else {
                vec![]
            }
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    });

    // --- Additional trained skills (3 + Int) ---
    let d = data.clone();
    let d_kind = data.clone();
    let d_apply = data.clone();
    let d_val = data.clone();
    let d_desc = data.clone();
    regs.push(SlotRegistration::<Pf2eState> {
        id: SlotId::new(SLOT_TRAINED_SKILLS),
        step: StepId::new(STEP),
        label: "Trained skills".into(),
        required: true,
        presentation_hint: Box::new(|_| None),
        kind: Box::new(move |state| SlotViewKind::Multi {
            count: additional_skill_count(&d_kind, state).unwrap_or(3),
        }),
        unlock: Box::new(|state| match state.class {
            Some(_) => Availability::Open,
            None => Availability::Locked {
                reason: "choose a class first".into(),
            },
        }),
        dependents: vec![],
        options: Box::new(move |state| skill_options(&d, state, &state.trained_skills)),
        apply: Box::new(move |state, decision| {
            let ids = sel_multi(&decision.selection)?;
            for id in ids {
                if d_apply.skill(id.as_str()).is_none() {
                    return Err(ApplyError::new(format!("unknown skill '{id}'")));
                }
            }
            state.trained_skills = ids.iter().map(|i| i.as_str().to_string()).collect();
            Ok(())
        }),
        validate: Box::new(move |state, decision| {
            let Some(expected) = additional_skill_count(&d_val, state) else {
                return vec![];
            };
            let picked = state.trained_skills.len();
            let mut out = Vec::new();
            if decision.is_none() || picked < expected as usize {
                let left = expected as usize - picked.min(expected as usize);
                let extras = &state.build.creation_extra;
                let bonus_note = if extras.is_empty() {
                    String::new()
                } else {
                    format!(
                        " (includes {} extra: {} trains a skill you already have)",
                        extras.len(),
                        extras.join(", ")
                    )
                };
                out.push(incomplete(
                    SLOT_TRAINED_SKILLS,
                    STEP,
                    "Skills",
                    &format!("{} skill choice(s) left{bonus_note}", left.max(1)),
                    "from Class",
                ));
            } else if picked > expected as usize {
                out.push(illegal(
                    SLOT_TRAINED_SKILLS,
                    STEP,
                    "Skills",
                    &format!(
                        "{picked} skills selected but only {expected} allowed (did Intelligence change?)"
                    ),
                    "from Class",
                ));
            }
            out.extend(duplicates(&d_val, state, SLOT_TRAINED_SKILLS, STEP));
            out
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    });

    regs
}

/// Picks of this slot that landed on a skill something else trains.
fn duplicates(
    data: &RulesData,
    state: &Pf2eState,
    slot: &str,
    step: &str,
) -> Vec<types::ChecklistEntry> {
    state
        .build
        .duplicates
        .iter()
        .filter(|(s, ..)| s == slot)
        .map(|(_, skill, owner)| {
            let name = data.skill(skill).map_or(skill.as_str(), |s| &s.name);
            let message = format!("{name} now comes from {owner} — pick a different skill");
            illegal(slot, step, "Skills", &message, "from Class")
        })
        .collect()
}

// ---- Skill increases, and the picks a level earns ----

/// Options for a skill increase: any skill below the highest rank the
/// class table allows at the slot's level, labeled with the rank it would
/// reach. The slot's own increase is left out of the count.
fn increase_options(data: &RulesData, state: &Pf2eState, level: u32) -> Vec<OptionView> {
    let class = state.class.as_ref().and_then(|id| data.class(id));
    let limits = class.map(|c| &c.skill_increase_limit);
    let limit = limits
        .and_then(|l| l.at(level))
        .unwrap_or(Proficiency::Legendary);
    let own = state.increases.get(&level);
    data.skills
        .iter()
        .map(|s| (s.id.clone(), s.name.clone(), state.skill_rank(&s.id)))
        .chain((state.build.lores.iter()).map(|l| (l.option_id(), l.name.clone(), l.rank)))
        .map(|(id, name, now)| {
            let own = own.is_some_and(|o| o.eq_ignore_ascii_case(&id));
            let (capped, next) = if own {
                (now > limit, now)
            } else {
                (now >= limit, now.next())
            };
            OptionView {
                id: OptionId::new(id),
                label: name,
                summary: match capped || own {
                    true => now.label().to_string(),
                    false => format!("{} → {}", now.label(), next.label()),
                },
                details: vec![],
                available: !capped,
                unavailable_reason: capped.then(|| match limits.and_then(|l| l.next_step(level)) {
                    Some(later) => {
                        format!("already {} — the ceiling before level {later}", now.label())
                    }
                    None => format!("already {}", now.label()),
                }),
                group: None,
                badge: None,
            }
        })
        .collect()
}

fn level_registrations(data: &Arc<RulesData>) -> Vec<SlotRegistration<Pf2eState>> {
    let mut regs = Vec::new();
    for level in 2..=data.max_advancement_level() {
        let step = step_level(level);
        if data.any_level_opens(level, LevelChoice::SkillIncrease) {
            let slot = slot_level_skill_increase(level);
            let (d, d_unlock, d_apply, d_val, d_desc) = (
                data.clone(),
                data.clone(),
                data.clone(),
                data.clone(),
                data.clone(),
            );
            let (slot_v, step_v) = (slot.clone(), step.clone());
            regs.push(SlotRegistration::<Pf2eState> {
                id: SlotId::new(&slot),
                step: StepId::new(&step),
                label: format!("Skill increase (level {level})"),
                required: true,
                presentation_hint: Box::new(|_| None),
                kind: Box::new(|_| SlotViewKind::Single),
                unlock: Box::new(move |state| {
                    let class = state.class.as_deref();
                    match state.level() as u32 >= level
                        && d_unlock.level_opens(class, level, LevelChoice::SkillIncrease)
                    {
                        true => Availability::Open,
                        false => Availability::Hidden,
                    }
                }),
                dependents: vec![],
                options: Box::new(move |state| increase_options(&d, state, level)),
                apply: Box::new(move |state, decision| {
                    let id = sel_single(&decision.selection)?;
                    // Which Lores there are is known once the whole build
                    // is; `validate` flags one that has gone.
                    let lore = id
                        .as_str()
                        .strip_prefix(LORE)
                        .is_some_and(|n| !n.is_empty());
                    if !lore && d_apply.skill(id.as_str()).is_none() {
                        return Err(ApplyError::new(format!("unknown skill '{id}'")));
                    }
                    state.increases.insert(level, id.to_string());
                    Ok(())
                }),
                validate: Box::new(move |state, _| {
                    let source = format!("from Level {level}");
                    let rule = "Skill increase";
                    let Some(own) = state.increases.get(&level) else {
                        let message = format!("Choose a skill to increase (level {level})");
                        return vec![incomplete(&slot_v, &step_v, rule, &message, &source)];
                    };
                    let options = increase_options(&d_val, state, level);
                    let option = (options.iter()).find(|o| o.id.as_str().eq_ignore_ascii_case(own));
                    let message = match option {
                        None => {
                            let name = display_name(&d_val, &OptionId::new(own));
                            Some(format!("{name} cannot be increased: you no longer have it"))
                        }
                        Some(o) => (o.unavailable_reason.as_ref())
                            .map(|reason| format!("{} cannot be increased: {reason}", o.label)),
                    };
                    (message.iter())
                        .map(|m| illegal(&slot_v, &step_v, rule, m, &source))
                        .collect()
                }),
                meters: Box::new(|_, _| vec![]),
                describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
            });
        }

        // Skills a level earns through Intelligence, or because something
        // gained at it trains a skill the character already has.
        let slot = slot_level_skills(level);
        let (d, d_apply, d_val, d_desc) = (data.clone(), data.clone(), data.clone(), data.clone());
        let (slot_v, step_v) = (slot.clone(), step.clone());
        let earned = move |state: &Pf2eState| {
            let earned = state.build.level_skills.get(&level);
            earned.map_or(0, |e| e.count)
        };
        regs.push(SlotRegistration::<Pf2eState> {
            id: SlotId::new(&slot),
            step: StepId::new(&step),
            label: format!("Extra trained skills (level {level})"),
            required: true,
            presentation_hint: Box::new(|_| None),
            kind: Box::new(move |state| SlotViewKind::Multi {
                count: earned(state),
            }),
            unlock: Box::new(move |state| {
                match earned(state) > 0 || state.level_skills.contains_key(&level) {
                    true => Availability::Open,
                    false => Availability::Hidden,
                }
            }),
            dependents: vec![],
            options: Box::new(move |state| {
                let own = state.level_skills.get(&level);
                skill_options(&d, state, own.map_or(&[], Vec::as_slice))
            }),
            apply: Box::new(move |state, decision| {
                let ids = sel_multi(&decision.selection)?;
                if let Some(id) = ids.iter().find(|id| d_apply.skill(id.as_str()).is_none()) {
                    return Err(ApplyError::new(format!("unknown skill '{id}'")));
                }
                let ids = ids.iter().map(|i| i.as_str().to_string()).collect();
                state.level_skills.insert(level, ids);
                Ok(())
            }),
            validate: Box::new(move |state, _| {
                let picked = state.level_skills.get(&level).map_or(0, Vec::len);
                let earned = state.build.level_skills.get(&level).cloned();
                let earned = earned.unwrap_or_default();
                let mut out = count_entries(
                    &slot_v,
                    &step_v,
                    "skill",
                    picked,
                    earned.count as usize,
                    || earned.because.join(", "),
                );
                out.extend(duplicates(&d_val, state, &slot_v, &step_v));
                out
            }),
            meters: Box::new(|_, _| vec![]),
            describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
        });
    }
    regs
}
