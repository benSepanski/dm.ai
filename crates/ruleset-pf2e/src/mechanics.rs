//! Shared PF2e mechanics: attribute/boost arithmetic, proficiency math,
//! money and Bulk, the folded character state, and sheet derivation.
//! Kind modules depend on this; this module never references a kind.

use std::collections::BTreeMap;

use engine_core::AbilityEffects;
use serde::Deserialize;
use types::{OptionId, SheetEntry, SheetSection, SheetView};

use crate::dm::{
    TARGET_AC, TARGET_ATTACK, TARGET_CLASS_DC, TARGET_DAMAGE, TARGET_FORTITUDE, TARGET_HP,
    TARGET_PERCEPTION, TARGET_REFLEX, TARGET_SPEED, TARGET_SPELL_ATTACK, TARGET_SPELL_DC,
    TARGET_WILL,
};

use crate::build::{Answer, Build};
use crate::data::{Effect, LevelChoice, Prerequisite, ProficiencyTarget, RulesData};

/// The six attributes. Remaster arithmetic is modifier-only: a boost is +1
/// to the modifier, a flaw is -1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Attribute {
    Str,
    Dex,
    Con,
    Int,
    Wis,
    Cha,
}

pub const ALL_ATTRIBUTES: [Attribute; 6] = [
    Attribute::Str,
    Attribute::Dex,
    Attribute::Con,
    Attribute::Int,
    Attribute::Wis,
    Attribute::Cha,
];

impl Attribute {
    pub fn name(self) -> &'static str {
        match self {
            Attribute::Str => "Strength",
            Attribute::Dex => "Dexterity",
            Attribute::Con => "Constitution",
            Attribute::Int => "Intelligence",
            Attribute::Wis => "Wisdom",
            Attribute::Cha => "Charisma",
        }
    }
    pub fn abbrev(self) -> &'static str {
        match self {
            Attribute::Str => "Str",
            Attribute::Dex => "Dex",
            Attribute::Con => "Con",
            Attribute::Int => "Int",
            Attribute::Wis => "Wis",
            Attribute::Cha => "Cha",
        }
    }
    pub fn option_id(self) -> OptionId {
        OptionId::new(format!("attr.{}", self.abbrev().to_lowercase()))
    }
    pub fn from_option_id(id: &OptionId) -> Option<Attribute> {
        ALL_ATTRIBUTES.into_iter().find(|a| a.option_id() == *id)
    }
}

/// Proficiency ranks; bonus is rank value + level when trained or better.
/// Ordered Untrained < Trained < Expert < Master < Legendary so overrides
/// can take a max.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Proficiency {
    Untrained,
    Trained,
    Expert,
    Master,
    Legendary,
}

impl Proficiency {
    pub fn parse(s: &str) -> Proficiency {
        match s {
            "trained" => Proficiency::Trained,
            "expert" => Proficiency::Expert,
            "master" => Proficiency::Master,
            "legendary" => Proficiency::Legendary,
            _ => Proficiency::Untrained,
        }
    }
    pub fn bonus(self, level: i32) -> i32 {
        match self {
            Proficiency::Untrained => 0,
            Proficiency::Trained => level + 2,
            Proficiency::Expert => level + 4,
            Proficiency::Master => level + 6,
            Proficiency::Legendary => level + 8,
        }
    }
    /// One rank up (Legendary stays Legendary).
    pub fn next(self) -> Proficiency {
        match self {
            Proficiency::Untrained => Proficiency::Trained,
            Proficiency::Trained => Proficiency::Expert,
            Proficiency::Expert => Proficiency::Master,
            Proficiency::Master | Proficiency::Legendary => Proficiency::Legendary,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Proficiency::Untrained => "untrained",
            Proficiency::Trained => "trained",
            Proficiency::Expert => "expert",
            Proficiency::Master => "master",
            Proficiency::Legendary => "legendary",
        }
    }
}

pub fn format_signed(n: i32) -> String {
    if n >= 0 {
        format!("+{n}")
    } else {
        format!("{n}")
    }
}

/// Coin arithmetic in copper pieces.
pub const STARTING_WEALTH_CP: i64 = 1500;

pub fn format_cp(cp: i64) -> String {
    let negative = cp < 0;
    let cp = cp.abs();
    let gp = cp / 100;
    let sp = (cp % 100) / 10;
    let rem = cp % 10;
    let mut parts = Vec::new();
    if gp > 0 {
        parts.push(format!("{gp} gp"));
    }
    if sp > 0 {
        parts.push(format!("{sp} sp"));
    }
    if rem > 0 || parts.is_empty() {
        parts.push(format!("{rem} cp"));
    }
    let joined = parts.join(", ");
    if negative {
        format!("-{joined}")
    } else {
        joined
    }
}

/// Bulk in tenths: "L" = 1, "2" = 20, "-"/"" = 0.
pub fn bulk_tenths(bulk: &str) -> i64 {
    match bulk.trim() {
        "L" | "l" => 1,
        "-" | "—" | "" => 0,
        n => n.parse::<i64>().map(|v| v * 10).unwrap_or(0),
    }
}

pub fn format_bulk_tenths(tenths: i64) -> String {
    let whole = tenths / 10;
    let light = tenths % 10;
    match (whole, light) {
        (0, 0) => "—".to_string(),
        (0, l) => format!("{l} L"),
        (w, 0) => format!("{w} Bulk"),
        (w, l) => format!("{w} Bulk, {l} L"),
    }
}

/// The folded PF2e character state. Kind modules write their slices during
/// the fold; mechanics reads the whole to derive the sheet.
#[derive(Debug, Clone, Default)]
pub struct Pf2eState {
    pub ancestry: Option<String>,
    pub heritage: Option<String>,
    pub ancestry_feat: Option<String>,
    pub background: Option<String>,
    /// The skill picked in the background's sub-choice slot, when its
    /// background offers one (Scholar pattern). Also steers the
    /// choice-dependent skill feat on the sheet.
    pub background_skill_choice: Option<String>,
    /// The Lore the player named for the background, when it asks for one.
    pub background_lore_choice: Option<String>,
    pub class: Option<String>,
    /// The chosen class's display name, resolved from its record at apply
    /// time — every source label derives from this, never from a literal.
    pub class_name: Option<String>,
    pub key_attribute: Option<Attribute>,
    pub class_feat: Option<String>,

    /// Spellcasting build choices (the Wizard).
    pub thesis: Option<String>,
    pub school: Option<String>,
    pub spellbook_cantrips: Vec<String>,
    pub spellbook_rank1: Vec<String>,

    /// Boosts by batch; duplicates within a batch are recorded as picked
    /// (validators flag them) but count once toward the modifier.
    pub boost_batches: BTreeMap<String, Vec<Attribute>>,
    pub flaws: Vec<Attribute>,

    pub class_skill_choice: Option<String>,
    /// The additional trained skills picked at creation.
    pub trained_skills: Vec<String>,
    /// Answers to the further choices feats ask for, by slot.
    pub answers: BTreeMap<String, Answer>,

    /// Bonus languages picked in the ancestry-language chooser, in pick
    /// order (display names from the ancestry's additional_languages).
    pub chosen_languages: Vec<String>,

    /// Equipment: chosen kit option (kit id, option id) and itemized extras.
    pub kit: Option<(String, Option<String>)>,
    pub extra_items: Vec<String>,

    pub name: Option<String>,
    pub concept: Option<String>,
    pub description: Option<String>,

    /// Level advances applied, in order: the character's level is one plus
    /// this count. Set only by the advance slots' `apply`.
    pub level_advances: u32,
    /// Feats taken at level-up, by level and kind.
    pub level_feats: BTreeMap<(u32, LevelChoice), String>,
    /// The skill each level's increase raised.
    pub increases: BTreeMap<u32, String>,
    pub level_boosts: BTreeMap<u32, Vec<Attribute>>,
    pub level_skills: BTreeMap<u32, Vec<String>>,
    pub level_languages: BTreeMap<u32, Vec<String>>,
    /// Spells added to the spellbook at level-up, (level, spell ID).
    pub spellbook_added: Vec<(u32, String)>,

    /// What the picks add up to, worked out once per replay after the last
    /// pick (`lib.rs`). No pick's `apply` may read it.
    pub build: Build,

    /// DM ability effects. Always empty on a folded state: only
    /// `derive_sheet` fills it, on its own private copy.
    pub(crate) dm: DmOverlay,
}

/// What DM abilities add, in the terms derivation reads.
#[derive(Debug, Clone, Default)]
pub(crate) struct DmOverlay {
    pub attributes: BTreeMap<Attribute, i32>,
    pub trained: Vec<String>,
    pub effects: AbilityEffects,
}

impl Pf2eState {
    /// The character's level: one plus the level advances applied — a
    /// fact of the log, never stored.
    pub fn level(&self) -> i32 {
        1 + self.level_advances as i32
    }

