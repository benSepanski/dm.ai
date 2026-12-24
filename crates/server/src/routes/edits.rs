//! Revision lifecycle: one locked, validated save per operation. Historical
//! operations are the receipts, so removal from a working log cannot erase one.
use super::*;
use crate::persistence::{EntryBody, Operation, Revision, RevisionEntry};
use axum::extract::Query;
use engine_core::{revision, sheet_diffs};
use serde::Deserialize;
use types::*;

fn invalid(message: impl Into<String>) -> Failure {
    Failure::Unprocessable(message.into())
}
pub(super) fn guard_idle(loaded: &Loaded) -> Result<(), Failure> {
    if loaded.revision.is_some() {
        return Err(invalid(
            "A build revision is in progress; resume or cancel it first",
        ));
    }
    Ok(())
}
fn described(rs: &dyn Ruleset, d: &Decision) -> ClearedDecision {
    rs.engine()
        .describe_decision(d)
        .unwrap_or_else(|| ClearedDecision {
            slot: d.slot.clone(),
            slot_label: d.slot.to_string(),
            selection_label: "Historical label unavailable".into(),
            selection: d.selection.clone(),
        })
}
fn levels(rs: &dyn Ruleset, log: &[Decision]) -> Vec<EditLevel> {
    revision::stage_ranges(rs, log)
        .iter()
        .enumerate()
        .map(|(i, (a, b))| EditLevel {
            level: i as u32 + 1,
            choices: log[*a..*b]
                .iter()
                .filter(|d| !rs.is_advance_slot(&d.slot))
                .map(|d| described(rs, d))
                .collect(),
        })
        .collect()
}
fn changes(rs: &dyn Ruleset, before: &[Decision], after: &[Decision]) -> Vec<ChoiceChange> {
    let mut slots: Vec<_> = before.iter().map(|d| d.slot.clone()).collect();
    for d in after {
        if !slots.contains(&d.slot) {
            slots.push(d.slot.clone());
        }
    }
    slots
        .iter()
        .filter_map(|slot| {
            let a = before.iter().find(|d| d.slot == *slot);
            let b = after.iter().find(|d| d.slot == *slot);
            if a.map(|d| &d.selection) == b.map(|d| &d.selection) {
                None
            } else {
                Some(ChoiceChange {
                    before: a.map(|d| described(rs, d)),
                    after: b.map(|d| described(rs, d)),
                })
            }
        })
        .collect()
}
fn op(
    request: &EditRequest,
    before: &[Decision],
    after: &[Decision],
    rs: &dyn Ruleset,
) -> Operation {
    let action = crate::persistence::revisions::action_name(&request.action);
    Operation {
        id: request.operation_id.clone(),
        payload: serde_json::to_string(request).expect("typed request serializes"),
        action: action.into(),
        at_millis: clock::now_millis(),
        removed: before
            .iter()
            .filter(|d| !after.contains(d))
            .cloned()
            .collect(),
        added: after
            .iter()
            .filter(|d| !before.contains(d))
            .cloned()
            .collect(),
        changes: changes(rs, before, after),
    }
}
/// The stored request behind an operation ID, across every kind of change.
fn receipt<'a>(loaded: &'a Loaded, id: &str) -> Option<&'a str> {
    let revisions = loaded
        .revision_history
        .iter()
        .filter_map(RevisionEntry::revision)
        .chain(&loaded.revision)
        .flat_map(|r| &r.operations)
        .map(|op| (&op.id, &op.payload));
    let abilities = loaded
        .revision_history
        .iter()
        .filter_map(RevisionEntry::ability)
        .map(|a| (&a.operation_id, &a.payload));
    revisions
        .chain(abilities)
        .find(|(op, _)| *op == id)
        .map(|(_, payload)| payload.as_str())
}
/// Whether this exact request already took effect. A retry after an
/// uncertain save is acknowledged only once the file is known durable.
pub(super) fn already_applied(
    store: &Store,
    l: &Loaded,
    id: &str,
    request: &impl serde::Serialize,
) -> Result<bool, Failure> {
    if id.trim().is_empty() {
        return Err(invalid("operation ID is required"));
    }
    let Some(stored) = receipt(l, id) else {
        return Ok(false);
    };
    if stored != serde_json::to_string(request).expect("typed request serializes") {
        return Err(invalid("operation ID already used for a different request"));
    }
    store.confirm_durability()?;
    Ok(true)
}
/// Why a finished character's stored sheet cannot be changed right now.
pub(super) enum Unready {
    Creation,
    LevelUp,
    Rules,
}
pub(super) fn unready(cx: &Ctx, loaded: &Loaded) -> Option<Unready> {
    if loaded.state != DocState::Finalized {
        Some(Unready::Creation)
    } else if loaded.has_pending_tail() {
        Some(Unready::LevelUp)
    } else if loaded.rules_version != cx.rs.rules_version()
        || status_for(cx.rs, cx.known, loaded) != VersionStatus::Current
    {
        Some(Unready::Rules)
    } else {
        None
    }
}
fn blocked(cx: &Ctx, loaded: &Loaded) -> Option<String> {
    if let Some(why) = unready(cx, loaded) {
        return Some(match why {
            Unready::Creation => "Finish character creation before editing",
            Unready::LevelUp => "Finish or abandon the pending level-up before editing",
            Unready::Rules => "Rules data changed. Cancel any revision, resolve the playable character's version, then start a new revision",
        }.into());
    }
    if let Some(r) = &loaded.revision {
        if let Err(reason) = r.validate_markers(cx.rs) {
            return Some(reason);
        }
    }
    None
}
fn view(cx: &Ctx, loaded: &Loaded) -> Result<EditView, Failure> {
    let blocked = blocked(cx, loaded);
    let r = loaded.revision.as_ref();
    let draft = if blocked.is_none() {
        r.map(|r| -> Result<DraftView, Failure> {
            let mut projection = cx
                .rs
                .engine()
                .project(&r.log, &loaded.dm_abilities())
                .map_err(|e| invalid(e.to_string()))?;
            // Continue and Apply are open whenever they would be accepted,
            // which includes problems the finished build already had.
            projection.can_finalize = check_levels(cx, r, &loaded.dm_abilities()).is_ok();
            Ok(DraftView {
                id: loaded.id.clone(),
                version: loaded.draft_version,
                current_step: r.cursor.clone(),
                projection,
                log: r.log.clone(),
                rules_version: r.rules_version.clone(),
                version_status: VersionStatus::Current,
                level_up: None,
                abilities: loaded.dm_abilities(),
            })
        })
        .transpose()?
    } else {
        None
    };
    let narrative = if blocked.is_none() && r.is_none() {
        let (creation, _) =
            revision::reopen(cx.rs, loaded.finalized_prefix(), 1).map_err(invalid)?;
        cx.rs
            .engine()
            .project(&creation, &loaded.dm_abilities())
            .map_err(|e| invalid(e.to_string()))?
            .steps
            .into_iter()
            .flat_map(|s| s.slots)
            .filter(|s| cx.rs.narrative_slots().contains(&s.id))
            .collect()
    } else {
        Vec::new()
    };
    Ok(EditView {
        id: loaded.id.clone(),
        version: loaded.draft_version,
        baseline: loaded.sheet.clone(),
        session: r.map(|r| r.session.clone()),
        target_level: r
            .map(|r| r.target_level)
            .unwrap_or_else(|| cx.rs.level_of(loaded.finalized_prefix()).unwrap_or(1)),
        current_level: r
            .map(|r| r.current_level)
            .unwrap_or_else(|| cx.rs.level_of(loaded.finalized_prefix()).unwrap_or(1)),
        draft,
        candidate: r.map(|r| r.sheet.clone()),
        deltas: r.map(|r| r.deltas.clone()).unwrap_or_default(),
        changed_choices: r.map(|r| r.changes.clone()).unwrap_or_default(),
        levels: r.map(|r| r.levels.clone()).unwrap_or_else(|| {
            if blocked.is_none() {
                levels(cx.rs, loaded.finalized_prefix())
            } else {
                Vec::new()
            }
        }),
        reference: r.map(|r| r.baseline_levels.clone()).unwrap_or_default(),
        narrative,
        blocked,
    })
}
pub(super) async fn get(
    State(app): State<SharedApp>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<EditView>, Failure> {
    let store = app.store.lock().await;
    let cx = app.ctx(&store)?;
    let loaded = store.load(&CharacterId::new(id))?;
    Ok(Json(view(&cx, &loaded)?))
}
fn outcome(
    cx: &Ctx,
    l: &Loaded,
    state: &str,
    message: Option<String>,
) -> Result<Json<EditOutcome>, Failure> {
    Ok(Json(EditOutcome {
        outcome: state.into(),
        message,
        view: view(cx, l)?,
    }))
}
pub(super) const CONFLICT: &str =
    "This character changed in another tab. Review the current state before trying again";
fn check_request(
    cx: &Ctx,
    store: &Store,
    l: &Loaded,
    q: &EditRequest,
) -> Result<Option<Json<EditOutcome>>, Failure> {
    if already_applied(store, l, &q.operation_id, q)? {
        return Ok(Some(outcome(cx, l, "already_applied", None)?));
    }
    if q.version != l.draft_version || q.session != l.revision.as_ref().map(|r| r.session.clone()) {
        return Ok(Some(outcome(cx, l, "conflict", Some(CONFLICT.into()))?));
    }
    if !matches!(q.action, EditAction::Cancel) {
        if let Some(reason) = blocked(cx, l) {
            return Err(invalid(reason));
        }
    }
    Ok(None)
}
fn new_revision(cx: &Ctx, l: &Loaded, session: String) -> Revision {
    let baseline = l.finalized_prefix().to_vec();
    let target = cx.rs.level_of(&baseline).unwrap_or(1);
    Revision {
        session,
        baseline_version: l.draft_version,
        target_level: target,
        current_level: target,
        boundary: 0,
        cursor: l.current_step.clone(),
        baseline_log: baseline.clone(),
        baseline_levels: levels(cx.rs, &baseline),
        levels: levels(cx.rs, &baseline),
        baseline_sheet: l.sheet.clone(),
        log: baseline,
        sheet: l.sheet.clone(),
        deltas: Vec::new(),
        changes: Vec::new(),
        rules_version: l.rules_version.clone(),
        started_at: clock::now_millis(),
        operations: Vec::new(),
    }
}
fn refresh(cx: &Ctx, r: &mut Revision, abilities: &[DmAbility]) -> Result<(), Failure> {
    let p = cx
        .rs
        .engine()
        .project(&r.log, abilities)
        .map_err(|e| invalid(e.to_string()))?;
    r.sheet = p.sheet;
    r.current_level = cx.rs.level_of(&r.log).map_err(|e| invalid(e.to_string()))?;
    if !p.steps.iter().any(|s| s.id == r.cursor) {
        r.cursor = p
            .steps
            .first()
            .map(|s| s.id.clone())
            .unwrap_or_else(|| StepId::new("review"));
    }
    r.deltas = sheet_diffs(&r.baseline_sheet, &r.sheet);
    r.changes = changes(cx.rs, &r.baseline_log, &r.log);
    r.levels = levels(cx.rs, &r.log);
    Ok(())
}
/// Refuse what the correction adds or leaves unmade; what the finished
/// build already carried is not held against it.
fn check_levels(cx: &Ctx, r: &Revision, abilities: &[DmAbility]) -> Result<(), Failure> {
    let corrected_from = revision::stage_ranges(cx.rs, &r.log)
        .iter()
        .position(|(_, end)| *end > r.boundary)
        .map_or(u32::MAX, |i| i as u32 + 1);
    let tolerated =
        revision::Tolerated::of(cx.rs, &r.baseline_log, corrected_from).map_err(invalid)?;
    revision::validate_levels(cx.rs, &r.log, &tolerated, abilities).map_err(invalid)?;
    Ok(())
}
fn append(
    rs: &dyn Ruleset,
    log: &[Decision],
    input: DecisionInput,
) -> Result<Vec<Decision>, Failure> {
    match rs
        .engine()
        .amend(log, input)
        .map_err(|e| invalid(e.to_string()))?
    {
        AppendOutcome::Appended(log) => Ok(log),
        AppendOutcome::AlreadyPresent => Err(invalid(
            "decision ID already exists; use a new operation ID",
        )),
    }
}
pub(super) fn save_entry(l: &mut Loaded, body: EntryBody, outcome: &str, reason: String) {
    let sequence = l
        .revision_history
        .last()
        .map(|h| h.sequence + 1)
        .unwrap_or(1);
    l.revision_history.push(RevisionEntry {
        sequence,
        outcome: outcome.into(),
        reason,
        at_millis: clock::now_millis(),
        body,
    });
}

pub(super) async fn mutate(
    State(app): State<SharedApp>,
    AxumPath(id): AxumPath<String>,
    Json(q): Json<EditRequest>,
) -> Result<Json<EditOutcome>, Failure> {
    // Early receipt check precedes entropy; recheck after the draw for races.
    let drawn = if let EditAction::Roll { slot } = &q.action {
        let (sides, dice, groups) = {
            let store = app.store.lock().await;
            let cx = app.ctx(&store)?;
            let l = store.load(&CharacterId::new(&id))?;
            if let Some(answer) = check_request(&cx, &store, &l, &q)? {
                return Ok(answer);
            }
            let r = l
                .revision
                .as_ref()
                .ok_or_else(|| invalid("start a revision first"))?;
            revision::writable(cx.rs, &r.log, r.boundary, slot).map_err(invalid)?;
            let p = cx
                .rs
                .engine()
                .project(&r.log, &l.dm_abilities())
                .map_err(|e| invalid(e.to_string()))?;
            let kind = p
                .steps
                .iter()
                .flat_map(|s| &s.slots)
                .find(|s| s.id == *slot)
                .map(|s| &s.kind);
            match kind {
                Some(SlotViewKind::Roll {
                    sides,
                    dice,
                    groups,
                }) => (*sides, *dice, *groups),
                _ => return Err(invalid("this is not an open roll choice")),
            }
        };
        Some(
            dice::roll_set(
                app.dice.as_ref(),
                &RollKey {
                    character: &id,
                    decision: &q.operation_id,
                },
                sides,
                dice,
                groups,
            )
            .map_err(|e| invalid(e.to_string()))?,
        )
    } else {
        None
    };
    let store = app.store.lock().await;
    let cx = app.ctx(&store)?;
    let mut l = store.load(&CharacterId::new(id))?;
    if let Some(answer) = check_request(&cx, &store, &l, &q)? {
        return Ok(answer);
    }
    match &q.action {
        EditAction::Start { level } => {
            guard_idle(&l)?;
            let mut r = new_revision(&cx, &l, q.operation_id.clone());
            let before = r.log.clone();
            let (log, boundary) = revision::reopen(cx.rs, &r.log, *level).map_err(invalid)?;
            r.log = log;
            r.boundary = boundary;
            refresh(&cx, &mut r, &l.dm_abilities())?;
            r.operations.push(op(&q, &before, &r.log, cx.rs));
            l.revision = Some(r);
        }
        EditAction::Details { changes: fields } => {
            guard_idle(&l)?;
            let fields = fields
                .iter()
                .enumerate()
                .map(|(i, d)| DecisionInput {
                    id: DecisionId::new(format!("{}-{i}", q.operation_id)),
                    slot: d.slot.clone(),
                    selection: d.selection.clone(),
                    source: DecisionSource::Player,
                })
                .collect();
            let log = revision::narrative(cx.rs, &l.log, fields).map_err(invalid)?;
            let mut r = new_revision(&cx, &l, q.operation_id.clone());
            r.log = log;
            refresh(&cx, &mut r, &l.dm_abilities())?;
            r.operations.push(op(&q, &l.log, &r.log, cx.rs));
            l.log = r.log.clone();
            l.sheet = r.sheet.clone();
            l.finalized_through = l.log.len();
            save_entry(
                &mut l,
                EntryBody::Revision(Box::new(r)),
                "details",
                String::new(),
            );
        }
        _ => {
            let mut r = l
                .revision
                .take()
                .ok_or_else(|| invalid("no revision is in progress"))?;
            let before = r.log.clone();
            let mut terminal = None;
            match &q.action {
                EditAction::Cancel => {
                    terminal = Some(("canceled", String::new()));
                }
                EditAction::Apply { reason } => {
                    if reason.trim().is_empty() {
                        return Err(invalid("give a reason before applying changes"));
                    }
                    check_levels(&cx, &r, &l.dm_abilities())?;
                    if cx.rs.level_of(&r.log).map_err(|e| invalid(e.to_string()))? != r.target_level
                    {
                        return Err(invalid(
                            "finish rebuilding to the original level before applying",
                        ));
                    }
                    l.log = r.log.clone();
                    l.sheet = r.sheet.clone();
                    l.finalized_through = l.log.len();
                    l.current_step = r.cursor.clone();
                    terminal = Some((
                        if r.changes.is_empty() {
                            "unchanged"
                        } else {
                            "applied"
                        },
                        reason.trim().to_string(),
                    ));
                }
                EditAction::Reopen { level } => {
                    let (log, boundary) =
                        revision::reopen(cx.rs, &r.log, *level).map_err(invalid)?;
                    r.log = log;
                    r.boundary = boundary;
                }
                EditAction::Continue => {
                    check_levels(&cx, &r, &l.dm_abilities())?;
                    if r.current_level >= r.target_level {
                        return Err(invalid(
                            "the original level is complete; review and apply changes",
                        ));
                    }
                    let next = cx
                        .rs
                        .next_level(&r.log)
                        .map_err(|e| invalid(e.to_string()))?
                        .ok_or_else(|| invalid("this class cannot reach the original level"))?;
                    let input = DecisionInput {
                        id: DecisionId::new(&q.operation_id),
                        slot: cx.rs.advance_slot(next),
                        selection: Selection::Option(cx.rs.advance_option(next)),
                        source: DecisionSource::Player,
                    };
                    r.log = append(cx.rs, &r.log, input)?;
                    r.boundary = r.log.len();
                }
                EditAction::Confirm { decision } => {
                    revision::writable(cx.rs, &r.log, r.boundary, &decision.slot)
                        .map_err(invalid)?;
                    let mut d = decision.clone();
                    d.id = DecisionId::new(&q.operation_id);
                    d.source = DecisionSource::Player;
                    let d = entered_only(ConfirmRequest {
                        version: q.version,
                        decision: d,
                    })?
                    .decision;
                    r.log = append(cx.rs, &r.log, d)?;
                    if decision.slot == cx.rs.class_slot() {
                        let mut probe = r.log.clone();
                        while cx.rs.level_of(&probe).map_err(|e| invalid(e.to_string()))?
                            < r.target_level
                        {
                            let n = cx
                                .rs
                                .next_level(&probe)
                                .map_err(|e| invalid(e.to_string()))?
                                .ok_or_else(|| {
                                    invalid("this class cannot reach the original level")
                                })?;
                            probe = append(
                                cx.rs,
                                &probe,
                                DecisionInput {
                                    id: DecisionId::new(format!("probe-{n}")),
                                    slot: cx.rs.advance_slot(n),
                                    selection: Selection::Option(cx.rs.advance_option(n)),
                                    source: DecisionSource::Player,
                                },
                            )?;
                        }
                    }
                }
                EditAction::Clear { slot } => {
                    revision::writable(cx.rs, &r.log, r.boundary, slot).map_err(invalid)?;
                    r.log = cx
                        .rs
                        .engine()
                        .clear(&r.log, slot)
                        .map_err(|e| invalid(e.to_string()))?;
                }
                EditAction::Roll { slot } => {
                    revision::writable(cx.rs, &r.log, r.boundary, slot).map_err(invalid)?;
                    r.log = append(
                        cx.rs,
                        &r.log,
                        DecisionInput {
                            id: DecisionId::new(&q.operation_id),
                            slot: slot.clone(),
                            selection: Selection::Rolled(vec![
                                drawn.ok_or_else(|| invalid("missing recorded roll"))?
                            ]),
                            source: DecisionSource::Player,
                        },
                    )?;
                }
                EditAction::Reuse { slot, record } => {
                    revision::writable(cx.rs, &r.log, r.boundary, slot).map_err(invalid)?;
                    if r.log.iter().any(|d| d.slot == *slot) {
                        return Err(invalid(
                            "clear this roll choice before reusing recorded dice",
                        ));
                    }
                    let d = find_record(&r, record)
                        .ok_or_else(|| invalid("recorded roll was not found in this session"))?;
                    if d.slot != *slot || !matches!(d.selection, Selection::Rolled(_)) {
                        return Err(invalid("recorded dice must belong to this same choice"));
                    }
                    r.log = append(
                        cx.rs,
                        &r.log,
                        DecisionInput {
                            id: DecisionId::new(&q.operation_id),
                            slot: slot.clone(),
                            selection: d.selection.clone(),
                            source: DecisionSource::Player,
                        },
                    )?;
                }
                EditAction::Step { step } => {
                    let p = cx
                        .rs
                        .engine()
                        .project(&r.log, &l.dm_abilities())
                        .map_err(|e| invalid(e.to_string()))?;
                    if !p.steps.iter().any(|s| s.id == *step) {
                        return Err(invalid("that step is not open"));
                    }
                    if r.cursor == *step {
                        l.revision = Some(r);
                        return outcome(&cx, &l, "saved", None);
                    }
                    r.cursor = step.clone();
                }
                _ => unreachable!("start and details handled above"),
            }
            if !matches!(q.action, EditAction::Cancel) {
                refresh(&cx, &mut r, &l.dm_abilities())?;
            }
            if !matches!(q.action, EditAction::Step { .. }) {
                // Cancellation needs no replay or current-rules descriptions.
                let event = if matches!(q.action, EditAction::Cancel) {
                    Operation {
                        id: q.operation_id.clone(),
                        payload: serde_json::to_string(&q).expect("typed request"),
                        action: "cancel".into(),
                        at_millis: clock::now_millis(),
                        removed: Vec::new(),
                        added: Vec::new(),
                        changes: Vec::new(),
                    }
                } else {
                    op(&q, &before, &r.log, cx.rs)
                };
                r.operations.push(event);
            }
            if let Some((state, reason)) = terminal {
                save_entry(&mut l, EntryBody::Revision(Box::new(r)), state, reason);
            } else {
                l.revision = Some(r);
            }
        }
    }
    l.draft_version += 1;
    store.save(&l)?;
    outcome(&cx, &l, "saved", None)
}

#[derive(Deserialize, Default)]
pub(super) struct Page {
    before: Option<u64>,
    offset: Option<usize>,
}
fn summary(e: &RevisionEntry) -> HistorySummary {
    HistorySummary {
        sequence: e.sequence,
        outcome: e.outcome.clone(),
        reason: e.reason.clone(),
        at_millis: e.at_millis,
        rules_version: e.rules_version().to_string(),
        ability: e
            .ability()
            .and_then(|a| a.after.as_ref().or(a.before.as_ref()))
            .map(|a| a.ability.name.clone()),
    }
}
pub(super) async fn history(
    State(app): State<SharedApp>,
    AxumPath(id): AxumPath<String>,
    Query(page): Query<Page>,
) -> Result<Json<HistoryPage>, Failure> {
    let store = app.store.lock().await;
    let l = store.load(&CharacterId::new(id))?;
    let entries: Vec<_> = l
        .revision_history
        .iter()
        .rev()
        .filter(|e| page.before.is_none_or(|n| e.sequence < n))
        .take(21)
        .collect();
    let next = if entries.len() > 20 {
        Some(entries[19].sequence)
    } else {
        None
    };
    Ok(Json(HistoryPage {
        entries: entries.into_iter().take(20).map(summary).collect(),
        next,
        cloned_from: l.cloned_from,
    }))
}
pub(super) async fn history_detail(
    State(app): State<SharedApp>,
    AxumPath((id, sequence)): AxumPath<(String, u64)>,
    Query(page): Query<Page>,
) -> Result<Json<HistoryDetail>, Failure> {
    let store = app.store.lock().await;
    let cx = app.ctx(&store)?;
    let l = store.load(&CharacterId::new(id))?;
    let e = l
        .revision_history
        .iter()
        .find(|e| e.sequence == sequence)
        .ok_or_else(|| invalid("history entry not found"))?;
    let r = match &e.body {
        EntryBody::Revision(r) => r,
        EntryBody::Ability(a) => {
            return Ok(Json(HistoryDetail {
                summary: summary(e),
                baseline: None,
                candidate: None,
                deltas: a.differences.clone(),
                changes: Vec::new(),
                operations: Vec::new(),
                next: None,
                ability: Some(AbilityHistory {
                    before: a.before.as_ref().map(super::abilities::view_of),
                    after: a.after.as_ref().map(super::abilities::view_of),
                    targets: super::abilities::targets_of(
                        &cx,
                        a.before.iter().chain(&a.after).map(|r| &r.ability),
                    ),
                    recalculated: a.recalculated.clone(),
                }),
            }));
        }
    };
    let offset = page.offset.unwrap_or(0);
    let operations = r
        .operations
        .iter()
        .skip(offset)
        .take(50)
        .map(|o| HistoryOperation {
            id: o.id.clone(),
            action: o.action.clone(),
            at_millis: o.at_millis,
            removed: o.removed.clone(),
            added: o.added.clone(),
            changes: o.changes.clone(),
        })
        .collect();
    Ok(Json(HistoryDetail {
        summary: summary(e),
        baseline: Some(r.baseline_sheet.clone()),
        candidate: Some(r.sheet.clone()),
        deltas: r.deltas.clone(),
        changes: r.changes.clone(),
        operations,
        next: if r.operations.len().saturating_sub(offset) > 50 {
            Some((offset + 50) as u64)
        } else {
            None
        },
        ability: None,
    }))
}
fn records(r: &Revision) -> Vec<(String, &Decision)> {
    let mut out = Vec::new();
    for (i, d) in r.baseline_log.iter().enumerate() {
        if matches!(d.selection, Selection::Rolled(_)) {
            out.push((format!("baseline:{i}"), d));
        }
    }
    for (i, o) in r.operations.iter().enumerate() {
        for (j, d) in o.added.iter().enumerate() {
            if matches!(d.selection, Selection::Rolled(_)) {
                out.push((format!("operation:{i}:{j}"), d));
            }
        }
    }
    out
}
fn find_record<'a>(r: &'a Revision, key: &str) -> Option<&'a Decision> {
    records(r)
        .into_iter()
        .find(|(id, _)| id == key)
        .map(|(_, d)| d)
}
pub(super) async fn saved_rolls(
    State(app): State<SharedApp>,
    AxumPath(id): AxumPath<String>,
    Query(page): Query<Page>,
) -> Result<Json<SavedRollPage>, Failure> {
    let store = app.store.lock().await;
    let l = store.load(&CharacterId::new(id))?;
    let r = l.revision.as_ref().ok_or_else(|| invalid("no revision"))?;
    let offset = page.offset.unwrap_or(0);
    let all = records(r);
    let rolls = all
        .iter()
        .skip(offset)
        .take(20)
        .map(|(key, d)| SavedRoll {
            record: key.clone(),
            choice: r
                .baseline_levels
                .iter()
                .flat_map(|l| &l.choices)
                .chain(
                    r.operations
                        .iter()
                        .flat_map(|o| o.changes.iter().filter_map(|c| c.after.as_ref())),
                )
                .find(|c| c.slot == d.slot && c.selection == d.selection)
                .cloned()
                .unwrap_or_else(|| ClearedDecision {
                    slot: d.slot.clone(),
                    slot_label: d.slot.to_string(),
                    selection_label: "Historical label unavailable".into(),
                    selection: d.selection.clone(),
                }),
        })
        .collect();
    Ok(Json(SavedRollPage {
        rolls,
        next: if all.len().saturating_sub(offset) > 20 {
            Some((offset + 20) as u64)
        } else {
            None
        },
    }))
}
pub(super) async fn version_history(
    State(app): State<SharedApp>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<serde_json::Value>, Failure> {
    let store = app.store.lock().await;
    let l = store.load(&CharacterId::new(id))?;
    // Explicit field allowlist; the storage document itself is never returned.
    Ok(Json(serde_json::Value::Array(l.version_history.iter().map(|e|serde_json::json!({"action":e.action,"from":e.from,"to":e.to,"at_millis":e.at_millis,"note":e.note,"superseded_values":e.superseded_values,"cleared_decisions":e.cleared_decisions})).collect())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    struct SwitchEntropy {
        failing: AtomicBool,
        calls: AtomicUsize,
    }
    impl Entropy for SwitchEntropy {
        fn faces(
            &self,
            _: &RollKey,
            sides: u8,
            count: usize,
        ) -> Result<Vec<u8>, dice::EntropyError> {
            self.calls.fetch_add(1, Ordering::Relaxed);
            if self.failing.load(Ordering::Relaxed) {
                Err(dice::EntropyError("injected entropy failure".into()))
            } else {
                Ok(vec![sides; count])
            }
        }
    }
    fn setup() -> (tempfile::TempDir, SharedApp, Arc<SwitchEntropy>) {
        let dir = tempfile::tempdir().unwrap();
        let rs = crate::shipped_rulesets()
            .into_iter()
            .find(|r| r.system() == "dnd5e")
            .unwrap();
        std::fs::write(
            dir.path().join("campaign.json"),
            r#"{"schema_version":1,"system":"dnd5e"}"#,
        )
        .unwrap();
        std::fs::create_dir(dir.path().join("characters")).unwrap();
        let log: Vec<Decision> = serde_json::from_str(include_str!(
            "../../../../checks/fixtures/ysolde-3.log.json"
        ))
        .unwrap();
        let doc = serde_json::json!({"schema_version":6,"id":"test","system":"dnd5e","rules_version":rs.rules_version(),"state":"finalized","current_step":"details","draft_version":1,"sheet":rs.engine().sheet(&log, &[]).unwrap(),"finalized_through":log.len(),"log":log});
        std::fs::write(
            dir.path().join("characters/test.json"),
            serde_json::to_vec(&doc).unwrap(),
        )
        .unwrap();
        let store = Store::open(dir.path(), &[("dnd5e".into(), "D&D".into())]).unwrap();
        let known = KnownVersions {
            current: rs.rules_version().into(),
            older_known: Default::default(),
        };
        let entropy = Arc::new(SwitchEntropy {
            failing: AtomicBool::new(false),
            calls: AtomicUsize::new(0),
        });
        let app = Arc::new(App {
            rulesets: vec![rs],
            known: BTreeMap::from([("dnd5e".into(), known)]),
            store: Mutex::new(store),
            name_pools: PathBuf::new(),
            dice: entropy.clone(),
            seeded_dice: false,
        });
        (dir, app, entropy)
    }
    async fn send(app: SharedApp, q: EditRequest) -> Result<Json<EditOutcome>, Failure> {
        mutate(State(app), AxumPath("test".into()), Json(q)).await
    }
    fn request(id: &str, version: u64, session: Option<&str>, action: EditAction) -> EditRequest {
        EditRequest {
            operation_id: id.into(),
            version,
            session: session.map(String::from),
            action,
        }
    }
    #[tokio::test]
    async fn acknowledged_roll_retries_need_no_entropy_after_terminal_actions() {
        for terminal in ["cancel", "apply"] {
            let (_dir, app, entropy) = setup();
            let start = send(
                app.clone(),
                request("start", 1, None, EditAction::Start { level: 3 }),
            )
            .await
            .ok()
            .unwrap()
            .0;
            let start = send(
                app.clone(),
                request(
                    "choose-roll",
                    start.view.version,
                    Some("start"),
                    EditAction::Confirm {
                        decision: serde_json::from_str(include_str!(
                            "../../../../checks/fixtures/ysolde-3-roll-request.json"
                        ))
                        .unwrap(),
                    },
                ),
            )
            .await
            .ok()
            .unwrap()
            .0;
            let slot = start
                .view
                .draft
                .as_ref()
                .unwrap()
                .projection
                .steps
                .iter()
                .flat_map(|s| &s.slots)
                .find(|s| matches!(s.kind, SlotViewKind::Roll { .. }))
                .unwrap()
                .id
                .clone();
            let roll = request(
                "roll",
                start.view.version,
                Some("start"),
                EditAction::Roll { slot },
            );
            let saved = send(app.clone(), roll.clone()).await.ok().unwrap().0;
            let action = if terminal == "apply" {
                EditAction::Apply {
                    reason: "test".into(),
                }
            } else {
                EditAction::Cancel
            };
            assert!(send(
                app.clone(),
                request("finish", saved.view.version, Some("start"), action)
            )
            .await
            .is_ok());
            let calls = entropy.calls.load(Ordering::Relaxed);
            entropy.failing.store(true, Ordering::Relaxed);
            let retry = send(app.clone(), roll).await.ok().unwrap().0;
            assert_eq!(retry.outcome, "already_applied");
            assert_eq!(entropy.calls.load(Ordering::Relaxed), calls);
        }
    }
    #[tokio::test]
    async fn directory_failures_after_rename_remain_uncertain_until_sync_succeeds() {
        for mode in [1, 2] {
            let (_dir, app, _) = setup();
            app.store
                .lock()
                .await
                .sync_failure
                .store(mode, Ordering::Relaxed);
            let q = request("start", 1, None, EditAction::Start { level: 3 });
            assert!(
                matches!(send(app.clone(),q.clone()).await,Err(Failure::Internal(m)) if m.contains("uncertain"))
            );
            let loaded = app
                .store
                .lock()
                .await
                .load(&CharacterId::new("test"))
                .unwrap();
            assert!(loaded.revision.is_some());
            assert!(
                matches!(send(app.clone(),q.clone()).await,Err(Failure::Internal(m)) if m.contains("uncertain"))
            );
            app.store
                .lock()
                .await
                .sync_failure
                .store(0, Ordering::Relaxed);
            let retry = send(app.clone(), q).await.ok().unwrap().0;
            assert_eq!(retry.outcome, "already_applied");
            assert_eq!(retry.view.version, 2);
        }
    }
    #[tokio::test]
    async fn an_uncertain_ability_save_reconciles_like_a_revision() {
        use crate::routes::abilities;
        for mode in [1, 2] {
            let (_dir, app, _) = setup();
            let fail = |mode| {
                let app = app.clone();
                async move {
                    let store = app.store.lock().await;
                    store.sync_failure.store(mode, Ordering::Relaxed);
                }
            };
            let send = |q: AbilityRequest| {
                abilities::mutate(State(app.clone()), AxumPath("test".into()), Json(q))
            };
            let mut q = AbilityRequest {
                operation_id: "add".into(),
                version: 1,
                action: AbilityAction::Add {
                    ability: AbilityInput {
                        name: "Scar".into(),
                        reason: "Survived".into(),
                        text: String::new(),
                        modifiers: Vec::new(),
                        grants: Vec::new(),
                    },
                },
                seen: Vec::new(),
            };
            let shown = send(q.clone()).await.ok().unwrap().0;
            assert_eq!(shown.outcome, "preview_changed");
            q.seen = shown.differences;
            fail(mode).await;
            for _ in 0..2 {
                assert!(
                    matches!(send(q.clone()).await, Err(Failure::Internal(m)) if m.contains("uncertain"))
                );
            }
            fail(0).await;
            let retry = send(q).await.ok().unwrap().0;
            assert_eq!(retry.outcome, "already_applied");
            assert_eq!(retry.view.version, 2);
            assert_eq!(retry.view.abilities.len(), 1);
        }
    }
}
