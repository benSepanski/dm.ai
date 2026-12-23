//! The browser copy of the engine: one serde-tagged request enum in, one
//! response enum out, with tsify-generated TypeScript declarations welded
//! into the wasm-bindgen `.d.ts`. The UI imports only the thin TS façade
//! over this module (`ui/src/engine`).
#![forbid(unsafe_code)]

use std::sync::Arc;

use engine_core::Ruleset;
use tsify::{Ts, Tsify};
use types::{EngineRequest, EngineResponse};
use wasm_bindgen::prelude::*;

/// Every shipped ruleset, the same embedded data the server holds. Adding
/// a game is one arm here (and one in the server) — no registry.
fn ruleset_for(system: &str) -> Option<Arc<dyn Ruleset>> {
    match system {
        "pf2e" => Some(ruleset_pf2e::embedded()),
        "dnd5e" => Some(ruleset_dnd5e::embedded()),
        _ => None,
    }
}

/// Surfaces Rust panic messages to the browser console so a dead engine is
/// loud, never a silently inert widget.
#[wasm_bindgen(start)]
pub fn start() {
    console_error_panic_hook::set_once();
}

/// The narrow boundary: every engine interaction is one request in, one
/// response out. Deserialization failures surface as catchable JS errors.
#[wasm_bindgen]
pub fn engine_request(
    system: &str,
    request: Ts<EngineRequest>,
) -> Result<Ts<EngineResponse>, JsError> {
    let request: EngineRequest = request.to_rust()?;
    let response = match ruleset_for(system) {
        Some(rs) => handle(rs.as_ref(), request),
        None => EngineResponse::Error {
            message: format!("unknown game system '{system}'"),
        },
    };
    Ok(response.into_ts()?)
}

fn handle(rs: &dyn Ruleset, request: EngineRequest) -> EngineResponse {
    let engine = rs.engine();
    match request {
        EngineRequest::EditPreview {
            log,
            candidates,
            abilities,
        } => match engine_core::revision::edit_preview(rs, &log, candidates, &abilities) {
            Ok(projection) => EngineResponse::Projection { projection },
            Err(message) => EngineResponse::Error { message },
        },
        EngineRequest::Reopen { log, level } => {
            match engine_core::revision::reopen(rs, &log, level) {
                Ok((log, boundary)) => EngineResponse::Reopened { log, boundary },
                Err(message) => EngineResponse::Error { message },
            }
        }
        EngineRequest::ValidateLevels { log } => {
            match engine_core::revision::validate_levels(rs, &log, &Default::default(), &[]) {
                Ok(_) => EngineResponse::Valid,
                Err(message) => EngineResponse::Error { message },
            }
        }
        EngineRequest::Project { log, abilities } => match engine.project(&log, &abilities) {
            Ok(projection) => EngineResponse::Projection { projection },
            Err(e) => EngineResponse::Error {
                message: e.to_string(),
            },
        },
        EngineRequest::Preview {
            log,
            candidate,
            abilities,
        } => match engine.preview(&log, &candidate, &abilities) {
            Ok(projection) => EngineResponse::Projection { projection },
            Err(e) => EngineResponse::Error {
                message: e.to_string(),
            },
        },
        EngineRequest::AbilityPreview { log, before, after } => {
            let sheets = engine
                .sheet(&log, &before)
                .and_then(|before| Ok((before, engine.sheet(&log, &after)?)));
            match sheets {
                Ok((before, after)) => EngineResponse::Differences {
                    differences: engine_core::sheet_diffs(&before, &after),
                },
                Err(e) => EngineResponse::Error {
                    message: e.to_string(),
                },
            }
        }
        EngineRequest::ClearPreview { log, slot } => match engine.clear_preview(&log, &slot) {
            Ok(preview) => EngineResponse::ClearPreview { preview },
            Err(e) => EngineResponse::Error {
                message: e.to_string(),
            },
        },
    }
}

/// The HTTP wire types aren't referenced by the engine boundary, but the UI
/// needs their TypeScript declarations from the same generated `.d.ts`.
/// This carrier keeps them alive through code generation; it is never
/// instantiated.
#[derive(Tsify, serde::Serialize, serde::Deserialize)]
pub struct WireTypeExports {
    pub ability_menu: types::AbilityMenuView,
    pub ability_request: types::AbilityRequest,
    pub ability_outcome: types::AbilityOutcome,
    pub edit_request: types::EditRequest,
    pub edit_outcome: types::EditOutcome,
    pub edit_view: types::EditView,
    pub history_page: types::HistoryPage,
    pub history_detail: types::HistoryDetail,
    pub saved_roll_page: types::SavedRollPage,
    pub roster: types::RosterView,
    pub campaign: types::CampaignView,
    pub declare_campaign_request: types::DeclareCampaignRequest,
    pub character: types::CharacterView,
    pub create_request: types::CreateCharacterRequest,
    pub confirm_request: types::ConfirmRequest,
    pub confirm_outcome: types::ConfirmOutcome,
    pub roll_request: types::RollRequest,
    pub clear_request: types::ClearRequest,
    pub clear_outcome: types::ClearOutcome,
    pub step_request: types::StepRequest,
    pub finalize_request: types::FinalizeRequest,
    pub finalize_outcome: types::FinalizeOutcome,
    pub api_error: types::ApiError,
    pub version_action_request: types::VersionActionRequest,
    pub version_resolution_outcome: types::VersionResolutionOutcome,
    pub version_flagged_error: types::VersionFlaggedError,
    pub quick_build_request: types::QuickBuildRequest,
    pub quick_build_result: types::QuickBuildResult,
    pub fill_remaining_request: types::FillRemainingRequest,
    pub fill_remaining_outcome: types::FillRemainingOutcome,
}

#[wasm_bindgen]
pub fn __wire_type_exports(value: Ts<WireTypeExports>) -> Ts<WireTypeExports> {
    value
}
