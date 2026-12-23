//! DM abilities: what the DM gave a character beyond the rules. The engine
//! sees [`DmAbility`], which carries no reason; reasons travel only on the
//! DM-menu and history views.

use serde::{Deserialize, Serialize};

use crate::{CharacterId, Decision, SheetDiff, SheetView};

/// Limits the server enforces and the form mirrors.
pub const ABILITY_NAME_MAX: usize = 120;
pub const ABILITY_REASON_MAX: usize = 1_000;
pub const ABILITY_TEXT_MAX: usize = 10_000;
pub const ABILITY_AMOUNT_MAX: i32 = 999;

/// The sheet section that lists abilities; diffs in it are the ability
/// itself, not a value the ability moved.
pub const ABILITY_SECTION: &str = "DM abilities";

/// One ability as derivation sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct DmAbility {
    pub id: String,
    pub name: String,
    pub text: String,
    pub modifiers: Vec<AbilityModifier>,
    pub grants: Vec<AbilityGrant>,
}

/// A flat amount on one ruleset-declared value. With a situation it is only
/// ever shown beside the value; the total never moves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AbilityModifier {
    pub target: String,
    pub amount: i32,
    pub situation: Option<String>,
}

/// Shipped content handed out regardless of eligibility. Name and text are
/// the content as it was when granted: what the sheet falls back to when a
/// rules update removes the content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AbilityGrant {
    pub content: String,
    pub name: String,
    pub text: String,
}

/// A value the DM can adjust on this character's sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AbilityTarget {
    pub id: String,
    pub label: String,
    pub group: String,
}

/// Content the DM can grant, with what the app will and will not calculate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct GrantOption {
    pub content: String,
    pub name: String,
    /// Render-ready kind and origin, e.g. "Class feat · Wizard · level 1".
    pub kind: String,
    pub text: String,
    /// Whether any part changes the calculated sheet.
    pub calculated: bool,
    /// Parts the app leaves to the DM, in words.
    pub not_applied: Vec<String>,
}

/// One ability's mark on one sheet entry. Kept beside the sections so a
/// sheet with no abilities is byte-identical to one from before them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct SheetAdjustment {
    pub section: String,
    pub label: String,
    pub ability: String,
    /// "+2 Strength", "Toughness", or "+2 when climbing".
    pub text: String,
    /// True when the note is only shown beside the value.
    pub situational: bool,
}

/// An ability as the DM menu shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AbilityView {
    pub ability: DmAbility,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AbilityMenuView {
    pub id: CharacterId,
    pub version: u64,
    pub sheet: SheetView,
    pub abilities: Vec<AbilityView>,
    /// What the browser engine needs to preview; empty while blocked.
    pub log: Vec<Decision>,
    pub targets: Vec<AbilityTarget>,
    /// Values the abilities adjust that this sheet does not show.
    pub missing_targets: Vec<AbilityTarget>,
    pub grants: Vec<GrantOption>,
    /// Stored values a fresh calculation already disagrees with. They move
    /// on the next save and are never credited to the ability.
    pub recalculated: Vec<SheetDiff>,
    /// Why abilities cannot change right now.
    pub blocked: Option<String>,
}

/// What the DM typed. Grant names and texts are filled in by the server.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AbilityInput {
    pub name: String,
    pub reason: String,
    pub text: String,
    pub modifiers: Vec<AbilityModifier>,
    pub grants: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AbilityAction {
    Add {
        ability: AbilityInput,
    },
    Edit {
        id: String,
        ability: AbilityInput,
        /// Why it changed (the ability's own reason is part of the input).
        change_reason: String,
    },
    Remove {
        id: String,
        change_reason: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AbilityRequest {
    pub operation_id: String,
    pub version: u64,
    pub action: AbilityAction,
    /// The differences the DM was shown. Only ever used to refuse: the
    /// server stores its own result, and nothing at all when these differ.
    pub seen: Vec<SheetDiff>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AbilityOutcome {
    /// saved | already_applied | conflict | preview_changed
    pub outcome: String,
    pub message: Option<String>,
    /// On `preview_changed`, the differences the server calculated.
    pub differences: Vec<SheetDiff>,
    pub view: AbilityMenuView,
}

/// The history body of an ability entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(tsify::Tsify))]
pub struct AbilityHistory {
    pub before: Option<AbilityView>,
    pub after: Option<AbilityView>,
    /// Names for the values either version adjusts.
    pub targets: Vec<AbilityTarget>,
    /// Values that had already drifted before this change.
    pub recalculated: Vec<SheetDiff>,
}
