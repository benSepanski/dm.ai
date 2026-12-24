//! Feats kind: the Fighting Style feat slot (the class's level-1 feature
//! whose choice is a feat record), the feat a later level gives, and what a
//! held feat asks (skills or tools, scores to raise). Chooser slots unlock from folded state, never by
//! asking a sibling module.

use std::sync::Arc;

use engine_core::{ApplyError, Availability, SlotRegistration};
use types::{OptionId, OptionView, Selection, SlotId, SlotViewKind, StepId};

use crate::data::{
    Effect, FeatChoice, FeatRecord, FeatureKind, Prerequisite, RulesData, SubclassFeature,
};
use crate::mechanics::{
    describe_selection, illegal, incomplete, parse_score_increase, score_increase_id,
    score_increase_label, sel_multi, sel_single, slot_level_feat, slot_level_increase,
    slot_level_skills, slot_level_style, step_level, Ability, Dnd5eState, HeldFeat, Proficiency,
    ScoreIncrease, SLOT_CLASS_STYLE, SLOT_FEAT_SKILLED, STEP_CLASS_CHOICES, STEP_ORIGIN,
};

fn option(id: &str, label: &str, summary: String, details: Vec<String>) -> OptionView {
    OptionView {
        id: OptionId::new(id),
        label: label.to_string(),
        summary,
        details,
        available: true,
        unavailable_reason: None,
        group: None,
        badge: None,
    }
}

/// Whether a feat's question for this level is open: creation's while it is
/// held, a later level's only while that is the character's level.
fn asked_now(state: &Dnd5eState, level: u32) -> bool {
    level == 1 || state.level() == level
}