    /// A skill's proficiency rank in the build, DM training included on a
    /// sheet's private copy.
    pub fn skill_rank(&self, skill: &str) -> Proficiency {
        let rank = self
            .build
            .skills
            .get(skill)
            .map_or(Proficiency::Untrained, |s| s.rank);
        // "At least trained", judged last: an increase the build already
        // spent on this skill must not stack on top of DM training.
        if self.dm.trained.iter().any(|id| id == skill) {
            return rank.max(Proficiency::Trained);
        }
        rank
    }

    /// Boosts less flaws up to a level: past +4, each boost is half a step.
    pub fn boosts_at(&self, attr: Attribute, level: u32) -> i32 {
        // Boosts gained together go to different attributes; a duplicate
        // is flagged by its validator and counts once.
        let counts = |batch: &Vec<Attribute>| i32::from(batch.contains(&attr));
        let creation: i32 = self.boost_batches.values().map(counts).sum();
        let later: i32 = self
            .level_boosts
            .range(..=level)
            .map(|(_, batch)| counts(batch))
            .sum();
        creation + later - self.flaws.iter().filter(|f| **f == attr).count() as i32
    }

    /// The build's own modifier at a level, DM changes left out.
    pub fn build_modifier(&self, attr: Attribute, level: u32) -> i32 {
        let boosts = self.boosts_at(attr, level);
        if boosts <= FULL_BOOSTS {
            boosts
        } else {
            FULL_BOOSTS + (boosts - FULL_BOOSTS) / 2
        }
    }

    /// Whether half of the next step is waiting for a second boost.
    pub fn half_boost(&self, attr: Attribute) -> bool {
        let over = self.boosts_at(attr, self.level() as u32) - FULL_BOOSTS;
        over > 0 && over % 2 == 1
    }

    pub fn modifier(&self, attr: Attribute) -> i32 {
        self.build_modifier(attr, self.level() as u32)
            + self.dm.attributes.get(&attr).copied().unwrap_or(0)
    }

    pub fn has_effect(&self, pred: impl Fn(&Effect) -> bool) -> bool {
        self.build.effects().any(pred)
    }

    /// Trained (or better) in the given skill ID under the folded state.
    pub fn is_trained(&self, skill: &str) -> bool {
        self.skill_rank(skill) >= Proficiency::Trained
    }

    /// How many languages the creation picker asks for: Intelligence at
    /// creation plus what the heritage and ancestry feat give.
    pub fn language_count(&self) -> u32 {
        self.build_modifier(Attribute::Int, 1).max(0) as u32 + self.build.creation_languages
    }

    /// Every language the build knows, the ancestry's own first.
    pub fn languages(&self, data: &RulesData) -> Vec<String> {
        let own = self.ancestry.as_ref().and_then(|id| data.ancestry(id));
        let mut out: Vec<String> = Vec::new();
        for lang in own
            .iter()
            .flat_map(|a| &a.languages)
            .chain(&self.chosen_languages)
            .chain(&self.build.languages)
            .chain(self.level_languages.values().flatten())
        {
            if !out.contains(lang) {
                out.push(lang.clone());
            }
        }
        out
    }

    /// The skill the background trains, with its source label.
    pub fn background_skill(&self, data: &RulesData) -> Option<(String, String)> {
        let b = data.background(self.background.as_ref()?)?;
        let skill = if b.skill.is_empty() {
            self.background_skill_choice.clone()?
        } else {
            b.skill.clone()
        };
        Some((skill, format!("Background: {}", b.name)))
    }

    /// The Lore the background trains, with its source label.
    pub fn background_lore(&self, data: &RulesData) -> Option<(String, String)> {
        let b = data.background(self.background.as_ref()?)?;
        let lore = if b.lore_player_named {
            self.background_lore_choice.clone()?
        } else {
            b.lore.clone()
        };
        (!lore.is_empty()).then(|| (lore, format!("Background: {}", b.name)))
    }

    /// The highest rank any effect gives a proficiency, with the feat or
    /// feature that gives it when that beats the class's own.
    pub fn proficiency(&self, base: &str, target: ProficiencyTarget) -> Ranked {
        let mut out = Ranked {
            rank: Proficiency::parse(base),
            source: None,
        };
        for s in &self.build.effects {
            if let Effect::ProficiencyOverride { target: t, rank } = &s.effect {
                if *t == target {
                    out.raise(rank.at(self.level() as u32), &s.source);
                }
            }
        }
        out
    }
}

/// Boosts that count in full; each one past these is half a step.
const FULL_BOOSTS: i32 = 4;

/// A proficiency rank and what raised it above the class's own.
#[derive(Debug, Clone)]
pub struct Ranked {
    pub rank: Proficiency,
    pub source: Option<String>,
}

impl Ranked {
    pub fn raise(&mut self, to: Option<Proficiency>, source: &str) {
        if let Some(to) = to.filter(|to| *to > self.rank) {
            self.rank = to;
            self.source = Some(source.to_string());
        }
    }
    /// " · from Battle Hardened", or nothing.
    fn note(&self) -> String {
        self.source
            .as_ref()
            .map(|s| format!(" · {} from {s}", self.rank.label()))
            .unwrap_or_default()
    }
}

/// Everything owned, derived from kit + extras: (item id, source label).
pub fn inventory(state: &Pf2eState, data: &RulesData) -> Vec<(String, String)> {
    let mut items = Vec::new();
    if let Some((kit_id, option)) = &state.kit {
        if let Some(kit) = data.kit(kit_id) {
            for item in &kit.contents {
                items.push((item.clone(), kit.name.clone()));
            }
            if let Some(option_id) = option {
                if let Some(opt) = kit.options.iter().find(|o| o.id == *option_id) {
                    for item in &opt.items {
                        items.push((item.clone(), kit.name.clone()));
                    }
                }
            }
        }
    }
    for item in &state.extra_items {
        items.push((item.clone(), "purchased".to_string()));
    }
    items
}

/// Total spend in cp (kit price + option price + extras).
pub fn total_spend_cp(state: &Pf2eState, data: &RulesData) -> i64 {
    let mut spend: i64 = 0;
    if let Some((kit_id, option)) = &state.kit {
        if let Some(kit) = data.kit(kit_id) {
            spend += kit.price_cp as i64;
            if let Some(option_id) = option {
                if let Some(opt) = kit.options.iter().find(|o| o.id == *option_id) {
                    spend += opt.price_cp as i64;
                }
            }
        }
    }
    for item in &state.extra_items {
        spend += item_price_cp(item, data);
    }
    spend
}

pub fn item_price_cp(id: &str, data: &RulesData) -> i64 {
    let e = &data.equipment;
    e.weapons
        .iter()
        .find(|r| r.id == id)
        .map(|r| r.price_cp as i64)
        .or_else(|| {
            e.armor
                .iter()
                .find(|r| r.id == id)
                .map(|r| r.price_cp as i64)
        })
        .or_else(|| {
            e.shields
                .iter()
                .find(|r| r.id == id)
                .map(|r| r.price_cp as i64)
        })
        .or_else(|| {
            e.gear
                .iter()
                .find(|r| r.id == id)
                .map(|r| r.price_cp as i64)
        })
        .unwrap_or(0)
}

pub fn item_name(id: &str, data: &RulesData) -> String {
    let e = &data.equipment;
    e.weapons
        .iter()
        .find(|r| r.id == id)
        .map(|r| r.name.clone())
        .or_else(|| e.armor.iter().find(|r| r.id == id).map(|r| r.name.clone()))
        .or_else(|| {
            e.shields
                .iter()
                .find(|r| r.id == id)
                .map(|r| r.name.clone())
        })
        .or_else(|| e.gear.iter().find(|r| r.id == id).map(|r| r.name.clone()))
        .unwrap_or_else(|| id.to_string())
}

