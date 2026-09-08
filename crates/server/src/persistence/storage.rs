//! Storage documents — the shapes serialized to disk. Private to the
//! persistence module: route handlers build responses from view types in
//! `types`, never from these (wire is not storage; enforced by visibility
//! and spot-checked by checks/crate_layering.rs).

use serde::{Deserialize, Serialize};
use types::{Decision, SheetDiff, SheetView, StepId};

/// Current schema, stamped on every write. v2 = v1 plus the `suggested`
/// decision source (quick build); v3 = v2 plus the `random` and `clone`
/// decision sources (roster ergonomics); v4 = v3 plus `finalized_through`
/// (level-up: how much of the log the stored sheet reflects); v5 = v4 plus
/// `system` (the game the character belongs to); v6 = v5 plus the `rolled`
/// selection kind (dnd-dice: recorded dice in the log). Structurally
/// v7 adds optional staged revisions and append-only revision history.
/// Absent fields are fixed up on read.
pub(crate) const SCHEMA_VERSION: u32 = 7;
/// Oldest schema this binary still reads. v1 files are accepted on load,
/// never rewritten by loading, and upgraded on their next ordinary write.
pub(crate) const MIN_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct CharacterDoc {
    /// Always first field so a human reading the file sees it immediately.
    pub(crate) schema_version: u32,
    pub(crate) id: String,
    /// The game this character belongs to (v5+). Absent on older files and
    /// resolved on read from the pin's registered prefix, else PF2e;
    /// written on the file's next write.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) system: Option<String>,
    /// The rules-data version the decision log was built against.
    pub(crate) rules_version: String,
    pub(crate) state: DocState,
    /// Server-side wizard cursor (resume lands here).
    pub(crate) current_step: StepId,
    /// Bumps on every accepted mutation; stale confirms are rejected.
    pub(crate) draft_version: u64,
    /// The materialized sheet — the load path. `verify` replays the log
    /// and reports divergence, but never rewrites this.
    pub(crate) sheet: SheetView,
    /// The ordered decision log — the source of truth under replay.
    pub(crate) log: Vec<Decision>,
    /// How many decisions of the log the stored sheet reflects (level-up):
    /// the finalized prefix. Decisions past it are a pending level. Absent
    /// on pre-v4 files and fixed up on read (draft → 0, finalized → the
    /// log length); written on every save from v4 on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) finalized_through: Option<usize>,
    /// Explicit version-resolution actions, oldest first. Written only by
    /// the version routes (re-pin / accept / keep-old / resolve-errors) —
    /// never by loading. Absent entirely on files that never resolved.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) version_history: Vec<VersionEvent>,
    /// Standing keep-old decision: the character stays on its stored
    /// derivation, un-flagged, until the shipped data version differs from
    /// `evaluated_against` again. Cleared by a later re-pin or accept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) keep_old: Option<KeepOldMarker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) revision: Option<super::Revision>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) revision_history: Vec<super::RevisionEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) cloned_from: Option<String>,
}

/// One recorded version-resolution action.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct VersionEvent {
    /// "re_pin" | "accept" | "keep_old" | "resolve_replay_error".
    pub(crate) action: String,
    /// The rules-data version the file pinned before the action.
    pub(crate) from: String,
    /// The version it pins after (for keep-old: unchanged, equals `from`).
    pub(crate) to: String,
    pub(crate) at_millis: u64,
    /// Human-readable note, e.g. "identical replay".
    pub(crate) note: String,
    /// For accept: every sheet value the action superseded, old → new —
    /// nothing the table saw is lost.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) superseded_values: Vec<SheetDiff>,
    /// For resolve-replay-error on a draft: the decisions the cascade
    /// cleared (slot and selection preserved verbatim).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) cleared_decisions: Vec<Decision>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct KeepOldMarker {
    /// The old version the character stays pinned to.
    pub(crate) pinned: String,
    /// The shipped version the decision was evaluated against; when the
    /// shipped version moves past this, the flag returns.
    pub(crate) evaluated_against: String,
    pub(crate) at_millis: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DocState {
    Draft,
    Finalized,
}

