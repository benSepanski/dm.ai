//! Ancestry kind: the ancestry slot, its heritage and level-1 ancestry
//! feat, and the ancestry free boost(s). Public surface: `registrations`.

use std::sync::Arc;

use engine_core::{ApplyError, Availability, SlotRegistration};
use types::{OptionId, OptionView, SlotId, SlotViewKind, StepId};

use crate::catalog::{feat_options, feat_problem, language_options, unanswerable, Drawn, Pool};
use crate::data::{HeritageRecord, RulesData};
use crate::followups::dependents;
use crate::mechanics::{
    attribute_options, count_entries, describe_selection, illegal, incomplete, lang_option_id,
    sel_attributes, sel_multi, sel_single, slot_level_languages, step_level, Pf2eState,
    SLOT_ANCESTRY, SLOT_ANCESTRY_FEAT, SLOT_ANCESTRY_FREE_BOOSTS, SLOT_ANCESTRY_LANGUAGES,
    SLOT_HERITAGE,
};

const STEP: &str = crate::mechanics::STEP_ANCESTRY;

/// The creation ancestry feat's pool.
fn pool() -> Pool {
    Pool::level(Drawn::Ancestry, 1)
}

/// Why a heritage cannot be taken: a choice it asks for has nothing in it.
fn heritage_problem(data: &RulesData, state: &Pf2eState, h: &HeritageRecord) -> Option<String> {
    unanswerable(data, state, SLOT_HERITAGE, &h.id, &h.effects, 1)
}