/// Derive the presentation-contract sheet from the folded state. Pure.
/// DM abilities are laid over a private copy of the state, so nothing
/// that decides choices can ever read them.
pub fn derive_sheet(state: &Pf2eState, data: &RulesData, effects: &AbilityEffects) -> SheetView {
    let overlaid;
    let state = if effects.is_empty() {
        state
    } else {
        overlaid = crate::dm::overlay(state, data, effects);
        &overlaid
    };
    let dm = |target: &str| state.dm.effects.amount(target);
    // Level is a fact of the log: one plus the advance decisions applied.
    let level = state.level();
    let name = state.name.clone().unwrap_or_default();
    let ancestry = state.ancestry.as_ref().and_then(|id| data.ancestry(id));
    let heritage = state.heritage.as_ref().and_then(|id| data.heritage(id));
    let class = state.class.as_ref().and_then(|id| data.class(id));

    let mut summary = Vec::new();
    {
        let mut identity = String::new();
        if let Some(a) = ancestry {
            identity.push_str(&a.name);
            if let Some(h) = heritage {
                identity = format!("{} ({})", identity, h.name);
            }
        }
        if let Some(c) = class {
            if !identity.is_empty() {
                identity.push(' ');
            }
            identity.push_str(&format!("{} {level}", c.name));
        }
        if !identity.is_empty() {
            summary.push(identity);
        }
        if let Some(a) = ancestry {
            let senses = a.shown_senses(state);
            let speed = effective_speed(state, data);
            summary.push(format!(
                "{} · Speed {} feet{}{}{}",
                capitalize(&a.size),
                speed.max(0),
                if speed < 0 { " (never below 0)" } else { "" },
                movement(state, data, speed.max(0)),
                if senses.is_empty() {
                    String::new()
                } else {
                    format!(" · {senses}")
                }
            ));
        }
    }

    let mut sections = Vec::new();

    // Attributes.
    let mut attr_entries = Vec::new();
    for attr in ALL_ATTRIBUTES {
        let m = state.modifier(attr);
        let mut parts: Vec<String> = Vec::new();
        for (batch, boosts) in &state.boost_batches {
            if boosts.contains(&attr) {
                parts.push(format!("+1 {}", batch_label(batch)));
            }
        }
        if state.flaws.contains(&attr) {
            parts.push("-1 ancestry flaw".to_string());
        }
        let leveled: Vec<String> = state
            .level_boosts
            .iter()
            .filter(|(_, boosts)| boosts.contains(&attr))
            .map(|(level, _)| level.to_string())
            .collect();
        if !leveled.is_empty() {
            parts.push(format!("boosted at level {}", leveled.join(", ")));
        }
        if state.half_boost(attr) {
            let next = state.build_modifier(attr, level as u32) + 1;
            parts.push(format!(
                "halfway to {}: one more boost completes it",
                format_signed(next)
            ));
        }
        attr_entries.push(SheetEntry {
            label: attr.name().to_string(),
            value: format_signed(m),
            detail: if parts.is_empty() {
                None
            } else {
                Some(parts.join(", "))
            },
        });
    }
    sections.push(SheetSection {
        title: "Attributes".to_string(),
        entries: attr_entries,
    });

    // Defense & vitals.
    if let Some(c) = class {
        let con = state.modifier(Attribute::Con);
        let dex = state.modifier(Attribute::Dex);
        let wis = state.modifier(Attribute::Wis);

        let ancestry_hp = ancestry.map(|a| a.hp).unwrap_or(0);
        let ancestry_hp = state
            .build
            .effects()
            .find_map(|e| match e {
                Effect::AncestryHpOverride { value } => Some(*value),
                _ => None,
            })
            .unwrap_or(ancestry_hp);
        let bonus_hp: Vec<(i32, &str)> = state
            .build
            .effects
            .iter()
            .filter_map(|s| match &s.effect {
                Effect::HpPerLevel { value } => Some((*value as i32 * level, s.source.as_str())),
                _ => None,
            })
            .collect();
        let hp = ancestry_hp as i32
            + (c.hp_per_level as i32 + con) * level
            + bonus_hp.iter().map(|(n, _)| n).sum::<i32>()
            + dm(TARGET_HP);
        let mut hp_detail = if level == 1 {
            format!(
                "{ancestry_hp} ancestry + {} class + {con} Con",
                c.hp_per_level
            )
        } else {
            format!(
                "{ancestry_hp} ancestry + ({} class + {con} Con) × {level} levels",
                c.hp_per_level
            )
        };
        for (bonus, source) in &bonus_hp {
            hp_detail.push_str(&format!(" + {bonus} {source}"));
        }
        let hp = if hp < 1 && !state.dm.effects.is_empty() {
            hp_detail.push_str(&format!(" = {hp}, never below 1"));
            1
        } else {
            hp
        };

        let worn = worn_armor(state, data);
        let armor_prof = armor_proficiency(state, c, worn);
        let prof = armor_prof.rank.bonus(level);
        let (ac, ac_detail) = match worn {
            Some(armor) => {
                let dex_used = dex.min(armor.dex_cap);
                (
                    10 + dex_used + armor.ac_bonus + prof,
                    format!(
                        "10 + {} Dex (cap {}) + {} {} + {} {} armor prof{}",
                        dex_used,
                        format_signed(armor.dex_cap),
                        armor.ac_bonus,
                        armor.name,
                        prof,
                        armor_prof.rank.label(),
                        armor_prof.note()
                    ),
                )
            }
            None => (
                10 + dex + prof,
                format!(
                    "10 + {dex} Dex + {prof} {} unarmored{}",
                    armor_prof.rank.label(),
                    armor_prof.note()
                ),
            ),
        };

        let save = |base: &str,
                    prof: ProficiencyTarget,
                    attr_mod: i32,
                    attr: &str,
                    target: &str|
         -> (String, String) {
            let p = state.proficiency(base, prof);
            let total = p.rank.bonus(level) + attr_mod + dm(target);
            (
                format_signed(total),
                format!(
                    "{} {} + {} {}{}",
                    p.rank.bonus(level),
                    p.rank.label(),
                    attr_mod,
                    attr,
                    p.note()
                ),
            )
        };
        let (fort, fort_d) = save(
            &c.proficiencies.fortitude,
            ProficiencyTarget::Fortitude,
            con,
            "Con",
            TARGET_FORTITUDE,
        );
        let (refl, refl_d) = save(
            &c.proficiencies.reflex,
            ProficiencyTarget::Reflex,
            dex,
            "Dex",
            TARGET_REFLEX,
        );
        let (will, will_d) = save(
            &c.proficiencies.will,
            ProficiencyTarget::Will,
            wis,
            "Wis",
            TARGET_WILL,
        );
        let (perc, perc_d) = save(
            &c.proficiencies.perception,
            ProficiencyTarget::Perception,
            wis,
            "Wis",
            TARGET_PERCEPTION,
        );
        let dc_prof = state.proficiency(&c.proficiencies.class_dc, ProficiencyTarget::ClassDc);
        let key = state.key_attribute.map_or(0, |a| state.modifier(a));
        let class_dc = 10 + dc_prof.rank.bonus(level) + key + dm(TARGET_CLASS_DC);

        let mut entries = vec![
            SheetEntry {
                label: "Hit Points".into(),
                value: hp.to_string(),
                detail: Some(hp_detail),
            },
            SheetEntry {
                label: "Armor Class".into(),
                value: (ac + dm(TARGET_AC)).to_string(),
                detail: Some(ac_detail),
            },
            SheetEntry {
                label: "Fortitude".into(),
                value: fort,
                detail: Some(fort_d),
            },
            SheetEntry {
                label: "Reflex".into(),
                value: refl,
                detail: Some(refl_d),
            },
            SheetEntry {
                label: "Will".into(),
                value: will,
                detail: Some(will_d),
            },
            SheetEntry {
                label: "Perception".into(),
                value: perc,
                detail: Some(format!("{perc_d} (initiative)")),
            },
        ];
        if state.key_attribute.is_some() {
            entries.push(SheetEntry {
                label: "Class DC".into(),
                value: class_dc.to_string(),
                detail: Some(format!(
                    "10 + {} {} + {key} {}{}",
                    dc_prof.rank.bonus(level),
                    dc_prof.rank.label(),
                    state.key_attribute.map_or("key attribute", |a| a.abbrev()),
                    dc_prof.note()
                )),
            });
        }
        sections.push(SheetSection {
            title: "Defense".to_string(),
            entries,
        });

        // Attacks.
        sections.push(SheetSection {
            title: "Attacks".to_string(),
            entries: attack_entries(state, data, c),
        });

        // Skills.
        sections.push(SheetSection {
            title: "Skills".to_string(),
            entries: skill_entries(state, data),
        });
    }

    // Features.
    let mut features = Vec::new();
    if let Some(a) = ancestry {
        for s in &a.specials {
            features.push(SheetEntry {
                label: s.name.clone(),
                value: format!("{} ancestry", a.name),
                detail: Some(s.text.clone()),
            });
        }
    }
    if let Some(h) = heritage {
        features.push(SheetEntry {
            label: h.name.clone(),
            value: "heritage".into(),
            detail: Some(h.text.clone()),
        });
    }
    if let Some(c) = class {
        for feature in &c.features {
            features.push(SheetEntry {
                label: feature.name.clone(),
                value: format!("{} feature", c.name),
                detail: Some(feature.text.clone()),
            });
        }
        for adv in c.advancement.iter().filter(|a| a.level as i32 <= level) {
            for feature in &adv.features {
                features.push(SheetEntry {
                    label: feature_label(state, &feature.id, &feature.name, adv.level),
                    value: format!("{} feature (level {})", c.name, adv.level),
                    detail: Some(feature.text.clone()),
                });
            }
        }
    }
    for held in &state.build.held {
        if let Some(entry) = feat_entry(state, data, held) {
            features.push(entry);
        }
    }
    for lore in &state.build.lores {
        // A feat that trains a Lore of its own lists it as the skill feat
        // it is; the background's Lore is not a feat.
        let named = state.build.held.iter().any(|h| {
            data.any_feat(&h.id).is_some_and(|(name, _, effects)| {
                name == lore.source
                    && effects
                        .iter()
                        .any(|e| matches!(e, Effect::GrantLore { name, .. } if *name == lore.name))
            })
        });
        if named {
            features.push(SheetEntry {
                label: format!("Additional Lore ({})", lore.name),
                value: "skill feat".into(),
                detail: Some(format!("from {}", lore.source)),
            });
        }
    }
    if !features.is_empty() {
        sections.push(SheetSection {
            title: "Features".to_string(),
            entries: features,
        });
    }

    // Equipment.
    let items = inventory(state, data);
    if !items.is_empty() || state.kit.is_some() {
        let mut entries: Vec<SheetEntry> = Vec::new();
        let mut bulk_total: i64 = 0;
        let mut armor_seen = false;
        for (id, source) in &items {
            let armor_record = data.equipment.armor.iter().find(|r| r.id == *id);
            let mut bulk = data
                .equipment
                .weapons
                .iter()
                .find(|r| r.id == *id)
                .map(|r| bulk_tenths(&r.bulk))
                .or_else(|| armor_record.map(|r| bulk_tenths(&r.bulk)))
                .or_else(|| {
                    data.equipment
                        .shields
                        .iter()
                        .find(|r| r.id == *id)
                        .map(|r| bulk_tenths(&r.bulk))
                })
                .or_else(|| {
                    data.equipment
                        .gear
                        .iter()
                        .find(|r| r.id == *id)
                        .map(|r| bulk_tenths(&r.bulk))
                })
                .unwrap_or(0);
            let mut note = source.clone();
            if let Some(a) = armor_record {
                if armor_seen {
                    // A second suit of armor is carried, not worn: +1 Bulk.
                    bulk += 10;
                    note = format!("{note}; carried");
                } else {
                    armor_seen = true;
                    note = format!("{note}; worn");
                }
                let _ = a;
            }
            bulk_total += bulk;
            entries.push(SheetEntry {
                label: item_name(id, data),
                value: format_bulk_tenths(bulk),
                detail: Some(note),
            });
        }
        let spend = total_spend_cp(state, data);
        entries.push(SheetEntry {
            label: "Coins".into(),
            value: format_cp(STARTING_WEALTH_CP - spend),
            detail: Some(format!(
                "15 gp starting wealth - {} spent",
                format_cp(spend)
            )),
        });
        let str_mod = state.modifier(Attribute::Str);
        let raised: Vec<(i32, &str)> = (state.build.effects.iter())
            .filter_map(|s| match &s.effect {
                Effect::BulkLimit { value } => Some((*value, s.source.as_str())),
                _ => None,
            })
            .collect();
        let more: i32 = raised.iter().map(|(v, _)| v).sum();
        let because: String = (raised.iter())
            .map(|(v, source)| format!(" · {} {source}", format_signed(*v)))
            .collect();
        entries.push(SheetEntry {
            label: "Bulk".into(),
            value: format_bulk_tenths(bulk_total),
            detail: Some(format!(
                "encumbered above {} Bulk, maximum {} Bulk{because}",
                5 + str_mod + more,
                10 + str_mod + more
            )),
        });
        sections.push(SheetSection {
            title: "Equipment".to_string(),
            entries,
        });
    }

    // Spellcasting (prepared casters): every value derived from the
    // class's printed spellcasting entry and the folded build choices.
    // Slot and per-day counts are stated facts; which spells are prepared
    // is session state and no business of this sheet.
    if let Some((c, sc)) = class.and_then(|c| c.spellcasting.as_ref().map(|sc| (c, sc))) {
        let attr = state
            .key_attribute
            .or_else(|| c.key_attribute_choice.first().copied());
        let m = attr.map(|a| state.modifier(a)).unwrap_or(0);
        let attr_label = attr.map(|a| a.abbrev()).unwrap_or("—");
        let attack = Proficiency::parse(&sc.attack_proficiency);
        let dc = Proficiency::parse(&sc.dc_proficiency);
        let mut entries = vec![
            SheetEntry {
                label: "Tradition".into(),
                value: capitalize(&sc.tradition),
                detail: None,
            },
            SheetEntry {
                label: "Spell attack".into(),
                value: format_signed(attack.bonus(level) + m + dm(TARGET_SPELL_ATTACK)),
                detail: Some(format!(
                    "{} {} + {m} {attr_label}",
                    attack.bonus(level),
                    attack.label()
                )),
            },
            SheetEntry {
                label: "Spell DC".into(),
                value: (10 + dc.bonus(level) + m + dm(TARGET_SPELL_DC)).to_string(),
                detail: Some(format!(
                    "10 + {} {} + {m} {attr_label}",
                    dc.bonus(level),
                    dc.label()
                )),
            },
        ];
        let school = state.school.as_ref().and_then(|id| data.school(id));
        let extra = if sc.school_extra_slot && school.is_some() {
            1
        } else {
            0
        };
        entries.push(SheetEntry {
            label: "Cantrips".into(),
            value: format!("{}/day", sc.cantrips_prepared + extra),
            detail: Some(format!(
                "heightened to rank {} (half level, rounded up){}",
                (level + 1) / 2,
                school
                    .filter(|_| extra > 0)
                    .map(|s| format!(" · includes 1 school cantrip ({} curriculum)", s.name))
                    .unwrap_or_default()
            )),
        });
        for (index, slots) in sc.slots_at(level as u32).iter().enumerate() {
            let rank = index as u32 + 1;
            entries.push(SheetEntry {
                label: format!("Rank {rank} slots"),
                value: (slots + extra).to_string(),
                detail: school
                    .filter(|_| extra > 0)
                    .map(|s| format!("includes 1 school slot ({} curriculum only)", s.name)),
            });
        }
        if let Some(t) = state.thesis.as_ref().and_then(|id| data.thesis(id)) {
            entries.push(SheetEntry {
                label: "Arcane thesis".into(),
                value: t.name.clone(),
                detail: None,
            });
        }
        if let Some(s) = school {
            entries.push(SheetEntry {
                label: "Arcane school".into(),
                value: s.name.clone(),
                detail: None,
            });
            if let Some(f) = data.spell(&s.focus_spell) {
                entries.push(SheetEntry {
                    label: "Focus pool".into(),
                    value: "1 Focus Point".into(),
                    detail: Some(format!("focus spell: {} (from {})", f.name, s.name)),
                });
            }
        }
        let book_names = |ids: &[String]| -> String {
            if ids.is_empty() {
                "none chosen yet".to_string()
            } else {
                ids.iter()
                    .map(|id| {
                        data.spell(id)
                            .map(|s| s.name.clone())
                            .unwrap_or_else(|| id.clone())
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        };
        entries.push(SheetEntry {
            label: "Spellbook (cantrips)".into(),
            value: book_names(&state.spellbook_cantrips),
            detail: None,
        });
        let max_rank = sc.max_rank_at(level as u32).max(1);
        for rank in 1..=max_rank {
            let mut ids: Vec<String> = if rank == 1 {
                state.spellbook_rank1.clone()
            } else {
                Vec::new()
            };
            ids.extend(
                state
                    .spellbook_added
                    .iter()
                    .filter(|(_, id)| data.spell(id).map(|sp| sp.rank == rank).unwrap_or(false))
                    .map(|(_, id)| id.clone()),
            );
            entries.push(SheetEntry {
                label: format!("Spellbook (rank {rank})"),
                value: book_names(&ids),
                detail: if rank == 1 {
                    school.map(|s| format!("includes the {} curriculum additions", s.name))
                } else {
                    None
                },
            });
        }
        entries.push(SheetEntry {
            label: "Preparation".into(),
            value: "at the table".into(),
            detail: Some(
                "Daily preparation is session play, not character creation —                  it arrives with the play features."
                    .into(),
            ),
        });
        sections.push(SheetSection {
            title: "Spellcasting".to_string(),
            entries,
        });
    }

    // Languages and lore. The value keeps the ancestry defaults first, in
    // record order, then chosen additional languages in pick order — with
    // nothing chosen it renders exactly as before.
    if ancestry.is_some() {
        let mut entries = vec![SheetEntry {
            label: "Languages".into(),
            value: state.languages(data).join(", "),
            detail: None,
        }];
        for lore in &state.build.lores {
            entries.push(SheetEntry {
                label: lore.name.clone(),
                value: lore.rank.label().into(),
                detail: Some(format!("{}{}", lore.source, increases_note(lore.increases))),
            });
        }
        sections.push(SheetSection {
            title: "Languages & Lore".to_string(),
            entries,
        });
    }

    SheetView {
        name,
        summary,
        sections,
        adjustments: Vec::new(),
    }
}

impl crate::data::AncestryRecord {
    /// What the sheet lists: a sense that a better one replaces is left out.
    fn shown_senses(&self, state: &Pf2eState) -> String {
        let outdone: Vec<&String> = (state.build.effects())
            .filter_map(|e| match e {
                Effect::Sense { replaces, .. } => replaces.as_ref(),
                _ => None,
            })
            .collect();
        let mut senses = self.senses_with_effects(state);
        senses.retain(|s| !outdone.contains(&s));
        senses.join(", ")
    }

    /// Every sense the character has. Prerequisites count the lesser one
    /// too: greater darkvision is still darkvision.
    fn senses_with_effects(&self, state: &Pf2eState) -> Vec<String> {
        let mut senses: Vec<String> = self.senses.clone();
        for e in state.build.effects() {
            match e {
                Effect::Sense { value, .. } => {
                    if !senses.contains(value) {
                        senses.push(value.clone());
                    }
                }
                // Grants `otherwise` normally; when the ancestry's own
                // base senses already include `otherwise`, upgrades to
                // `sense` instead (the Aiuvarin/Dromaar rule).
                Effect::SenseUpgrade { sense, otherwise } => {
                    let granted = if self.senses.contains(otherwise) {
                        sense
                    } else {
                        otherwise
                    };
                    if !senses.contains(granted) {
                        senses.push(granted.clone());
                    }
                }
                _ => {}
            }
        }
        senses
    }
}

/// How many skill increases the player spent, when any.
fn increases_note(increases: u32) -> String {
    match increases {
        0 => String::new(),
        1 => " · 1 skill increase".into(),
        n => format!(" · {n} skill increases"),
    }
}

fn batch_label(batch: &str) -> String {
    match batch {
        "ancestry" => "ancestry".to_string(),
        "ancestry-free" => "ancestry (free)".to_string(),
        "background" => "background".to_string(),
        "class" => "class key attribute".to_string(),
        "free" => "free boost".to_string(),
        other => other.to_string(),
    }
}

pub fn worn_armor<'a>(
    state: &Pf2eState,
    data: &'a RulesData,
) -> Option<&'a crate::data::ArmorRecord> {
    inventory(state, data)
        .iter()
        .find_map(|(id, _)| data.equipment.armor.iter().find(|r| r.id == *id))
}

fn effective_speed(state: &Pf2eState, data: &RulesData) -> i32 {
    let base = state
        .ancestry
        .as_ref()
        .and_then(|id| data.ancestry(id))
        .map(|a| a.speed)
        .unwrap_or(25);
    let bonus: i32 = state
        .build
        .effects()
        .map(|e| match e {
            Effect::SpeedBonus { value } => *value,
            _ => 0,
        })
        .sum();
    let ignore_armor = state.has_effect(|e| matches!(e, Effect::IgnoreArmorSpeedPenalty));
    let armor_penalty = match worn_armor(state, data) {
        Some(a) if !ignore_armor => {
            // Meeting the armor's Strength requirement reduces the Speed
            // penalty by 5 feet.
            if state.modifier(Attribute::Str) >= a.str_req {
                (a.speed_penalty + 5).min(0)
            } else {
                a.speed_penalty
            }
        }
        _ => 0,
    };
    base + bonus + armor_penalty + state.dm.effects.amount(TARGET_SPEED)
}

fn attack_entries(
    state: &Pf2eState,
    data: &RulesData,
    class: &crate::data::ClassRecord,
) -> Vec<SheetEntry> {
    let level = state.level();
    let str_ = state.modifier(Attribute::Str);
    let dex = state.modifier(Attribute::Dex);
    let dm_attack = state.dm.effects.amount(TARGET_ATTACK);
    let dm_damage = state.dm.effects.amount(TARGET_DAMAGE);
    let mut entries = Vec::new();

    let p = &class.proficiencies;
    // The best rank that applies: the class's own, a feature that raises
    // the category, or a chosen weapon group.
    let by_category = |category: &str, group: &str| -> Ranked {
        let (base, target) = match category {
            "simple" => (&p.simple_weapons, ProficiencyTarget::SimpleWeapons),
            "martial" => (&p.martial_weapons, ProficiencyTarget::MartialWeapons),
            "advanced" => (&p.advanced_weapons, ProficiencyTarget::AdvancedWeapons),
            _ => (&p.unarmed_attacks, ProficiencyTarget::UnarmedAttacks),
        };
        let mut ranked = state.proficiency(base, target);
        for g in &state.build.weapon_groups {
            if g.group.eq_ignore_ascii_case(group) {
                let rank = if target == ProficiencyTarget::AdvancedWeapons {
                    g.advanced_rank
                } else {
                    g.rank
                };
                ranked.raise(Some(rank), &format!("{} ({})", g.source, g.group));
            }
        }
        ranked
    };
    let prof_for = |category: &str, group: &str, weapon: &str| -> Ranked {
        let mut ranked = by_category(category, group);
        let simpler = match category {
            "martial" => "simple",
            "advanced" => "martial",
            _ => return ranked,
        };
        for s in &state.build.effects {
            if let Effect::WeaponFamiliarity { weapons } = &s.effect {
                if weapons.iter().any(|w| w == weapon) {
                    ranked.raise(Some(by_category(simpler, group).rank), &s.source);
                }
            }
        }
        ranked
    };
    // Extra damage by proficiency rank; a later feature replaces an
    // earlier one rather than adding to it.
    let extra_damage = |rank: Proficiency| -> (i32, String) {
        state
            .build
            .effects
            .iter()
            .filter_map(|s| match &s.effect {
                Effect::WeaponDamageByRank {
                    expert,
                    master,
                    legendary,
                } => {
                    let n = match rank {
                        Proficiency::Untrained | Proficiency::Trained => 0,
                        Proficiency::Expert => *expert,
                        Proficiency::Master => *master,
                        Proficiency::Legendary => *legendary,
                    };
                    (n > 0).then(|| (n, format!(" · +{n} damage from {}", s.source)))
                }
                _ => None,
            })
            .max_by_key(|(n, _)| *n)
            .unwrap_or_default()
    };

    // Fist first — everyone has it, unless a replaces_fist unarmed-attack
    // effect (Iron Fists pattern) swaps it out below.
    let unarmed = by_category("unarmed", crate::data::UNARMED_GROUP);
    let unarmed_prof = unarmed.rank;
    let (unarmed_extra, mut unarmed_note) = extra_damage(unarmed_prof);
    unarmed_note.insert_str(0, &unarmed.note());
    let fist_replaced = state.has_effect(|e| {
        matches!(
            e,
            Effect::UnarmedAttack {
                replaces_fist: true,
                ..
            }
        )
    });
    if !fist_replaced {
        let fist_attr = if dex > str_ { dex } else { str_ };
        let fist_attr_name = if dex > str_ { "Dex" } else { "Str" };
        entries.push(SheetEntry {
            label: "Fist".into(),
            value: format!(
                "{} · 1d4{} B",
                format_signed(unarmed_prof.bonus(level) + fist_attr + dm_attack),
                if str_ + unarmed_extra + dm_damage != 0 {
                    format_signed(str_ + unarmed_extra + dm_damage)
                } else {
                    String::new()
                }
            ),
            detail: Some(format!(
                "{} {} + {} {} · agile, finesse, nonlethal, unarmed{unarmed_note}",
                unarmed_prof.bonus(level),
                unarmed_prof.label(),
                fist_attr,
                fist_attr_name
            )),
        });
    }
    for e in state.build.effects() {
        if let Effect::UnarmedAttack {
            name,
            damage,
            traits,
            range,
            replaces_fist: _,
        } = e
        {
            // Kept simple by design: a `range` marks a true ranged
            // unarmed attack (Seedpod) — Dex to the attack roll, no
            // attribute to damage. Melee unarmed attacks use Str (Dex
            // with finesse when higher) and add Str to damage.
            let (attr, attr_name, dmg_mod) = if range.is_some() {
                (dex, "Dex", 0)
            } else {
                let finesse = traits.iter().any(|t| t == "finesse");
                if finesse && dex > str_ {
                    (dex, "Dex", str_)
                } else {
                    (str_, "Str", str_)
                }
            };
            let dmg_mod = dmg_mod + unarmed_extra + dm_damage;
            entries.push(SheetEntry {
                label: name.clone(),
                value: format!(
                    "{} · {}{}",
                    format_signed(unarmed_prof.bonus(level) + attr + dm_attack),
                    damage,
                    if dmg_mod != 0 {
                        format!(" ({})", format_signed(dmg_mod))
                    } else {
                        String::new()
                    }
                ),
                detail: Some(format!(
                    "{} {} + {} {}{} · {}{unarmed_note}",
                    unarmed_prof.bonus(level),
                    unarmed_prof.label(),
                    attr,
                    attr_name,
                    range
                        .as_ref()
                        .map(|r| format!(" · {r}"))
                        .unwrap_or_default(),
                    traits.join(", ")
                )),
            });
        }
    }

    for (id, _) in inventory(state, data) {
        let Some(w) = data.equipment.weapons.iter().find(|r| r.id == id) else {
            continue;
        };
        let Some(damage) = &w.damage else { continue }; // ammunition
        let ranked = prof_for(&w.category, &w.group, &w.id);
        let prof = ranked.rank;
        let (extra, extra_note) = extra_damage(prof);
        // "Thrown 10 ft." marks a melee weapon you can also throw. Plain
        // "thrown" marks a ranged weapon (javelin, dart): it attacks with
        // Dex and still adds Str to damage.
        let melee_thrown = w.traits.iter().any(|t| t.starts_with("thrown "));
        let is_ranged = w.range.is_some() && !melee_thrown;
        let hurled = w.traits.iter().any(|t| t == "thrown");
        let finesse = w.traits.iter().any(|t| t == "finesse");
        let propulsive = w.traits.iter().any(|t| t == "propulsive");
        let (attr, attr_name) = if is_ranged || (finesse && dex > str_) {
            (dex, "Dex")
        } else {
            (str_, "Str")
        };
        let bonus = prof.bonus(level) + attr + dm_attack;
        let dmg_mod = if is_ranged && !hurled {
            if propulsive && str_ > 0 {
                str_ / 2
            } else if propulsive {
                str_
            } else {
                0
            }
        } else {
            str_
        } + extra
            + dm_damage;
        entries.push(SheetEntry {
            label: w.name.clone(),
            value: format!(
                "{} · {}{}",
                format_signed(bonus),
                damage,
                if dmg_mod != 0 {
                    format_signed(dmg_mod)
                } else {
                    String::new()
                }
            ),
            detail: Some(format!(
                "{} {} ({}) + {} {}{}{}{}{extra_note}",
                prof.bonus(level),
                prof.label(),
                w.category,
                attr,
                attr_name,
                w.range
                    .as_ref()
                    .map(|r| format!(" · {r}"))
                    .unwrap_or_default(),
                if w.traits.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", w.traits.join(", "))
                },
                ranked.note()
            )),
        });
    }
    entries
}

