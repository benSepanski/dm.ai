//! Pure revision planning. Levels are delimited by ruleset-owned advance
//! decisions, never inferred from slot names or presentation strings.
use crate::{AppendOutcome, Ruleset};
use std::collections::BTreeSet;
use types::{Decision, DecisionInput, DmAbility, SlotId};

pub fn stage_ranges(rs: &dyn Ruleset, log: &[Decision]) -> Vec<(usize, usize)> {
    let mut starts = vec![0];
    for (i, d) in log.iter().enumerate() {
        if rs.is_advance_slot(&d.slot) {
            starts.push(i);
        }
    }
    starts
        .iter()
        .enumerate()
        .map(|(i, start)| (*start, starts.get(i + 1).copied().unwrap_or(log.len())))
        .collect()
}

pub fn reopen(
    rs: &dyn Ruleset,
    log: &[Decision],
    level: u32,
) -> Result<(Vec<Decision>, usize), String> {
    if level == 0 {
        return Err("choose a recorded level to reopen".into());
    }
    let ranges = stage_ranges(rs, log);
    let (start, end) = *ranges
        .get(level as usize - 1)
        .ok_or("that level is not in this working build")?;
    let retained = log[..end].to_vec();
    rs.engine().folds(&retained).map_err(|e| e.to_string())?;
    Ok((retained, if level == 1 { 0 } else { start + 1 }))
}

/// Replay each decision through append (including unlock/shape checks), then
/// validate each level while its own checklist is live. A final-level sheet
/// alone is not proof that earlier levels were complete.
pub fn validate_levels(
    rs: &dyn Ruleset,
    log: &[Decision],
    abilities: &[DmAbility],
) -> Result<types::ProjectionView, String> {
    for (i, d) in log.iter().enumerate() {
        if rs.is_advance_slot(&d.slot) {
            complete(rs, &log[..i])?;
        }
    }
    complete(rs, log)?;
    rs.engine()
        .project(log, abilities)
        .map_err(|e| e.to_string())
}

pub fn complete(rs: &dyn Ruleset, log: &[Decision]) -> Result<(), String> {
    let entries = rs.engine().revalidate(log).map_err(|e| e.to_string())?;
    if !entries.is_empty() {
        let level = rs.level_of(log).map_err(|e| e.to_string())?;
        let first = &entries[0];
        return Err(format!("Level {level}: {} ({})", first.message, first.slot));
    }
    Ok(())
}

pub fn writable(
    rs: &dyn Ruleset,
    log: &[Decision],
    boundary: usize,
    slot: &SlotId,
) -> Result<(), String> {
    if rs.is_advance_slot(slot) {
        return Err("levels advance through Continue, not a choice".into());
    }
    // Only the open steps are read here; the sheet is thrown away.
    let active = rs.engine().project(log, &[]).map_err(|e| e.to_string())?;
    if !active
        .steps
        .iter()
        .any(|step| step.slots.iter().any(|s| s.id == *slot))
    {
        return Err("reopen this choice's level before editing it".into());
    }
    let mut affected = vec![slot.clone()];
    if let Ok(preview) = rs.engine().clear_preview(log, slot) {
        affected.extend(preview.cleared.into_iter().map(|d| d.slot));
    }
    if log[..boundary.min(log.len())]
        .iter()
        .any(|d| affected.contains(&d.slot))
    {
        return Err(
            "this change affects a completed earlier level; reopen that level first".into(),
        );
    }
    Ok(())
}

pub fn narrative(
    rs: &dyn Ruleset,
    log: &[Decision],
    changes: Vec<DecisionInput>,
) -> Result<Vec<Decision>, String> {
    let allowed = rs.narrative_slots();
    let mut seen = BTreeSet::new();
    let mut out = log.to_vec();
    for input in changes {
        if !allowed.contains(&input.slot) || !seen.insert(input.slot.clone()) {
            return Err("details may change each narrative field only once".into());
        }
        if let Some(i) = out.iter().position(|d| d.slot == input.slot) {
            out[i] = input.into_decision(i as u32);
        } else {
            let i = out
                .iter()
                .position(|d| rs.is_advance_slot(&d.slot))
                .unwrap_or(out.len());
            out.insert(i, input.into_decision(i as u32));
        }
    }
    for (i, d) in out.iter_mut().enumerate() {
        d.order = i as u32;
    }
    validate_levels(rs, &out, &[])?;
    Ok(out)
}

pub fn edit_preview(
    rs: &dyn Ruleset,
    log: &[Decision],
    candidates: Vec<DecisionInput>,
    abilities: &[DmAbility],
) -> Result<types::ProjectionView, String> {
    let mut changed = log.to_vec();
    for candidate in candidates {
        changed = match rs
            .engine()
            .amend(&changed, candidate)
            .map_err(|e| e.to_string())?
        {
            AppendOutcome::Appended(log) => log,
            AppendOutcome::AlreadyPresent => changed,
        };
    }
    rs.engine()
        .project(&changed, abilities)
        .map_err(|e| e.to_string())
}
