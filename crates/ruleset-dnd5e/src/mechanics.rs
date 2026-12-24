//! Shared 5.5e mechanics: abilities and modifiers, the proficiency bonus,
//! the folded character state, option-id conventions, checklist helpers,
//! and sheet derivation. Kind modules depend on this; this module never
//! references a kind.

use std::collections::BTreeMap;

use engine_core::{AbilityEffects, ApplyError};
use serde::Deserialize;
use types::{
    ChecklistEntry, ChecklistSeverity, OptionId, RollOrigin, RolledSet, Selection, SheetEntry,
    SheetSection, SheetView, SlotId, StepId,
};

use crate::data::{ArmorRecord, Effect, RollSpec, RulesData, WeaponRecord};
use crate::dm::{
    TARGET_AC, TARGET_ATTACK, TARGET_DAMAGE, TARGET_HP, TARGET_INITIATIVE, TARGET_SPEED,
};

/// The six abilities, in the published order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ability {
    Str,
    Dex,
    Con,
    Int,
    Wis,
    Cha,
}

impl Ability {
    pub const ALL: [Ability; 6] = [
        Ability::Str,
        Ability::Dex,
        Ability::Con,
        Ability::Int,
        Ability::Wis,
        Ability::Cha,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Ability::Str => "Strength",
            Ability::Dex => "Dexterity",
            Ability::Con => "Constitution",
            Ability::Int => "Intelligence",
            Ability::Wis => "Wisdom",
            Ability::Cha => "Charisma",
        }
    }
    pub fn abbrev(self) -> &'static str {
        match self {
            Ability::Str => "Str",
            Ability::Dex => "Dex",
            Ability::Con => "Con",
            Ability::Int => "Int",
            Ability::Wis => "Wis",
            Ability::Cha => "Cha",
        }
    }
    /// The lowercase key used inside option IDs (`str`, `dex`, ...).
    pub fn key(self) -> &'static str {
        match self {
            Ability::Str => "str",
            Ability::Dex => "dex",
            Ability::Con => "con",
            Ability::Int => "int",
            Ability::Wis => "wis",
            Ability::Cha => "cha",
        }
    }
    pub fn from_key(key: &str) -> Option<Ability> {
        Ability::ALL.into_iter().find(|a| a.key() == key)
    }
}

/// The published modifier table: (score − 10) ÷ 2, rounded down.
pub fn modifier_of(score: u32) -> i32 {
    (score as i32 - 10).div_euclid(2)
}

/// The published Proficiency Bonus by character level (+2 through 4,
/// +3 through 8, ...).
pub fn proficiency_bonus(level: u32) -> i32 {
    2 + ((level.max(1) - 1) / 4) as i32
}

/// No ability-score increase can raise a score above this (Character
/// Origins, "Ability Scores").
pub const ABILITY_SCORE_CAP: u32 = 20;

pub fn format_signed(n: i32) -> String {
    if n >= 0 {
        format!("+{n}")
    } else {
        n.to_string()
    }
}

/// Render pounds the way the equipment tables do ("55 lb.", "0.25 lb.").
pub fn format_weight(lb: f64) -> String {
    if (lb - lb.round()).abs() < 1e-9 {
        format!("{} lb.", lb.round() as i64)
    } else {
        let s = format!("{lb:.2}");
        format!("{} lb.", s.trim_end_matches('0').trim_end_matches('.'))
    }
}

pub fn format_gp(gp: u32) -> String {
    format!("{gp} GP")
}

// ---- Dice ------------------------------------------------------------

/// A group's total under a rolling method: the highest `keep` faces,
/// summed. Pure arithmetic over recorded faces — the roll itself is a
/// recorded input, never regenerated.
pub fn group_total(faces: &[u8], spec: RollSpec) -> u32 {
    let mut sorted: Vec<u8> = faces.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    sorted
        .iter()
        .take(spec.keep as usize)
        .map(|f| *f as u32)
        .sum()
}

/// The faces a group drops (its lowest beyond `keep`), for rendering.
pub fn dropped_faces(faces: &[u8], spec: RollSpec) -> Vec<u8> {
    let mut sorted: Vec<u8> = faces.to_vec();
    sorted.sort_unstable_by(|a, b| b.cmp(a));
    sorted.iter().skip(spec.keep as usize).copied().collect()
}

/// Every group's total of one rolled set, in group order.
pub fn roll_totals(set: &RolledSet, spec: RollSpec) -> Vec<u32> {
    set.groups.iter().map(|g| group_total(g, spec)).collect()
}

/// Render-ready tag for a set's origin.
pub fn origin_label(origin: RollOrigin) -> &'static str {
    match origin {
        RollOrigin::App => "rolled",
        RollOrigin::Entered => "entered",
    }
}

