//! The further choices feats, heritages and features ask for. Every place
//! that can hold one has the same short list of slots, and each slot asks
//! whatever `build::resolve` says its holder needs next. A choice whose
//! level finished without it is asked again, once, in the "Unfinished from
//! earlier levels" step of the next level.

use std::sync::Arc;

use engine_core::{ApplyError, Availability, SlotRegistration};
use types::{ChecklistEntry, Selection, SlotId, SlotViewKind, StepId};

use crate::build::{followup_slot, late_slot, Answer, Asked, Question, FEAT_SLOTS, FOLLOWUPS};
use crate::catalog::question_options;
use crate::data::RulesData;
use crate::mechanics::{
    describe_selection, illegal, incomplete, lore_name_from_text, slot_level_features, step_level,
    Pf2eState, SLOT_ANCESTRY_FEAT, SLOT_BACKGROUND, SLOT_CLASS_FEAT, SLOT_FEAT_GENERAL_FEAT,
    SLOT_FEAT_LORE, SLOT_FEAT_SKILLS, SLOT_HERITAGE, SLOT_HERITAGE_GENERAL_FEAT,
    SLOT_HERITAGE_SKILLS, SLOT_NATURAL_AMBITION, SLOT_PROFICIENCY_CHOICE, STEP_ANCESTRY,
    STEP_BACKGROUND, STEP_CLASS, STEP_UNFINISHED,
};

/// How a question reads as a card title.
pub fn title(asked: &Asked) -> String {
    let from = &asked.source;
    match &asked.question {
        Question::Skills { count: 1, .. } => format!("Skill from {from}"),
        Question::Skills { .. } => format!("Skills from {from}"),
        Question::Lore => format!("Lore from {from}"),
        Question::Feat { .. } => format!("Feat from {from}"),
        Question::Proficiency { .. } => format!("Proficiency from {from}"),
        Question::WeaponGroup => format!("Weapon group for {from}"),
        Question::Languages { .. } => format!("Languages from {from}"),
        Question::Specialty { prompt, .. } => format!("{from}: {}", prompt.to_lowercase()),
        Question::Ancestry => format!("Ancestry for {from}"),
        Question::Heritage { .. } => format!("Heritage from {from}"),
    }
}

fn wanted(question: &Question) -> usize {
    match question {
        Question::Skills { count, .. } | Question::Languages { count } => *count as usize,
        _ => 1,
    }
}

/// A question that is open: nobody answered it, and its level is over.
pub fn overdue(asked: &Asked, state: &Pf2eState) -> bool {
    asked.answer.is_none() && asked.level < state.level() as u32
}

/// Whether the "unfinished" step has anything to show at this level.
pub fn unfinished(state: &Pf2eState) -> bool {
    state
        .build
        .asked
        .iter()
        .any(|a| overdue(a, state) || answered_now(a, state))
}

fn answered_now(asked: &Asked, state: &Pf2eState) -> bool {
    asked.late
        && asked
            .answer
            .as_ref()
            .is_some_and(|a| a.level == state.level() as u32)
}

struct Slot {
    id: String,
    step: String,
    label: String,
    dependents: Vec<SlotId>,
}

fn known(data: &RulesData, id: &str) -> bool {
    [crate::build::GROUP, crate::build::PICK, crate::build::LORE]
        .iter()
        .any(|prefix| id.starts_with(prefix))
        || data.any_feat(id).is_some()
        || data.skill(id).is_some()
        || data.ancestry(id).is_some()
        || data.heritage(id).is_some()
        || crate::data::ProficiencyTarget::from_option_id(id).is_some()
        || (data.languages().iter()).any(|l| crate::mechanics::lang_option_id(l) == id)
}

