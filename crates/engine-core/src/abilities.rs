//! DM abilities over a finished fold. A ruleset's derivation receives only
//! [`AbilityEffects`]: modifiers summed per value and granted content as a
//! set. So the order abilities were added cannot matter, granting something
//! twice counts once, and no reason or name reaches game code.
//!
//! Which entries an ability touched is worked out by deriving again without
//! each contribution, rather than by asking rulesets to keep track: a value
//! that depends on Strength three steps away is found the same way as
//! Strength itself.

use std::collections::{BTreeMap, BTreeSet};

use types::{
    AbilityTarget, DmAbility, GrantOption, SheetAdjustment, SheetEntry, SheetSection, SheetView,
    ABILITY_SECTION,
};

/// Totals are clamped here so no stored amount can overflow a derivation.
const TOTAL_LIMIT: i32 = 1_000_000;

/// Everything a derivation may know about a character's DM abilities.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AbilityEffects {
    amounts: BTreeMap<String, i32>,
    grants: BTreeSet<String>,
}

impl AbilityEffects {
    fn of(abilities: &[DmAbility]) -> Self {
        let mut out = Self::default();
        for ability in abilities {
            for m in ability.modifiers.iter().filter(|m| m.situation.is_none()) {
                let total = out.amounts.entry(m.target.clone()).or_insert(0);
                *total = total.saturating_add(m.amount);
            }
            out.grants
                .extend(ability.grants.iter().map(|g| g.content.clone()));
        }
        for total in out.amounts.values_mut() {
            *total = (*total).clamp(-TOTAL_LIMIT, TOTAL_LIMIT);
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.amounts.is_empty() && self.grants.is_empty()
    }

    /// The summed always-on modifier on a value (0 when none).
    pub fn amount(&self, target: &str) -> i32 {
        self.amounts.get(target).copied().unwrap_or(0)
    }

    /// Granted content IDs. Unknown ones are the caller's to ignore.
    pub fn grants(&self) -> impl Iterator<Item = &str> {
        self.grants.iter().map(String::as_str)
    }

    fn sources(&self) -> Vec<Source> {
        self.amounts
            .iter()
            .filter(|(_, total)| **total != 0)
            .map(|(id, _)| Source::Amount(id.clone()))
            .chain(self.grants.iter().cloned().map(Source::Grant))
            .collect()
    }

    fn without(&self, source: &Source) -> Self {
        let mut out = self.clone();
        match source {
            Source::Amount(id) => {
                out.amounts.remove(id);
            }
            Source::Grant(id) => {
                out.grants.remove(id);
            }
        }
        out
    }

    fn only(&self, source: &Source) -> Self {
        let mut out = Self::default();
        match source {
            Source::Amount(id) => {
                out.amounts.insert(id.clone(), self.amount(id));
            }
            Source::Grant(id) => {
                out.grants.insert(id.clone());
            }
        }
        out
    }
}

/// One independent contribution: every modifier on a value, or one grant.
enum Source {
    Amount(String),
    Grant(String),
}

/// A value a ruleset lets the DM adjust, and where sheets show it.
#[derive(Debug, Clone)]
pub struct AdjustableValue {
    pub target: AbilityTarget,
    /// (section, entry label); `None` means every entry of the section.
    pub shown_at: Vec<(String, Option<String>)>,
}

/// Whether a folded build already holds some content, by ID.
pub type HeldFn<S> = Box<dyn Fn(&S, &str) -> bool + Send + Sync>;

/// What a ruleset says about DM abilities, apart from derivation itself.
pub struct AbilityRules<S> {
    pub values: Vec<AdjustableValue>,
    pub grants: Vec<GrantOption>,
    /// Whether the build already holds this content by its own choices.
    pub held: HeldFn<S>,
}

impl<S> AbilityRules<S> {
    /// A ruleset that offers nothing to adjust or grant.
    pub fn none() -> Self {
        Self {
            values: Vec::new(),
            grants: Vec::new(),
            held: Box::new(|_, _| false),
        }
    }

    fn label(&self, target: &str) -> String {
        self.values
            .iter()
            .find(|v| v.target.id == target)
            .map_or_else(|| target.to_string(), |v| v.target.label.clone())
    }

    /// The entries of `sheet` that show this value.
    fn entries_of(&self, target: &str, sheet: &SheetView) -> Vec<(String, String)> {
        let Some(value) = self.values.iter().find(|v| v.target.id == target) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        for (section, label) in &value.shown_at {
            if section == IDENTITY {
                if !sheet.summary.is_empty() {
                    out.push((IDENTITY.into(), SUMMARY.into()));
                }
                continue;
            }
            for entry in sheet
                .sections
                .iter()
                .filter(|s| s.title == *section)
                .flat_map(|s| &s.entries)
            {
                if label.as_ref().is_none_or(|l| *l == entry.label) {
                    out.push((section.clone(), entry.label.clone()));
                }
            }
        }
        out
    }