/// Proficiency in what is worn: the class's own, a feature that raises
/// it, or armor training taken category by category.
fn armor_proficiency(
    state: &Pf2eState,
    class: &crate::data::ClassRecord,
    worn: Option<&crate::data::ArmorRecord>,
) -> Ranked {
    let p = &class.proficiencies;
    let category = worn.map_or("unarmored", |a| a.category.as_str());
    let order = ["light", "medium", "heavy"];
    let Some(index) = order.iter().position(|c| *c == category) else {
        return state.proficiency(&p.unarmored_defense, ProficiencyTarget::UnarmoredDefense);
    };
    let mut ranked = state.proficiency(&p.armor, ProficiencyTarget::Armor);
    let training = state.build.effects.iter().filter_map(|s| match &s.effect {
        Effect::ArmorTraining { rank } => Some((rank, &s.source)),
        _ => None,
    });
    if let Some((rank, source)) = training.skip(index).last() {
        ranked.raise(rank.at(state.level() as u32), source);
    }
    ranked
}

/// The other ways the character moves, after its Speed.
fn movement(state: &Pf2eState, data: &RulesData, speed: i32) -> String {
    let mut modes: BTreeMap<&str, i32> = BTreeMap::new();
    for e in state.build.effects() {
        if let Effect::Movement {
            mode,
            value,
            requires,
        } = e
        {
            if requires
                .iter()
                .all(|p| meets(data, p, state) != Some(false))
            {
                let best = modes.entry(mode).or_default();
                *best = (*best).max(value.unwrap_or(speed));
            }
        }
    }
    modes
        .iter()
        .map(|(mode, feet)| format!(", {mode} {feet} feet"))
        .collect()
}