fn problems(
    data: &RulesData,
    state: &Pf2eState,
    asked: &Asked,
    slot: &str,
    step: &str,
) -> Vec<ChecklistEntry> {
    let source = format!("from {}", asked.source);
    let rule = title(asked);
    let Some(answer) = &asked.answer else {
        let left = wanted(&asked.question);
        let message = match &asked.question {
            Question::Skills { .. } => format!("{left} skill choice(s) left"),
            Question::Languages { .. } => format!("{left} language choice(s) left"),
            Question::Lore => format!("Name the Lore skill from {}", asked.source),
            _ => format!("Make the choice {} asks for", asked.source),
        };
        return vec![incomplete(slot, step, &rule, &message, &source)];
    };
    let mut out = Vec::new();
    if matches!(asked.question, Question::Lore) {
        if answer.text.is_none() {
            out.push(illegal(slot, step, &rule, "Name a Lore skill", &source));
        }
        return out;
    }
    let (picked, wanted) = (answer.ids.len(), wanted(&asked.question));
    if picked < wanted {
        let message = format!("{} choice(s) left", wanted - picked);
        out.push(incomplete(slot, step, &rule, &message, &source));
    } else if picked > wanted {
        let message = format!("{picked} chosen but only {wanted} allowed");
        out.push(illegal(slot, step, &rule, &message, &source));
    }
    let options = question_options(data, state, asked);
    for (i, id) in answer.ids.iter().enumerate() {
        let name = data.choice_name(id);
        let duplicate =
            (state.build.duplicates.iter()).find(|(s, skill, _)| s == slot && skill == id);
        let reason = if let Some((_, _, owner)) = duplicate {
            Some(format!(
                "{name} now comes from {owner} — pick a different skill"
            ))
        } else if answer.ids[..i].contains(id) {
            Some(format!("{name} is chosen twice"))
        } else {
            match options.iter().find(|o| o.id.as_str() == id) {
                Some(o) => (o.unavailable_reason.as_ref()).map(|r| format!("{name}: {r}")),
                None => Some(format!("{name} is not offered here any more")),
            }
        };
        if let Some(reason) = reason {
            out.push(illegal(slot, step, &rule, &reason, &source));
        }
    }
    out
}