/// Render-ready faces: "6, 5, 3, 1".
pub fn faces_text(faces: &[u8]) -> String {
    faces
        .iter()
        .map(|f| f.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

// ---- Option-id conventions -------------------------------------------

/// `score.<ability>.<value>` — one assignment option.
pub fn score_option_id(ability: Ability, value: u32) -> OptionId {
    OptionId::new(format!("score.{}.{value}", ability.key()))
}

/// `score.<ability>.<value>.<n>` — the n-th listing of a value offered
/// more than once (a rolled total that came up twice); the first listing
/// carries no suffix, so every pre-dice id is the first instance.
pub fn score_instance_id(ability: Ability, value: u32, instance: usize) -> OptionId {
    if instance <= 1 {
        score_option_id(ability, value)
    } else {
        OptionId::new(format!("score.{}.{value}.{instance}", ability.key()))
    }
}

/// The ability and value of a score option, with or without an instance
/// suffix (which listing was picked never matters to the fold).
pub fn parse_score_option(id: &OptionId) -> Option<(Ability, u32)> {
    let rest = id.as_str().strip_prefix("score.")?;
    let mut parts = rest.split('.');
    let key = parts.next()?;
    let value = parts.next()?;
    if let Some(instance) = parts.next() {
        instance.parse::<usize>().ok().filter(|n| *n >= 2)?;
    }
    if parts.next().is_some() {
        return None;
    }
    Some((Ability::from_key(key)?, value.parse().ok()?))
}

/// How a background's increases are distributed among its abilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Increase {
    /// +2 to the first, +1 to the second.
    TwoOne(Ability, Ability),
    /// +1 to each of the background's three abilities.
    AllOne,
}

impl Increase {
    pub fn option_id(self) -> OptionId {
        match self {
            Increase::TwoOne(a, b) => OptionId::new(format!("increase.{}2-{}1", a.key(), b.key())),
            Increase::AllOne => OptionId::new("increase.all1"),
        }
    }
    pub fn parse(id: &OptionId) -> Option<Increase> {
        let rest = id.as_str().strip_prefix("increase.")?;
        if rest == "all1" {
            return Some(Increase::AllOne);
        }
        let (two, one) = rest.split_once('-')?;
        let a = Ability::from_key(two.strip_suffix('2')?)?;
        let b = Ability::from_key(one.strip_suffix('1')?)?;
        Some(Increase::TwoOne(a, b))
    }
    /// Render-ready label given the background's abilities (for AllOne).
    pub fn label(self, abilities: &[Ability]) -> String {
        match self {
            Increase::TwoOne(a, b) => format!("{} +2, {} +1", a.name(), b.name()),
            Increase::AllOne => abilities
                .iter()
                .map(|a| format!("{} +1", a.name()))
                .collect::<Vec<_>>()
                .join(", "),
        }
    }
    /// The seven legal distributions over three abilities, in a stable
    /// order: the six ordered pairs, then +1 to each.
    pub fn all(abilities: &[Ability]) -> Vec<Increase> {
        let mut out = Vec::new();
        for a in abilities {
            for b in abilities {
                if a != b {
                    out.push(Increase::TwoOne(*a, *b));
                }
            }
        }
        out.push(Increase::AllOne);
        out
    }
    pub fn amounts(self, abilities: &[Ability]) -> BTreeMap<Ability, i32> {
        let mut map = BTreeMap::new();
        match self {
            Increase::TwoOne(a, b) => {
                map.insert(a, 2);
                map.insert(b, 1);
            }
            Increase::AllOne => {
                for a in abilities {
                    map.insert(*a, 1);
                }
            }
        }
        map
    }
}

/// The scores one feat raised, and by how much.
pub type ScoreIncrease = Vec<(Ability, u32)>;

/// `increase.str2` or `increase.str1-dex1`.
pub fn score_increase_id(increase: &[(Ability, u32)]) -> OptionId {
    let parts: Vec<String> = increase
        .iter()
        .map(|(a, n)| format!("{}{n}", a.key()))
        .collect();
    OptionId::new(format!("increase.{}", parts.join("-")))
}

pub fn parse_score_increase(id: &OptionId) -> Option<ScoreIncrease> {
    id.as_str()
        .strip_prefix("increase.")?
        .split('-')
        .map(|part| {
            let digits = part.find(|c: char| c.is_ascii_digit())?;
            let (key, amount) = part.split_at(digits);
            Some((Ability::from_key(key)?, amount.parse().ok()?))
        })
        .collect()
}

pub fn score_increase_label(increase: &[(Ability, u32)]) -> String {
    increase
        .iter()
        .map(|(a, n)| format!("{} +{n}", a.name()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// How a background's equipment offer was taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundEquipment {
    Package,
    Gold,
}

pub const BACKGROUND_EQUIPMENT_PACKAGE: &str = "background-equipment.package";
pub const BACKGROUND_EQUIPMENT_GOLD: &str = "background-equipment.gold";

// ---- The folded state ---------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct Dnd5eState {
    pub class: Option<String>,
    /// The chosen class's display name, resolved from its record at apply
    /// time — source labels derive from this, never from a literal.
    pub class_name: Option<String>,
    pub background: Option<String>,
    pub increase: Option<Increase>,
    pub background_equipment: Option<BackgroundEquipment>,
    pub species: Option<String>,
    pub species_skill: Option<String>,
    pub species_feat: Option<String>,
    pub species_ancestry: Option<String>,
    pub score_method: Option<String>,
    /// The rolling method's recorded history, oldest first, the last set
    /// live (dnd-dice). Empty under every other method.
    pub rolled_sets: Vec<RolledSet>,
    /// Assignment picks in pick order; validators judge one per ability
    /// and (array, roll) each value at most as often as offered. The
    /// first pick per ability counts.
    pub assignments: Vec<(Ability, u32)>,
    pub class_skills: Vec<String>,
    pub fighting_style: Option<String>,
    pub masteries: Vec<String>,
    /// Skill or tool IDs chosen through the creation feats that ask.
    pub skilled_picks: Vec<String>,
    /// What each level's own choices added, by level.
    pub level_feats: BTreeMap<u32, String>,
    pub level_increases: BTreeMap<u32, ScoreIncrease>,
    pub level_skills: BTreeMap<u32, Vec<String>>,
    pub level_styles: BTreeMap<u32, String>,
    pub level_masteries: BTreeMap<u32, Vec<String>>,
    /// The chosen class package ID, or the class's gold-alternative ID.
    pub equipment_package: Option<String>,
    pub name: Option<String>,
    pub description: Option<String>,
    /// Level advances applied, in order: the character's level is one plus
    /// this count. Set only by the advance slots' `apply`.
    pub level_advances: u32,
    /// How each level's hit points are decided (dnd-dice): take the fixed
    /// value or roll the hit die. Absent means the fixed value.
    pub hit_points_choice: BTreeMap<u32, HitPointsChoice>,
    /// Rolled hit dice by level (dnd-dice): each level's recorded history,
    /// the last set live. A level absent here takes the class's fixed value.
    pub hit_die_rolls: BTreeMap<u32, Vec<RolledSet>>,
    /// Fixed class features granted by advances, (level, feature ID).
    pub granted_features: Vec<(u32, String)>,
    pub subclass: Option<String>,

    /// DM ability effects. Always empty on a folded state: only
    /// `derive_sheet` fills it, on its own private copy.
    pub(crate) dm: DmOverlay,
}

/// What DM abilities add, in the terms derivation reads.
#[derive(Debug, Clone, Default)]
pub(crate) struct DmOverlay {
    /// Always-on modifiers to ability scores.
    pub scores: BTreeMap<Ability, i32>,
    /// Granted feats the build does not already hold.
    pub feats: Vec<String>,
    /// Granted skill training the build does not already have.
    pub trained: Vec<String>,
    pub effects: AbilityEffects,
}

/// The published choice at each level: the fixed value, or a roll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitPointsChoice {
    Fixed,
    Roll,
}

pub const HP_OPTION_FIXED: &str = "hp.fixed";
pub const HP_OPTION_ROLL: &str = "hp.roll";

/// One feat the character holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldFeat {
    pub id: String,
    /// What gave it: the background, the species, or the class or subclass.
    pub source: String,
    pub name: String,
    /// The level it was taken at (1 in creation).
    pub level: u32,
}

impl HeldFeat {
    /// The feat as a source of something else: "Skilled (level 8)".
    pub fn as_source(&self) -> String {
        if self.level == 1 {
            self.name.clone()
        } else {
            format!("{} (level {})", self.name, self.level)
        }
    }
}

/// One skill or tool proficiency and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proficiency {
    pub id: String,
    pub source: String,
}

/// One carried item line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Carried {
    pub item: String,
    pub count: u32,
    pub source: String,
}

impl Dnd5eState {
    pub fn level(&self) -> u32 {
        1 + self.level_advances
    }

    /// The live rolled set (the most recent), if the rolling method has
    /// recorded one.
    pub fn live_roll(&self) -> Option<&RolledSet> {
        self.rolled_sets.last()
    }

    /// The live hit-die face for a level, with its origin, when that level
    /// rolled; `None` means the fixed value applies.
    pub fn hit_die_live(&self, level: u32) -> Option<(u8, RollOrigin)> {
        let set = self.hit_die_rolls.get(&level)?.last()?;
        let face = *set.groups.first()?.first()?;
        Some((face, set.origin))
    }

    /// The scores a method offers under the current state: the array's
    /// values, the cost table's scores, or the live rolled set's totals
    /// (highest first). Empty for a rolling method with nothing rolled.
    pub fn offered_scores(&self, method: &crate::data::ScoreMethodRecord) -> Vec<u32> {
        match (method.is_roll(), method.roll) {
            (true, Some(spec)) => self
                .live_roll()
                .map(|set| {
                    let mut totals = roll_totals(set, spec);
                    totals.sort_unstable_by(|a, b| b.cmp(a));
                    totals
                })
                .unwrap_or_default(),
            (true, None) => Vec::new(),
            _ => method.offered_scores(),
        }
    }

    pub fn proficiency_bonus(&self) -> i32 {
        proficiency_bonus(self.level())
    }

    /// The generated score assigned to an ability (first pick wins), before
    /// the background's increase.
    pub fn base_score(&self, ability: Ability) -> Option<u32> {
        self.assignments
            .iter()
            .find(|(a, _)| *a == ability)
            .map(|(_, v)| *v)
    }