/// What stays unanswered is said on the sheet, never silently nothing.
const NOT_CHOSEN: &str = " (choice not made)";

/// A leveled feature's name with what was chosen for it.
fn feature_label(state: &Pf2eState, id: &str, name: &str, level: u32) -> String {
    let asked = state
        .build
        .asked
        .iter()
        .find(|a| a.source_id == id && a.level == level);
    match asked.map(|a| a.answer.as_ref()) {
        None => name.to_string(),
        Some(None) => format!("{name}{NOT_CHOSEN}"),
        Some(Some(answer)) => {
            let chosen: Vec<&str> = answer
                .ids
                .iter()
                .map(|id| id.trim_start_matches(crate::build::GROUP))
                .collect();
            format!("{name} ({})", chosen.join(", "))
        }
    }
}

/// One held feat as the sheet lists it.
fn feat_entry(
    state: &Pf2eState,
    data: &RulesData,
    held: &crate::build::Held,
) -> Option<SheetEntry> {
    let feat = data.feat(&held.id)?;
    let background = state.background.as_ref().and_then(|b| data.background(b));
    let mut label = feat.name.to_string();
    if held.slot == SLOT_BACKGROUND {
        // A background can say what its feat applies to.
        let shown = background.and_then(|b| match &state.background_skill_choice {
            Some(s) if !b.skill_feat_by_choice.is_empty() => b.skill_feat_label_for_choice(data, s),
            _ => b.skill_feat_label(data),
        });
        label = shown.unwrap_or(label);
    }
    if !held.applies_to.is_empty() && !label.ends_with(')') {
        label = format!("{label} ({})", held.applies_to.join(", "));
    }
    if state.build.unanswered(&held.id, held.level) {
        label.push_str(NOT_CHOSEN);
    }
    let mut detail = feat.text.to_string();
    for p in feat.prerequisites {
        if let Some(text) = unjudged(data, p, state) {
            detail.push_str(&format!(" Prerequisite not checked by the app: {text}."));
        }
    }
    Some(SheetEntry {
        label,
        value: held.via.clone(),
        detail: Some(detail),
    })
}

