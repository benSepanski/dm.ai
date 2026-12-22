//! Private storage for revision work and evidence. Wire views are built by the
//! routes; canonical operations also carry durable request receipts.
use serde::{Deserialize, Serialize};
use types::{ChoiceChange, Decision, SheetDiff, SheetView, StepId};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Revision {
    pub session: String,
    pub baseline_version: u64,
    pub target_level: u32,
    pub current_level: u32,
    pub boundary: usize,
    pub cursor: StepId,
    pub baseline_log: Vec<Decision>,
    pub baseline_levels: Vec<types::EditLevel>,
    pub levels: Vec<types::EditLevel>,
    pub baseline_sheet: SheetView,
    pub log: Vec<Decision>,
    pub sheet: SheetView,
    pub deltas: Vec<SheetDiff>,
    pub changes: Vec<ChoiceChange>,
    pub rules_version: String,
    pub started_at: u64,
    pub operations: Vec<Operation>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Operation {
    pub id: String,
    /// Canonical typed request serialized once; never a client-chosen hash.
    pub payload: String,
    pub action: String,
    pub at_millis: u64,
    pub removed: Vec<Decision>,
    pub added: Vec<Decision>,
    pub changes: Vec<ChoiceChange>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct RevisionEntry {
    pub sequence: u64,
    pub outcome: String,
    pub reason: String,
    pub at_millis: u64,
    pub revision: Revision,
}

pub(crate) fn validate(
    revision: Option<&Revision>,
    history: &[RevisionEntry],
    finalized: bool,
    has_tail: bool,
) -> Result<(), String> {
    if revision.is_some() && (!finalized || has_tail) {
        return Err("revision cannot coexist with creation or pending level".into());
    }
    let mut receipts = std::collections::BTreeSet::new();
    let mut sessions = std::collections::BTreeSet::new();
    let mut seq = 0;
    for e in history {
        if e.sequence <= seq
            || !matches!(
                e.outcome.as_str(),
                "applied" | "canceled" | "unchanged" | "details"
            )
        {
            return Err("invalid revision history sequence/outcome".into());
        }
        seq = e.sequence;
    }
    for r in history.iter().map(|e| &e.revision).chain(revision) {
        if r.session.is_empty()
            || !sessions.insert(&r.session)
            || r.boundary > r.log.len()
            || r.current_level == 0
            || r.current_level > r.target_level
            || r.rules_version.is_empty()
            || r.operations.is_empty()
        {
            return Err("invalid revision workspace or snapshot".into());
        }
        for log in [&r.log, &r.baseline_log] {
            let mut ids = std::collections::BTreeSet::new();
            let mut slots = std::collections::BTreeSet::new();
            if log
                .iter()
                .enumerate()
                .any(|(i, d)| d.order as usize != i || !ids.insert(&d.id) || !slots.insert(&d.slot))
            {
                return Err("invalid revision decision sequence".into());
            }
        }
        for op in &r.operations {
            let request = serde_json::from_str::<types::EditRequest>(&op.payload)
                .map_err(|_| "invalid revision receipt payload")?;
            let initial = matches!(
                request.action,
                types::EditAction::Start { .. } | types::EditAction::Details { .. }
            );
            if op.id.is_empty()
                || !receipts.insert(&op.id)
                || request.operation_id != op.id
                || action_name(&request.action) != op.action
                || (initial && (request.session.is_some() || request.operation_id != r.session))
                || (!initial && request.session.as_deref() != Some(r.session.as_str()))
            {
                return Err("invalid or duplicate revision receipt".into());
            }
        }
    }
    Ok(())
}

/// One canonical action spelling for storage and receipt validation.
pub(crate) fn action_name(action: &types::EditAction) -> &'static str {
    use types::EditAction::*;
    match action {
        Start { .. } => "start",
        Reopen { .. } => "reopen",
        Confirm { .. } => "confirm",
        Clear { .. } => "clear",
        Roll { .. } => "roll",
        Reuse { .. } => "reuse",
        Continue => "continue",
        Apply { .. } => "apply",
        Cancel => "cancel",
        Step { .. } => "step",
        Details { .. } => "details",
    }
}

impl Revision {
    /// Rule-dependent markers are checked only against their original pin.
    pub(crate) fn validate_markers(&self, rs: &dyn engine_core::Ruleset) -> Result<(), String> {
        if self.rules_version != rs.rules_version() {
            return Ok(());
        }
        let ranges = engine_core::revision::stage_ranges(rs, &self.log);
        let expected_boundary = if ranges.len() == 1 {
            0
        } else {
            ranges.last().unwrap().0 + 1
        };
        if self.current_level as usize != ranges.len()
            || self.target_level as usize
                != engine_core::revision::stage_ranges(rs, &self.baseline_log).len()
            || self.boundary != expected_boundary
        {
            return Err(
                "Revision level markers are inconsistent; cancel this revision before editing"
                    .into(),
            );
        }
        Ok(())
    }
}