    /// The background's distributed increases, resolved against its
    /// abilities.
    pub fn increases(&self, data: &RulesData) -> BTreeMap<Ability, i32> {
        let Some(increase) = self.increase else {
            return BTreeMap::new();
        };
        let abilities = self
            .background
            .as_ref()
            .and_then(|id| data.background(id))
            .map(|b| b.abilities.as_slice())
            .unwrap_or_default();
        increase.amounts(abilities)
    }

    /// The final score: generated value plus increases. `None` until the
    /// ability is assigned (increases alone do not make a score).
    pub fn score(&self, ability: Ability, data: &RulesData) -> Option<u32> {
        Some(self.unfloored_score(ability, data)?.max(1) as u32)
    }

    fn unfloored_score(&self, ability: Ability, data: &RulesData) -> Option<i32> {
        let own = self.own_score(ability, data)? as i32;
        Some(own + self.dm.scores.get(&ability).copied().unwrap_or(0))
    }

    /// The score the character's own choices give, which is what limits and
    /// prerequisites read: a DM ability never moves it.
    pub fn own_score(&self, ability: Ability, data: &RulesData) -> Option<u32> {
        let base = self.base_score(ability)?;
        let background = self.increases(data).get(&ability).copied().unwrap_or(0);
        let feats: u32 = self
            .score_increases(data)
            .filter(|(_, a, _)| *a == ability)
            .map(|(_, _, n)| n)
            .sum();
        Some(base + background.max(0) as u32 + feats)
    }

    /// The character's own score as it stood on reaching a level, before that
    /// level's own increase.
    pub fn score_reaching(&self, level: u32, ability: Ability, data: &RulesData) -> u32 {
        let since: u32 = self
            .score_increases(data)
            .filter(|(l, a, _)| *l >= level && *a == ability)
            .map(|(_, _, n)| n)
            .sum();
        self.own_score(ability, data).unwrap_or(0) - since
    }

    /// Every increase a held feat gave, (level, ability, amount).
    pub fn score_increases<'a>(
        &'a self,
        data: &'a RulesData,
    ) -> impl Iterator<Item = (u32, Ability, u32)> + 'a {
        self.level_increases
            .iter()
            .filter(|(level, _)| self.increase_offer(**level, data).is_some())
            .flat_map(|(level, picks)| picks.iter().map(|(a, n)| (*level, *a, *n)))
    }

    /// What the feat taken at a level lets the player raise, if anything.
    pub fn increase_offer<'a>(&self, level: u32, data: &'a RulesData) -> Option<&'a Effect> {
        data.feat(self.level_feats.get(&level)?)?
            .effects
            .iter()
            .find(|e| matches!(e, Effect::AbilityIncrease { .. }))
    }

    /// The modifier of the final score; an unassigned ability counts as 10
    /// (+0) so derived numbers stay meaningful mid-wizard.
    pub fn modifier(&self, ability: Ability, data: &RulesData) -> i32 {
        modifier_of(self.score(ability, data).unwrap_or(10))
    }

    /// Every feat the character holds: the background's origin feat, the
    /// species' chosen origin feat, the Fighting Style feat, then what each
    /// level added.
    pub fn feats(&self, data: &RulesData) -> Vec<HeldFeat> {
        let mut out = Vec::new();
        if let Some(b) = self.background.as_ref().and_then(|id| data.background(id)) {
            out.push(HeldFeat {
                id: b.feat.clone(),
                source: b.name.clone(),
                name: b.feat_label(data),
                level: 1,
            });
        }
        let mut hold = |id: Option<&String>, source: Option<&String>, level: u32| {
            if let (Some(feat), Some(source)) = (id.and_then(|id| data.feat(id)), source) {
                out.push(HeldFeat {
                    id: feat.id.clone(),
                    source: source.clone(),
                    name: feat.name.clone(),
                    level,
                });
            }
        };
        let species = self.species.as_ref().and_then(|id| data.species(id));
        hold(self.species_feat.as_ref(), species.map(|s| &s.name), 1);
        hold(self.fighting_style.as_ref(), self.class_name.as_ref(), 1);
        let subclass = self.subclass.as_ref().and_then(|id| data.subclass(id));
        for level in 2..=self.level() {
            hold(
                self.level_feats.get(&level),
                self.class_name.as_ref(),
                level,
            );
            hold(
                self.level_styles.get(&level),
                subclass.map(|s| &s.name),
                level,
            );
        }
        out
    }

    /// Every weapon whose mastery the character can use, in pick order.
    pub fn all_masteries(&self) -> impl Iterator<Item = &String> {
        self.masteries
            .iter()
            .chain(self.level_masteries.values().flatten())
    }

    /// Every feat whose effects apply, (feat ID, display name): the held
    /// ones, then any a DM ability granted.
    fn active_feats(&self, data: &RulesData) -> Vec<(String, String)> {
        let granted = self.dm.feats.iter().filter_map(|id| data.feat(id));
        self.feats(data)
            .into_iter()
            .map(|f| (f.id, f.name))
            .chain(granted.map(|f| (f.id.clone(), f.name.clone())))
            .collect()
    }

    pub fn effects(&self, data: &RulesData) -> Vec<Effect> {
        let held = self.feats(data);
        let held = held.iter().filter_map(|f| data.feat(&f.id));
        let granted = self.dm.feats.iter().filter_map(|id| data.feat(id));
        held.flat_map(|f| f.effects.iter())
            .chain(
                granted
                    .flat_map(|f| f.effects.iter())
                    .filter(|e| crate::dm::sort_effect(e).is_ok()),
            )
            .cloned()
            .collect()
    }

    pub fn has_effect(&self, data: &RulesData, pred: impl Fn(&Effect) -> bool) -> bool {
        self.effects(data).iter().any(pred)
    }

    /// How many skills or tools the feats taken at a level let the player
    /// choose, and the feat to name for it. Creation's feats share one slot.
    pub fn skill_picks_at(&self, level: u32, data: &RulesData) -> Option<(u32, String)> {
        let asking: Vec<(u32, String)> = self
            .feats(data)
            .into_iter()
            .filter(|f| f.level == level)
            .filter_map(|f| {
                let count = data.feat(&f.id)?.skill_or_tool_choices();
                (count > 0).then(|| (count, f.as_source()))
            })
            .collect();
        let name = asking.first()?.1.clone();
        Some((asking.iter().map(|(n, _)| n).sum(), name))
    }

    /// Everything chosen through feats that ask, (skill or tool ID, source).
    fn feat_picks(&self, data: &RulesData) -> Vec<Proficiency> {
        let mut out = Vec::new();
        let levels = std::iter::once((1, &self.skilled_picks))
            .chain(self.level_skills.iter().map(|(l, picks)| (*l, picks)));
        for (level, picks) in levels.filter(|(_, picks)| !picks.is_empty()) {
            if let Some((_, source)) = self.skill_picks_at(level, data) {
                out.extend(picks.iter().map(|id| Proficiency {
                    id: id.clone(),
                    source: source.clone(),
                }));
            }
        }
        out
    }

    /// Skill proficiencies in canonical precedence: background, species,
    /// class picks, then feat picks. Duplicates are kept (validators flag
    /// them); the first grant owns the skill.
    pub fn skill_proficiencies(&self, data: &RulesData) -> Vec<Proficiency> {
        let mut out = Vec::new();
        if let Some(b) = self.background.as_ref().and_then(|id| data.background(id)) {
            for s in &b.skills {
                out.push(Proficiency {
                    id: s.clone(),
                    source: b.name.clone(),
                });
            }
        }
        if let (Some(skill), Some(sp)) = (
            &self.species_skill,
            self.species.as_ref().and_then(|id| data.species(id)),
        ) {
            out.push(Proficiency {
                id: skill.clone(),
                source: sp.name.clone(),
            });
        }
        if let Some(class) = &self.class_name {
            for s in &self.class_skills {
                out.push(Proficiency {
                    id: s.clone(),
                    source: class.clone(),
                });
            }
        }
        out.extend(
            self.feat_picks(data)
                .into_iter()
                .filter(|p| data.skill(&p.id).is_some()),
        );
        for skill in &self.dm.trained {
            out.push(Proficiency {
                id: skill.clone(),
                source: "a DM ability".into(),
            });
        }
        out
    }

    pub fn is_proficient_in_skill(&self, skill: &str, data: &RulesData) -> bool {
        self.skill_proficiencies(data).iter().any(|p| p.id == skill)
    }

    /// Tool proficiencies: the background's tool, then feat picks.
    pub fn tool_proficiencies(&self, data: &RulesData) -> Vec<Proficiency> {
        let mut out = Vec::new();
        if let Some(b) = self.background.as_ref().and_then(|id| data.background(id)) {
            out.push(Proficiency {
                id: b.tool.clone(),
                source: b.name.clone(),
            });
        }
        out.extend(
            self.feat_picks(data)
                .into_iter()
                .filter(|p| data.tool(&p.id).is_some()),
        );
        out
    }

    /// Everything carried: the class package's items, then the
    /// background package's. The gold alternatives carry nothing.
    pub fn inventory(&self, data: &RulesData) -> Vec<Carried> {
        let mut out = Vec::new();
        if let Some(class) = self.class.as_ref().and_then(|id| data.class(id)) {
            if let Some(p) = self
                .equipment_package
                .as_ref()
                .and_then(|id| class.equipment_packages.iter().find(|p| &p.id == id))
            {
                for line in &p.items {
                    out.push(Carried {
                        item: line.item.clone(),
                        count: line.count,
                        source: format!("{} package {}", class.name, p.label),
                    });
                }
            }
        }
        if let (Some(BackgroundEquipment::Package), Some(b)) = (
            self.background_equipment,
            self.background.as_ref().and_then(|id| data.background(id)),
        ) {
            for line in &b.equipment.items {
                out.push(Carried {
                    item: line.item.clone(),
                    count: line.count,
                    source: b.name.clone(),
                });
            }
        }
        out
    }

    /// Coin in GP with its sources.
    pub fn coin(&self, data: &RulesData) -> Vec<(u32, String)> {
        let mut out = Vec::new();
        if let Some(class) = self.class.as_ref().and_then(|id| data.class(id)) {
            if let Some(id) = &self.equipment_package {
                if *id == class.gold_alternative.id {
                    out.push((
                        class.gold_alternative.gold,
                        format!("{} option {}", class.name, class.gold_alternative.label),
                    ));
                } else if let Some(p) = class.equipment_packages.iter().find(|p| &p.id == id) {
                    out.push((p.gold, format!("{} package {}", class.name, p.label)));
                }
            }
        }
        if let Some(b) = self.background.as_ref().and_then(|id| data.background(id)) {
            match self.background_equipment {
                Some(BackgroundEquipment::Package) => {
                    out.push((b.equipment.gold, b.name.clone()));
                }
                Some(BackgroundEquipment::Gold) => {
                    out.push((b.gold_alternative, b.name.clone()));
                }
                None => {}
            }
        }
        out
    }

    /// The worn armor (the first non-shield armor carried) and whether a
    /// shield is carried.
    pub fn worn_armor<'a>(&self, data: &'a RulesData) -> Option<&'a ArmorRecord> {
        self.inventory(data)
            .iter()
            .filter_map(|c| data.armor(&c.item))
            .find(|a| !a.is_shield())
    }

    pub fn shield<'a>(&self, data: &'a RulesData) -> Option<&'a ArmorRecord> {
        self.inventory(data)
            .iter()
            .filter_map(|c| data.armor(&c.item))
            .find(|a| a.is_shield())
    }
}