fn skill_entries(state: &Pf2eState, data: &RulesData) -> Vec<SheetEntry> {
    let level = state.level();
    // Some feats add part of the level to untrained checks.
    let untrained = state
        .build
        .effects
        .iter()
        .filter_map(|s| match &s.effect {
            Effect::UntrainedSkillBonus { level_plus } => {
                let bonus = level + level_plus.at(level as u32)?;
                Some((bonus.max(0), s.source.as_str()))
            }
            _ => None,
        })
        .max();
    let armor = worn_armor(state, data);
    let str_mod = state.modifier(Attribute::Str);
    let check_penalty = match armor {
        Some(a) if str_mod < a.str_req => a.check_penalty,
        _ => 0,
    };
    data.skills
        .iter()
        .map(|skill| {
            let owned = state.build.skills.get(&skill.id);
            let trained_source = owned
                .map(|s| s.source.clone())
                .filter(|source| !source.is_empty())
                .or_else(|| {
                    let granted = state.dm.trained.contains(&skill.id);
                    granted.then(|| "a DM ability".to_string())
                });
            let prof = state.skill_rank(&skill.id);
            let increases = owned.map_or(0, |s| s.increases);
            let (prof_bonus, helped) = match untrained {
                Some((bonus, source)) if prof == Proficiency::Untrained => (bonus, Some(source)),
                _ => (prof.bonus(level), None),
            };
            let attr_mod = state.modifier(skill.attribute);
            let physical = matches!(skill.attribute, Attribute::Str | Attribute::Dex);
            let penalty = if physical { check_penalty } else { 0 };
            let total = prof_bonus + attr_mod + penalty + state.dm.effects.amount(&skill.id);
            let mut detail = format!(
                "{} {} + {} {}",
                prof_bonus,
                prof.label(),
                attr_mod,
                skill.attribute.abbrev()
            );
            if penalty != 0 {
                detail.push_str(&format!(" {penalty} armor check penalty"));
            }
            if let Some(source) = trained_source {
                detail.push_str(&format!(" · from {source}"));
            }
            detail.push_str(&increases_note(increases));
            if let Some(source) = helped {
                detail.push_str(&format!(" · untrained bonus from {source}"));
            }
            SheetEntry {
                label: skill.name.clone(),
                value: format_signed(total),
                detail: Some(detail),
            }
        })
        .collect()
}

// ---- Selection parsing and checklist helpers shared by kind modules ----

use engine_core::ApplyError;
use types::{ChecklistEntry, ChecklistSeverity, Selection, SlotId, StepId};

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

pub fn sel_attribute(selection: &Selection) -> Result<Attribute, ApplyError> {
    let id = sel_single(selection)?;
    Attribute::from_option_id(id)
        .ok_or_else(|| ApplyError::new(format!("'{id}' is not an attribute")))
}