    /// Whether a contribution could change a value at all. Unknown content,
    /// text-only content and content the build already holds cannot, so
    /// marking never derives a sheet for them.
    fn can_move(&self, state: &S, source: &Source) -> bool {
        match source {
            Source::Amount(id) => self.values.iter().any(|v| v.target.id == *id),
            Source::Grant(id) => {
                self.grants.iter().any(|o| o.content == *id && o.calculated)
                    && !(self.held)(state, id)
            }
        }
    }

    /// The values this sheet actually shows.
    pub(crate) fn offered(&self, sheet: &SheetView) -> Vec<AbilityTarget> {
        self.values
            .iter()
            .filter(|v| !self.entries_of(&v.target.id, sheet).is_empty())
            .map(|v| v.target.clone())
            .collect()
    }
}

fn signed(amount: i32) -> String {
    if amount < 0 {
        format!("−{}", amount.unsigned_abs())
    } else {
        format!("+{amount}")
    }
}

/// (section, label) → every (value, detail) shown under it, in order.
type Shown<'a> = BTreeMap<(&'a str, &'a str), Vec<(&'a str, Option<&'a str>)>>;

/// Where comparisons and marks place the sheet's summary lines.
pub const IDENTITY: &str = "Identity";
pub const SUMMARY: &str = "Summary";

fn shown(sheet: &SheetView) -> Shown<'_> {
    let mut out: Shown = BTreeMap::new();
    for line in &sheet.summary {
        out.entry((IDENTITY, SUMMARY))
            .or_default()
            .push((line, None));
    }
    for section in &sheet.sections {
        for e in &section.entries {
            out.entry((&section.title, &e.label))
                .or_default()
                .push((&e.value, e.detail.as_deref()));
        }
    }
    out
}

fn same_shape(a: &SheetView, b: &SheetView) -> bool {
    a.summary.len() == b.summary.len()
        && a.sections.len() == b.sections.len()
        && a.sections.iter().zip(&b.sections).all(|(x, y)| {
            x.title == y.title
                && x.entries.len() == y.entries.len()
                && x.entries
                    .iter()
                    .zip(&y.entries)
                    .all(|(e, f)| e.label == f.label)
        })
}

/// Every (section, label) the two sheets show differently. Contributions
/// rarely add or remove entries, so sheets are normally compared in place;
/// this runs twice per contribution.
fn moved<'a>(a: &'a SheetView, b: &'a SheetView) -> BTreeSet<(&'a str, &'a str)> {
    let mut out = BTreeSet::new();
    if same_shape(a, b) {
        if a.summary != b.summary {
            out.insert((IDENTITY, SUMMARY));
        }
        for (x, y) in a.sections.iter().zip(&b.sections) {
            for (e, f) in x.entries.iter().zip(&y.entries) {
                if e.value != f.value || e.detail != f.detail {
                    out.insert((x.title.as_str(), e.label.as_str()));
                }
            }
        }
        return out;
    }
    let (a, b) = (shown(a), shown(b));
    out.extend(a.keys().chain(b.keys()).filter(|k| a.get(*k) != b.get(*k)));
    out
}

/// The sheet with abilities applied, marked, and listed.
pub(crate) fn sheet_with<S>(
    state: &S,
    abilities: &[DmAbility],
    rules: &AbilityRules<S>,
    derive: &dyn Fn(&S, &AbilityEffects) -> SheetView,
) -> SheetView {
    let none = AbilityEffects::default();
    let base = derive(state, &none);
    if abilities.is_empty() {
        return base;
    }
    let effects = AbilityEffects::of(abilities);
    let names = display_names(abilities);
    let mut sheet = derive(state, &effects);
    let adjustments = {
        let mut out = adjustments(state, abilities, rules, &effects, &base, &sheet, derive);
        out.extend(situational_notes(abilities, rules, &sheet));
        for a in &mut out {
            if !a.situational {
                a.text = describe_source(&a.text, abilities, rules, &a.ability);
            }
        }
        // `ability` held the ID until here, so same-named abilities on a
        // hand-edited file stay distinct while marks are being matched.
        for a in &mut out {
            if let Some(at) = abilities.iter().position(|x| x.id == a.ability) {
                a.ability = names[at].clone();
            }
        }
        out
    };
    sheet.adjustments = adjustments;
    let section = section(state, abilities, &names, rules, &sheet);
    sheet.sections.push(section);
    sheet
}

