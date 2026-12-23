//! Random legal characters of either game, sampled through the real engine.
#![allow(dead_code)]
use engine_core::{
    AppendOutcome, Ruleset, Sampler, SlotSuggestion, SuggestionContext, SuggestionPlan,
};
use types::{
    Decision, DecisionId, DecisionInput, DecisionSource, OptionId, OptionView, Selection, SlotId,
    SlotViewKind,
};

/// Which option a slot must take, when a test needs one in particular.
pub type Forced<'a> = &'a dyn Fn(&SuggestionContext) -> Option<OptionId>;

pub fn unforced(_: &SuggestionContext) -> Option<OptionId> {
    None
}

pub fn append(
    rs: &dyn Ruleset,
    log: &[Decision],
    slot: &SlotId,
    selection: Selection,
) -> Result<Vec<Decision>, String> {
    let input = DecisionInput {
        id: DecisionId::new(format!("take.{slot}")),
        slot: slot.clone(),
        selection,
        source: DecisionSource::Random,
    };
    match rs.engine().append(log, input) {
        Ok(AppendOutcome::Appended(log)) => Ok(log),
        Ok(AppendOutcome::AlreadyPresent) => Err("already present".into()),
        Err(e) => Err(e.to_string()),
    }
}

/// One option per group first (scores, boosts), then the rest shuffled.
fn candidates(sampler: &mut Sampler, legal: &[&OptionView]) -> Vec<OptionId> {
    let order = sampler.shuffled(legal);
    let (mut head, mut rest) = (Vec::new(), Vec::new());
    let (mut groups, mut labels) = (Vec::new(), Vec::new());
    for o in order {
        let grouped = o.group.is_some() && legal.iter().any(|x| x.group != o.group);
        if !grouped || groups.contains(&o.group) || labels.contains(&&o.label) {
            rest.push(o.id.clone());
        } else {
            groups.push(o.group.clone());
            labels.push(&o.label);
            head.push(o.id.clone());
        }
    }
    head.extend(rest);
    head
}

/// Fill every open required choice at random, resampling picks a later one
/// left short. Panics when a choice cannot be filled: a dead end.
pub fn fill(
    rs: &dyn Ruleset,
    log: &[Decision],
    sampler: &mut Sampler,
    forced: Forced,
) -> Vec<Decision> {
    try_fill(rs, log, sampler, forced).unwrap_or_else(|e| panic!("dead end: {e}"))
}

pub fn try_fill(
    rs: &dyn Ruleset,
    log: &[Decision],
    sampler: &mut Sampler,
    forced: Forced,
) -> Result<Vec<Decision>, String> {
    let mut suggest = |ctx: &SuggestionContext| -> Option<SlotSuggestion> {
        if *ctx.slot == rs.name_slot() {
            return Some(SlotSuggestion::Text("Seedling".into()));
        }
        if let SlotViewKind::Text { .. } = ctx.kind {
            let topics = rs.text_fill_candidates(ctx.slot);
            return sampler.pick(&topics).cloned().map(SlotSuggestion::Text);
        }
        if let Some(id) = forced(ctx).or_else(|| rs.mint_pin(ctx.slot)) {
            if ctx.options.iter().any(|o| o.available && o.id == id) {
                return Some(SlotSuggestion::Candidates(vec![id]));
            }
        }
        let legal: Vec<&OptionView> = ctx.options.iter().filter(|o| o.available).collect();
        (!legal.is_empty()).then(|| SlotSuggestion::Candidates(candidates(sampler, &legal)))
    };
    let mut current = log.to_vec();
    for _ in 0..12 {
        let plan: SuggestionPlan = rs
            .engine()
            .expand_suggestions(
                &current,
                &mut suggest,
                &|slot| DecisionId::new(format!("random.{slot}")),
                DecisionSource::Random,
            )
            .expect("sampled log replays");
        let flagged: Vec<SlotId> = rs
            .engine()
            .project(&plan.log, &[])
            .expect("sampled log projects")
            .checklist
            .into_iter()
            .map(|e| e.slot)
            .collect();
        if flagged.is_empty() {
            assert!(plan.unresolved.is_empty(), "{:#?}", plan.unresolved);
            return Ok(plan.log);
        }
        // Nothing before this call's own picks is ever touched.
        current = plan.log;
        for slot in flagged {
            if log.iter().all(|d| d.slot != slot) {
                if let Ok(cleared) = rs.engine().clear(&current, &slot) {
                    current = cleared;
                }
            }
        }
    }
    let view = rs.engine().project(&current, &[]).unwrap();
    Err(format!("{:#?}", view.checklist))
}

pub fn class_ids(rs: &dyn Ruleset) -> Vec<OptionId> {
    rs.engine()
        .project(&[], &[])
        .unwrap()
        .steps
        .into_iter()
        .flat_map(|s| s.slots)
        .find(|s| s.id == rs.class_slot())
        .unwrap()
        .options
        .into_iter()
        .map(|o| o.id)
        .collect()
}

pub fn create(
    rs: &dyn Ruleset,
    class: &OptionId,
    sampler: &mut Sampler,
    f: Forced,
) -> Vec<Decision> {
    let log = append(rs, &[], &rs.class_slot(), Selection::Option(class.clone())).unwrap();
    fill(rs, &log, sampler, f)
}

pub fn advance(rs: &dyn Ruleset, log: &[Decision], level: u32) -> Vec<Decision> {
    append(
        rs,
        log,
        &rs.advance_slot(level),
        Selection::Option(rs.advance_option(level)),
    )
    .unwrap()
}

/// Level a finished build at random until `level` or its cap.
pub fn level_to(
    rs: &dyn Ruleset,
    log: &[Decision],
    level: u32,
    sampler: &mut Sampler,
    forced: Forced,
) -> Vec<Decision> {
    let mut log = log.to_vec();
    while let Some(next) = rs.next_level(&log).unwrap().filter(|n| *n <= level) {
        log = fill(rs, &advance(rs, &log, next), sampler, forced);
    }
    log
}
