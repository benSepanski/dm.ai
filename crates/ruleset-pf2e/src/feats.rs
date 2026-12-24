//! Feats kind: the creation class feat and every level's feat slots. What
//! a feat goes on to ask is the followups module's; what makes one
//! eligible is the catalog's.

use std::sync::Arc;

use engine_core::{ApplyError, Availability, SlotRegistration};
use types::{ChecklistEntry, SlotId, SlotViewKind, StepId};

use crate::build::FEAT_SLOTS;
use crate::catalog::{feat_options, feat_problem, Drawn, Pool};
use crate::data::{LevelChoice, RulesData};
use crate::followups::dependents;
use crate::mechanics::{
    capitalize, describe_selection, illegal, incomplete, sel_single, step_level, Pf2eState,
    SLOT_CLASS_FEAT,
};

const STEP: &str = crate::mechanics::STEP_CLASS;

/// A held feat the rules would refuse today, as a checklist entry.
pub fn refused(
    data: &RulesData,
    state: &Pf2eState,
    slot: &str,
    step: &str,
    id: &str,
    pool: &Pool,
) -> Vec<ChecklistEntry> {
    let Some(feat) = data.feat(id) else {
        return vec![];
    };
    feat_problem(data, state, slot, &feat, pool)
        .map(|reason| {
            let message = format!("{} is not allowed: {reason}", feat.name);
            illegal(slot, step, "Feat", &message, &format!("from {}", feat.name))
        })
        .into_iter()
        .collect()
}

fn known_feat(data: &RulesData, id: &str) -> Result<String, ApplyError> {
    data.feat(id)
        .map(|f| f.id.to_string())
        .ok_or_else(|| ApplyError::new(format!("unknown feat '{id}'")))
}

pub fn registrations(data: &Arc<RulesData>) -> Vec<SlotRegistration<Pf2eState>> {
    let mut regs = Vec::new();
    for level in 2..=data.max_advancement_level() {
        for (choice, slot) in FEAT_SLOTS {
            if data.any_level_opens(level, choice) {
                regs.push(level_feat(data, level, choice, slot(level)));
            }
        }
    }

    // --- The class feat ---
    let pool = || Pool::level(Drawn::Class, 1);
    let (d, d_unlock, d_apply, d_val, d_desc) = (
        data.clone(),
        data.clone(),
        data.clone(),
        data.clone(),
        data.clone(),
    );
    regs.push(SlotRegistration::<Pf2eState> {
        id: SlotId::new(SLOT_CLASS_FEAT),
        step: StepId::new(STEP),
        label: "Class feat".into(),
        required: true,
        presentation_hint: Box::new(|_| None),
        kind: Box::new(|_| SlotViewKind::Single),
        unlock: Box::new(move |state| match &state.class {
            // A class whose table grants no level-1 class feat (the
            // Wizard) hides the slot entirely.
            Some(id) => match d_unlock.class(id) {
                Some(c) if !c.level1_class_feat => Availability::Hidden,
                _ => Availability::Open,
            },
            None => Availability::Locked {
                reason: "choose a class first".into(),
            },
        }),
        dependents: dependents(SLOT_CLASS_FEAT),
        options: Box::new(move |state| feat_options(&d, state, SLOT_CLASS_FEAT, &pool())),
        apply: Box::new(move |state, decision| {
            let id = sel_single(&decision.selection)?;
            state.class_feat = Some(known_feat(&d_apply, id.as_str())?);
            Ok(())
        }),
        validate: Box::new(move |state, _| match (&state.class, &state.class_feat) {
            (None, _) => vec![],
            (Some(_), Some(id)) => refused(&d_val, state, SLOT_CLASS_FEAT, STEP, id, &pool()),
            (Some(_), None) => vec![incomplete(
                SLOT_CLASS_FEAT,
                STEP,
                "Class feat",
                "Choose a level-1 class feat",
                "from Class",
            )],
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    });
    regs
}

/// One feat slot of one level: distinct per level, hidden until the
/// character gets there, required from then on.
fn level_feat(
    data: &Arc<RulesData>,
    level: u32,
    choice: LevelChoice,
    slot: String,
) -> SlotRegistration<Pf2eState> {
    let step = step_level(level);
    let label = choice.label();
    let pool = move || {
        let drawn = match choice {
            LevelChoice::ClassFeat => Drawn::Class,
            LevelChoice::SkillFeat => Drawn::Skill,
            LevelChoice::GeneralFeat => Drawn::General,
            LevelChoice::AncestryFeat => Drawn::Ancestry,
            LevelChoice::AttributeBoosts | LevelChoice::SkillIncrease => Drawn::Nothing,
        };
        Pool::level(drawn, level)
    };
    let (d, d_unlock, d_apply, d_val, d_desc) = (
        data.clone(),
        data.clone(),
        data.clone(),
        data.clone(),
        data.clone(),
    );
    let (slot_o, slot_v) = (slot.clone(), slot.clone());
    SlotRegistration::<Pf2eState> {
        id: SlotId::new(&slot),
        step: StepId::new(&step),
        label: format!("{} (level {level})", capitalize(label)),
        required: true,
        presentation_hint: Box::new(|_| None),
        kind: Box::new(|_| SlotViewKind::Single),
        unlock: Box::new(move |state| opens(&d_unlock, state, level, choice)),
        dependents: dependents(&slot),
        options: Box::new(move |state| feat_options(&d, state, &slot_o, &pool())),
        apply: Box::new(move |state, decision| {
            let id = known_feat(&d_apply, sel_single(&decision.selection)?.as_str())?;
            state.level_feats.insert((level, choice), id);
            Ok(())
        }),
        validate: Box::new(
            move |state, _| match state.level_feats.get(&(level, choice)) {
                Some(id) => refused(&d_val, state, &slot_v, &step, id, &pool()),
                None => {
                    let article = match choice {
                        LevelChoice::AncestryFeat => "an",
                        _ => "a",
                    };
                    vec![incomplete(
                        &slot_v,
                        &step,
                        &capitalize(label),
                        &format!("Choose {article} {label} (level {level})"),
                        &format!("from Level {level}"),
                    )]
                }
            },
        ),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    }
}

/// Open once the character reaches a level whose class table has this.
fn opens(data: &RulesData, state: &Pf2eState, level: u32, choice: LevelChoice) -> Availability {
    let reached = state.level() as u32 >= level;
    match reached && data.level_opens(state.class.as_deref(), level, choice) {
        true => Availability::Open,
        false => Availability::Hidden,
    }
}