// ---- Selection helpers ---------------------------------------------------

pub fn sel_single(selection: &Selection) -> Result<&OptionId, ApplyError> {
    match selection {
        Selection::Option(id) => Ok(id),
        _ => Err(ApplyError::new("expected a single option")),
    }
}

pub fn sel_multi(selection: &Selection) -> Result<&[OptionId], ApplyError> {
    match selection {
        Selection::Options(ids) => Ok(ids),
        _ => Err(ApplyError::new("expected a list of options")),
    }
}

pub fn sel_text(selection: &Selection) -> Result<&str, ApplyError> {
    match selection {
        Selection::Text(t) => Ok(t),
        _ => Err(ApplyError::new("expected text")),
    }
}

pub fn incomplete(
    slot: &str,
    step: &str,
    rule: &str,
    message: &str,
    source: &str,
) -> ChecklistEntry {
    ChecklistEntry {
        severity: ChecklistSeverity::Incomplete,
        slot: SlotId::new(slot),
        step: StepId::new(step),
        rule: rule.to_string(),
        message: message.to_string(),
        source: source.to_string(),
    }
}

pub fn illegal(slot: &str, step: &str, rule: &str, message: &str, source: &str) -> ChecklistEntry {
    ChecklistEntry {
        severity: ChecklistSeverity::Illegal,
        slot: SlotId::new(slot),
        step: StepId::new(step),
        rule: rule.to_string(),
        message: message.to_string(),
        source: source.to_string(),
    }
}

/// Render-ready display name for any record or synthetic option ID.
pub fn display_name(data: &RulesData, id: &OptionId) -> String {
    let s = id.as_str();
    if let Some((ability, value)) = parse_score_option(id) {
        return format!("{} {value}", ability.name());
    }
    if let Some(increase) = Increase::parse(id) {
        // The background is unknown here; render the pairs and a generic
        // all-one label.
        return match increase {
            Increase::TwoOne(a, b) => format!("{} +2, {} +1", a.name(), b.name()),
            Increase::AllOne => "+1 to each".to_string(),
        };
    }
    if s == BACKGROUND_EQUIPMENT_PACKAGE {
        return "equipment package".to_string();
    }
    if s == BACKGROUND_EQUIPMENT_GOLD {
        return "coin instead of the package".to_string();
    }
    if let Some(level) = s.strip_prefix("advance.") {
        return format!("Level {level}");
    }
    for c in &data.classes {
        if let Some(p) = c.equipment_packages.iter().find(|p| p.id == s) {
            return format!("{} package {}", c.name, p.label);
        }
        if c.gold_alternative.id == s {
            return format!("{} option {}", c.name, c.gold_alternative.label);
        }
    }
    for sp in &data.species {
        if let Some(t) = &sp.choice_trait {
            if let Some(o) = t.options.iter().find(|o| o.id == s) {
                return o.name.clone();
            }
        }
    }
    data.skill(s)
        .map(|r| r.name.clone())
        .or_else(|| data.score_method(s).map(|r| r.name.clone()))
        .or_else(|| data.species(s).map(|r| r.name.clone()))
        .or_else(|| data.background(s).map(|r| r.name.clone()))
        .or_else(|| data.feat(s).map(|r| r.name.clone()))
        .or_else(|| data.class(s).map(|r| r.name.clone()))
        .or_else(|| data.subclass(s).map(|r| r.name.clone()))
        .or_else(|| data.item_name(s))
        .unwrap_or_else(|| s.to_string())
}

pub fn describe_selection(data: &std::sync::Arc<RulesData>, selection: &Selection) -> String {
    match selection {
        Selection::Option(id) => display_name(data, id),
        Selection::Options(ids) => ids
            .iter()
            .map(|id| display_name(data, id))
            .collect::<Vec<_>>()
            .join(", "),
        Selection::Text(t) => {
            let t = t.trim();
            if t.chars().count() > 40 {
                format!("\"{}…\"", t.chars().take(40).collect::<String>())
            } else {
                format!("\"{t}\"")
            }
        }
        // Roll slots register their own describe (totals are theirs).
        Selection::Rolled(sets) => format!("{} rolled set(s)", sets.len()),
    }
}