pub fn registrations(data: &Arc<RulesData>) -> Vec<SlotRegistration<Pf2eState>> {
    let mut regs = Vec::new();

    // --- Ancestry ---
    let d = data.clone();
    let d_apply = data.clone();
    let d_desc = data.clone();
    regs.push(SlotRegistration::<Pf2eState> {
        id: SlotId::new(SLOT_ANCESTRY),
        step: StepId::new(STEP),
        label: "Ancestry".into(),
        required: true,
        presentation_hint: Box::new(|_| None),
        kind: Box::new(|_| SlotViewKind::Single),
        unlock: Box::new(|_| Availability::Open),
        dependents: vec![
            SlotId::new(SLOT_HERITAGE),
            SlotId::new(SLOT_ANCESTRY_FEAT),
            SlotId::new(SLOT_ANCESTRY_FREE_BOOSTS),
            SlotId::new(SLOT_ANCESTRY_LANGUAGES),
        ],
        options: Box::new(move |_| {
            d.ancestries
                .iter()
                .map(|a| OptionView {
                    id: OptionId::new(&a.id),
                    label: a.name.clone(),
                    summary: format!(
                        "HP {} · {} · Speed {} ft",
                        a.hp,
                        crate::mechanics::capitalize(&a.size),
                        a.speed
                    ),
                    details: {
                        let mut lines = Vec::new();
                        let boosts: Vec<&str> = a.boosts.iter().map(|b| b.name()).collect();
                        let mut boost_line = String::from("Boosts: ");
                        if !boosts.is_empty() {
                            boost_line.push_str(&boosts.join(", "));
                            boost_line.push_str(", ");
                        }
                        boost_line.push_str(&format!("{} free", a.free_boosts));
                        lines.push(boost_line);
                        if !a.flaws.is_empty() {
                            lines.push(format!(
                                "Flaw: {}",
                                a.flaws
                                    .iter()
                                    .map(|f| f.name())
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ));
                        }
                        if !a.senses.is_empty() {
                            lines.push(a.senses.join(", "));
                        }
                        lines.push(format!("Languages: {}", a.languages.join(", ")));
                        lines
                    },
                    available: true,
                    unavailable_reason: None,
                    group: None,
                    badge: None,
                })
                .collect()
        }),
        apply: Box::new(move |state, decision| {
            let id = sel_single(&decision.selection)?;
            let record = d_apply
                .ancestry(id.as_str())
                .ok_or_else(|| ApplyError::new(format!("unknown ancestry '{id}'")))?;
            state.ancestry = Some(record.id.clone());
            state
                .boost_batches
                .insert("ancestry".into(), record.boosts.clone());
            state.flaws = record.flaws.clone();
            Ok(())
        }),
        validate: Box::new(|state, _| {
            if state.ancestry.is_none() {
                vec![incomplete(
                    SLOT_ANCESTRY,
                    STEP,
                    "Ancestry",
                    "Choose an ancestry",
                    "character creation",
                )]
            } else {
                vec![]
            }
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    });

    // --- Heritage ---
    let d = data.clone();
    let d_apply = data.clone();
    let d_val = data.clone();
    let d_desc = data.clone();
    regs.push(SlotRegistration::<Pf2eState> {
        id: SlotId::new(SLOT_HERITAGE),
        step: StepId::new(STEP),
        label: "Heritage".into(),
        required: true,
        presentation_hint: Box::new(|_| None),
        kind: Box::new(|_| SlotViewKind::Single),
        unlock: Box::new(|state| match state.ancestry {
            Some(_) => Availability::Open,
            None => Availability::Locked {
                reason: "choose an ancestry first".into(),
            },
        }),
        // The ancestry-feat catalog derives from the heritage too
        // (versatile-heritage union), so a heritage change clears it.
        dependents: [
            dependents(SLOT_HERITAGE),
            vec![SlotId::new(SLOT_ANCESTRY_FEAT)],
        ]
        .concat(),
        options: Box::new(move |state| {
            let Some(ancestry) = &state.ancestry else {
                return vec![];
            };
            // The chosen ancestry's own heritages ∪ the versatile ones
            // (ancestry: null), selectable under any ancestry.
            d.heritages
                .iter()
                .filter(|h| h.ancestry.as_ref() == Some(ancestry) || h.is_versatile())
                .map(|h| {
                    let unavailable = heritage_problem(&d, state, h);
                    OptionView {
                        id: OptionId::new(&h.id),
                        label: h.name.clone(),
                        summary: h.text.clone(),
                        details: vec![],
                        available: unavailable.is_none(),
                        unavailable_reason: unavailable,
                        group: None,
                        badge: None,
                    }
                })
                .collect()
        }),
        apply: Box::new(move |state, decision| {
            let id = sel_single(&decision.selection)?;
            let record = d_apply
                .heritage(id.as_str())
                .ok_or_else(|| ApplyError::new(format!("unknown heritage '{id}'")))?;
            state.heritage = Some(record.id.clone());
            Ok(())
        }),
        validate: Box::new(move |state, _| {
            if state.ancestry.is_none() {
                return vec![];
            }
            let Some(record) = state.heritage.as_ref().and_then(|id| d_val.heritage(id)) else {
                return vec![incomplete(
                    SLOT_HERITAGE,
                    STEP,
                    "Heritage",
                    "Choose a heritage",
                    "from Ancestry",
                )];
            };
            let problem = if !record.is_versatile() && state.ancestry != record.ancestry {
                Some("does not belong to the chosen ancestry".to_string())
            } else {
                heritage_problem(&d_val, state, record)
            };
            problem
                .map(|reason| {
                    let message = format!("{} is not allowed: {reason}", record.name);
                    illegal(SLOT_HERITAGE, STEP, "Heritage", &message, "from Ancestry")
                })
                .into_iter()
                .collect()
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    });

    // --- Ancestry feat ---
    let d = data.clone();
    let d_apply = data.clone();
    let d_val = data.clone();
    let d_desc = data.clone();
    regs.push(SlotRegistration::<Pf2eState> {
        id: SlotId::new(SLOT_ANCESTRY_FEAT),
        step: StepId::new(STEP),
        label: "Ancestry feat".into(),
        required: true,
        presentation_hint: Box::new(|_| None),
        kind: Box::new(|_| SlotViewKind::Single),
        unlock: Box::new(|state| match state.ancestry {
            Some(_) => Availability::Open,
            None => Availability::Locked {
                reason: "choose an ancestry first".into(),
            },
        }),
        dependents: dependents(SLOT_ANCESTRY_FEAT),
        options: Box::new(move |state| feat_options(&d, state, SLOT_ANCESTRY_FEAT, &pool())),
        apply: Box::new(move |state, decision| {
            let id = sel_single(&decision.selection)?;
            let record = d_apply
                .ancestry_feat(id.as_str())
                .ok_or_else(|| ApplyError::new(format!("unknown ancestry feat '{id}'")))?;
            state.ancestry_feat = Some(record.id.clone());
            Ok(())
        }),
        validate: Box::new(move |state, _| {
            if state.ancestry.is_none() {
                return vec![];
            }
            let slot = SLOT_ANCESTRY_FEAT;
            let feat = state.ancestry_feat.as_ref().and_then(|id| d_val.feat(id));
            let Some(feat) = feat else {
                return vec![incomplete(
                    slot,
                    STEP,
                    "Ancestry feat",
                    "Choose a level-1 ancestry feat",
                    "from Ancestry",
                )];
            };
            feat_problem(&d_val, state, slot, &feat, &pool())
                .map(|reason| {
                    let message = format!("{} is not allowed: {reason}", feat.name);
                    illegal(slot, STEP, "Ancestry feat", &message, "from Ancestry")
                })
                .into_iter()
                .collect()
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    });

    // --- Ancestry free boost(s) ---
    let d = data.clone();
    let d_desc = data.clone();
    let d_validate = data.clone();
    regs.push(SlotRegistration::<Pf2eState> {
        id: SlotId::new(SLOT_ANCESTRY_FREE_BOOSTS),
        step: StepId::new(STEP),
        label: "Ancestry free boost".into(),
        required: true,
        presentation_hint: Box::new(|_| Some("attribute-boosts".into())),
        kind: Box::new(move |state| {
            let count = state
                .ancestry
                .as_ref()
                .and_then(|id| d.ancestry(id))
                .map(|a| a.free_boosts)
                .unwrap_or(1);
            SlotViewKind::Multi { count }
        }),
        unlock: Box::new(|state| match state.ancestry {
            Some(_) => Availability::Open,
            None => Availability::Locked {
                reason: "choose an ancestry first".into(),
            },
        }),
        dependents: vec![],
        options: Box::new(|state| {
            let fixed = state
                .boost_batches
                .get("ancestry")
                .cloned()
                .unwrap_or_default();
            attribute_options(move |attr| {
                // Kept short: this renders inside <option> text. The full
                // rule lives in the checklist when it actually trips.
                if fixed.contains(&attr) {
                    Some("already has an ancestry boost".to_string())
                } else {
                    None
                }
            })
        }),
        apply: Box::new(|state, decision| {
            let attrs = sel_attributes(&decision.selection)?;
            state
                .boost_batches
                .entry("ancestry".into())
                .or_default()
                .extend(attrs);
            Ok(())
        }),
        validate: Box::new(move |state, decision| {
            let Some(ancestry_id) = &state.ancestry else {
                return vec![];
            };
            let expected = d_validate
                .ancestry(ancestry_id)
                .map(|a| a.free_boosts as usize)
                .unwrap_or(1);
            let record = d_validate.ancestry(ancestry_id);
            let fixed_count = record.map(|a| a.boosts.len()).unwrap_or(0);
            let batch = state
                .boost_batches
                .get("ancestry")
                .cloned()
                .unwrap_or_default();
            let picked = batch.len().saturating_sub(fixed_count);
            let mut out = Vec::new();
            if decision.is_none() || picked < expected {
                let left = expected - picked.min(expected);
                out.push(incomplete(
                    SLOT_ANCESTRY_FREE_BOOSTS,
                    STEP,
                    "Attribute boosts",
                    &format!("{} free ancestry boost(s) left", left.max(1)),
                    "from Ancestry",
                ));
            }
            if picked > expected {
                out.push(illegal(
                    SLOT_ANCESTRY_FREE_BOOSTS,
                    STEP,
                    "Attribute boosts",
                    &format!("{picked} boosts chosen but only {expected} allowed"),
                    "from Ancestry",
                ));
            }
            let mut sorted = batch.clone();
            sorted.sort();
            let mut deduped = sorted.clone();
            deduped.dedup();
            if sorted.len() != deduped.len() {
                out.push(illegal(
                    SLOT_ANCESTRY_FREE_BOOSTS,
                    STEP,
                    "Attribute boosts",
                    "Boosts gained at the same time must go to different attributes",
                    "from Ancestry",
                ));
            }
            out
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    });

    // --- Additional languages ---
    // Multi-select from the ancestry's additional_languages list; the count
    // is dynamic — max(0, Int modifier) + bonus-language effects — and
    // recomputed on every projection, like the trained-skills count. With
    // no list, or a count of zero and nothing picked, the slot is absent
    // (never blocks finalize); it stays visible while stale picks exist so
    // the over-pick flag can point at them.
    let d = data.clone();
    let d_opts = data.clone();
    let d_apply = data.clone();
    let d_desc = data.clone();
    regs.push(SlotRegistration::<Pf2eState> {
        id: SlotId::new(SLOT_ANCESTRY_LANGUAGES),
        step: StepId::new(STEP),
        label: "Additional languages".into(),
        required: true,
        presentation_hint: Box::new(|_| None),
        kind: Box::new(move |state| SlotViewKind::Multi {
            count: state.language_count(),
        }),
        unlock: Box::new(move |state| {
            let list_present = state
                .ancestry
                .as_ref()
                .and_then(|id| d.ancestry(id))
                .map(|a| !a.additional_languages.is_empty())
                .unwrap_or(false);
            if list_present && (state.language_count() > 0 || !state.chosen_languages.is_empty()) {
                Availability::Open
            } else {
                Availability::Hidden
            }
        }),
        dependents: vec![],
        options: Box::new(move |state| {
            let count = state.language_count();
            language_options(&d_opts, state, &state.chosen_languages, count, false)
        }),
        apply: Box::new(move |state, decision| {
            let ids = sel_multi(&decision.selection)?;
            state.chosen_languages = known_languages(&d_apply, ids)?;
            Ok(())
        }),
        validate: Box::new(move |state, decision| {
            let expected = state.language_count() as usize;
            let picked = state.chosen_languages.len();
            let mut out = Vec::new();
            if expected > 0 && (decision.is_none() || picked < expected) {
                out.push(incomplete(
                    SLOT_ANCESTRY_LANGUAGES,
                    STEP,
                    "Languages",
                    &format!(
                        "{} additional language choice(s) left",
                        expected - picked.min(expected)
                    ),
                    "from Ancestry",
                ));
            }
            if picked > expected {
                out.push(illegal(
                    SLOT_ANCESTRY_LANGUAGES,
                    STEP,
                    "Languages",
                    &format!(
                        "{picked} languages selected but only {expected} allowed \
                         (did Intelligence change?)"
                    ),
                    "from Ancestry",
                ));
            }
            let mut sorted = state.chosen_languages.clone();
            sorted.sort();
            let mut deduped = sorted.clone();
            deduped.dedup();
            if sorted.len() != deduped.len() {
                out.push(illegal(
                    SLOT_ANCESTRY_LANGUAGES,
                    STEP,
                    "Languages",
                    "Each additional language must be different",
                    "from Ancestry",
                ));
            }
            out
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    });

    // --- Languages a level earns ---
    for level in 2..=data.max_advancement_level() {
        let (slot, step) = (slot_level_languages(level), step_level(level));
        let (d, d_apply, d_desc) = (data.clone(), data.clone(), data.clone());
        let (slot_v, step_v) = (slot.clone(), step.clone());
        let earned = move |state: &Pf2eState| {
            let earned = state.build.level_languages.get(&level);
            earned.copied().unwrap_or(0)
        };
        regs.push(SlotRegistration::<Pf2eState> {
            id: SlotId::new(&slot),
            step: StepId::new(&step),
            label: format!("New languages (level {level})"),
            required: true,
            presentation_hint: Box::new(|_| None),
            kind: Box::new(move |state| SlotViewKind::Multi {
                count: earned(state),
            }),
            unlock: Box::new(move |state| {
                match earned(state) > 0 || state.level_languages.contains_key(&level) {
                    true => Availability::Open,
                    false => Availability::Hidden,
                }
            }),
            dependents: vec![],
            options: Box::new(move |state| {
                let own = state.level_languages.get(&level);
                let own = own.map_or(&[][..], Vec::as_slice);
                language_options(&d, state, own, earned(state), false)
            }),
            apply: Box::new(move |state, decision| {
                let ids = sel_multi(&decision.selection)?;
                let languages = known_languages(&d_apply, ids)?;
                state.level_languages.insert(level, languages);
                Ok(())
            }),
            validate: Box::new(move |state, _| {
                let own = state.level_languages.get(&level);
                let own = own.map_or(&[][..], Vec::as_slice);
                let mut out = count_entries(
                    &slot_v,
                    &step_v,
                    "language",
                    own.len(),
                    earned(state) as usize,
                    || format!("Level {level}"),
                );
                let elsewhere = state.level_languages.iter().filter(|(l, _)| **l != level);
                let before: Vec<&String> = (state.chosen_languages.iter())
                    .chain(&state.build.languages)
                    .chain(elsewhere.flat_map(|(_, picked)| picked))
                    .collect();
                for (i, lang) in own.iter().enumerate() {
                    if own[..i].contains(lang) || before.contains(&lang) {
                        let message = format!("{lang} is already known");
                        out.push(illegal(
                            &slot_v,
                            &step_v,
                            "Extra languages",
                            &message,
                            &format!("from Level {level}"),
                        ));
                    }
                }
                out
            }),
            meters: Box::new(|_, _| vec![]),
            describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
        });
    }

    regs
}

/// The names behind language option IDs.
fn known_languages(data: &RulesData, ids: &[OptionId]) -> Result<Vec<String>, ApplyError> {
    let all = data.languages();
    ids.iter()
        .map(|id| {
            all.iter()
                .find(|lang| lang_option_id(lang) == id.as_str())
                .map(|lang| lang.to_string())
                .ok_or_else(|| ApplyError::new(format!("unknown language '{id}'")))
        })
        .collect()
}
