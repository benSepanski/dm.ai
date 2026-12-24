//! Eligibility: which feats, skills and other content a choice offers and
//! why something in it cannot be taken. Cards, the one door that adds a
//! choice, and the validators that report an old pick all read this.

use types::{OptionId, OptionView};

use crate::build::{Asked, Question, GROUP, LORE, PICK};
use crate::data::{Catalog, Effect, FeatKind, FeatRef, RulesData, Specialty};
use crate::mechanics::{
    capitalize, lang_option_id, prereq_description, prereq_unavailable, unjudged, Pf2eState,
};

/// The feats a slot draws from.
#[derive(Debug, Clone)]
pub struct Pool {
    pub catalog: Drawn,
    /// The highest feat level the slot takes.
    pub max_level: u32,
    /// The level the slot belongs to.
    pub at: u32,
    pub only: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drawn {
    Class,
    Skill,
    /// General feats, skill feats among them.
    General,
    /// The character's own ancestry, its heritage's, and any adopted one.
    Ancestry,
    /// One adopted ancestry only.
    Adopted(String),
    Nothing,
}

impl Pool {
    pub fn level(catalog: Drawn, level: u32) -> Pool {
        Pool {
            catalog,
            max_level: level,
            at: level,
            only: Vec::new(),
        }
    }

    fn has(&self, data: &RulesData, state: &Pf2eState, feat: &FeatRef) -> bool {
        let member = match (&self.catalog, feat.kind) {
            (Drawn::Class, FeatKind::Class(class)) => state.class.as_deref() == Some(class),
            (Drawn::Skill, FeatKind::Skill) => true,
            (Drawn::General, FeatKind::General | FeatKind::Skill) => true,
            (Drawn::Adopted(id), FeatKind::Ancestry(of)) => id == of,
            (Drawn::Ancestry, FeatKind::Ancestry(of)) => {
                state.ancestry.as_deref() == Some(of)
                    || state.build.adopted.iter().any(|a| a == of)
                    || (state.heritage.as_ref())
                        .and_then(|id| data.heritage(id))
                        .is_some_and(|h| h.feat_ancestries.iter().any(|a| a == of))
            }
            _ => false,
        };
        member && (self.only.is_empty() || self.only.iter().any(|id| id == feat.id))
    }