// ---- Step and slot IDs ----------------------------------------------------

/// The skill whose passive score the sheet carries (a record ID, resolved
/// to its name at render time).
pub const SKILL_PERCEPTION: &str = "skill.perception";

pub const STEP_CLASS: &str = "class";
pub const STEP_ORIGIN: &str = "origin";
pub const STEP_SCORES: &str = "scores";
pub const STEP_CLASS_CHOICES: &str = "class-choices";
pub const STEP_EQUIPMENT: &str = "equipment";
pub const STEP_DETAILS: &str = "details";

pub const SLOT_CLASS: &str = "dnd5e.class";
pub const SLOT_CLASS_SKILLS: &str = "dnd5e.class.skills";
pub const SLOT_CLASS_STYLE: &str = "dnd5e.class.style";
pub const SLOT_CLASS_MASTERIES: &str = "dnd5e.class.masteries";
pub const SLOT_BACKGROUND: &str = "dnd5e.background";
pub const SLOT_BACKGROUND_INCREASE: &str = "dnd5e.background.increase";
pub const SLOT_BACKGROUND_EQUIPMENT: &str = "dnd5e.background.equipment";
pub const SLOT_SPECIES: &str = "dnd5e.species";
pub const SLOT_SPECIES_SKILL: &str = "dnd5e.species.skill";
pub const SLOT_SPECIES_FEAT: &str = "dnd5e.species.feat";
pub const SLOT_SPECIES_ANCESTRY: &str = "dnd5e.species.ancestry";
pub const SLOT_SCORES_METHOD: &str = "dnd5e.scores.method";
pub const SLOT_SCORES_ROLL: &str = "dnd5e.scores.roll";
pub const SLOT_SCORES_ASSIGN: &str = "dnd5e.scores.assign";
pub const SLOT_FEAT_SKILLED: &str = "dnd5e.feats.skilled";
pub const SLOT_EQUIPMENT_PACKAGE: &str = "dnd5e.equipment.package";
pub const SLOT_NAME: &str = "dnd5e.details.name";
pub const SLOT_DESCRIPTION: &str = "dnd5e.details.description";

/// The never-live step holding a level's advance slot.
pub fn step_level_advance(level: u32) -> String {
    format!("level-{level}-advance")
}
/// The rendered step for a pending level's choices.
pub fn step_level(level: u32) -> String {
    format!("level-{level}")
}
pub fn slot_level_advance(level: u32) -> String {
    format!("dnd5e.level.{level}.advance")
}
pub fn slot_level_subclass(level: u32) -> String {
    format!("dnd5e.level.{level}.subclass")
}
/// The feat a level lets the player take, and what that feat asks.
pub fn slot_level_feat(level: u32) -> String {
    format!("dnd5e.level.{level}.feat")
}
pub fn slot_level_increase(level: u32) -> String {
    format!("dnd5e.level.{level}.feat.increase")
}
pub fn slot_level_skills(level: u32) -> String {
    format!("dnd5e.level.{level}.feat.skills")
}
/// The further Fighting Style feat a subclass gives at a level.
pub fn slot_level_style(level: u32) -> String {
    format!("dnd5e.level.{level}.style")
}
/// The further weapon masteries a level adds.
pub fn slot_level_masteries(level: u32) -> String {
    format!("dnd5e.level.{level}.masteries")
}
/// The unrequired hit-die roll slot of a level (dnd-dice): absent, the
/// class's fixed value applies.
pub fn slot_level_hit_die(level: u32) -> String {
    format!("dnd5e.level.{level}.hit-die")
}
/// The unrequired fixed-or-roll choice of a level (dnd-dice): absent means
/// the fixed value; choosing to roll opens the hit-die slot.
pub fn slot_level_hit_points(level: u32) -> String {
    format!("dnd5e.level.{level}.hit-points")
}
/// The level an advance slot ID advances to, if it is one.
pub fn advance_level_of(slot: &str) -> Option<u32> {
    slot.strip_prefix("dnd5e.level.")?
        .strip_suffix(".advance")?
        .parse()
        .ok()
}

// ---- Sheet derivation ------------------------------------------------------

fn entry(label: impl Into<String>, value: impl Into<String>, detail: Option<String>) -> SheetEntry {
    SheetEntry {
        label: label.into(),
        value: value.into(),
        detail,
    }
}

/// The ability a weapon attack uses and why: Ranged weapons use
/// Dexterity, Melee weapons Strength, and Finesse lets the better of the
/// two stand in.
fn attack_ability(weapon: &WeaponRecord, state: &Dnd5eState, data: &RulesData) -> Ability {
    let base = if weapon.is_ranged() {
        Ability::Dex
    } else {
        Ability::Str
    };
    if weapon.has_property("Finesse") {
        let (s, d) = (
            state.modifier(Ability::Str, data),
            state.modifier(Ability::Dex, data),
        );
        if d > s {
            Ability::Dex
        } else if s > d {
            Ability::Str
        } else {
            base
        }
    } else {
        base
    }
}

