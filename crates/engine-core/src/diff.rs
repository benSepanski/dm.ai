//! Sheet comparison: the one definition of "what changed" shared by the
//! server's stored differences and the browser's previews.

use types::{SheetDiff, SheetView};

use crate::abilities::{IDENTITY, SUMMARY};

/// A multi-line explanation scoped to a change: the first line (the rule)
/// plus every later line absent from the old explanation. Single-line
/// explanations pass through untouched.
pub fn scope_explanation(new_detail: &str, old_detail: &str) -> String {
    let mut lines = new_detail.lines();
    let Some(rule) = lines.next() else {
        return String::new();
    };
    let rest: Vec<&str> = lines.collect();
    if rest.is_empty() {
        return new_detail.to_string();
    }
    let old_lines: Vec<&str> = old_detail.lines().collect();
    let mut out = vec![rule];
    out.extend(rest.into_iter().filter(|l| !old_lines.contains(l)));
    out.join("\n")
}

/// What DM abilities contribute to a value, in words. An entry's own detail
/// explains only the rules part, which alone would not add up to the value.
fn dm_part(sheet: &SheetView, section: &str, label: &str) -> Option<String> {
    let lines: Vec<String> = sheet
        .adjustments
        .iter()
        .filter(|a| !a.situational && a.section == section && a.label == label)
        .map(|a| format!("DM: {} ({})", a.text, a.ability))
        .collect();
    (!lines.is_empty()).then(|| lines.join("\n"))
}

/// Every sheet value that differs, old → new. Identity lines (name and
/// summary) are diffed alongside section entries; entries present on only
/// one side show "(absent)" on the other.
pub fn sheet_diffs(old: &SheetView, new: &SheetView) -> Vec<SheetDiff> {
    sheet_diffs_explained(old, new, old)
}

/// `sheet_diffs` with the explanations scoped against `baseline` rather
/// than `old`: values still compare the stored sheet to the new fold (what
/// the table saw against what it will see), but "which bullets are new" is
/// judged against a fresh fold under today's rules and wording — a stored
/// sheet written by an earlier build keeps its old detail text until the
/// character is re-derived, and must not make every bullet look new.
pub fn sheet_diffs_explained(
    old: &SheetView,
    new: &SheetView,
    baseline: &SheetView,
) -> Vec<SheetDiff> {
    const ABSENT: &str = "(absent)";
    let mut diffs = Vec::new();
    if old.name != new.name {
        diffs.push(SheetDiff {
            section: "Identity".into(),
            label: "Name".into(),
            old: old.name.clone(),
            new: new.name.clone(),
            why: None,
        });
    }
    if old.summary != new.summary {
        diffs.push(SheetDiff {
            section: "Identity".into(),
            label: "Summary".into(),
            old: old.summary.join(" · "),
            new: new.summary.join(" · "),
            why: dm_part(new, IDENTITY, SUMMARY),
        });
    }
    // The explanation rides with the value: the new sheet entry's own
    // detail, so a diff reader sees why a number moved. A multi-line
    // detail is a rule line followed by bullet lines (the wire type's
    // shape convention); a diff keeps the rule and only the bullets that
    // are new against the old entry — what changed, not the whole history.
    let why_of = |section: &str, label: &str| -> Option<String> {
        let rules = new
            .entry(section, label)
            .and_then(|e| e.detail.clone())
            .map(|detail| {
                let old_detail = baseline
                    .entry(section, label)
                    .and_then(|e| e.detail.clone())
                    .unwrap_or_default();
                scope_explanation(&detail, &old_detail)
            });
        let parts: Vec<String> = rules
            .into_iter()
            .chain(dm_part(new, section, label))
            .collect();
        (!parts.is_empty()).then(|| parts.join("\n"))
    };
    for section in &old.sections {
        for entry in &section.entries {
            let new_value = new
                .entry(&section.title, &entry.label)
                .map(|e| e.value.as_str());
            if new_value != Some(entry.value.as_str()) {
                diffs.push(SheetDiff {
                    section: section.title.clone(),
                    label: entry.label.clone(),
                    old: entry.value.clone(),
                    new: new_value.unwrap_or(ABSENT).to_string(),
                    why: why_of(&section.title, &entry.label),
                });
            }
        }
    }
    for section in &new.sections {
        for entry in &section.entries {
            if old.entry(&section.title, &entry.label).is_none() {
                diffs.push(SheetDiff {
                    section: section.title.clone(),
                    label: entry.label.clone(),
                    old: ABSENT.to_string(),
                    new: entry.value.clone(),
                    why: why_of(&section.title, &entry.label),
                });
            }
        }
    }
    diffs
}

#[cfg(test)]
mod scope_tests {
    use super::scope_explanation;

    #[test]
    fn keeps_the_rule_and_only_the_new_bullets() {
        let old = "Rule.\n• Level 1: 10 + 0 = 10";
        let new = "Rule.\n• Level 1: 10 + 0 = 10\n• Level 2: fixed value 6 + 0 = 6";
        assert_eq!(
            scope_explanation(new, old),
            "Rule.\n• Level 2: fixed value 6 + 0 = 6"
        );
        // A rule that itself changed still leads; every bullet is then new.
        let changed = "Rule (+1).\n• Level 1: 10 + 1 = 11\n• Level 2: fixed value 6 + 1 = 7";
        assert_eq!(scope_explanation(changed, old), changed);
        // Single-line explanations pass through; an absent old one too.
        assert_eq!(
            scope_explanation("7 expert + 2 Con", "6 trained + 2 Con"),
            "7 expert + 2 Con"
        );
        assert_eq!(scope_explanation(new, ""), new);
    }
}