/// Comparisons match entries by label, so a repeated name gets a number:
/// otherwise a second "Boon" would hide behind the first.
fn display_names(abilities: &[DmAbility]) -> Vec<String> {
    let mut used: BTreeSet<String> = BTreeSet::new();
    abilities
        .iter()
        .map(|a| {
            let mut name = a.name.clone();
            let mut n = 2;
            while !used.insert(name.clone()) {
                name = format!("{} ({n})", a.name);
                n += 1;
            }
            name
        })
        .collect()
}

/// Marks for always-on contributions. `text` carries the source key until
/// [`describe_source`] words it.
fn adjustments<S>(
    state: &S,
    abilities: &[DmAbility],
    rules: &AbilityRules<S>,
    effects: &AbilityEffects,
    base: &SheetView,
    full: &SheetView,
    derive: &dyn Fn(&S, &AbilityEffects) -> SheetView,
) -> Vec<SheetAdjustment> {
    let full_shown = shown(full);
    let mut out = Vec::new();
    let mut explained: BTreeSet<(&str, &str)> = BTreeSet::new();
    let mut sources = effects.sources();
    sources.retain(|source| rules.can_move(state, source));
    for source in &sources {
        // Two tests, because either alone can miss a contribution that a
        // cap or a rounded-down modifier hides.
        let without = derive(state, &effects.without(source));
        let only = derive(state, &effects.only(source));
        let mut keys = moved(full, &without);
        keys.extend(moved(base, &only));
        for key in full_shown.keys().filter(|k| keys.contains(*k)) {
            explained.insert(*key);
            mark(&mut out, *key, source, abilities);
        }
    }
    // A value moved only by several contributions together: name them all.
    for key in moved(full, base) {
        if full_shown.contains_key(&key) && !explained.contains(&key) {
            for source in &sources {
                mark(&mut out, key, source, abilities);
            }
        }
    }
    out
}

fn mark(
    out: &mut Vec<SheetAdjustment>,
    (section, label): (&str, &str),
    source: &Source,
    abilities: &[DmAbility],
) {
    for ability in abilities {
        let key = match source {
            Source::Amount(id)
                if ability
                    .modifiers
                    .iter()
                    .any(|m| m.situation.is_none() && m.target == *id) =>
            {
                format!("m:{id}")
            }
            Source::Grant(id) if ability.grants.iter().any(|g| g.content == *id) => {
                format!("g:{id}")
            }
            _ => continue,
        };
        out.push(SheetAdjustment {
            section: section.to_string(),
            label: label.to_string(),
            ability: ability.id.clone(),
            text: key,
            situational: false,
        });
    }
}

fn describe_source<S>(
    key: &str,
    abilities: &[DmAbility],
    rules: &AbilityRules<S>,
    ability: &str,
) -> String {
    let Some(ability) = abilities.iter().find(|a| a.id == ability) else {
        return String::new();
    };
    if let Some(target) = key.strip_prefix("m:") {
        let amount = ability
            .modifiers
            .iter()
            .filter(|m| m.situation.is_none() && m.target == target)
            .fold(0i32, |sum, m| sum.saturating_add(m.amount));
        return format!("{} {}", signed(amount), rules.label(target));
    }
    let content = key.strip_prefix("g:").unwrap_or(key);
    ability
        .grants
        .iter()
        .find(|g| g.content == content)
        .map(|g| grant_name(g, rules))
        .unwrap_or_default()
}

fn grant_name<S>(grant: &types::AbilityGrant, rules: &AbilityRules<S>) -> String {
    rules
        .grants
        .iter()
        .find(|o| o.content == grant.content)
        .map_or_else(|| grant.name.clone(), |o| o.name.clone())
}

fn situational_notes<S>(
    abilities: &[DmAbility],
    rules: &AbilityRules<S>,
    sheet: &SheetView,
) -> Vec<SheetAdjustment> {
    let mut out = Vec::new();
    for ability in abilities {
        for m in &ability.modifiers {
            let Some(situation) = &m.situation else {
                continue;
            };
            for (section, label) in rules.entries_of(&m.target, sheet) {
                out.push(SheetAdjustment {
                    section,
                    label,
                    ability: ability.id.clone(),
                    text: format!("{} {situation}", signed(m.amount)),
                    situational: true,
                });
            }
        }
    }
    out
}