pub fn sel_attributes(selection: &Selection) -> Result<Vec<Attribute>, ApplyError> {
    sel_multi(selection)?
        .iter()
        .map(|id| {
            Attribute::from_option_id(id)
                .ok_or_else(|| ApplyError::new(format!("'{id}' is not an attribute")))
        })
        .collect()
}

// ---- Prerequisites (shared by every catalog that evaluates them) ----

/// How a prerequisite reads on a card.
pub fn prereq_description(data: &RulesData, p: &Prerequisite) -> String {
    match p {
        Prerequisite::Attribute { attribute, value } => {
            format!("{} {}", attribute.name(), format_signed(*value))
        }
        Prerequisite::Rank { of, rank } => {
            let what = match of.as_str() {
                PERCEPTION => "Perception".to_string(),
                ANY_SKILL => "at least one skill".to_string(),
                ANY_LORE => "at least one Lore".to_string(),
                other => match other.strip_prefix(crate::build::LORE) {
                    Some(lore) => lore.to_string(),
                    None => data
                        .skill(other)
                        .map_or_else(|| other.to_string(), |s| s.name.clone()),
                },
            };
            format!("{} in {what}", rank.label())
        }
        Prerequisite::Has { name, .. } => name.clone(),
        Prerequisite::Sense { sense } => sense.clone(),
        Prerequisite::AskTable { text } => text.clone(),
        Prerequisite::AnyOf { of } => {
            let parts: Vec<String> = of.iter().map(|p| prereq_description(data, p)).collect();
            parts.join(" or ")
        }
    }
}

const PERCEPTION: &str = "perception";
const ANY_SKILL: &str = "any-skill";
pub const ANY_LORE: &str = "any-lore";
/// What a prerequisite calls having a spellcasting class feature.
const SPELLCASTING: &str = "spellcasting";

/// Whether the build meets a prerequisite; `None` when only the table can
/// say. The match is exhaustive on purpose: a new kind must be judged
/// before it compiles.
#[deny(clippy::wildcard_enum_match_arm)]
pub fn meets(data: &RulesData, p: &Prerequisite, state: &Pf2eState) -> Option<bool> {
    let class = state.class.as_ref().and_then(|id| data.class(id));
    Some(match p {
        Prerequisite::Attribute { attribute, value } => state.modifier(*attribute) >= *value,
        Prerequisite::Rank { of, rank } => match of.as_str() {
            PERCEPTION => {
                let base = class.map_or("", |c| c.proficiencies.perception.as_str());
                state.proficiency(base, ProficiencyTarget::Perception).rank >= *rank
            }
            ANY_SKILL => data.skills.iter().any(|s| state.skill_rank(&s.id) >= *rank),
            ANY_LORE => state.build.lores.iter().any(|l| l.rank >= *rank),
            other => match other.strip_prefix(crate::build::LORE) {
                Some(lore) => state
                    .build
                    .lores
                    .iter()
                    .any(|l| l.name.eq_ignore_ascii_case(lore) && l.rank >= *rank),
                None => state.skill_rank(other) >= *rank,
            },
        },
        Prerequisite::Has { id, name } => {
            let feature = || {
                class.is_some_and(|c| {
                    c.features.iter().any(|f| f.name == *name)
                        || c.advancement
                            .iter()
                            .filter(|a| a.level <= state.level() as u32)
                            .any(|a| a.features.iter().any(|f| f.id == *id))
                })
            };
            if id == SPELLCASTING {
                class.is_some_and(|c| c.spellcasting.is_some())
            } else {
                state.heritage.as_ref() == Some(id)
                    || state.build.held.iter().any(|h| h.id == *id)
                    || feature()
            }
        }
        Prerequisite::Sense { sense } => state
            .ancestry
            .as_ref()
            .and_then(|a| data.ancestry(a))
            .is_some_and(|a| a.senses_with_effects(state).contains(sense)),
        Prerequisite::AskTable { .. } => return None,
        Prerequisite::AnyOf { of } => {
            let judged: Vec<Option<bool>> = of.iter().map(|p| meets(data, p, state)).collect();
            if judged.contains(&Some(true)) {
                true
            } else if judged.contains(&None) {
                return None;
            } else {
                false
            }
        }
    })
}

/// What the app cannot judge about a prerequisite, if anything.
pub fn unjudged(data: &RulesData, p: &Prerequisite, state: &Pf2eState) -> Option<String> {
    meets(data, p, state)
        .is_none()
        .then(|| prereq_description(data, p))
}

/// Why the first unmet prerequisite rules an option out. Judged when a
/// choice is offered and reported when it later stops holding; replaying
/// a saved build never asks.
pub fn prereq_unavailable(
    data: &RulesData,
    prereqs: &[Prerequisite],
    state: &Pf2eState,
) -> Option<String> {
    prereqs
        .iter()
        .find(|p| meets(data, p, state) == Some(false))
        .map(|p| format!("requires {}", prereq_description(data, p)))
}

// ---- Player-named Lore skills ----

/// Normalize the player-typed Lore subject into the sheet's "<Typed> Lore"
/// form: trims, strips one trailing "Lore" word (any ASCII case) so typing
/// "Steppe Lore" doesn't render "Steppe Lore Lore", and rejects an empty
/// subject.
pub fn lore_name_from_text(text: &str) -> Result<String, ApplyError> {
    let t = text.trim();
    let bytes = t.as_bytes();
    let t = if bytes.len() > 5 && bytes[bytes.len() - 5..].eq_ignore_ascii_case(b" lore") {
        t[..t.len() - 5].trim_end()
    } else {
        t
    };
    if t.is_empty() || t.eq_ignore_ascii_case("lore") {
        return Err(ApplyError::new("name the Lore's subject (e.g. \"Steppe\")"));
    }
    Ok(format!("{t} Lore"))
}

// ---- Language options ----

/// Option ID for a language name ("Sylvan" → "lang.sylvan"). Languages are
/// plain names on ancestry records, not records of their own, so the slot
/// derives stable option IDs from the names.
pub fn lang_option_id(name: &str) -> String {
    format!("lang.{}", name.trim().to_lowercase().replace(' ', "-"))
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

/// Too few or too many picks in a slot a level earned.
pub fn count_entries(
    slot: &str,
    step: &str,
    noun: &str,
    picked: usize,
    earned: usize,
    because: impl Fn() -> String,
) -> Vec<ChecklistEntry> {
    let rule = format!("Extra {noun}s");
    if picked < earned {
        let message = format!("{} {noun} choice(s) left", earned - picked);
        vec![incomplete(
            slot,
            step,
            &rule,
            &message,
            &format!("from {}", because()),
        )]
    } else if picked > earned {
        let message = format!("{picked} {noun}s chosen but only {earned} earned at this level");
        vec![illegal(slot, step, &rule, &message, "from this level")]
    } else {
        vec![]
    }
}

/// Render-ready display name for any record or attribute option ID.
pub fn display_name(data: &RulesData, id: &OptionId) -> String {
    let s = id.as_str();
    if let Some(attr) = Attribute::from_option_id(id) {
        return attr.name().to_string();
    }
    if let Some(target) = ProficiencyTarget::from_option_id(s) {
        return capitalize(target.name());
    }
    for prefix in [crate::build::GROUP, crate::build::PICK, crate::build::LORE] {
        if let Some(name) = s.strip_prefix(prefix) {
            return name.to_string();
        }
    }
    if s.starts_with("lang.") {
        // Language options carry name-derived IDs; recover the display
        // name from the ancestry language lists.
        for a in &data.ancestries {
            for lang in a.languages.iter().chain(a.additional_languages.iter()) {
                if lang_option_id(lang) == s {
                    return lang.clone();
                }
            }
        }
        return s.trim_start_matches("lang.").to_string();
    }
    data.ancestry(s)
        .map(|r| r.name.clone())
        .or_else(|| data.spell(s).map(|r| r.name.clone()))
        .or_else(|| data.thesis(s).map(|r| r.name.clone()))
        .or_else(|| data.school(s).map(|r| r.name.clone()))
        .or_else(|| data.heritage(s).map(|r| r.name.clone()))
        .or_else(|| data.ancestry_feat(s).map(|r| r.name.clone()))
        .or_else(|| data.background(s).map(|r| r.name.clone()))
        .or_else(|| data.class(s).map(|r| r.name.clone()))
        .or_else(|| data.class_feat(s).map(|r| r.name.clone()))
        .or_else(|| data.general_feat(s).map(|r| r.name.clone()))
        .or_else(|| data.skill(s).map(|r| r.name.clone()))
        .or_else(|| data.kit(s).map(|r| r.name.clone()))
        .or_else(|| {
            data.kit("kit.fighter").and_then(|k| {
                k.options
                    .iter()
                    .find(|o| o.id == s)
                    .map(|o| format!("{} — {}", k.name, o.name))
            })
        })
        .unwrap_or_else(|| item_name(s, data))
}

/// A describe closure for slots whose selections are option IDs or text.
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
        // PF2e registers no roll slot; the arm exists for the type.
        Selection::Rolled(sets) => format!("{} rolled set(s)", sets.len()),
    }
}

