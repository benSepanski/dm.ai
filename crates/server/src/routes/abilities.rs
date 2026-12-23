//! The DM menu's door: read and change what the DM gave a character beyond
//! the rules. Saves follow the revision routes' steps in the same order:
//! receipt, version, blocked states, input, then one atomic write.
use super::edits::{already_applied, save_entry, unready, Unready, CONFLICT};
use super::*;
use crate::persistence::revisions::ability_outcome;
use crate::persistence::{AbilityChange, AbilityRecord, EntryBody};
use engine_core::sheet_diffs;
use types::*;

fn invalid(message: impl Into<String>) -> Failure {
    Failure::Unprocessable(message.into())
}

pub(super) fn view_of(record: &AbilityRecord) -> AbilityView {
    AbilityView {
        ability: record.ability.clone(),
        reason: record.reason.clone(),
    }
}

/// Names for the values these abilities adjust. An ID this game no longer
/// knows is its own name.
pub(super) fn targets_of<'a>(
    cx: &Ctx,
    abilities: impl IntoIterator<Item = &'a DmAbility>,
) -> Vec<AbilityTarget> {
    let known = cx.rs.engine().adjustable_values();
    let mut out: Vec<AbilityTarget> = Vec::new();
    for m in abilities.into_iter().flat_map(|a| &a.modifiers) {
        if out.iter().any(|t| t.id == m.target) {
            continue;
        }
        out.push(
            known
                .iter()
                .find(|t| t.id == m.target)
                .cloned()
                .unwrap_or_else(|| AbilityTarget {
                    id: m.target.clone(),
                    label: m.target.clone(),
                    group: String::new(),
                }),
        );
    }
    out
}

fn blocked(cx: &Ctx, l: &Loaded) -> Option<&'static str> {
    if l.revision.is_some() {
        return Some("A build revision is open. Apply or cancel it, then come back.");
    }
    unready(cx, l).map(|why| match why {
        Unready::Creation => "This character isn't finished. DM abilities start once it is.",
        Unready::LevelUp => "A level-up is in progress. Finish or abandon it, then come back.",
        Unready::Rules => {
            "This character uses a different rules version. Its abilities stay as they are until it moves to the current rules."
        }
    })
}

fn sheet(cx: &Ctx, l: &Loaded, abilities: &[DmAbility]) -> Result<SheetView, Failure> {
    cx.rs
        .engine()
        .sheet(l.finalized_prefix(), abilities)
        .map_err(|e| invalid(e.to_string()))
}

fn view(cx: &Ctx, l: &Loaded) -> Result<AbilityMenuView, Failure> {
    let blocked = blocked(cx, l);
    let mut out = AbilityMenuView {
        id: l.id.clone(),
        version: l.draft_version,
        sheet: l.sheet.clone(),
        abilities: l.abilities.iter().map(view_of).collect(),
        log: Vec::new(),
        targets: Vec::new(),
        missing_targets: Vec::new(),
        grants: Vec::new(),
        recalculated: Vec::new(),
        blocked: blocked.map(str::to_string),
    };
    if blocked.is_none() {
        let engine = cx.rs.engine();
        out.log = l.finalized_prefix().to_vec();
        out.targets = engine
            .ability_targets(l.finalized_prefix())
            .map_err(|e| invalid(e.to_string()))?;
        out.missing_targets = targets_of(cx, l.abilities.iter().map(|a| &a.ability));
        out.missing_targets
            .retain(|t| !out.targets.iter().any(|x| x.id == t.id));
        out.grants = engine.grant_options().to_vec();
        out.recalculated = sheet_diffs(&l.sheet, &sheet(cx, l, &l.dm_abilities())?);
    }
    Ok(out)
}

pub(super) async fn get(
    State(app): State<SharedApp>,
    AxumPath(id): AxumPath<String>,
) -> Result<Json<AbilityMenuView>, Failure> {
    let store = app.store.lock().await;
    let cx = app.ctx(&store)?;
    let l = store.load(&CharacterId::new(id))?;
    Ok(Json(view(&cx, &l)?))
}

fn outcome(
    cx: &Ctx,
    l: &Loaded,
    outcome: &str,
    message: Option<&str>,
    differences: Vec<SheetDiff>,
) -> Result<Json<AbilityOutcome>, Failure> {
    Ok(Json(AbilityOutcome {
        outcome: outcome.into(),
        message: message.map(str::to_string),
        differences,
        view: view(cx, l)?,
    }))
}

fn required(field: &str, value: &str, max: usize) -> Result<String, Failure> {
    let value = value.trim();
    if value.is_empty() {
        return Err(invalid(format!("{field} is required")));
    }
    limited(field, value, max)
}
fn limited(field: &str, value: &str, max: usize) -> Result<String, Failure> {
    let value = value.trim();
    if value.chars().count() > max {
        return Err(invalid(format!("{field} is longer than {max} characters")));
    }
    Ok(value.to_string())
}

