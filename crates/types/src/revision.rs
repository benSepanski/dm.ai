//! Explicit revision API views. Historical descriptions accompany the original
//! decisions; clients never derive rules or impersonate a historical actor.
use crate::{
    CharacterId, ClearedDecision, Decision, DecisionInput, DraftView, SheetDiff, SheetView, SlotId,
    SlotView, StepId,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct EditRequest {
    pub operation_id: String,
    pub version: u64,
    pub session: Option<String>,
    pub action: EditAction,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EditAction {
    Start { level: u32 },
    Reopen { level: u32 },
    Confirm { decision: DecisionInput },
    Clear { slot: SlotId },
    Roll { slot: SlotId },
    Reuse { slot: SlotId, record: String },
    Continue,
    Apply { reason: String },
    Cancel,
    Step { step: StepId },
    Details { changes: Vec<DecisionInput> },
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct EditLevel {
    pub level: u32,
    pub choices: Vec<ClearedDecision>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SavedRoll {
    pub record: String,
    pub choice: ClearedDecision,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct EditView {
    pub id: CharacterId,
    pub version: u64,
    pub baseline: SheetView,
    pub session: Option<String>,
    pub target_level: u32,
    pub current_level: u32,
    pub draft: Option<DraftView>,
    pub candidate: Option<SheetView>,
    pub deltas: Vec<SheetDiff>,
    pub changed_choices: Vec<ChoiceChange>,
    pub levels: Vec<EditLevel>,
    pub reference: Vec<EditLevel>,
    pub narrative: Vec<SlotView>,
    pub blocked: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct EditOutcome {
    /// saved | already_applied | conflict
    pub outcome: String,
    pub message: Option<String>,
    pub view: EditView,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct ChoiceChange {
    pub before: Option<ClearedDecision>,
    pub after: Option<ClearedDecision>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct HistorySummary {
    pub sequence: u64,
    pub outcome: String,
    pub reason: String,
    pub at_millis: u64,
    pub rules_version: String,
    /// The ability's name, on DM ability entries.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ability: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct HistoryPage {
    pub entries: Vec<HistorySummary>,
    pub next: Option<u64>,
    pub cloned_from: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct HistoryOperation {
    pub id: String,
    pub action: String,
    pub at_millis: u64,
    pub removed: Vec<Decision>,
    pub added: Vec<Decision>,
    pub changes: Vec<ChoiceChange>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct HistoryDetail {
    pub summary: HistorySummary,
    /// The whole sheets of a revision; ability entries keep differences only.
    pub baseline: Option<SheetView>,
    pub candidate: Option<SheetView>,
    pub deltas: Vec<SheetDiff>,
    pub changes: Vec<ChoiceChange>,
    pub operations: Vec<HistoryOperation>,
    pub next: Option<u64>,
    /// Present on DM ability entries, which have no choices or operations.
    pub ability: Option<crate::AbilityHistory>,
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SavedRollPage {
    pub rolls: Vec<SavedRoll>,
    pub next: Option<u64>,
}