fn registration(data: &Arc<RulesData>, slot: Slot, base: &str) -> SlotRegistration<Pf2eState> {
    let late = slot.id != base;
    let base: Arc<str> = base.into();
    let (id, step) = (slot.id.clone(), slot.step.clone());
    let (d_opts, d_apply, d_val, d_desc) = (data.clone(), data.clone(), data.clone(), data.clone());
    let (b_hint, b_kind, b_unlock, b_opts, b_val) = (
        base.clone(),
        base.clone(),
        base.clone(),
        base.clone(),
        base.clone(),
    );
    SlotRegistration::<Pf2eState> {
        id: SlotId::new(&slot.id),
        step: StepId::new(&slot.step),
        label: slot.label,
        required: true,
        presentation_hint: Box::new(move |state| {
            let asked = state.build.asked_at(&b_hint)?;
            matches!(asked.question, Question::Feat { .. }).then(|| "feat-list".into())
        }),
        kind: Box::new(
            move |state| match state.build.asked_at(&b_kind).map(|a| &a.question) {
                Some(Question::Lore) => SlotViewKind::Text { multiline: false },
                Some(Question::Languages { count }) => SlotViewKind::Multi { count: *count },
                Some(Question::Skills { count, .. }) if *count > 1 => {
                    SlotViewKind::Multi { count: *count }
                }
                _ => SlotViewKind::Single,
            },
        ),
        unlock: Box::new(move |state| {
            let own = if late {
                state.answers.get(&late_slot(&b_unlock))
            } else {
                state.answers.get(&*b_unlock)
            };
            let shown = match state.build.asked_at(&b_unlock) {
                // An answer nothing asks for any more stays in sight of
                // the level that holds it, so it can be named and cleared.
                None => own.is_some_and(|a| a.level == state.level() as u32),
                Some(a) if late => overdue(a, state) || answered_now(a, state),
                Some(a) if a.answer.is_some() => !a.late,
                Some(a) => !overdue(a, state),
            };
            match shown {
                true => Availability::Open,
                false => Availability::Hidden,
            }
        }),
        dependents: slot.dependents,
        options: Box::new(move |state| {
            state
                .build
                .asked_at(&b_opts)
                .map(|a| question_options(&d_opts, state, a))
                .unwrap_or_default()
        }),
        apply: Box::new(move |state, decision| {
            let (ids, text) = match &decision.selection {
                Selection::Option(id) => (vec![id.as_str().to_string()], None),
                Selection::Options(ids) => {
                    (ids.iter().map(|i| i.as_str().to_string()).collect(), None)
                }
                Selection::Text(t) => (vec![], Some(lore_name_from_text(t)?)),
                Selection::Rolled(_) => return Err(ApplyError::new("expected a choice")),
            };
            if let Some(id) = ids.iter().find(|id| !known(&d_apply, id)) {
                return Err(ApplyError::new(format!("unknown option '{id}'")));
            }
            let level = state.level() as u32;
            state
                .answers
                .insert(id.clone(), Answer { ids, text, level });
            Ok(())
        }),
        validate: Box::new(move |state, decision| {
            let slot = match late {
                true => late_slot(&b_val),
                false => b_val.to_string(),
            };
            match state.build.asked_at(&b_val) {
                Some(asked) => problems(&d_val, state, asked, &slot, &step),
                None if decision.is_some() => vec![illegal(
                    &slot,
                    &step,
                    "Unused answer",
                    "Nothing asks for this choice any more, so it does nothing",
                    "from an earlier rules version",
                )],
                None => vec![],
            }
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    }
}

/// The slots creation has always used, with the holder each serves.
const NAMED: [(&str, &str, &str); 7] = [
    (
        SLOT_HERITAGE_GENERAL_FEAT,
        SLOT_HERITAGE,
        "General feat (heritage)",
    ),
    (SLOT_HERITAGE_SKILLS, SLOT_HERITAGE, "Skill (heritage)"),
    (
        SLOT_FEAT_GENERAL_FEAT,
        SLOT_ANCESTRY_FEAT,
        "General feat (ancestry feat)",
    ),
    (
        SLOT_NATURAL_AMBITION,
        SLOT_ANCESTRY_FEAT,
        "Bonus class feat",
    ),
    (
        SLOT_FEAT_SKILLS,
        SLOT_ANCESTRY_FEAT,
        "Skills (ancestry feat)",
    ),
    (SLOT_PROFICIENCY_CHOICE, "", "Proficiency choice"),
    (SLOT_FEAT_LORE, "", "Lore (feat)"),
];

/// Every slot that clears when the feat, heritage or feature in `holder`
/// changes. A slot any creation feat can use clears with all of them.
pub fn dependents(holder: &str) -> Vec<SlotId> {
    let creation = [
        SLOT_HERITAGE,
        SLOT_ANCESTRY_FEAT,
        SLOT_CLASS_FEAT,
        SLOT_BACKGROUND,
    ];
    let mut out: Vec<String> = NAMED
        .iter()
        .filter(|(_, of, _)| *of == holder || (of.is_empty() && creation.contains(&holder)))
        .map(|(slot, ..)| slot.to_string())
        .collect();
    out.extend((1..=FOLLOWUPS).map(|i| followup_slot(holder, i)));
    with_late(out)
}

fn with_late(slots: Vec<String>) -> Vec<SlotId> {
    slots
        .iter()
        .flat_map(|s| [SlotId::new(s), SlotId::new(late_slot(s))])
        .collect()
}

pub fn registrations(data: &Arc<RulesData>) -> Vec<SlotRegistration<Pf2eState>> {
    let mut slots: Vec<(String, String, String, Vec<SlotId>)> = Vec::new();
    for (slot, holder, label) in NAMED {
        // A feat picked here can ask its own questions through any later
        // slot its holder has.
        let picks_feat = [
            SLOT_HERITAGE_GENERAL_FEAT,
            SLOT_FEAT_GENERAL_FEAT,
            SLOT_NATURAL_AMBITION,
        ]
        .contains(&slot);
        let deps = if picks_feat {
            dependents(holder)
                .into_iter()
                .filter(|d| d.as_str() != slot && d.as_str() != late_slot(slot))
                .collect()
        } else {
            vec![]
        };
        slots.push((slot.into(), STEP_ANCESTRY.into(), label.into(), deps));
    }
    let mut holders: Vec<(String, String, String)> = vec![
        (
            SLOT_HERITAGE.into(),
            STEP_ANCESTRY.into(),
            "Heritage".into(),
        ),
        (
            SLOT_ANCESTRY_FEAT.into(),
            STEP_ANCESTRY.into(),
            "Ancestry feat".into(),
        ),
        (
            SLOT_CLASS_FEAT.into(),
            STEP_CLASS.into(),
            "Class feat".into(),
        ),
        (
            SLOT_BACKGROUND.into(),
            STEP_BACKGROUND.into(),
            "Background".into(),
        ),
    ];
    for level in 2..=data.max_advancement_level() {
        let step = step_level(level);
        holders.push((
            slot_level_features(level),
            step.clone(),
            format!("Class feature (level {level})"),
        ));
        for (choice, slot) in FEAT_SLOTS {
            if data.any_level_opens(level, choice) {
                let label = crate::mechanics::capitalize(choice.label());
                holders.push((
                    slot(level),
                    step.clone(),
                    format!("{label} (level {level})"),
                ));
            }
        }
    }
    for (holder, step, label) in holders {
        for index in 1..=FOLLOWUPS {
            let later = (index + 1..=FOLLOWUPS).map(|i| followup_slot(&holder, i));
            slots.push((
                followup_slot(&holder, index),
                step.clone(),
                format!("{label}: further choice"),
                with_late(later.collect()),
            ));
        }
    }
    let mut regs = Vec::new();
    for (id, step, label, dependents) in slots {
        let late = Slot {
            id: late_slot(&id),
            step: STEP_UNFINISHED.into(),
            label: label.clone(),
            dependents: dependents.clone(),
        };
        let on_time = Slot {
            id: id.clone(),
            step,
            label,
            dependents,
        };
        regs.push(registration(data, on_time, &id));
        regs.push(registration(data, late, &id));
    }
    regs
}
