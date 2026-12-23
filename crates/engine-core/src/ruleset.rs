//! The ruleset boundary as a contract, not a type: one object-safe surface
//! the server, the WASM bundle, and the checks talk to, so two rulesets can
//! stand behind one runtime selector. Log in, views out — no game
//! vocabulary here (slots, levels, versions, pools; never classes or
//! scores).
//!
//! `EngineOps` is the engine half (one blanket implementation over
//! `Engine<S>`); `Ruleset` adds the escape hatches a ruleset answers from
//! its own data (which slot is the name, what level a log is at, which
//! slot advances it, what a mint may write into a required text slot).

use std::collections::BTreeMap;

use types::{
    AbilityTarget, ClearPreview, ClearedDecision, Decision, DecisionId, DecisionInput,
    DecisionSource, DmAbility, GrantOption, OptionId, ProjectionView, SheetView, SlotId, StepId,
};

use crate::{
    AppendOutcome, Engine, EngineError, SlotSuggestion, SuggestionContext, SuggestionPlan,
};

/// The engine operations the routes and the browser call, state-erased.
pub trait EngineOps: Send + Sync {
    /// Replay the log and discard the state: "does this log fold?".
    fn folds(&self, log: &[Decision]) -> Result<(), EngineError>;
    /// Stored-log legality without constructing presentation catalogs.
    fn revalidate(&self, log: &[Decision]) -> Result<Vec<types::ChecklistEntry>, EngineError>;
    /// Every operation that produces a sheet takes the character's DM
    /// abilities, with no default: a caller that forgets them does not
    /// compile. Only unfinished characters pass an empty list.
    fn sheet(&self, log: &[Decision], abilities: &[DmAbility]) -> Result<SheetView, EngineError>;
    fn project(
        &self,
        log: &[Decision],
        abilities: &[DmAbility],
    ) -> Result<ProjectionView, EngineError>;
    fn ability_targets(&self, log: &[Decision]) -> Result<Vec<AbilityTarget>, EngineError>;
    fn adjustable_values(&self) -> Vec<AbilityTarget>;
    fn grant_options(&self) -> &[GrantOption];
    fn preview(
        &self,
        log: &[Decision],
        candidate: &DecisionInput,
        abilities: &[DmAbility],
    ) -> Result<ProjectionView, EngineError>;
    fn append(&self, log: &[Decision], input: DecisionInput) -> Result<AppendOutcome, EngineError>;
    fn amend(&self, log: &[Decision], input: DecisionInput) -> Result<AppendOutcome, EngineError>;
    fn clear_preview(&self, log: &[Decision], slot: &SlotId) -> Result<ClearPreview, EngineError>;
    fn clear(&self, log: &[Decision], slot: &SlotId) -> Result<Vec<Decision>, EngineError>;
    fn expand_suggestions(
        &self,
        log: &[Decision],
        suggest: &mut dyn FnMut(&SuggestionContext) -> Option<SlotSuggestion>,
        mint_id: &dyn Fn(&SlotId) -> DecisionId,
        source: DecisionSource,
    ) -> Result<SuggestionPlan, EngineError>;
    fn unresolved_suggestions(
        &self,
        log: &[Decision],
        suggest: &mut dyn FnMut(&SuggestionContext) -> Option<SlotSuggestion>,
        source: DecisionSource,
    ) -> Result<Vec<types::UnresolvedSuggestion>, EngineError>;
    fn live_steps(&self, log: &[Decision]) -> Result<Vec<(StepId, String)>, EngineError>;
    fn describe_decision(&self, decision: &Decision) -> Option<ClearedDecision>;
}