/// Parse outcome for one file on disk.
#[derive(Debug)]
pub(crate) enum ParsedDoc {
    /// Boxed: the doc dwarfs the other variants (clippy large_enum_variant).
    Ok(Box<CharacterDoc>),
    /// JSON parsed but the schema version is newer than this binary knows.
    NewerSchema { version: u32 },
    /// Unparseable or schema-invalid.
    Corrupt { message: String },
}

pub(crate) fn parse_doc(text: &str) -> ParsedDoc {
    // Peek the version first so a newer-schema file is distinguishable
    // from corruption.
    #[derive(Deserialize)]
    struct VersionPeek {
        schema_version: Option<u64>,
    }
    let version = match serde_json::from_str::<VersionPeek>(text) {
        Ok(peek) => peek.schema_version.unwrap_or(0),
        Err(e) => {
            return ParsedDoc::Corrupt {
                message: format!("not a valid character document: {e}"),
            }
        }
    };
    if version > u64::from(SCHEMA_VERSION) {
        return ParsedDoc::NewerSchema {
            version: version.min(u64::from(u32::MAX)) as u32,
        };
    }
    match serde_json::from_str::<CharacterDoc>(text) {
        Ok(doc) if (MIN_SCHEMA_VERSION..=SCHEMA_VERSION).contains(&doc.schema_version) => {
            // A marker past the log's end is structural corruption, not a
            // pending level.
            if doc.finalized_through.is_some_and(|m| m > doc.log.len()) {
                return ParsedDoc::Corrupt {
                    message: "schema-invalid: finalized_through exceeds the decision log".into(),
                };
            }
            if let Err(message) = super::revisions::validate(
                doc.revision.as_ref(),
                &doc.revision_history,
                doc.state == DocState::Finalized,
                doc.finalized_through
                    .is_some_and(|m| m > 0 && m < doc.log.len()),
            ) {
                return ParsedDoc::Corrupt { message };
            }
            if doc.revision.as_ref().is_some_and(|r| {
                r.baseline_log != doc.log
                    || r.baseline_sheet != doc.sheet
                    || r.rules_version != doc.rules_version
                    || r.baseline_version >= doc.draft_version
            }) {
                return ParsedDoc::Corrupt {
                    message: "revision baseline does not match the playable document".into(),
                };
            }
            ParsedDoc::Ok(Box::new(doc))
        }
        Ok(doc) => ParsedDoc::Corrupt {
            message: format!("unsupported schema version {}", doc.schema_version),
        },
        Err(e) => ParsedDoc::Corrupt {
            message: format!("schema-invalid: {e}"),
        },
    }
}

/// Serialize borrowed fields: a long archive must not be duplicated in memory
/// merely to atomically save one new operation. The owned read shape stays
/// private and independently schema-validated.
pub(super) fn encode(l: &super::Loaded) -> Result<String, serde_json::Error> {
    #[derive(Serialize)]
    struct WriteDoc<'a> {
        schema_version: u32,
        id: &'a str,
        system: &'a str,
        rules_version: &'a str,
        state: DocState,
        current_step: &'a StepId,
        draft_version: u64,
        sheet: &'a SheetView,
        log: &'a [Decision],
        finalized_through: usize,
        #[serde(skip_serializing_if = "<[VersionEvent]>::is_empty")]
        version_history: &'a [VersionEvent],
        #[serde(skip_serializing_if = "Option::is_none")]
        keep_old: &'a Option<KeepOldMarker>,
        #[serde(skip_serializing_if = "Option::is_none")]
        revision: &'a Option<super::Revision>,
        #[serde(skip_serializing_if = "<[super::RevisionEntry]>::is_empty")]
        revision_history: &'a [super::RevisionEntry],
        #[serde(skip_serializing_if = "Option::is_none")]
        cloned_from: &'a Option<String>,
    }
    serde_json::to_string_pretty(&WriteDoc {
        schema_version: SCHEMA_VERSION,
        id: l.id.as_str(),
        system: &l.system,
        rules_version: &l.rules_version,
        state: l.state,
        current_step: &l.current_step,
        draft_version: l.draft_version,
        sheet: &l.sheet,
        log: &l.log,
        finalized_through: l.finalized_through,
        version_history: &l.version_history,
        keep_old: &l.keep_old,
        revision: &l.revision,
        revision_history: &l.revision_history,
        cloned_from: &l.cloned_from,
    })
}