/// DM abilities are laid over a private copy of the state, so nothing
/// that decides choices can ever read them.
pub fn derive_sheet(state: &Dnd5eState, data: &RulesData, effects: &AbilityEffects) -> SheetView {
    let overlaid;
    let state = if effects.is_empty() {
        state
    } else {
        overlaid = crate::dm::overlay(state, data, effects);
        &overlaid
    };
    let dm = |target: &str| state.dm.effects.amount(target);
    let proficiencies = state.skill_proficiencies(data);
    let level = state.level();
    let pb = state.proficiency_bonus();
    let name = state.name.clone().unwrap_or_default();
    let species = state.species.as_ref().and_then(|id| data.species(id));
    let class = state.class.as_ref().and_then(|id| data.class(id));
    let subclass = state.subclass.as_ref().and_then(|id| data.subclass(id));
    let background = state.background.as_ref().and_then(|id| data.background(id));

    let mut summary = Vec::new();
    {
        let mut identity = String::new();
        if let Some(sp) = species {
            identity.push_str(&sp.name);
        }
        if let Some(c) = class {
            if !identity.is_empty() {
                identity.push(' ');
            }
            identity.push_str(&format!("{} {level}", c.name));
            if let Some(sc) = subclass {
                identity.push_str(&format!(" ({})", sc.name));
            }
        }
        if !identity.is_empty() {
            summary.push(identity);
        }
        if let Some(sp) = species {
            let mut line = format!("{} · Speed {} ft.", sp.size, effective_speed(state, data));
            if let Some(dv) = sp.darkvision {
                line.push_str(&format!(" · Darkvision {dv} ft."));
            }
            for e in state.effects(data) {
                if let Effect::Truesight { feet } = e {
                    line.push_str(&format!(" · Truesight {feet} ft."));
                }
            }
            summary.push(line);
        }
    }

    let mut sections = Vec::new();

    // Ability scores: score and modifier, with the composition. Under a
    // rolling method the composition names the faces behind the value
    // and whether the app rolled them or the player entered them.
    let method = state
        .score_method
        .as_ref()
        .and_then(|id| data.score_method(id));
    let method_name = method.map(|m| m.name.clone());
    let increases = state.increases(data);
    let mut ability_entries = Vec::new();
    // Groups of the live set already shown for an earlier ability, so two
    // equal totals each name their own faces.
    let mut shown_groups: Vec<usize> = Vec::new();
    for ability in Ability::ALL {
        let base = state.base_score(ability);
        let score = state.score(ability, data);
        let mut parts = Vec::new();
        if let Some(b) = base {
            let rolled = method
                .filter(|m| m.is_roll())
                .and_then(|m| m.roll)
                .and_then(|spec| {
                    let set = state.live_roll()?;
                    let (index, faces) =
                        set.groups.iter().enumerate().find(|(i, g)| {
                            !shown_groups.contains(i) && group_total(g, spec) == b
                        })?;
                    shown_groups.push(index);
                    Some(format!(
                        "{b} ({}: {} → {b}, {})",
                        method_name.clone().unwrap_or_default(),
                        faces_text(faces),
                        origin_label(set.origin)
                    ))
                });
            parts.push(rolled.unwrap_or_else(|| {
                format!(
                    "{b} ({})",
                    method_name.clone().unwrap_or_else(|| "assigned".into())
                )
            }));
        }
        if let (Some(inc), Some(bg)) = (increases.get(&ability), background) {
            parts.push(format!("+{inc} ({})", bg.name));
        }
        for (level, _, n) in state
            .score_increases(data)
            .filter(|(_, a, _)| *a == ability)
        {
            let feat = state.level_feats.get(&level).and_then(|id| data.feat(id));
            let name = feat.map(|f| f.name.as_str()).unwrap_or_default();
            parts.push(format!("+{n} ({name}, level {level})"));
        }
        if let Some(raw) = state.unfloored_score(ability, data).filter(|raw| *raw < 1) {
            parts.push(format!("= {raw}, never below 1"));
        }
        let value = match score {
            Some(s) => format!("{s} ({})", format_signed(modifier_of(s))),
            None => "—".to_string(),
        };
        ability_entries.push(entry(
            ability.name(),
            value,
            if parts.is_empty() {
                Some("not yet assigned".into())
            } else {
                Some(parts.join(" "))
            },
        ));
    }
    sections.push(SheetSection {
        title: "Ability Scores".into(),
        entries: ability_entries,
    });

    // Combat.
    let con = state.modifier(Ability::Con, data);
    let dex = state.modifier(Ability::Dex, data);
    let mut combat = Vec::new();
    match class {
        Some(c) => {
            // The breakdown is one rule line and one bullet per level (the
            // UI renders the lines as written; a diff keeps the rule and
            // the bullets that changed): what the class gives at level 1,
            // what each later level added — the fixed value or the die that
            // was rolled or entered — plus the Constitution modifier and any
            // species bonus, each bullet complete on its own. The value
            // column carries the total, so no bullet repeats it.
            let con_term = if con >= 0 {
                format!("+ {con}")
            } else {
                format!("− {}", -con)
            };
            let species_bonus = species
                .filter(|s| s.hp_bonus_per_level > 0)
                .map(|s| (s.hp_bonus_per_level as i32, s.name.clone()));
            let species_term = species_bonus
                .as_ref()
                .map(|(b, name)| format!(" + {b} ({name})"))
                .unwrap_or_default();
            let species_rule = species_bonus
                .as_ref()
                .map(|(b, name)| format!(" and {b} from {name}"))
                .unwrap_or_default();
            let per_level_bonus = species_bonus.as_ref().map(|(b, _)| *b).unwrap_or(0);
            let mut hp = c.hp_at_level_1 as i32 + con + per_level_bonus;
            let mut lines = vec![
                format!(
                    "{}: {} hit points at level 1, then each level adds a d{} roll (or the fixed value {}) plus your Constitution modifier ({}){}.",
                    c.name,
                    c.hp_at_level_1,
                    c.hit_die,
                    c.hp_per_level,
                    format_signed(con),
                    species_rule
                ),
                format!(
                    "• Level 1: {} {con_term}{species_term} = {hp}",
                    c.hp_at_level_1
                ),
            ];
            // Per level: the live rolled face or the fixed value, plus Con,
            // minimum 1 per level (SRD 5.2.1 p. 23, "Gaining a Level"), plus
            // the species bonus.
            for l in 2..=level {
                let (value, how) = match state.hit_die_live(l) {
                    Some((face, origin)) => (face as i32, origin_label(origin).to_string()),
                    None => (c.hp_per_level as i32, "fixed value".to_string()),
                };
                let raw = value + con;
                let gain = raw.max(1) + per_level_bonus;
                hp += gain;
                if raw < 1 {
                    lines.push(format!(
                        "• Level {l}: {how} {value} {con_term} = {raw}, minimum 1 → 1{species_term}{}",
                        if per_level_bonus > 0 { format!(" = {gain}") } else { String::new() }
                    ));
                } else {
                    lines.push(format!(
                        "• Level {l}: {how} {value} {con_term}{species_term} = {gain}"
                    ));
                }
            }
            hp += dm(TARGET_HP);
            if hp < 1 && !state.dm.effects.is_empty() {
                lines.push(format!("• Total {hp}, never below 1"));
            }
            let detail = lines.join("\n");
            combat.push(entry("Hit Points", hp.max(1).to_string(), Some(detail)));
        }
        None => combat.push(entry("Hit Points", "—", Some("choose a class".into()))),
    }
    combat.push(armor_class_entry(state, data));
    {
        let mut init = dex + dm(TARGET_INITIATIVE);
        let mut parts = vec![format!("{dex} Dex")];
        if state.has_effect(data, |e| *e == Effect::InitiativeProficiency) {
            init += pb;
            let feat = state
                .active_feats(data)
                .into_iter()
                .find(|(id, _)| {
                    data.feat(id)
                        .is_some_and(|f| f.effects.contains(&Effect::InitiativeProficiency))
                })
                .map(|(_, name)| name)
                .unwrap_or_default();
            parts.push(format!("+{pb} proficiency ({feat})"));
        }
        combat.push(entry(
            "Initiative",
            format_signed(init),
            Some(parts.join(", ")),
        ));
    }
    {
        let (speed, detail) = speed_with_detail(state, data);
        combat.push(entry("Speed", format!("{speed} ft."), detail));
    }
    combat.push(entry(
        "Proficiency Bonus",
        format_signed(pb),
        Some(format!("level {level}")),
    ));
    if let Some(c) = class {
        combat.push(entry(
            "Hit Dice",
            format!("{level}d{}", c.hit_die),
            Some(format!("d{} per {} level", c.hit_die, c.name)),
        ));
    }
    if let Some(perception) = data.skill(SKILL_PERCEPTION) {
        let (bonus, detail) = skill_bonus(state, data, &proficiencies, &perception.id);
        combat.push(entry(
            format!("Passive {}", perception.name),
            (10 + bonus).to_string(),
            Some(format!("10 + {}", detail)),
        ));
    }
    sections.push(SheetSection {
        title: "Combat".into(),
        entries: combat,
    });

    // Saving throws.
    let mut saves = Vec::new();
    for ability in Ability::ALL {
        let m = state.modifier(ability, data);
        let proficient = class.is_some_and(|c| c.saving_throws.contains(&ability));
        let total = if proficient { m + pb } else { m } + dm(&crate::dm::save_target(ability));
        let detail = if proficient {
            format!(
                "{m} {} + {pb} proficiency (from {})",
                ability.abbrev(),
                class.map(|c| c.name.as_str()).unwrap_or_default()
            )
        } else {
            format!("{m} {}", ability.abbrev())
        };
        saves.push(entry(ability.name(), format_signed(total), Some(detail)));
    }
    sections.push(SheetSection {
        title: "Saving Throws".into(),
        entries: saves,
    });

    // Skills: all eighteen, proficient ones marked with their source.
    let mut skills = Vec::new();
    for skill in &data.skills {
        let (bonus, detail) = skill_bonus(state, data, &proficiencies, &skill.id);
        skills.push(entry(&skill.name, format_signed(bonus), Some(detail)));
    }
    sections.push(SheetSection {
        title: "Skills".into(),
        entries: skills,
    });

    // Attacks: one per carried weapon; empty when nothing is carried.
    sections.push(SheetSection {
        title: "Attacks".into(),
        entries: attack_entries(state, data),
    });

    // Features.
    sections.push(SheetSection {
        title: "Features".into(),
        entries: feature_entries(state, data),
    });

    // Equipment.
    sections.push(SheetSection {
        title: "Equipment".into(),
        entries: equipment_entries(state, data),
    });

    SheetView {
        name,
        summary,
        sections,
        adjustments: Vec::new(),
    }
}