impl<S: Send + Sync + 'static> EngineOps for Engine<S> {
    fn folds(&self, log: &[Decision]) -> Result<(), EngineError> {
        self.fold(log).map(|_| ())
    }
    fn revalidate(&self, log: &[Decision]) -> Result<Vec<types::ChecklistEntry>, EngineError> {
        Engine::revalidate(self, log)
    }
    fn sheet(&self, log: &[Decision], abilities: &[DmAbility]) -> Result<SheetView, EngineError> {
        Engine::sheet(self, log, abilities)
    }
    fn project(
        &self,
        log: &[Decision],
        abilities: &[DmAbility],
    ) -> Result<ProjectionView, EngineError> {
        Engine::project(self, log, abilities)
    }
    fn ability_targets(&self, log: &[Decision]) -> Result<Vec<AbilityTarget>, EngineError> {
        Engine::ability_targets(self, log)
    }
    fn adjustable_values(&self) -> Vec<AbilityTarget> {
        Engine::adjustable_values(self)
    }
    fn grant_options(&self) -> &[GrantOption] {
        Engine::grant_options(self)
    }
    fn preview(
        &self,
        log: &[Decision],
        candidate: &DecisionInput,
        abilities: &[DmAbility],
    ) -> Result<ProjectionView, EngineError> {
        Engine::preview(self, log, candidate, abilities)
    }
    fn append(&self, log: &[Decision], input: DecisionInput) -> Result<AppendOutcome, EngineError> {
        Engine::append(self, log, input)
    }
    fn amend(&self, log: &[Decision], input: DecisionInput) -> Result<AppendOutcome, EngineError> {
        Engine::amend(self, log, input)
    }
    fn clear_preview(&self, log: &[Decision], slot: &SlotId) -> Result<ClearPreview, EngineError> {
        Engine::clear_preview(self, log, slot)
    }
    fn clear(&self, log: &[Decision], slot: &SlotId) -> Result<Vec<Decision>, EngineError> {
        Engine::clear(self, log, slot)
    }
    fn expand_suggestions(
        &self,
        log: &[Decision],
        suggest: &mut dyn FnMut(&SuggestionContext) -> Option<SlotSuggestion>,
        mint_id: &dyn Fn(&SlotId) -> DecisionId,
        source: DecisionSource,
    ) -> Result<SuggestionPlan, EngineError> {
        Engine::expand_suggestions(self, log, suggest, mint_id, source)
    }
    fn unresolved_suggestions(
        &self,
        log: &[Decision],
        suggest: &mut dyn FnMut(&SuggestionContext) -> Option<SlotSuggestion>,
        source: DecisionSource,
    ) -> Result<Vec<types::UnresolvedSuggestion>, EngineError> {
        Engine::unresolved_suggestions(self, log, suggest, source)
    }
    fn live_steps(&self, log: &[Decision]) -> Result<Vec<(StepId, String)>, EngineError> {
        Engine::live_steps(self, log)
    }
    fn describe_decision(&self, decision: &Decision) -> Option<ClearedDecision> {
        Engine::describe_decision(self, decision)
    }
}

/// A suggested build: class record ID → (slot → suggestion), the planner's
/// shape, translated from content once per ruleset.
pub type SuggestedBuild = (String, BTreeMap<SlotId, SlotSuggestion>);

/// One game system, assembled: its engine plus the handful of questions
/// the server and browser must ask a ruleset that the engine cannot
/// answer on its own. Every method is a pure function of the ruleset's
/// embedded data and the log it is handed.
pub trait Ruleset: Send + Sync {
    /// The system id — the campaign declaration's value, the rules-data
    /// directory name, and the prefix of every rules version ("pf2e").
    fn system(&self) -> &str;
    /// Render-ready game name ("Pathfinder 2e").
    fn system_name(&self) -> &str;
    /// The shipped manifest version — what new characters pin.
    fn rules_version(&self) -> &str;
    /// Prior shipped versions this one supersedes, oldest first.
    fn supersedes(&self) -> &[String];
    /// The shipped-versions lineage document, verbatim (its key set is the
    /// server's older-known input).
    fn shipped_versions_json(&self) -> &str;
    /// License and attribution paragraphs the app must display.
    fn license_lines(&self) -> Vec<String>;

    fn engine(&self) -> &dyn EngineOps;

    /// The free-text slot that names the character.
    fn name_slot(&self) -> SlotId;
    /// Explicit narrative allowlist; free text alone is not permission.
    fn narrative_slots(&self) -> Vec<SlotId>;
    /// The slot whose options are the shipped classes.
    fn class_slot(&self) -> SlotId;
    /// The character level a log folds to.
    fn level_of(&self, log: &[Decision]) -> Result<u32, EngineError>;
    /// The level a finalized log can advance to next, if any.
    fn next_level(&self, log: &[Decision]) -> Result<Option<u32>, EngineError>;
    /// The highest level any class reaches so far. A character stopped below
    /// it is waiting for its class; one at it has reached the top.
    fn top_level(&self) -> u32;
    /// The step that asks again for choices finished levels missed, when
    /// the ruleset has one.
    fn unfinished_step(&self) -> Option<StepId> {
        None
    }
    /// Where a choice its own level missed is asked again.
    fn asked_again_in(&self, _slot: &SlotId) -> Option<SlotId> {
        None
    }
    /// The advance slot for a level and its one option.
    fn advance_slot(&self, level: u32) -> SlotId;
    fn advance_option(&self, level: u32) -> OptionId;
    fn is_advance_slot(&self, slot: &SlotId) -> bool;
    /// Every published suggested build (empty when the rules publish none).
    fn suggested_builds(&self) -> &[SuggestedBuild];
    /// Candidate texts a random mint may write into a required text slot
    /// (own-authored app vocabulary, never rules content); empty means the
    /// slot must stay open.
    fn text_fill_candidates(&self, slot: &SlotId) -> Vec<String>;
    /// The record id a random mint keys its name pool on (the ancestry or
    /// species chosen in the log), if any.
    fn name_pool_key(&self, log: &[Decision]) -> Option<String>;
    /// The option a random mint always takes for a slot, when the ruleset
    /// pins one (a generation method the mint should not vary); `None`
    /// lets the mint sample the slot's legal options.
    fn mint_pin(&self, _slot: &SlotId) -> Option<OptionId> {
        None
    }
}
