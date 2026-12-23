//! Private storage for revision work and evidence. Wire views are built by the
//! routes; canonical operations also carry durable request receipts.
use serde::{Deserialize, Serialize};
use types::{ChoiceChange, Decision, DmAbility, SheetDiff, SheetView, StepId};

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
/// One ability with the reason it was given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct AbilityRecord {
    pub ability: DmAbility,
    pub reason: String,
}
/// One recorded add, edit or removal. Also its own durable receipt.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct AbilityChange {
    pub operation_id: String,
    /// Canonical typed request, serialized once.
    pub payload: String,
    pub rules_version: String,
    pub before: Option<AbilityRecord>,
    pub after: Option<AbilityRecord>,
    /// What the ability moved.
    pub differences: Vec<SheetDiff>,
    /// Stored values that had already drifted, corrected by the same save.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub recalculated: Vec<SheetDiff>,
}
/// What a history entry records, stored under the key of its kind:
/// `"revision": {…}` exactly as v7 wrote it, or `"ability": {…}`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EntryBody {
    Revision(Box<Revision>),
    Ability(Box<AbilityChange>),
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(try_from = "RawEntry")]
pub(crate) struct RevisionEntry {
    pub sequence: u64,
    pub outcome: String,
    pub reason: String,
    pub at_millis: u64,
    #[serde(flatten)]
    pub body: EntryBody,
}
/// The read shape. Flattening an enum on read would buffer every entry of a
/// long archive as untyped values first.
#[derive(Deserialize)]
struct RawEntry {
    sequence: u64,
    outcome: String,
    reason: String,
    at_millis: u64,
    revision: Option<Box<Revision>>,
    ability: Option<Box<AbilityChange>>,
}
impl TryFrom<RawEntry> for RevisionEntry {
    type Error = &'static str;
    fn try_from(raw: RawEntry) -> Result<Self, Self::Error> {
        let body = match (raw.revision, raw.ability) {
            (Some(r), None) => EntryBody::Revision(r),
            (None, Some(a)) => EntryBody::Ability(a),
            _ => return Err("a history entry records exactly one kind of change"),
        };
        Ok(Self {
            sequence: raw.sequence,
            outcome: raw.outcome,
            reason: raw.reason,
            at_millis: raw.at_millis,
            body,
        })
    }
}
impl RevisionEntry {
    pub(crate) fn revision(&self) -> Option<&Revision> {
        match &self.body {
            EntryBody::Revision(r) => Some(r),
            EntryBody::Ability(_) => None,
        }
    }
    pub(crate) fn ability(&self) -> Option<&AbilityChange> {
        match &self.body {
            EntryBody::Ability(a) => Some(a),
            EntryBody::Revision(_) => None,
        }
    }
    pub(crate) fn rules_version(&self) -> &str {
        match &self.body {
            EntryBody::Revision(r) => &r.rules_version,
            EntryBody::Ability(a) => &a.rules_version,
        }
    }
}

/// Structure only: form limits and content IDs are judged when an ability
/// is saved, never when a file is opened.
pub(crate) fn validate_abilities(
    abilities: &[AbilityRecord],
    finalized: bool,
) -> Result<(), String> {
    if !finalized && !abilities.is_empty() {
        return Err("an unfinished character cannot carry DM abilities".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    if abilities
        .iter()
        .any(|a| a.ability.id.is_empty() || !ids.insert(&a.ability.id))
    {
        return Err("DM abilities need distinct IDs".into());
    }
    Ok(())
}

/// The outcome an ability change is filed under, from what it did.
pub(crate) fn ability_outcome(change: &AbilityChange) -> Option<&'static str> {
    match (&change.before, &change.after) {
        (None, Some(_)) => Some("ability_added"),
        (Some(_), Some(_)) => Some("ability_edited"),
        (Some(_), None) => Some("ability_removed"),
        (None, None) => None,
    }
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
        let outcome_fits = match &e.body {
            EntryBody::Revision(_) => matches!(
                e.outcome.as_str(),
                "applied" | "canceled" | "unchanged" | "details"
            ),
            EntryBody::Ability(a) => ability_outcome(a) == Some(e.outcome.as_str()),
        };
        if e.sequence <= seq || !outcome_fits {
            return Err("invalid revision history sequence/outcome".into());
        }
        seq = e.sequence;
    }
    for a in history.iter().filter_map(RevisionEntry::ability) {
        let request = serde_json::from_str::<types::AbilityRequest>(&a.payload)
            .map_err(|_| "invalid ability receipt payload")?;
        if a.operation_id.is_empty()
            || a.rules_version.is_empty()
            || request.operation_id != a.operation_id
            || !receipts.insert(&a.operation_id)
        {
            return Err("invalid or duplicate ability receipt".into());
        }
    }
    for r in history
        .iter()
        .filter_map(RevisionEntry::revision)
        .chain(revision)
    {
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