/// The species' Speed, reduced by 10 when worn heavy armor's Strength
/// requirement is unmet.
fn speed_with_detail(state: &Dnd5eState, data: &RulesData) -> (i32, Option<String>) {
    let species = state.species.as_ref().and_then(|id| data.species(id));
    let base = species.map(|s| s.speed).unwrap_or(30);
    let mut detail = species.map(|s| s.name.clone());
    let mut speed = base;
    if let Some(armor) = state.worn_armor(data) {
        if let Some(req) = armor.strength_requirement {
            let str_score = state.score(Ability::Str, data).unwrap_or(10);
            if str_score < req {
                speed -= 10;
                detail = Some(format!(
                    "{} − 10 ({} requires Strength {req})",
                    detail.unwrap_or_default(),
                    armor.name
                ));
            }
        }
    }
    speed += state.dm.effects.amount(TARGET_SPEED);
    if speed < 0 {
        detail = Some(format!(
            "{} = {speed}, never below 0",
            detail.unwrap_or_default()
        ));
        speed = 0;
    }
    (speed, detail)
}

fn effective_speed(state: &Dnd5eState, data: &RulesData) -> i32 {
    speed_with_detail(state, data).0
}

fn armor_class_entry(state: &Dnd5eState, data: &RulesData) -> SheetEntry {
    let dex = state.modifier(Ability::Dex, data);
    let class = state.class.as_ref().and_then(|id| data.class(id));
    let mut ac;
    let mut parts = Vec::new();
    match state.worn_armor(data) {
        Some(armor) => {
            ac = armor.base_ac;
            parts.push(format!("{} ({})", armor.base_ac, armor.name));
            if armor.add_dex {
                let applied = match armor.dex_max {
                    Some(max) => dex.min(max),
                    None => dex,
                };
                ac += applied;
                parts.push(match armor.dex_max {
                    Some(max) => format!("{applied} Dex (max {max})"),
                    None => format!("{applied} Dex"),
                });
            }
            if class.is_some_and(|c| !c.is_trained_with_armor(armor)) {
                parts.push("(not trained with this armor)".into());
            }
            for (id, name) in state.active_feats(data) {
                if let Some(feat) = data.feat(&id) {
                    for effect in &feat.effects {
                        if let Effect::ArmorClassBonusArmored { bonus } = effect {
                            ac += bonus;
                            parts.push(format!("{} ({name})", format_signed(*bonus)));
                        }
                    }
                }
            }
        }
        None => {
            ac = 10 + dex;
            parts.push(format!("10 + {dex} Dex (unarmored)"));
        }
    }
    if let Some(shield) = state.shield(data) {
        if class.is_none_or(|c| c.is_trained_with_armor(shield)) {
            ac += shield.base_ac;
            parts.push(format!("+{} ({})", shield.base_ac, shield.name));
        }
    }
    ac += state.dm.effects.amount(TARGET_AC);
    entry("Armor Class", ac.to_string(), Some(parts.join(" ")))
}

/// A skill's total bonus and its render-ready breakdown.
/// `proficiencies` is the caller's [`Dnd5eState::skill_proficiencies`], so a
/// sheet works the list out once rather than once per skill.
fn skill_bonus(
    state: &Dnd5eState,
    data: &RulesData,
    proficiencies: &[Proficiency],
    skill_id: &str,
) -> (i32, String) {
    let Some(skill) = data.skill(skill_id) else {
        return (0, String::new());
    };
    let m = state.modifier(skill.ability, data);
    let pb = state.proficiency_bonus();
    let dm = state.dm.effects.amount(skill_id);
    match proficiencies.iter().find(|p| p.id == skill_id) {
        Some(p) => (
            m + pb + dm,
            format!(
                "{m} {} + {pb} proficiency (from {})",
                skill.ability.abbrev(),
                p.source
            ),
        ),
        None => (m + dm, format!("{m} {}", skill.ability.abbrev())),
    }
}

fn attack_entries(state: &Dnd5eState, data: &RulesData) -> Vec<SheetEntry> {
    let class = state.class.as_ref().and_then(|id| data.class(id));
    let pb = state.proficiency_bonus();
    let ranged_bonus: i32 = state
        .effects(data)
        .iter()
        .filter_map(|e| match e {
            Effect::RangedAttackBonus { bonus } => Some(*bonus),
            _ => None,
        })
        .sum();
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for carried in state.inventory(data) {
        let Some(weapon) = data.weapon(&carried.item) else {
            continue;
        };
        if seen.contains(&weapon.id) {
            continue;
        }
        seen.push(weapon.id.clone());
        let ability = attack_ability(weapon, state, data);
        let m = state.modifier(ability, data);
        let proficient = class.is_some_and(|c| c.is_proficient_with_weapon(weapon));
        let mut attack = m + state.dm.effects.amount(TARGET_ATTACK);
        let mut parts = vec![format!("{m} {}", ability.abbrev())];
        if proficient {
            attack += pb;
            parts.push(format!("+{pb} proficiency"));
        }
        if weapon.is_ranged() && ranged_bonus != 0 {
            attack += ranged_bonus;
            parts.push(format!("{} ranged", format_signed(ranged_bonus)));
        }
        let damage_bonus = m + state.dm.effects.amount(TARGET_DAMAGE);
        let dmg_mod = if damage_bonus != 0 {
            format_signed(damage_bonus)
        } else {
            String::new()
        };
        let mut damage = format!("{}{dmg_mod} {}", weapon.damage, weapon.damage_type);
        if let Some(v) = &weapon.versatile_damage {
            damage.push_str(&format!(" ({v}{dmg_mod} two-handed)"));
        }
        let mut detail = parts.join(", ");
        if !weapon.properties.is_empty() {
            detail.push_str(&format!("; {}", weapon.properties.join(", ")));
        }
        if let Some(r) = &weapon.range {
            detail.push_str(&format!(" (range {r})"));
        }
        let chosen = state.all_masteries().any(|id| *id == weapon.id);
        detail.push_str(&format!(
            "; mastery: {}{}",
            weapon.mastery,
            if chosen { " (chosen)" } else { "" }
        ));
        if carried.count > 1 {
            detail.push_str(&format!("; ×{}", carried.count));
        }
        out.push(entry(
            &weapon.name,
            format!("{} · {damage}", format_signed(attack)),
            Some(detail),
        ));
    }
    out
}