/// Attribute options for boost slots.
pub fn attribute_options(
    exclude_note: impl Fn(Attribute) -> Option<String>,
) -> Vec<types::OptionView> {
    ALL_ATTRIBUTES
        .into_iter()
        .map(|attr| {
            let note = exclude_note(attr);
            types::OptionView {
                id: attr.option_id(),
                label: attr.name().to_string(),
                summary: String::new(),
                details: vec![],
                available: note.is_none(),
                unavailable_reason: note,
                group: None,
                badge: None,
            }
        })
        .collect()
}

// ---- Slot and step identifiers ----
// Single-sourced here so kind modules can wire dependents without
// referencing each other (kinds -> mechanics -> engine-core).

pub const STEP_CONCEPT: &str = "concept";
pub const STEP_ANCESTRY: &str = "ancestry";
pub const STEP_BACKGROUND: &str = "background";
pub const STEP_CLASS: &str = "class";
pub const STEP_BOOSTS: &str = "boosts";
pub const STEP_EQUIPMENT: &str = "equipment";
pub const STEP_DETAILS: &str = "details";

pub const SLOT_CONCEPT: &str = "pf2e.concept";
pub const SLOT_ANCESTRY: &str = "pf2e.ancestry";
pub const SLOT_HERITAGE: &str = "pf2e.ancestry.heritage";
pub const SLOT_ANCESTRY_FEAT: &str = "pf2e.ancestry.feat";
pub const SLOT_ANCESTRY_FREE_BOOSTS: &str = "pf2e.boosts.ancestry-free";
pub const SLOT_ANCESTRY_LANGUAGES: &str = "pf2e.ancestry.languages";
pub const SLOT_BACKGROUND: &str = "pf2e.background";
pub const SLOT_BACKGROUND_SKILL: &str = "pf2e.background.skill";
pub const SLOT_BACKGROUND_LORE: &str = "pf2e.background.lore";
pub const SLOT_BACKGROUND_BOOST_CHOICE: &str = "pf2e.boosts.background-choice";
pub const SLOT_BACKGROUND_BOOST_FREE: &str = "pf2e.boosts.background-free";
pub const SLOT_CLASS: &str = "pf2e.class";
pub const SLOT_KEY_ATTRIBUTE: &str = "pf2e.class.key-attribute";
pub const SLOT_CLASS_FEAT: &str = "pf2e.class.feat";
pub const SLOT_CLASS_SKILL: &str = "pf2e.skills.class-choice";
pub const SLOT_TRAINED_SKILLS: &str = "pf2e.skills.trained";
pub const SLOT_HERITAGE_SKILLS: &str = "pf2e.skills.heritage-choice";
pub const SLOT_FEAT_SKILLS: &str = "pf2e.skills.feat-choice";
pub const SLOT_FEAT_LORE: &str = "pf2e.skills.feat-lore";
pub const SLOT_PROFICIENCY_CHOICE: &str = "pf2e.feats.proficiency-choice";
pub const SLOT_HERITAGE_GENERAL_FEAT: &str = "pf2e.feats.general.heritage";
pub const SLOT_FEAT_GENERAL_FEAT: &str = "pf2e.feats.general.ancestry-feat";
pub const SLOT_NATURAL_AMBITION: &str = "pf2e.feats.class.natural-ambition";
pub const SLOT_FREE_BOOSTS: &str = "pf2e.boosts.free";
pub const SLOT_KIT: &str = "pf2e.equipment.kit";
pub const SLOT_EXTRA_ITEMS: &str = "pf2e.equipment.extra";
pub const SLOT_NAME: &str = "pf2e.details.name";
pub const SLOT_DESCRIPTION: &str = "pf2e.details.description";
pub const SLOT_THESIS: &str = "pf2e.class.thesis";
pub const SLOT_SCHOOL: &str = "pf2e.class.school";
pub const SLOT_SPELLBOOK_CANTRIPS: &str = "pf2e.class.spellbook.cantrips";
pub const SLOT_SPELLBOOK_RANK1: &str = "pf2e.class.spellbook.rank1";

// ---- Level-up identifiers (level 2 and up) ----
// Every level's slots are distinct registrations; the IDs are minted from
// the level so kind modules and the server agree without literals.

/// The step that holds a level's advance decision — never live, so the
/// advance is appendable by the start-level route but never rendered.
pub fn step_level_advance(level: u32) -> String {
    format!("level-{level}-advance")
}
/// Choices earlier levels should have asked for and did not.
pub const STEP_UNFINISHED: &str = "unfinished";
/// The rendered step for a pending level's choices.
pub fn step_level(level: u32) -> String {
    format!("level-{level}")
}
pub fn slot_level_advance(level: u32) -> String {
    format!("pf2e.level.{level}.advance")
}
pub fn slot_level_class_feat(level: u32) -> String {
    format!("pf2e.level.{level}.class-feat")
}
pub fn slot_level_skill_feat(level: u32) -> String {
    format!("pf2e.level.{level}.skill-feat")
}
pub fn slot_level_general_feat(level: u32) -> String {
    format!("pf2e.level.{level}.general-feat")
}
pub fn slot_level_ancestry_feat(level: u32) -> String {
    format!("pf2e.level.{level}.ancestry-feat")
}
/// The holder of the further choices a level's class features ask for.
pub fn slot_level_features(level: u32) -> String {
    format!("pf2e.level.{level}.features")
}
pub fn slot_level_boosts(level: u32) -> String {
    format!("pf2e.level.{level}.boosts")
}
/// Skill picks a level earns through Intelligence or a redundant grant.
pub fn slot_level_skills(level: u32) -> String {
    format!("pf2e.level.{level}.skills")
}
pub fn slot_level_languages(level: u32) -> String {
    format!("pf2e.level.{level}.languages")
}
pub fn slot_level_skill_increase(level: u32) -> String {
    format!("pf2e.level.{level}.skill-increase")
}
pub fn slot_level_spellbook(level: u32) -> String {
    format!("pf2e.level.{level}.spellbook")
}
/// The level an advance slot ID advances to, if the ID is one.
pub fn advance_level_of(slot: &str) -> Option<u32> {
    slot.strip_prefix("pf2e.level.")?
        .strip_suffix(".advance")?
        .parse()
        .ok()
}

/// Every slot ID a suggested build may name: the creation slots and the
/// slots each level opens. The further choices feats ask for are not
/// among them; a suggested build picks feats that need none.
pub fn known_slot_ids(data: &RulesData) -> Vec<String> {
    let mut ids: Vec<String> = creation_slot_ids().iter().map(|s| s.to_string()).collect();
    for level in 2..=data.max_advancement_level() {
        ids.push(slot_level_advance(level));
        for (_, slot) in crate::build::FEAT_SLOTS {
            ids.push(slot(level));
        }
        ids.push(slot_level_skill_increase(level));
        ids.push(slot_level_boosts(level));
        ids.push(slot_level_spellbook(level));
    }
    ids
}

fn creation_slot_ids() -> &'static [&'static str] {
    &[
        SLOT_CONCEPT,
        SLOT_ANCESTRY,
        SLOT_HERITAGE,
        SLOT_ANCESTRY_FEAT,
        SLOT_ANCESTRY_FREE_BOOSTS,
        SLOT_ANCESTRY_LANGUAGES,
        SLOT_BACKGROUND,
        SLOT_BACKGROUND_SKILL,
        SLOT_BACKGROUND_LORE,
        SLOT_BACKGROUND_BOOST_CHOICE,
        SLOT_BACKGROUND_BOOST_FREE,
        SLOT_CLASS,
        SLOT_KEY_ATTRIBUTE,
        SLOT_CLASS_FEAT,
        SLOT_CLASS_SKILL,
        SLOT_TRAINED_SKILLS,
        SLOT_HERITAGE_SKILLS,
        SLOT_FEAT_SKILLS,
        SLOT_FEAT_LORE,
        SLOT_PROFICIENCY_CHOICE,
        SLOT_HERITAGE_GENERAL_FEAT,
        SLOT_FEAT_GENERAL_FEAT,
        SLOT_NATURAL_AMBITION,
        SLOT_FREE_BOOSTS,
        SLOT_KIT,
        SLOT_EXTRA_ITEMS,
        SLOT_NAME,
        SLOT_DESCRIPTION,
        SLOT_THESIS,
        SLOT_SCHOOL,
        SLOT_SPELLBOOK_CANTRIPS,
        SLOT_SPELLBOOK_RANK1,
    ]
}

pub fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}