    fn lists(&self, data: &RulesData, state: &Pf2eState, feat: &FeatRef) -> bool {
        self.has(data, state, feat)
            && feat.level <= self.max_level
            && !(feat.first_level_only && self.at > 1)
    }
}

/// Why this feat cannot sit in this slot, judged against the build as it
/// stands with the slot's own pick left out of the count.
pub fn feat_problem(
    data: &RulesData,
    state: &Pf2eState,
    slot: &str,
    feat: &FeatRef,
    pool: &Pool,
) -> Option<String> {
    if !pool.has(data, state, feat) {
        return Some("not one of the feats offered here".into());
    }
    if feat.level > pool.max_level {
        return Some(format!("a level {} feat", feat.level));
    }
    if feat.first_level_only && pool.at > 1 {
        return Some("can only be taken at 1st level".into());
    }
    // What this slot's own feat went on to choose is part of the same pick,
    // or answering a feat's question would make the feat itself illegal.
    let own = |h: &crate::build::Held| {
        let follows = |a: &Asked| {
            a.belongs_to(slot) && (h.slot == a.slot || h.slot == crate::build::late_slot(&a.slot))
        };
        h.slot == slot || state.build.asked.iter().any(follows)
    };
    let elsewhere = |h: &crate::build::Held| h.id == feat.id && !own(h);
    if !feat.repeatable && state.build.held.iter().any(elsewhere) {
        return Some("already selected".into());
    }
    prereq_unavailable(data, feat.prerequisites, state)
        .or_else(|| unanswerable(data, state, slot, feat.id, feat.effects, pool.at))
}

pub fn feat_options(
    data: &RulesData,
    state: &Pf2eState,
    slot: &str,
    pool: &Pool,
) -> Vec<OptionView> {
    let mut feats: Vec<FeatRef> = data
        .feats()
        .filter(|f| pool.lists(data, state, f))
        .collect();
    feats.sort_by_key(|f| std::cmp::Reverse(f.level));
    feats
        .iter()
        .map(|f| {
            let problem = feat_problem(data, state, slot, f, pool);
            let mut details = vec![match f.actions {
                Some(actions) => format!("{actions} · {}", f.text),
                None => f.text.to_string(),
            }];
            if let Some(req) = f.requirements {
                details.push(format!("Requirements (at time of use): {req}"));
            }
            for p in f.prerequisites {
                details.push(match unjudged(data, p, state) {
                    Some(text) => format!("Prerequisite not checked by the app: {text}"),
                    None => format!("Prerequisite: {}", prereq_description(data, p)),
                });
            }
            OptionView {
                id: OptionId::new(f.id),
                label: f.name.to_string(),
                summary: String::new(),
                details,
                available: problem.is_none(),
                unavailable_reason: problem,
                group: (pool.max_level > 1).then(|| format!("Level {} feats", f.level)),
                badge: None,
            }
        })
        .collect()
}

/// Why an option whose effects ask for a further choice would leave the
/// player with nothing to choose.
pub fn unanswerable(
    data: &RulesData,
    state: &Pf2eState,
    slot: &str,
    source_id: &str,
    effects: &[Effect],
    at: u32,
) -> Option<String> {
    effects.iter().find_map(|e| match e {
        Effect::ChooseFromCatalog {
            catalog,
            max_level,
            only,
            ..
        } => {
            if let Some(missing) = catalog.unshipped() {
                return Some(format!(
                    "requires a choice from '{missing}', which has no entries in this rules-data version"
                ));
            }
            // Until there is a class, or an adopted ancestry, there is no
            // telling; choosing the class later is judged again.
            if *catalog == Catalog::AdoptedAncestryFeats
                || (*catalog == Catalog::ClassFeats && state.class.is_none())
            {
                return None;
            }
            let pool = drawn(*catalog, *max_level, only, None, at);
            let any = data.feats().any(|f| {
                pool.lists(data, state, &f)
                    && feat_problem(data, state, slot, &f, &pool).is_none()
            });
            (!any).then(|| "nothing it lets you choose is left to take".to_string())
        }
        Effect::ChooseSkills { .. } => {
            let own = own_picks(state, slot);
            let left = data
                .skills
                .iter()
                .any(|s| !state.build.skills.contains_key(&s.id) || own.contains(&s.id));
            (!left).then(|| "every skill is already trained".to_string())
        }
        Effect::Specialize { from, .. } => {
            let offered = specialties(data, state, from);
            if let (true, Specialty::SkillWith { rank, feat, .. }) = (offered.is_empty(), from) {
                return Some(format!(
                    "needs a skill you are {} in that {} applies to",
                    rank.label(),
                    data.choice_name(feat)
                ));
            }
            // A feat that can repeat needs something new each time.
            let own = |a: &Asked| a.belongs_to(slot);
            let any = (offered.iter()).any(|(id, name)| !applied(state, source_id, own, id, name));
            (!any).then(|| "already taken for everything it can apply to".to_string())
        }
        Effect::BonusLanguages { .. } => {
            let own = state
                .build
                .asked
                .iter()
                .any(|a| a.belongs_to(slot) && a.answer.is_some());
            let left = data.languages().len() > state.languages(data).len();
            (!left && !own).then(|| "every published language is already known".to_string())
        }
        _ => None,
    })
}

/// Skills picked through the further choices of this slot's feat.
fn own_picks(state: &Pf2eState, slot: &str) -> Vec<String> {
    state
        .build
        .asked
        .iter()
        .filter(|a| a.belongs_to(slot))
        .filter_map(|a| a.answer.as_ref())
        .flat_map(|a| a.ids.iter().cloned())
        .collect()
}

/// Whether another copy of this feat already applies to the option: one
/// that asked, or one granted with its choice made. `own` marks the copy
/// being judged.
fn applied(
    state: &Pf2eState,
    source_id: &str,
    own: impl Fn(&Asked) -> bool,
    id: &str,
    name: &str,
) -> bool {
    let asked = state.build.asked.iter().any(|a| {
        a.source_id == source_id
            && !own(a)
            && (a.answer.as_ref()).is_some_and(|x| x.ids.iter().any(|i| i == id))
    });
    asked
        || state
            .build
            .held
            .iter()
            .any(|h| h.id == source_id && h.settled && h.applies_to.iter().any(|a| a == name))
}

/// What a specialty can apply to, as (option, name).
fn specialties(data: &RulesData, state: &Pf2eState, from: &Specialty) -> Vec<(String, String)> {
    let (rank, within) = match from {
        Specialty::OneOf(names) => {
            let one = |n: &String| (format!("{PICK}{n}"), n.clone());
            return names.iter().map(one).collect();
        }
        Specialty::SkillAt(rank) => (rank, None),
        Specialty::SkillWith { rank, of, feat } => (rank, Some((of, feat))),
    };
    let fits = |listed_as: &str, name: &str| {
        within.is_none_or(|(of, feat)| {
            of.iter().any(|x| x == listed_as)
                && (state.build.held.iter())
                    .any(|h| h.id == *feat && h.applies_to.iter().any(|a| a == name))
        })
    };
    let skills = (data.skills.iter())
        .filter(|s| state.skill_rank(&s.id) >= *rank && fits(&s.id, &s.name))
        .map(|s| (s.id.clone(), s.name.clone()));
    let lores = (state.build.lores.iter())
        .filter(|l| l.rank >= *rank && fits(crate::mechanics::ANY_LORE, &l.name))
        .map(|l| (format!("{LORE}{}", l.name), l.name.clone()));
    skills.chain(lores).collect()
}

fn drawn(
    catalog: Catalog,
    max_level: u32,
    only: &[String],
    adopted: Option<&String>,
    at: u32,
) -> Pool {
    Pool {
        catalog: match (catalog, adopted) {
            (Catalog::ClassFeats, _) => Drawn::Class,
            (Catalog::GeneralFeats, _) => Drawn::General,
            (Catalog::AncestryFeats, _) => Drawn::Ancestry,
            (Catalog::AdoptedAncestryFeats, Some(id)) => Drawn::Adopted(id.clone()),
            _ => Drawn::Nothing,
        },
        max_level,
        at,
        only: only.to_vec(),
    }
}

fn plain(id: String, label: String, blocked: Option<String>) -> OptionView {
    OptionView {
        id: OptionId::new(id),
        label,
        summary: String::new(),
        details: vec![],
        available: blocked.is_none(),
        unavailable_reason: blocked,
        group: None,
        badge: None,
    }
}

/// Every skill, with those something else trains unavailable. `own` are
/// the slot's current picks.
pub fn skill_options(data: &RulesData, state: &Pf2eState, own: &[String]) -> Vec<OptionView> {
    data.skills
        .iter()
        .map(|s| {
            let blocked = state
                .build
                .skills
                .get(&s.id)
                .filter(|_| !own.contains(&s.id))
                .map(|t| match t.source.as_str() {
                    "" => "already trained".to_string(),
                    source => format!("already trained (from {source})"),
                });
            OptionView {
                summary: format!("{} ({})", s.name, s.attribute.abbrev()),
                ..plain(s.id.clone(), s.name.clone(), blocked)
            }
        })
        .collect()
}

/// Languages to learn: the ancestry's own list, or every published one
/// when that has too few left (or `any` is allowed).
pub fn language_options(
    data: &RulesData,
    state: &Pf2eState,
    own: &[String],
    count: u32,
    any: bool,
) -> Vec<OptionView> {
    let known = state.languages(data);
    let view = |lang: &str| {
        let taken = known.iter().any(|k| k == lang) && !own.iter().any(|o| o == lang);
        plain(
            lang_option_id(lang),
            lang.to_string(),
            taken.then(|| "already known".to_string()),
        )
    };
    let listed: Vec<OptionView> = state
        .ancestry
        .as_ref()
        .and_then(|id| data.ancestry(id))
        .map(|a| a.additional_languages.iter().map(|l| view(l)).collect())
        .unwrap_or_default();
    if !any && listed.iter().filter(|o| o.available).count() >= count as usize {
        return listed;
    }
    data.languages().iter().map(|l| view(l)).collect()
}

/// What a further choice offers.
pub fn question_options(data: &RulesData, state: &Pf2eState, asked: &Asked) -> Vec<OptionView> {
    let own: Vec<String> = asked
        .answer
        .as_ref()
        .map(|a| a.ids.clone())
        .unwrap_or_default();
    // Another copy of the same feat has to apply to something else.
    let once = |id: String, label: String| {
        let own = |a: &Asked| a.slot == asked.slot;
        let blocked = applied(state, &asked.source_id, own, &id, &label)
            .then(|| format!("already chosen for {}", asked.source));
        plain(id, label, blocked)
    };
    match &asked.question {
        Question::Lore => vec![],
        Question::Skills { from, .. } => {
            let all = skill_options(data, state, &own);
            let listed: Vec<OptionView> = all
                .iter()
                .filter(|o| from.iter().any(|s| s == o.id.as_str()))
                .cloned()
                .collect();
            // Already trained in everything on the list: any other skill.
            if listed.iter().any(|o| o.available) {
                listed
            } else {
                all
            }
        }
        Question::Feat {
            catalog,
            max_level,
            only,
            adopted,
        } => {
            let pool = drawn(*catalog, *max_level, only, adopted.as_ref(), asked.level);
            let slot = match asked.late {
                true => crate::build::late_slot(&asked.slot),
                false => asked.slot.clone(),
            };
            feat_options(data, state, &slot, &pool)
        }
        Question::Proficiency { targets, rank } => targets
            .iter()
            .map(|t| OptionView {
                summary: format!("becomes {} · from {}", rank.label(), asked.source),
                ..plain(t.option_id(), capitalize(t.name()), None)
            })
            .collect(),
        Question::WeaponGroup => data
            .weapon_groups()
            .into_iter()
            .map(|g| {
                let in_group: Vec<&str> = data
                    .equipment
                    .weapons
                    .iter()
                    .filter(|w| w.damage.is_some() && w.group == g)
                    .map(|w| w.name.as_str())
                    .collect();
                OptionView {
                    summary: in_group.join(", "),
                    ..plain(format!("{GROUP}{g}"), g, None)
                }
            })
            .collect(),
        Question::Languages { count } => {
            let own: Vec<String> = own.iter().map(|id| data.choice_name(id)).collect();
            language_options(data, state, &own, *count, true)
        }
        Question::Specialty { from, .. } => specialties(data, state, from)
            .into_iter()
            .map(|(id, name)| once(id, name))
            .collect(),
        Question::Ancestry => data
            .ancestries
            .iter()
            .filter(|a| state.ancestry.as_ref() != Some(&a.id))
            .map(|a| once(a.id.clone(), a.name.clone()))
            .collect(),
        Question::Heritage { ancestry } => data
            .heritages
            .iter()
            .filter(|h| h.ancestry.as_ref() == Some(ancestry))
            .map(|h| {
                let blocked =
                    unanswerable(data, state, &asked.slot, &h.id, &h.effects, asked.level);
                OptionView {
                    summary: h.text.clone(),
                    ..plain(h.id.clone(), h.name.clone(), blocked)
                }
            })
            .collect(),
    }
}