fn feature_entries(state: &Dnd5eState, data: &RulesData) -> Vec<SheetEntry> {
    let level = state.level();
    let class = state.class.as_ref().and_then(|id| data.class(id));
    let mut out = Vec::new();
    // The text gives the first number; the sheet adds it once it has grown.
    let used = |uses: &Option<crate::data::Growth>| {
        let grown = uses.as_ref().filter(|u| u.at(level) > u.first());
        grown.map_or(String::new(), |u| format!(" · {} uses", u.at(level)))
    };
    if let Some(c) = class {
        for f in &c.features {
            let (value, detail) = if c.fighting_style_feature.as_deref() == Some(f.id.as_str()) {
                match state.fighting_style.as_ref().and_then(|id| data.feat(id)) {
                    Some(feat) => (feat.name.clone(), format!("{} — {}", feat.text, f.text)),
                    None => ("not yet chosen".to_string(), f.text.clone()),
                }
            } else if c.weapon_mastery_feature.as_deref() == Some(f.id.as_str()) {
                let chosen: Vec<String> = state
                    .all_masteries()
                    .filter_map(|id| data.weapon(id))
                    .map(|w| format!("{} ({})", w.name, w.mastery))
                    .collect();
                (
                    if chosen.is_empty() {
                        "not yet chosen".to_string()
                    } else {
                        chosen.join(", ")
                    },
                    f.text.clone(),
                )
            } else {
                (format!("{} 1{}", c.name, used(&f.uses)), f.text.clone())
            };
            out.push(entry(&f.name, value, Some(detail)));
        }
        let granted: Vec<_> = state
            .granted_features
            .iter()
            .filter_map(|(at, id)| Some((*at, c.feature(id)?)))
            .collect();
        for (at, f) in &granted {
            if granted
                .iter()
                .any(|(_, g)| g.replaces.as_ref() == Some(&f.id))
            {
                continue;
            }
            out.push(entry(
                &f.name,
                format!("{} {at}{}", c.name, used(&f.uses)),
                Some(f.text.clone()),
            ));
        }
    }
    if let Some(sc) = state.subclass.as_ref().and_then(|id| data.subclass(id)) {
        let reached = || sc.features.iter().filter(|f| f.level <= level);
        for f in reached() {
            if reached().any(|g| g.replaces.as_ref() == Some(&f.id)) {
                continue;
            }
            let (mut value, mut detail) = (format!("{} {}", sc.name, f.level), f.text.clone());
            if f.fighting_style_choice {
                match state
                    .level_styles
                    .get(&f.level)
                    .and_then(|id| data.feat(id))
                {
                    Some(feat) => {
                        value = feat.name.clone();
                        detail = format!("{} — {}", feat.text, f.text);
                    }
                    None => value = "not yet chosen".to_string(),
                }
            }
            out.push(entry(&f.name, value, Some(detail)));
        }
    }
    if let Some(sp) = state.species.as_ref().and_then(|id| data.species(id)) {
        for t in &sp.traits {
            out.push(entry(&t.name, sp.name.clone(), Some(t.text.clone())));
        }
        if let Some(ct) = &sp.choice_trait {
            let chosen = state
                .species_ancestry
                .as_ref()
                .and_then(|id| ct.options.iter().find(|o| &o.id == id));
            match chosen {
                Some(o) => out.push(entry(
                    &ct.name,
                    o.name.clone(),
                    Some(format!("{} {}", ct.text, o.text)),
                )),
                None => out.push(entry(&ct.name, "not yet chosen", Some(ct.text.clone()))),
            }
        }
    }
    for held in state.feats(data) {
        let Some(feat) = data.feat(&held.id) else {
            continue;
        };
        let by_level = state.level_feats.contains_key(&held.level);
        if feat.is_fighting_style() && !by_level {
            // Rendered under the feature that gave it above.
            continue;
        }
        let mut value = if held.level == 1 {
            format!("origin feat from {}", held.source)
        } else {
            format!("feat from {} {}", held.source, held.level)
        };
        if feat.effects.contains(&Effect::SpellChoicesUnsupported) {
            value.push_str(" · spell choices not yet supported");
        }
        if state.increase_offer(held.level, data).is_some() {
            value.push_str(&match state.level_increases.get(&held.level) {
                Some(raised) => format!(" · {}", score_increase_label(raised)),
                None => " · choice not made".to_string(),
            });
        }
        if feat.skill_or_tool_choices() > 0 {
            let source = held.as_source();
            let picks: Vec<String> = state
                .feat_picks(data)
                .iter()
                .filter(|p| p.source == source)
                .map(|p| {
                    data.skill(&p.id)
                        .map(|s| s.name.clone())
                        .or_else(|| data.tool(&p.id).map(|t| t.name.clone()))
                        .unwrap_or_else(|| p.id.clone())
                })
                .collect();
            if !picks.is_empty() {
                value.push_str(&format!(" · {}", picks.join(", ")));
            }
        }
        // Two copies of one feat are told apart by their level.
        let label = if feat.repeatable {
            held.as_source()
        } else {
            held.name
        };
        out.push(entry(label, value, Some(feat.text.clone())));
    }
    if let Some(b) = state.background.as_ref().and_then(|id| data.background(id)) {
        let tool = data
            .tool(&b.tool)
            .map(|t| t.name.clone())
            .unwrap_or_default();
        out.push(entry(
            "Tool Proficiency",
            tool,
            Some(format!("from {}", b.name)),
        ));
    }
    let feat_tools: Vec<String> = state
        .tool_proficiencies(data)
        .into_iter()
        .filter(|p| {
            state
                .background
                .as_ref()
                .and_then(|id| data.background(id))
                .is_none_or(|b| b.tool != p.id)
        })
        .filter_map(|p| {
            data.tool(&p.id)
                .map(|t| format!("{} (from {})", t.name, p.source))
        })
        .collect();
    if !feat_tools.is_empty() {
        out.push(entry(
            "Additional Tool Proficiencies",
            feat_tools.join(", "),
            None,
        ));
    }
    out
}

fn equipment_entries(state: &Dnd5eState, data: &RulesData) -> Vec<SheetEntry> {
    let mut out = Vec::new();
    let mut total = 0.0;
    let worn = state.worn_armor(data).map(|a| a.id.clone());
    for carried in state.inventory(data) {
        let Some(weight) = data.item_weight(&carried.item) else {
            continue;
        };
        let name = data.item_name(&carried.item).unwrap_or_default();
        let line_weight = weight * carried.count as f64;
        total += line_weight;
        let label = if carried.count > 1 {
            format!("{name} ×{}", carried.count)
        } else {
            name
        };
        let kind = if let Some(w) = data.weapon(&carried.item) {
            format!("{} {} weapon", w.category, w.kind)
        } else if let Some(a) = data.armor(&carried.item) {
            if a.is_shield() {
                "shield".to_string()
            } else if worn.as_deref() == Some(a.id.as_str()) {
                format!("{} armor (worn)", a.category)
            } else {
                format!("{} armor", a.category)
            }
        } else if data.tool(&carried.item).is_some() {
            "tool".to_string()
        } else {
            "gear".to_string()
        };
        out.push(entry(
            label,
            format_weight(line_weight),
            Some(format!("{kind}; from {}", carried.source)),
        ));
    }
    let str_score = state.score(Ability::Str, data).unwrap_or(10);
    let species = state.species.as_ref().and_then(|id| data.species(id));
    let multiplier = if species.is_some_and(|s| s.powerful_build) {
        30
    } else {
        15
    };
    let capacity = str_score * multiplier;
    out.push(entry(
        "Total Weight",
        format_weight(total),
        Some(format!(
            "carrying capacity {} (Strength {str_score} × {multiplier}{})",
            format_weight(capacity as f64),
            if multiplier == 30 {
                ", one size larger"
            } else {
                ""
            }
        )),
    ));
    let coin = state.coin(data);
    let gp: u32 = coin.iter().map(|(g, _)| *g).sum();
    out.push(entry(
        "Coin",
        format_gp(gp),
        if coin.is_empty() {
            None
        } else {
            Some(
                coin.iter()
                    .map(|(g, s)| format!("{} from {s}", format_gp(*g)))
                    .collect::<Vec<_>>()
                    .join(" + "),
            )
        },
    ));
    out
}