/// Judge what the DM typed and fill in what they did not. An edit may keep
/// a value or grant this sheet or build no longer offers; it cannot add one.
fn accept(
    cx: &Ctx,
    l: &Loaded,
    id: &str,
    input: &AbilityInput,
    before: Option<&DmAbility>,
) -> Result<AbilityRecord, Failure> {
    let engine = cx.rs.engine();
    let name = required("Name", &input.name, ABILITY_NAME_MAX)?;
    let reason = required("Reason", &input.reason, ABILITY_REASON_MAX)?;
    let text = limited("Rules text", &input.text, ABILITY_TEXT_MAX)?;
    let targets = engine
        .ability_targets(l.finalized_prefix())
        .map_err(|e| invalid(e.to_string()))?;
    let mut modifiers = Vec::new();
    for m in &input.modifiers {
        let known = targets.iter().any(|t| t.id == m.target)
            || before.is_some_and(|b| b.modifiers.iter().any(|x| x.target == m.target));
        if !known {
            return Err(invalid(format!(
                "Modifier: '{}' is not a value on this sheet",
                m.target
            )));
        }
        if m.amount == 0 || m.amount.unsigned_abs() > ABILITY_AMOUNT_MAX.unsigned_abs() {
            return Err(invalid(format!(
                "Modifier: the amount must be between −{ABILITY_AMOUNT_MAX} and +{ABILITY_AMOUNT_MAX}, and not 0"
            )));
        }
        let situation = m
            .situation
            .as_ref()
            .map(|s| required("Situation", s, ABILITY_NAME_MAX))
            .transpose()?;
        modifiers.push(AbilityModifier {
            situation,
            ..m.clone()
        });
    }
    let mut grants: Vec<AbilityGrant> = Vec::new();
    for content in &input.grants {
        if grants.iter().any(|g| g.content == *content) {
            return Err(invalid(format!("Grant: '{content}' is listed twice")));
        }
        let shipped = engine
            .grant_options()
            .iter()
            .find(|o| o.content == *content)
            .map(|o| AbilityGrant {
                content: o.content.clone(),
                name: o.name.clone(),
                text: o.text.clone(),
            });
        let kept = || {
            before?
                .grants
                .iter()
                .find(|g| g.content == *content)
                .cloned()
        };
        grants.push(shipped.or_else(kept).ok_or_else(|| {
            invalid(format!(
                "Grant: '{content}' is not something this game ships"
            ))
        })?);
    }
    Ok(AbilityRecord {
        ability: DmAbility {
            id: id.to_string(),
            name,
            text,
            modifiers,
            grants,
        },
        reason,
    })
}

pub(super) async fn mutate(
    State(app): State<SharedApp>,
    AxumPath(id): AxumPath<String>,
    Json(q): Json<AbilityRequest>,
) -> Result<Json<AbilityOutcome>, Failure> {
    let store = app.store.lock().await;
    let cx = app.ctx(&store)?;
    let mut l = store.load(&CharacterId::new(id))?;
    if already_applied(&store, &l, &q.operation_id, &q)? {
        return outcome(&cx, &l, "already_applied", None, Vec::new());
    }
    if q.version != l.draft_version {
        return outcome(&cx, &l, "conflict", Some(CONFLICT), Vec::new());
    }
    if let Some(reason) = blocked(&cx, &l) {
        return Err(invalid(reason));
    }

    let mut next = l.abilities.clone();
    let position = |id: &str| {
        l.abilities
            .iter()
            .position(|a| a.ability.id == id)
            .ok_or_else(|| invalid("This character no longer has that ability"))
    };
    let (before, after, reason) = match &q.action {
        AbilityAction::Add { ability } => {
            // A clone holds abilities whose receipts stayed with the
            // original, so the receipt check alone cannot see this.
            if l.abilities.iter().any(|a| a.ability.id == q.operation_id) {
                return Err(invalid("operation ID already used for a different request"));
            }
            let record = accept(&cx, &l, &q.operation_id, ability, None)?;
            next.push(record.clone());
            let reason = record.reason.clone();
            (None, Some(record), reason)
        }
        AbilityAction::Edit {
            id,
            ability,
            change_reason,
        } => {
            let at = position(id)?;
            let before = l.abilities[at].clone();
            let record = accept(&cx, &l, id, ability, Some(&before.ability))?;
            let reason = required("Reason for the change", change_reason, ABILITY_REASON_MAX)?;
            next[at] = record.clone();
            (Some(before), Some(record), reason)
        }
        AbilityAction::Remove { id, change_reason } => {
            let at = position(id)?;
            let reason = required("Reason for the change", change_reason, ABILITY_REASON_MAX)?;
            (Some(next.remove(at)), None, reason)
        }
    };

    // Three sheets, so a stored sheet that had already drifted is never
    // mistaken for something the ability did.
    let fresh = sheet(&cx, &l, &l.dm_abilities())?;
    let recalculated = sheet_diffs(&l.sheet, &fresh);
    l.abilities = next;
    let result = sheet(&cx, &l, &l.dm_abilities())?;
    let differences = sheet_diffs(&fresh, &result);
    if differences != q.seen {
        let current = store.load(&l.id)?;
        return outcome(
            &cx,
            &current,
            "preview_changed",
            Some("Nothing was saved: the preview was out of date. Check the corrected changes and save again. If this keeps happening, reload the page."),
            differences,
        );
    }

    let change = AbilityChange {
        payload: serde_json::to_string(&q).expect("typed request serializes"),
        operation_id: q.operation_id,
        rules_version: l.rules_version.clone(),
        before,
        after,
        differences,
        recalculated,
    };
    let filed = ability_outcome(&change).expect("every action has a before or an after");
    l.sheet = result;
    l.draft_version += 1;
    save_entry(&mut l, EntryBody::Ability(Box::new(change)), filed, reason);
    store.save(&l)?;
    outcome(&cx, &l, "saved", None, Vec::new())
}
