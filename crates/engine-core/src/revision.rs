//! Pure revision planning. Levels are delimited by ruleset-owned advance
//! decisions, never inferred from slot names or presentation strings.
use crate::{AppendOutcome, Ruleset};
use std::collections::BTreeSet;
use types::{ChecklistEntry, ChecklistSeverity, Decision, DecisionInput, DmAbility, SlotId};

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

/// Everything each level's own checklist says about a build, judged while
/// that level was the current one. A final-level sheet alone is not proof
/// that earlier levels were complete.
pub fn problems(rs: &dyn Ruleset, log: &[Decision]) -> Result<Vec<(u32, ChecklistEntry)>, String> {
    let mut out = Vec::new();
    for (i, (_, end)) in stage_ranges(rs, log).iter().enumerate() {
        let entries = rs.engine().revalidate(&log[..*end]);
        let entries = entries.map_err(|e| e.to_string())?;
        out.extend(entries.into_iter().map(|e| (i as u32 + 1, e)));
    }
    Ok(out)
}

/// What a finished build carries that today's rules would not let it
/// finish with, in words for the review: missing choices, refused picks,
/// answers nothing asks for. A choice missing since an earlier level is
/// said once, and not at all when a later level answered it.
pub fn notices(rs: &dyn Ruleset, log: &[Decision]) -> Result<Vec<String>, String> {
    let mut seen = BTreeSet::new();
    let ranges = stage_ranges(rs, log);
    Ok(problems(rs, log)?
        .into_iter()
        .filter(|(level, e)| {
            let again = rs.asked_again_in(&e.slot);
            let missing = e.severity == ChecklistSeverity::Incomplete;
            let later = &log[ranges[*level as usize - 1].1..];
            let answers = |d: &Decision| d.slot == e.slot || Some(&d.slot) == again.as_ref();
            if missing && later.iter().any(answers) {
                return false;
            }
            if let Some(again) = again {
                seen.insert((again, e.message.clone()));
            }
            seen.insert((e.slot.clone(), e.message.clone()))
        })
        .map(|(level, e)| format!("Level {level} · {}: {}", e.rule, e.message))
        .collect())
}

/// Problems a corrected build may keep, because the finished build it
/// started from already had them.
#[derive(Default)]
pub struct Tolerated {
    known: BTreeSet<(u32, SlotId, String)>,
    /// The first level being corrected: its own choices must be made.
    corrected_from: u32,
}

impl Tolerated {
    pub fn of(
        rs: &dyn Ruleset,
        baseline: &[Decision],
        corrected_from: u32,
    ) -> Result<Tolerated, String> {
        let known = problems(rs, baseline)?
            .into_iter()
            .map(|(level, e)| (level, e.slot, e.message))
            .collect();
        Ok(Tolerated {
            known,
            corrected_from,
        })
    }

    fn allows(&self, rs: &dyn Ruleset, level: u32, e: &ChecklistEntry) -> bool {
        let reopened = level >= self.corrected_from
            && e.severity == ChecklistSeverity::Incomplete
            && rs.unfinished_step().as_ref() != Some(&e.step);
        !reopened
            && self
                .known
                .contains(&(level, e.slot.clone(), e.message.clone()))
    }
}

/// Check every level of a build, refusing anything `tolerated` does not
/// cover.
pub fn validate_levels(
    rs: &dyn Ruleset,
    log: &[Decision],
    tolerated: &Tolerated,
    abilities: &[DmAbility],
) -> Result<types::ProjectionView, String> {
    let found = problems(rs, log)?;
    if let Some((level, e)) = found.iter().find(|(l, e)| !tolerated.allows(rs, *l, e)) {
        return Err(format!("Level {level}: {} ({})", e.message, e.slot));
    }
    rs.engine()
        .project(log, abilities)
        .map_err(|e| e.to_string())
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
    // Only what this change breaks counts against it.
    let tolerated = Tolerated::of(rs, log, u32::MAX)?;
    validate_levels(rs, &out, &tolerated, &[])?;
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
