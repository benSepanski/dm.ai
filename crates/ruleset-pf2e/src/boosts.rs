//! The four free attribute boosts, at creation and at the levels whose
//! table grants them. Not a kind module.

use std::sync::Arc;

use engine_core::{Availability, SlotRegistration};
use types::{ChecklistEntry, OptionView, SlotId, SlotViewKind, StepId};

use crate::data::{LevelChoice, RulesData};
use crate::mechanics::{
    attribute_options, describe_selection, format_signed, illegal, incomplete, sel_attributes,
    slot_level_boosts, step_level, Attribute, Pf2eState, SLOT_FREE_BOOSTS,
};

const STEP: &str = crate::mechanics::STEP_BOOSTS;
const COUNT: usize = 4;

fn problems(slot: &str, step: &str, batch: &[Attribute], source: &str) -> Vec<ChecklistEntry> {
    let rule = "Attribute boosts";
    let mut out = Vec::new();
    if batch.len() < COUNT {
        let message = format!("{} free boost(s) left", COUNT - batch.len());
        out.push(incomplete(slot, step, rule, &message, source));
    }
    if batch.len() > COUNT {
        let message = format!("{} boosts chosen but only {COUNT} allowed", batch.len());
        out.push(illegal(slot, step, rule, &message, source));
    }
    if (1..batch.len()).any(|i| batch[..i].contains(&batch[i])) {
        let message = "Boosts gained at the same time must go to different attributes";
        out.push(illegal(slot, step, rule, message, "Player Core pg. 19"));
    }
    out
}

/// What a boost at this level does to each attribute, past +4 included.
fn level_options(state: &Pf2eState, level: u32) -> Vec<OptionView> {
    attribute_options(|_| None)
        .into_iter()
        .map(|mut o| {
            if let Some(attr) = Attribute::from_option_id(&o.id) {
                let before = state.build_modifier(attr, level - 1);
                let mut boosted = state.clone();
                boosted.level_boosts.insert(level, vec![attr]);
                let after = boosted.build_modifier(attr, level);
                o.summary = if after > before {
                    format!("{} → {}", format_signed(before), format_signed(after))
                } else {
                    format!(
                        "{}, halfway to {}",
                        format_signed(before),
                        format_signed(before + 1)
                    )
                };
            }
            o
        })
        .collect()
}

pub fn registrations(data: &Arc<RulesData>) -> Vec<SlotRegistration<Pf2eState>> {
    let d_desc = data.clone();
    let mut regs = vec![SlotRegistration::<Pf2eState> {
        id: SlotId::new(SLOT_FREE_BOOSTS),
        step: StepId::new(STEP),
        label: "Free attribute boosts".into(),
        required: true,
        presentation_hint: Box::new(|_| Some("attribute-boosts".into())),
        kind: Box::new(|_| SlotViewKind::Multi {
            count: COUNT as u32,
        }),
        unlock: Box::new(|_| Availability::Open),
        dependents: vec![],
        options: Box::new(|_| attribute_options(|_| None)),
        apply: Box::new(|state, decision| {
            let attrs = sel_attributes(&decision.selection)?;
            state.boost_batches.insert("free".into(), attrs);
            Ok(())
        }),
        validate: Box::new(|state, _| {
            let batch = state.boost_batches.get("free").cloned().unwrap_or_default();
            problems(SLOT_FREE_BOOSTS, STEP, &batch, "character creation")
        }),
        meters: Box::new(|_, _| vec![]),
        describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
    }];
    for level in 2..=data.max_advancement_level() {
        if !data.any_level_opens(level, LevelChoice::AttributeBoosts) {
            continue;
        }
        let (slot, step) = (slot_level_boosts(level), step_level(level));
        let (d_unlock, d_desc) = (data.clone(), data.clone());
        let (slot_v, step_v) = (slot.clone(), step.clone());
        regs.push(SlotRegistration::<Pf2eState> {
            id: SlotId::new(&slot),
            step: StepId::new(&step),
            label: format!("Attribute boosts (level {level})"),
            required: true,
            presentation_hint: Box::new(|_| Some("attribute-boosts".into())),
            kind: Box::new(|_| SlotViewKind::Multi {
                count: COUNT as u32,
            }),
            unlock: Box::new(move |state| {
                let class = state.class.as_deref();
                match state.level() as u32 >= level
                    && d_unlock.level_opens(class, level, LevelChoice::AttributeBoosts)
                {
                    true => Availability::Open,
                    false => Availability::Hidden,
                }
            }),
            dependents: vec![],
            options: Box::new(move |state| level_options(state, level)),
            apply: Box::new(move |state, decision| {
                let attrs = sel_attributes(&decision.selection)?;
                state.level_boosts.insert(level, attrs);
                Ok(())
            }),
            validate: Box::new(move |state, _| {
                let batch = state.level_boosts.get(&level).cloned().unwrap_or_default();
                problems(&slot_v, &step_v, &batch, &format!("from Level {level}"))
            }),
            meters: Box::new(|_, _| vec![]),
            describe: Box::new(move |sel| describe_selection(&d_desc, sel)),
        });
    }
    regs
}