fn skill_picks(state: &Dnd5eState, level: u32) -> &[String] {
    if level == 1 {
        &state.skilled_picks
    } else {
        state
            .level_skills
            .get(&level)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
}

/// The feats held by the time a level's feat is chosen, without that feat.
fn held_before(state: &Dnd5eState, data: &RulesData, level: u32) -> Vec<HeldFeat> {
    let mut held = state.feats(data);
    let own = state.level_feats.get(&level);
    if let Some(i) = held
        .iter()
        .position(|f| f.level == level && Some(&f.id) == own)
    {
        held.remove(i);
    }
    held.retain(|f| f.level <= level);
    held
}

/// Why the character does not qualify for a feat at a level.
#[deny(clippy::wildcard_enum_match_arm)]
fn prerequisite_problem(
    state: &Dnd5eState,
    data: &RulesData,
    level: u32,
    prerequisite: &Prerequisite,
) -> Option<String> {
    match prerequisite {
        Prerequisite::Level { level: needed } => {
            (level < *needed).then(|| format!("requires level {needed}"))
        }
        Prerequisite::Score { any_of, at_least } => {
            let met = any_of
                .iter()
                .any(|a| state.score_reaching(level, *a, data) >= *at_least);
            let names: Vec<_> = any_of.iter().map(|a| a.name()).collect();
            (!met).then(|| format!("requires {} {at_least}", names.join(" or ")))
        }
        Prerequisite::Feature { feature } => match feature {
            FeatureKind::FightingStyle => {
                let class = state.class.as_ref().and_then(|id| data.class(id));
                class
                    .is_none_or(|c| c.fighting_style_feature.is_none())
                    .then(|| "requires the Fighting Style feature".into())
            }
            // No shipped class casts spells.
            FeatureKind::Spellcasting => Some("requires the Spellcasting feature".into()),
        },
    }
}

/// Why a feat cannot be held at a level, judged as of that level.
fn feat_problem(
    state: &Dnd5eState,
    data: &RulesData,
    level: u32,
    feat: &FeatRecord,
) -> Option<String> {
    let unmet = feat
        .prerequisites
        .iter()
        .find_map(|p| prerequisite_problem(state, data, level, p));
    if unmet.is_some() {
        return unmet;
    }
    let copies = held_before(state, data, level)
        .iter()
        .filter(|f| f.id == feat.id)
        .count() as u32;
    if copies > 0 && !feat.repeatable {
        return Some("already taken".into());
    }
    if let Some(limit) = feat.repeat_limit.filter(|limit| copies >= *limit) {
        return Some(format!("can be taken {limit} times at most"));
    }
    None
}

/// Why a feat's own question would have no answer, so it is never offered.
#[deny(clippy::wildcard_enum_match_arm)]
fn unanswerable(
    state: &Dnd5eState,
    data: &RulesData,
    level: u32,
    feat: &FeatRecord,
) -> Option<String> {
    feat.effects.iter().find_map(|effect| match effect {
        Effect::AbilityIncrease { max, .. } => increases(effect)
            .iter()
            .all(|i| over_limit(state, data, level, i, *max).is_some())
            .then(|| format!("no score it raises can go above {max}")),
        Effect::ChooseSkillsOrTools { count } => {
            let source = state.skill_picks_at(level, data).map(|(_, s)| s);
            let open = skill_options(state, data, source.as_deref().unwrap_or_default())
                .iter()
                .filter(|o| o.available)
                .count();
            (open < *count as usize)
                .then(|| format!("fewer than {count} skills and tools are left to choose"))
        }
        Effect::InitiativeProficiency
        | Effect::SpellChoicesUnsupported
        | Effect::RangedAttackBonus { .. }
        | Effect::Truesight { .. }
        | Effect::ArmorClassBonusArmored { .. } => None,
    })
}

/// Every distinct way to take a score increase, in the published order.
fn increases(effect: &Effect) -> Vec<ScoreIncrease> {
    fn spread(way: &[u32], from: &[Ability], so_far: &ScoreIncrease, out: &mut Vec<ScoreIncrease>) {
        let Some((amount, rest)) = way.split_first() else {
            let mut done = so_far.clone();
            done.sort();
            if !out.contains(&done) {
                out.push(done);
            }
            return;
        };
        for ability in from {
            if so_far.iter().all(|(a, _)| a != ability) {
                let mut next = so_far.clone();
                next.push((*ability, *amount));
                spread(rest, from, &next, out);
            }
        }
    }
    let Effect::AbilityIncrease { ways, from, .. } = effect else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for way in ways {
        spread(way, from, &Vec::new(), &mut out);
    }
    out
}

/// The score an increase would push past its limit, if any.
fn over_limit(
    state: &Dnd5eState,
    data: &RulesData,
    level: u32,
    increase: &[(Ability, u32)],
    max: u32,
) -> Option<String> {
    increase.iter().find_map(|(ability, amount)| {
        let score = state.score_reaching(level, *ability, data);
        (score + amount > max).then(|| {
            format!(
                "{} is {score}, and this feat can't raise a score above {max}",
                ability.name()
            )
        })
    })
}

/// Skills and tools a feat can add, those from other sources unavailable.
fn skill_options(state: &Dnd5eState, data: &RulesData, own_source: &str) -> Vec<OptionView> {
    let skills = state.skill_proficiencies(data);
    let tools = state.tool_proficiencies(data);
    let offer = |mut o: OptionView, group: &str, held: &[Proficiency]| {
        o.group = Some(group.into());
        if let Some(p) = held
            .iter()
            .find(|p| p.id == o.id.as_str() && p.source != own_source)
        {
            o.available = false;
            o.unavailable_reason = Some(format!("already proficient from {}", p.source));
        }
        o
    };
    let mut out = Vec::new();
    for s in &data.skills {
        let summary = format!("{} skill", s.ability.name());
        out.push(offer(
            option(&s.id, &s.name, summary, vec![]),
            "Skills",
            &skills,
        ));
    }
    for t in &data.equipment.tools {
        out.push(offer(
            option(&t.id, &t.name, t.text.clone(), vec![]),
            "Tools",
            &tools,
        ));
    }
    out
}

/// The skills-or-tools question of the feats taken at one level.
fn skills_slot(data: &Arc<RulesData>, level: u32) -> SlotRegistration<Dnd5eState> {
    let (slot, step) = if level == 1 {
        (SLOT_FEAT_SKILLED.to_string(), STEP_ORIGIN.to_string())
    } else {
        (slot_level_skills(level), step_level(level))
    };
    let d_kind = data.clone();
    let d_unlock = data.clone();
    let d_opts = data.clone();
    let d_apply = data.clone();
    let d_val = data.clone();
    let d_desc = data.clone();
    SlotRegistration::<Dnd5eState> {
        id: SlotId::new(&slot),
        step: StepId::new(&step),
        label: "Feat skills and tools".into(),
        required: true,
        presentation_hint: Box::new(|_| None),
        kind: Box::new(move |state| SlotViewKind::Multi {
            count: state.skill_picks_at(level, &d_kind).map_or(0, |(n, _)| n),
        }),
        unlock: Box::new(move |state| {
            if asked_now(state, level) && state.skill_picks_at(level, &d_unlock).is_some() {
                Availability::Open
            } else {
                Availability::Hidden
            }
        }),
        dependents: vec![],
        options: Box::new(move |state| {
            let source = state.skill_picks_at(level, &d_opts).map(|(_, s)| s);
            skill_options(state, &d_opts, &source.unwrap_or_default())
        }),
        apply: Box::new(move |state, decision| {
            let ids = sel_multi(&decision.selection)?;
            if state.skill_picks_at(level, &d_apply).is_none() {
                return Err(ApplyError::new("no held feat grants skill or tool choices"));
            }
            for id in ids {
                if d_apply.skill(id.as_str()).is_none() && d_apply.tool(id.as_str()).is_none() {
                    return Err(ApplyError::new(format!(
                        "'{id}' is neither a skill nor a tool"
                    )));
                }
            }
            let picks = ids.iter().map(|i| i.as_str().to_string()).collect();
            if level == 1 {
                state.skilled_picks = picks;
            } else {
                state.level_skills.insert(level, picks);
            }
            Ok(())
        }),
        validate: Box::new(move |state, decision| {
            let Some((count, feat)) = state.skill_picks_at(level, &d_val) else {
                return vec![];
            };
            let count = count as usize;
            let chosen = skill_picks(state, level);
            let source = format!("from {feat}");
            let mut out = Vec::new();
            if decision.is_none() || chosen.len() < count {
                out.push(incomplete(
                    &slot,
                    &step,
                    &feat,
                    &format!(
                        "{} skill or tool choice(s) left",
                        count - chosen.len().min(count)
                    ),
                    &source,
                ));
            }
            if chosen.len() > count {
                out.push(illegal(
                    &slot,
                    &step,
                    &feat,
                    &format!("Choose exactly {count} skills or tools"),
                    &source,
                ));
            }
            let mut sorted = chosen.to_vec();
            sorted.sort();
            sorted.dedup();
            if sorted.len() != chosen.len() {
                out.push(illegal(
                    &slot,
                    &step,
                    &feat,
                    "Each skill or tool can be chosen only once",
                    &source,
                ));
            }
            let skills = state.skill_proficiencies(&d_val);
            let tools = state.tool_proficiencies(&d_val);
            for pick in chosen {
                let owner = skills
                    .iter()
                    .chain(tools.iter())
                    .find(|p| p.id == *pick && p.source != feat);
                if let Some(p) = owner {
                    let name = d_val
                        .skill(pick)
                        .map(|s| s.name.clone())
                        .or_else(|| d_val.tool(pick).map(|t| t.name.clone()))
                        .unwrap_or_else(|| pick.clone());
                    out.push(illegal(
                        &slot,
                        &step,
                        &feat,
                        &format!(
                            "{name} is already granted by {} — choose a different one",
                            p.source
                        ),
                        &source,
                    ));
                }
            }
            out
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    }
}

/// The feat a level of the class lets the player take.
fn feat_slot(data: &Arc<RulesData>, level: u32) -> SlotRegistration<Dnd5eState> {
    fn choice<'a>(data: &'a RulesData, state: &Dnd5eState, level: u32) -> Option<&'a FeatChoice> {
        let class = data.class(state.class.as_ref()?)?;
        class.advancement_at(level)?.feat_choice.as_ref()
    }
    let d_unlock = data.clone();
    let d_opts = data.clone();
    let d_apply = data.clone();
    let d_val = data.clone();
    let d_desc = data.clone();
    SlotRegistration::<Dnd5eState> {
        id: SlotId::new(slot_level_feat(level)),
        step: StepId::new(step_level(level)),
        label: "Feat".into(),
        required: true,
        presentation_hint: Box::new(|_| None),
        kind: Box::new(|_| SlotViewKind::Single),
        unlock: Box::new(move |state| {
            if state.level() == level && choice(&d_unlock, state, level).is_some() {
                Availability::Open
            } else {
                Availability::Hidden
            }
        }),
        dependents: vec![
            SlotId::new(slot_level_increase(level)),
            SlotId::new(slot_level_skills(level)),
        ],
        options: Box::new(move |state| {
            // Feats above the level are not listed; the rest come highest
            // level first, then in the order they are published.
            let mut feats: Vec<&FeatRecord> =
                d_opts.feats.iter().filter(|f| f.level() <= level).collect();
            feats.sort_by_key(|f| std::cmp::Reverse((f.level(), f.is_fighting_style())));
            feats
                .into_iter()
                .map(|f| {
                    let mut o = option(&f.id, &f.name, f.text.clone(), vec![]);
                    o.group = Some(format!("{}s", f.category_name()));
                    o.unavailable_reason = feat_problem(state, &d_opts, level, f)
                        .or_else(|| unanswerable(state, &d_opts, level, f));
                    o.available = o.unavailable_reason.is_none();
                    o
                })
                .collect()
        }),
        apply: Box::new(move |state, decision| {
            let id = sel_single(&decision.selection)?;
            let feat = d_apply
                .feat(id.as_str())
                .ok_or_else(|| ApplyError::new(format!("unknown feat '{id}'")))?;
            state.level_feats.insert(level, feat.id.clone());
            Ok(())
        }),
        validate: Box::new(move |state, decision| {
            let Some(choice) = choice(&d_val, state, level) else {
                return vec![];
            };
            let source = format!(
                "from {} level {level}",
                state.class_name.as_deref().unwrap_or_default()
            );
            let feat = state.level_feats.get(&level).and_then(|id| d_val.feat(id));
            match feat.filter(|_| decision.is_some()) {
                None => vec![incomplete(
                    &slot_level_feat(level),
                    &step_level(level),
                    &choice.name,
                    "Choose a feat",
                    &source,
                )],
                Some(feat) => feat_problem(state, &d_val, level, feat)
                    .map(|why| {
                        illegal(
                            &slot_level_feat(level),
                            &step_level(level),
                            &choice.name,
                            &format!("{}: {why}", feat.name),
                            &source,
                        )
                    })
                    .into_iter()
                    .collect(),
            }
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    }
}

/// Which scores the feat taken at a level raises.
fn increase_slot(data: &Arc<RulesData>, level: u32) -> SlotRegistration<Dnd5eState> {
    let d_unlock = data.clone();
    let d_opts = data.clone();
    let d_val = data.clone();
    SlotRegistration::<Dnd5eState> {
        id: SlotId::new(slot_level_increase(level)),
        step: StepId::new(step_level(level)),
        label: "Ability score increase".into(),
        required: true,
        presentation_hint: Box::new(|_| None),
        kind: Box::new(|_| SlotViewKind::Single),
        unlock: Box::new(move |state| {
            if state.level() == level && state.increase_offer(level, &d_unlock).is_some() {
                Availability::Open
            } else {
                Availability::Hidden
            }
        }),
        dependents: vec![],
        options: Box::new(move |state| {
            let Some(effect @ Effect::AbilityIncrease { max, ways, .. }) =
                state.increase_offer(level, &d_opts)
            else {
                return vec![];
            };
            increases(effect)
                .iter()
                .map(|increase| {
                    let becomes: Vec<String> = increase
                        .iter()
                        .map(|(a, n)| {
                            let from = state.score_reaching(level, *a, &d_opts);
                            format!("{} {from} becomes {}", a.name(), from + n)
                        })
                        .collect();
                    let mut o = option(
                        score_increase_id(increase).as_str(),
                        &score_increase_label(increase),
                        becomes.join(", "),
                        vec![],
                    );
                    if ways.len() > 1 {
                        o.group = Some(match increase.len() {
                            1 => "Raise one score".into(),
                            n => format!("Raise {n} scores"),
                        });
                    }
                    o.unavailable_reason = over_limit(state, &d_opts, level, increase, *max);
                    o.available = o.unavailable_reason.is_none();
                    o
                })
                .collect()
        }),
        apply: Box::new(move |state, decision| {
            let id = sel_single(&decision.selection)?;
            let increase = parse_score_increase(id)
                .ok_or_else(|| ApplyError::new(format!("'{id}' is not a score increase")))?;
            state.level_increases.insert(level, increase);
            Ok(())
        }),
        validate: Box::new(move |state, _| {
            let Some(effect @ Effect::AbilityIncrease { max, .. }) =
                state.increase_offer(level, &d_val)
            else {
                return vec![];
            };
            let feat = state.level_feats.get(&level).and_then(|id| d_val.feat(id));
            let name = feat.map(|f| f.name.as_str()).unwrap_or_default();
            let (slot, step) = (slot_level_increase(level), step_level(level));
            let source = format!("from {name}");
            let Some(chosen) = state.level_increases.get(&level) else {
                let ask = "Choose what this feat raises";
                return vec![incomplete(&slot, &step, name, ask, &source)];
            };
            let problem = if increases(effect).contains(chosen) {
                over_limit(state, &d_val, level, chosen, *max)
            } else {
                Some(format!("{name} does not offer this increase"))
            };
            problem
                .map(|why| illegal(&slot, &step, name, &why, &source))
                .into_iter()
                .collect()
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(|sel| match sel {
            Selection::Option(id) => parse_score_increase(id)
                .map(|i| score_increase_label(&i))
                .unwrap_or_else(|| id.to_string()),
            other => format!("{other:?}"),
        }),
    }
}

/// The further Fighting Style feat a subclass gives at a level.
fn extra_style_slot(data: &Arc<RulesData>, level: u32) -> SlotRegistration<Dnd5eState> {
    fn feature<'a>(
        data: &'a RulesData,
        state: &Dnd5eState,
        level: u32,
    ) -> Option<(&'a str, &'a SubclassFeature)> {
        let subclass = data.subclass(state.subclass.as_ref()?)?;
        let feature = subclass
            .features
            .iter()
            .find(|f| f.level == level && f.fighting_style_choice)?;
        Some((subclass.name.as_str(), feature))
    }
    fn styles(data: &RulesData, state: &Dnd5eState, level: u32) -> Vec<OptionView> {
        let own = state.level_styles.get(&level);
        let held = state.feats(data);
        data.feats
            .iter()
            .filter(|f| f.is_fighting_style())
            .map(|f| {
                let mut o = option(&f.id, &f.name, f.text.clone(), vec![]);
                if own != Some(&f.id) && held.iter().any(|h| h.id == f.id) {
                    o.available = false;
                    o.unavailable_reason = Some("already taken".into());
                }
                o
            })
            .collect()
    }
    let d_unlock = data.clone();
    let d_opts = data.clone();
    let d_apply = data.clone();
    let d_val = data.clone();
    let d_desc = data.clone();
    SlotRegistration::<Dnd5eState> {
        id: SlotId::new(slot_level_style(level)),
        step: StepId::new(step_level(level)),
        label: "Additional fighting style".into(),
        required: true,
        presentation_hint: Box::new(|_| None),
        kind: Box::new(|_| SlotViewKind::Single),
        unlock: Box::new(move |state| {
            // Not opened when every style is already held.
            if state.level() == level
                && feature(&d_unlock, state, level).is_some()
                && styles(&d_unlock, state, level).iter().any(|o| o.available)
            {
                Availability::Open
            } else {
                Availability::Hidden
            }
        }),
        dependents: vec![],
        options: Box::new(move |state| styles(&d_opts, state, level)),
        apply: Box::new(move |state, decision| {
            let id = sel_single(&decision.selection)?;
            let feat = d_apply
                .feat(id.as_str())
                .filter(|f| f.is_fighting_style())
                .ok_or_else(|| ApplyError::new(format!("'{id}' is not a Fighting Style feat")))?;
            state.level_styles.insert(level, feat.id.clone());
            Ok(())
        }),
        validate: Box::new(move |state, _| {
            let Some((subclass, f)) = feature(&d_val, state, level) else {
                return vec![];
            };
            let (slot, step) = (slot_level_style(level), step_level(level));
            let source = format!("from {subclass}");
            let held = state.feats(&d_val);
            match state.level_styles.get(&level) {
                Some(id) if held.iter().filter(|h| h.id == *id).count() > 1 => {
                    let why = "This Fighting Style feat is already taken";
                    vec![illegal(&slot, &step, &f.name, why, &source)]
                }
                None if styles(&d_val, state, level).iter().any(|o| o.available) => {
                    let ask = "Choose a Fighting Style feat";
                    vec![incomplete(&slot, &step, &f.name, ask, &source)]
                }
                _ => vec![],
            }
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    }
}

pub fn registrations(data: &Arc<RulesData>) -> Vec<SlotRegistration<Dnd5eState>> {
    let mut regs = Vec::new();

    // --- Fighting Style ---
    let d_unlock = data.clone();
    let d_opts = data.clone();
    let d_apply = data.clone();
    let d_val = data.clone();
    let d_desc = data.clone();
    regs.push(SlotRegistration::<Dnd5eState> {
        id: SlotId::new(SLOT_CLASS_STYLE),
        step: StepId::new(STEP_CLASS_CHOICES),
        label: "Fighting style".into(),
        required: true,
        presentation_hint: Box::new(|_| None),
        kind: Box::new(|_| SlotViewKind::Single),
        unlock: Box::new(move |state| {
            match state.class.as_ref().and_then(|id| d_unlock.class(id)) {
                Some(c) if c.fighting_style_feature.is_some() => Availability::Open,
                Some(_) => Availability::Hidden,
                None => Availability::Locked {
                    reason: "choose a class first".into(),
                },
            }
        }),
        dependents: vec![],
        options: Box::new(move |_| {
            d_opts
                .feats
                .iter()
                .filter(|f| f.is_fighting_style())
                .map(|f| option(&f.id, &f.name, f.text.clone(), vec![]))
                .collect()
        }),
        apply: Box::new(move |state, decision| {
            let id = sel_single(&decision.selection)?;
            let Some(c) = state.class.as_ref().and_then(|id| d_apply.class(id)) else {
                return Err(ApplyError::new("choose a class before its fighting style"));
            };
            if c.fighting_style_feature.is_none() {
                return Err(ApplyError::new(format!(
                    "{} does not grant a fighting style",
                    c.name
                )));
            }
            let feat = d_apply
                .feat(id.as_str())
                .ok_or_else(|| ApplyError::new(format!("unknown feat '{id}'")))?;
            if !feat.is_fighting_style() {
                return Err(ApplyError::new(format!(
                    "{} is not a Fighting Style feat",
                    feat.name
                )));
            }
            state.fighting_style = Some(feat.id.clone());
            Ok(())
        }),
        validate: Box::new(move |state, decision| {
            let Some(c) = state.class.as_ref().and_then(|id| d_val.class(id)) else {
                return vec![];
            };
            let Some(feature) = c
                .fighting_style_feature
                .as_ref()
                .and_then(|id| c.feature(id))
            else {
                return vec![];
            };
            if decision.is_none() || state.fighting_style.is_none() {
                vec![incomplete(
                    SLOT_CLASS_STYLE,
                    STEP_CLASS_CHOICES,
                    &feature.name,
                    &format!("Choose a {} feat", feature.name),
                    &format!("from {}", c.name),
                )]
            } else {
                vec![]
            }
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    });

    // --- What feats ask, in creation and at each level that gives one ---
    regs.push(skills_slot(data, 1));
    for level in data.feat_choice_levels() {
        regs.push(feat_slot(data, level));
        regs.push(increase_slot(data, level));
        regs.push(skills_slot(data, level));
    }
    for level in data.extra_style_levels() {
        regs.push(extra_style_slot(data, level));
    }

    regs
}
