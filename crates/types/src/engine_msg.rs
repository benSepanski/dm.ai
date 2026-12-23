//! The narrow WASM boundary: one request enum in, one response enum out.
//! The browser engine is stateless — every request carries the full log.

use serde::{Deserialize, Serialize};

use crate::{ClearPreview, Decision, DecisionInput, DmAbility, ProjectionView, SheetDiff, SlotId};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(tag = "request", rename_all = "snake_case")]
pub enum EngineRequest {
    /// Project the wizard (steps, options, checklist, sheet) from a log.
    Project {
        log: Vec<Decision>,
        abilities: Vec<DmAbility>,
    },
    /// Project what the wizard would look like if `candidate` were
    /// confirmed — the live preview while a selection is still tentative.
    Preview {
        log: Vec<Decision>,
        candidate: DecisionInput,
        abilities: Vec<DmAbility>,
    },
    EditPreview {
        log: Vec<Decision>,
        candidates: Vec<DecisionInput>,
        abilities: Vec<DmAbility>,
    },
    /// The sheet differences between two ability lists over one build: the
    /// DM menu's live preview.
    AbilityPreview {
        log: Vec<Decision>,
        before: Vec<DmAbility>,
        after: Vec<DmAbility>,
    },
    Reopen {
        log: Vec<Decision>,
        level: u32,
    },
    ValidateLevels {
        log: Vec<Decision>,
    },
    /// What would changing this confirmed slot clear?
    ClearPreview {
        log: Vec<Decision>,
        slot: SlotId,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(tag = "response", rename_all = "snake_case")]
pub enum EngineResponse {
    Projection {
        projection: ProjectionView,
    },
    ClearPreview {
        preview: ClearPreview,
    },
    Reopened {
        log: Vec<Decision>,
        boundary: usize,
    },
    Differences {
        differences: Vec<SheetDiff>,
    },
    Valid,
    /// The request could not be processed (malformed log, unknown slot).
    Error {
        message: String,
    },
}