/// The DM abilities section. Statuses are part of the displayed value, so
/// the ordinary sheet comparison notices when one changes.
fn section<S>(
    state: &S,
    abilities: &[DmAbility],
    names: &[String],
    rules: &AbilityRules<S>,
    sheet: &SheetView,
) -> SheetSection {
    let entries = abilities
        .iter()
        .zip(names)
        .map(|(ability, name)| {
            let mut statuses = Vec::new();
            let mut lines: Vec<String> = Vec::new();
            if !ability.text.trim().is_empty() {
                lines.push(ability.text.trim().to_string());
            }
            for m in &ability.modifiers {
                let mut status = format!("{} {}", signed(m.amount), rules.label(&m.target));
                if let Some(situation) = &m.situation {
                    status.push_str(&format!(" {situation}"));
                }
                if rules.entries_of(&m.target, sheet).is_empty() {
                    status.push_str(" (not applied: this sheet does not show it)");
                }
                statuses.push(status);
            }
            for g in &ability.grants {
                let option = rules.grants.iter().find(|o| o.content == g.content);
                let (name, text, status) = match option {
                    None => (&g.name, &g.text, "no longer calculated"),
                    Some(o) if (rules.held)(state, &g.content) => {
                        (&o.name, &o.text, "already chosen, counts once")
                    }
                    Some(o) if o.calculated && o.not_applied.is_empty() => {
                        (&o.name, &o.text, "applied")
                    }
                    Some(o) if o.calculated => (&o.name, &o.text, "partly applied"),
                    Some(o) => (&o.name, &o.text, "as text"),
                };
                statuses.push(format!("{name} ({status})"));
                if !text.is_empty() {
                    lines.push(format!("• {name}: {text}"));
                }
                // The build's own copy applies in full, choices included.
                let own = (rules.held)(state, &g.content);
                for reason in option.iter().filter(|_| !own).flat_map(|o| &o.not_applied) {
                    lines.push(format!("• {name}, not applied: {reason}"));
                }
            }
            SheetEntry {
                label: name.clone(),
                value: if statuses.is_empty() {
                    "as written".into()
                } else {
                    statuses.join(" · ")
                },
                detail: (!lines.is_empty()).then(|| lines.join("\n")),
            }
        })
        .collect();
    SheetSection {
        title: ABILITY_SECTION.into(),
        entries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use types::AbilityModifier;

    fn always(name: &str, target: &str, amount: i32) -> DmAbility {
        DmAbility {
            id: name.into(),
            name: name.into(),
            text: String::new(),
            modifiers: vec![AbilityModifier {
                target: target.into(),
                amount,
                situation: None,
            }],
            grants: Vec::new(),
        }
    }

    /// Who is named on the one value of a sheet calculated by `derive`.
    fn marked(abilities: &[DmAbility], derive: fn(&AbilityEffects) -> i32) -> Vec<String> {
        let mut rules = AbilityRules::<()>::none();
        rules.values = ["a", "b", "c"]
            .map(|id| AdjustableValue {
                target: AbilityTarget {
                    id: id.into(),
                    label: id.into(),
                    group: String::new(),
                },
                shown_at: Vec::new(),
            })
            .into();
        let sheet = sheet_with(&(), abilities, &rules, &|_, effects| SheetView {
            name: String::new(),
            summary: Vec::new(),
            sections: vec![SheetSection {
                title: "S".into(),
                entries: vec![SheetEntry {
                    label: "L".into(),
                    value: derive(effects).to_string(),
                    detail: None,
                }],
            }],
            adjustments: Vec::new(),
        });
        sheet.adjustments.into_iter().map(|a| a.ability).collect()
    }

    #[test]
    fn a_contribution_hidden_by_a_floor_is_still_named() {
        // The boon changes nothing here: the curse holds the value at 1
        // with or without it. Alone it would, so the reader is told.
        let list = [always("Boon", "a", 2), always("Curse", "b", -99)];
        let names = marked(&list, |e| (10 + e.amount("a") + e.amount("b")).max(1));
        assert_eq!(names, ["Boon", "Curse"]);
    }

    #[test]
    fn a_value_only_several_contributions_move_names_them_all() {
        // Any two of three are enough, so no single one is ever decisive.
        let list = ["a", "b", "c"].map(|t| always(t, t, 1));
        let names = marked(&list, |e| {
            i32::from(e.amount("a") + e.amount("b") + e.amount("c") >= 2)
        });
        assert_eq!(names, ["a", "b", "c"]);
    }

    #[test]
    fn a_contribution_that_does_nothing_is_not_named() {
        let list = [always("Boon", "a", 2), always("Elsewhere", "b", 2)];
        assert_eq!(marked(&list, |e| e.amount("a")), ["Boon"]);
    }
}
