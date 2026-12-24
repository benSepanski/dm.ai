//! Rules-data records: parsed from the versioned JSON files, passed in as
//! strings (this crate never touches a filesystem). Every record carries a
//! stable ID and per-record license metadata.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::mechanics::{Attribute, Proficiency};

#[derive(Debug, Clone, Deserialize)]
pub struct SourceRef {
    pub book: String,
    pub page: u32,
    pub url: String,
    pub license: String,
    pub attribution: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub version: String,
    pub system: String,
    pub description: String,
    /// Prior shipped data versions this one supersedes, oldest first. Every
    /// entry must have its ID set recorded in rules-data/shipped-versions.json
    /// (lint-enforced); the server treats these as "older known" versions.
    #[serde(default)]
    pub supersedes: Vec<String>,
    pub license_notice: LicenseNotice,
}

#[derive(Debug, Clone, Deserialize)]
pub struct LicenseNotice {
    pub orc_notice: String,
    pub attribution: String,
    pub reserved: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AncestryRecord {
    pub id: String,
    pub name: String,
    pub hp: u32,
    pub size: String,
    pub speed: i32,
    pub boosts: Vec<Attribute>,
    pub free_boosts: u32,
    pub flaws: Vec<Attribute>,
    pub languages: Vec<String>,
    /// Languages a character of this ancestry may pick as bonus languages
    /// (the "additional languages" list under each Player Core ancestry).
    /// The chooser slot grants max(0, Int modifier) + bonus-language effects
    /// picks from this list; an empty list means no chooser exists for the
    /// ancestry. Entries must not repeat `languages` (integrity-checked).
    #[serde(default)]
    pub additional_languages: Vec<String>,
    pub traits: Vec<String>,
    pub senses: Vec<String>,
    pub specials: Vec<SpecialAbility>,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SpecialAbility {
    pub name: String,
    pub text: String,
}

/// Feat catalog keys — the namespace shared by `AncestryFeatRecord.ancestry`
/// and `HeritageRecord.feat_ancestries`. Convention (integrity-enforced):
/// a key is either a full ancestry record ID (`"ancestry.elf"`, exactly as
/// base ancestry feats already use) or a versatile heritage's *short key* —
/// the last dot-segment of the heritage's record ID
/// (`"heritage.versatile.aiuvarin"` → `"aiuvarin"`). Versatile-heritage
/// feats set `ancestry` to that short key; a versatile heritage lists in
/// `feat_ancestries` its own short key plus any full ancestry IDs whose
/// feat catalogs it opens (e.g. Aiuvarin → `["aiuvarin", "ancestry.elf"]`).
#[derive(Debug, Clone, Deserialize)]
pub struct HeritageRecord {
    pub id: String,
    /// The ancestry this heritage belongs to, or `null` for a versatile
    /// heritage — selectable at the heritage step under *any* ancestry.
    /// Data files write `"ancestry": null` explicitly for readability.
    #[serde(default)]
    pub ancestry: Option<String>,
    pub name: String,
    pub text: String,
    /// Extra ancestry-feat catalog keys unioned into the ancestry-feat
    /// options while this heritage is chosen (see the catalog-key
    /// convention above). The base ancestry's own feats are always in the
    /// union and need not be listed.
    #[serde(default)]
    pub feat_ancestries: Vec<String>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    pub source: SourceRef,
}

impl HeritageRecord {
    /// Versatile heritages are the ones unbound from an ancestry.
    pub fn is_versatile(&self) -> bool {
        self.ancestry.is_none()
    }
    /// The short key versatile-heritage feats use as their catalog key:
    /// the last dot-segment of the heritage's record ID.
    pub fn short_key(&self) -> &str {
        self.id.rsplit('.').next().unwrap_or(&self.id)
    }
}

/// A value that changes at set character levels: the entry at or below the
/// level applies. Written as one value, or as `{"1": .., "17": ..}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByLevel<T>(BTreeMap<u32, T>);

impl<T: Copy> ByLevel<T> {
    pub fn at(&self, level: u32) -> Option<T> {
        self.0.range(..=level).next_back().map(|(_, v)| *v)
    }
    /// What changes exactly at this level.
    pub fn step(&self, level: u32) -> Option<T> {
        self.0.get(&level).copied()
    }
    /// The first later level at which the value changes.
    pub fn next_step(&self, level: u32) -> Option<u32> {
        self.0.range(level + 1..).next().map(|(l, _)| *l)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for ByLevel<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Either<T> {
            One(T),
            // An untagged enum hands map keys over as text.
            Steps(BTreeMap<String, T>),
        }
        match Either::deserialize(d)? {
            Either::One(v) => Ok(ByLevel(BTreeMap::from([(0, v)]))),
            Either::Steps(m) if m.is_empty() => Err(serde::de::Error::custom("no level is listed")),
            Either::Steps(m) => m
                .into_iter()
                .map(|(level, v)| Ok((level.parse().map_err(serde::de::Error::custom)?, v)))
                .collect::<Result<_, _>>()
                .map(ByLevel),
        }
    }
}

/// Something a feat requires. All of a feat's prerequisites must hold. A
/// closed list: an unknown kind does not parse, so none can be ignored.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Prerequisite {
    /// An attribute modifier of at least `value`.
    Attribute {
        attribute: Attribute,
        value: i32,
    },
    /// A proficiency rank in a skill ID, "perception", "any-skill",
    /// "any-lore" or a Lore by name ("lore:Cooking Lore").
    Rank {
        of: String,
        rank: Proficiency,
    },
    /// A feat, class feature or heritage ID the build holds, or
    /// "spellcasting". `name` is how the requirement reads.
    Has {
        id: String,
        name: String,
    },
    Sense {
        sense: String,
    },
    /// Something the app cannot judge: never blocks, always marked.
    AskTable {
        text: String,
    },
    AnyOf {
        of: Vec<Prerequisite>,
    },
}

#[derive(Debug, Clone, Deserialize)]
pub struct AncestryFeatRecord {
    pub id: String,
    /// Feat catalog key: a full ancestry ID, or a versatile heritage's
    /// short key (see the convention on [`HeritageRecord`]).
    pub ancestry: String,
    pub level: u32,
    pub name: String,
    #[serde(default)]
    pub prerequisites: Vec<Prerequisite>,
    pub text: String,
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// Can only be taken at 1st level.
    #[serde(default)]
    pub first_level_only: bool,
    /// Can be taken more than once, with a different choice each time.
    #[serde(default)]
    pub repeatable: bool,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct BackgroundRecord {
    pub id: String,
    pub name: String,
    pub text: String,
    pub boost_choice: Vec<Attribute>,
    /// The fixed trained-skill grant. May be empty ("") when the
    /// background trains a chosen skill instead (`skill_choice`).
    pub skill: String,
    /// When non-empty, the background opens a sub-choice slot
    /// ("pf2e.background.skill") to pick exactly one of these skill IDs;
    /// the pick feeds the same collision/replacement machinery as the
    /// fixed grant. A background must have `skill` or `skill_choice`.
    #[serde(default)]
    pub skill_choice: Vec<String>,
    /// The fixed Lore grant. Empty when `lore_player_named` is true.
    pub lore: String,
    /// When true, the background opens a text slot
    /// ("pf2e.background.lore") where the player names the Lore; it lands
    /// trained on the sheet as "<Typed> Lore".
    #[serde(default)]
    pub lore_player_named: bool,
    /// The fixed skill-feat grant, as a general-feat ID (e.g.
    /// "feat.skill.battle-medicine"; integrity-checked to resolve in
    /// `general_feats`). May be empty when the feat follows the skill
    /// sub-choice (`skill_feat_by_choice`). The sheet renders the
    /// referenced feat record's name unless `skill_feat_display`
    /// overrides it.
    pub skill_feat: String,
    /// Display override for a parameterized fixed grant (Nomad's
    /// "Assurance (Survival)"): rendered instead of the referenced feat
    /// record's name. Empty means no override; only meaningful alongside
    /// a non-empty `skill_feat` (integrity-checked).
    #[serde(default)]
    pub skill_feat_display: String,
    /// Choice-dependent skill feat: skill ID (must appear in
    /// `skill_choice`) → general-feat ID (integrity-checked to resolve in
    /// `general_feats`). When non-empty, the sheet's background
    /// skill-feat entry follows the chosen skill.
    #[serde(default)]
    pub skill_feat_by_choice: std::collections::BTreeMap<String, String>,
    /// Display overrides for parameterized choice-dependent grants
    /// (Scholar's "Assurance (Arcana)"): skill ID → rendered label. Keys
    /// must be a subset of `skill_feat_by_choice` keys
    /// (integrity-checked); a missing key renders the referenced feat
    /// record's name.
    #[serde(default)]
    pub skill_feat_display_by_choice: std::collections::BTreeMap<String, String>,
    pub source: SourceRef,
}

impl BackgroundRecord {
    /// The rendered label of the fixed skill-feat grant: the display
    /// override when present, else the referenced feat record's name.
    /// None when there is no fixed grant (`skill_feat` empty) or the ID
    /// dangles (shipped data cannot dangle — integrity rejects it).
    pub fn skill_feat_label(&self, data: &RulesData) -> Option<String> {
        if self.skill_feat.is_empty() {
            return None;
        }
        if !self.skill_feat_display.is_empty() {
            return Some(self.skill_feat_display.clone());
        }
        data.general_feat(&self.skill_feat).map(|f| f.name.clone())
    }

    /// The rendered label of the choice-dependent skill-feat grant under
    /// the chosen `skill`, with the same override-then-name fallback.
    pub fn skill_feat_label_for_choice(&self, data: &RulesData, skill: &str) -> Option<String> {
        if let Some(display) = self.skill_feat_display_by_choice.get(skill) {
            return Some(display.clone());
        }
        let id = self.skill_feat_by_choice.get(skill)?;
        data.general_feat(id).map(|f| f.name.clone())
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClassRecord {
    pub id: String,
    pub name: String,
    pub text: String,
    pub key_attribute_choice: Vec<Attribute>,
    pub hp_per_level: u32,
    pub proficiencies: ClassProficiencies,
    pub class_skill_choice: Vec<String>,
    pub additional_skills_base: u32,
    pub features: Vec<SpecialAbility>,
    /// Whether the class grants a level-1 class feat (Fighter yes, Wizard
    /// no — the advancement table states it discretely). Defaults true.
    #[serde(default = "default_true")]
    pub level1_class_feat: bool,
    /// Prepared spellcasting, when the class has it (the Wizard). Absent
    /// for non-casters; counts and proficiencies are transcription from
    /// the class's printed spellcasting entry.
    #[serde(default)]
    pub spellcasting: Option<SpellcastingDef>,
    /// True while the class deliberately ships without a suggested build
    /// (the Wizard until `wizard-content` adds its quick build); integrity
    /// then allows the absent block instead of failing.
    #[serde(default)]
    pub quick_build_deferred: bool,
    /// The app-authored suggested build the quick-build planner interprets
    /// directly (no per-slot suggest hook). Integrity requires every
    /// shipped class to carry one. See [`SuggestedBuild`].
    #[serde(default)]
    pub suggested_build: Option<SuggestedBuild>,
    /// The class's advancement table past level 1: per level, the fixed
    /// features gained (records with IDs, so a feature name never lives in
    /// source) and the choices it opens. The highest level listed is the
    /// class's shipped cap.
    #[serde(default)]
    pub advancement: Vec<AdvancementLevel>,
    /// The highest rank a skill increase can reach, by level.
    pub skill_increase_limit: ByLevel<Proficiency>,
    pub source: SourceRef,
}

/// One level of a class's advancement table (level 2 and up).
#[derive(Debug, Clone, Deserialize)]
pub struct AdvancementLevel {
    pub level: u32,
    #[serde(default)]
    pub choices: Vec<LevelChoice>,
    #[serde(default)]
    pub features: Vec<ClassFeature>,
}

/// A choice a level can open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LevelChoice {
    AttributeBoosts,
    SkillIncrease,
    AncestryFeat,
    ClassFeat,
    SkillFeat,
    GeneralFeat,
}

impl LevelChoice {
    pub fn label(self) -> &'static str {
        match self {
            LevelChoice::AttributeBoosts => "attribute boosts",
            LevelChoice::SkillIncrease => "skill increase",
            LevelChoice::AncestryFeat => "ancestry feat",
            LevelChoice::ClassFeat => "class feat",
            LevelChoice::SkillFeat => "skill feat",
            LevelChoice::GeneralFeat => "general feat",
        }
    }
}

/// A feat from any catalog, as eligibility and its card read it.
#[derive(Clone, Copy)]
pub struct FeatRef<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub level: u32,
    pub text: &'a str,
    pub actions: Option<&'a str>,
    pub requirements: Option<&'a str>,
    pub prerequisites: &'a [Prerequisite],
    pub effects: &'a [Effect],
    pub repeatable: bool,
    pub first_level_only: bool,
    pub kind: FeatKind<'a>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FeatKind<'a> {
    /// Feats of one class.
    Class(&'a str),
    /// Feats of one ancestry or versatile heritage.
    Ancestry(&'a str),
    General,
    Skill,
}

impl ClassFeatRecord {
    fn view(&self) -> FeatRef<'_> {
        FeatRef {
            id: &self.id,
            name: &self.name,
            level: self.level,
            text: &self.text,
            actions: Some(&self.actions),
            requirements: self.requirements.as_deref(),
            prerequisites: &self.prerequisites,
            effects: &self.effects,
            repeatable: false,
            first_level_only: false,
            kind: FeatKind::Class(&self.class),
        }
    }
}
impl AncestryFeatRecord {
    fn view(&self) -> FeatRef<'_> {
        FeatRef {
            id: &self.id,
            name: &self.name,
            level: self.level,
            text: &self.text,
            actions: None,
            requirements: None,
            prerequisites: &self.prerequisites,
            effects: &self.effects,
            repeatable: self.repeatable,
            first_level_only: self.first_level_only,
            kind: FeatKind::Ancestry(&self.ancestry),
        }
    }
}
impl GeneralFeatRecord {
    fn view(&self) -> FeatRef<'_> {
        FeatRef {
            id: &self.id,
            name: &self.name,
            level: self.level,
            text: &self.text,
            actions: None,
            requirements: None,
            prerequisites: &self.prerequisites,
            effects: &self.effects,
            repeatable: self.repeatable,
            first_level_only: false,
            // The catalog's ID convention tells skill feats apart.
            kind: if self.id.starts_with("feat.skill.") {
                FeatKind::Skill
            } else {
                FeatKind::General
            },
        }
    }
}

/// A fixed class feature gained at a level: a record with an ID (the
/// class-isolation scan keeps its name out of source), its printed text,
/// and any mechanical effects it carries (Bravery's Will → expert).
#[derive(Debug, Clone, Deserialize)]
pub struct ClassFeature {
    pub id: String,
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub effects: Vec<Effect>,
}

impl ClassRecord {
    /// The highest level this class's advancement table defines — the
    /// shipped cap (1 when the table is empty).
    pub fn level_cap(&self) -> u32 {
        self.advancement.iter().map(|a| a.level).max().unwrap_or(1)
    }

    pub fn advancement_at(&self, level: u32) -> Option<&AdvancementLevel> {
        self.advancement.iter().find(|a| a.level == level)
    }
}

/// The suggested-build block: dm.ai-curated choices (spec req 7 **[call]**
/// — PF2e publishes only the class kit and key attribute as quick-build
/// anchors, so everything else here is app-authored content, never
/// presented as Paizo-published). One entry per slot the build fills.
///
/// Design rule for authoring: prefer options that open no chooser chains;
/// when a chosen option does open a sub-slot (Skilled Human's skill
/// chooser), the block MUST carry a candidates entry for that sub-slot so
/// the expansion stays deterministic and complete. A slot the block cannot
/// parameterize simply stays open on the checklist.
#[derive(Debug, Clone, Deserialize)]
pub struct SuggestedBuild {
    /// One-line intent note for hand-inspection; not rendered.
    #[serde(default)]
    pub description: String,
    pub entries: Vec<SuggestedBuildEntry>,
}

/// One slot's suggestion: ordered candidate option IDs (the planner takes
/// the first legal one, or the first legal N for a state-dependent
/// multi-pick — author the list longer than needed), or free text for a
/// text slot. Exactly one of the two forms (integrity-checked); an empty
/// candidates list is legal (a multi slot whose count may be zero, or a
/// deliberately-empty list slot).
#[derive(Debug, Clone, Deserialize)]
pub struct SuggestedBuildEntry {
    pub slot: String,
    #[serde(default)]
    pub candidates: Vec<String>,
    #[serde(default)]
    pub text: Option<String>,
}

/// A prepared-caster class's spellcasting shape, as the printed class entry
/// states it: tradition, prepared counts, spellbook size, and the school
/// extra slot. Transcription, never invention.
#[derive(Debug, Clone, Deserialize)]
pub struct SpellcastingDef {
    /// "arcane" (the only shipped tradition this slice).
    pub tradition: String,
    pub attack_proficiency: String,
    pub dc_proficiency: String,
    /// Cantrips prepared each day.
    pub cantrips_prepared: u32,
    /// Rank-1 spell slots (before the school's extra slot).
    pub rank1_slots: u32,
    /// Spellbook contents at level 1: freely chosen cantrips and rank-1
    /// spells, plus rank-1 spells added from the school's curriculum.
    pub spellbook_cantrips: u32,
    pub spellbook_rank1: u32,
    pub spellbook_curriculum_rank1: u32,
    /// Spell slots per rank by character level (index 0 = rank 1), as the
    /// printed spells-per-day table states them: `{"2": [3], "3": [3, 2]}`.
    /// Level 1 falls back to `rank1_slots` when absent.
    #[serde(default)]
    pub slots_by_level: std::collections::BTreeMap<u32, Vec<u32>>,
    /// Spells added to the spellbook at each level past the first (the
    /// printed "two spells per level" rule). Defaults to 2.
    #[serde(default = "default_spells_per_level")]
    pub spells_per_level: u32,
    /// Whether the arcane school grants the extra curriculum-only
    /// preparations (one cantrip, one spell of each castable rank — the
    /// printed wizard-spellcasting rule).
    pub school_extra_slot: bool,
}

/// One printed heightening entry on a spell. Exactly the two printed
/// shapes — "Heightened (+N)" and "Heightened (Nth)" — and nothing more
/// (architecture: the schema admits no other variants).
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HeighteningEntry {
    /// "Heightened (+step)": applies per `step` ranks above the base.
    PerRank { step: u32, text: String },
    /// "Heightened (rank)": applies at exactly that rank.
    Fixed { rank: u32, text: String },
}

#[derive(Debug, Clone, Deserialize)]
pub struct SpellRecord {
    pub id: String,
    pub name: String,
    /// 0 = cantrip.
    pub rank: u32,
    /// Focus spells never appear in spellbook catalogs; they are granted
    /// (by a school) and cast from the focus pool.
    #[serde(default)]
    pub focus: bool,
    pub traditions: Vec<String>,
    pub traits: Vec<String>,
    /// Action cost as printed: "1", "2", "3", "1 to 3", "reaction", "free".
    pub actions: String,
    /// The defense the spell targets, as printed: "AC" for attack-roll
    /// spells, "basic Reflex" and kin for saves; absent when none.
    #[serde(default)]
    pub defense: Option<String>,
    #[serde(default)]
    pub range: Option<String>,
    #[serde(default)]
    pub area: Option<String>,
    #[serde(default)]
    pub targets: Option<String>,
    #[serde(default)]
    pub duration: Option<String>,
    pub text: String,
    #[serde(default)]
    pub heightening: Vec<HeighteningEntry>,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ThesisRecord {
    pub id: String,
    pub name: String,
    pub text: String,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SchoolRecord {
    pub id: String,
    pub name: String,
    pub text: String,
    /// Curriculum spell IDs by rank, as the school's printed list states.
    pub curriculum_cantrips: Vec<String>,
    pub curriculum_rank1: Vec<String>,
    /// The school's granted focus spell (a `focus: true` spell record).
    pub focus_spell: String,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SpellsFile {
    pub spells: Vec<SpellRecord>,
    pub theses: Vec<ThesisRecord>,
    pub schools: Vec<SchoolRecord>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClassProficiencies {
    pub perception: String,
    pub fortitude: String,
    pub reflex: String,
    pub will: String,
    pub simple_weapons: String,
    pub martial_weapons: String,
    pub advanced_weapons: String,
    pub unarmed_attacks: String,
    pub armor: String,
    pub unarmored_defense: String,
    pub class_dc: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClassFeatRecord {
    pub id: String,
    pub class: String,
    pub level: u32,
    pub name: String,
    pub actions: String,
    #[serde(default)]
    pub prerequisites: Vec<Prerequisite>,
    pub requirements: Option<String>,
    pub text: String,
    #[serde(default)]
    pub effects: Vec<Effect>,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GeneralFeatRecord {
    pub id: String,
    pub level: u32,
    pub name: String,
    #[serde(default)]
    pub prerequisites: Vec<Prerequisite>,
    pub text: String,
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// Can be taken more than once, with a different choice each time.
    #[serde(default)]
    pub repeatable: bool,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SkillRecord {
    pub id: String,
    pub name: String,
    pub attribute: Attribute,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EquipmentFile {
    pub weapons: Vec<WeaponRecord>,
    pub armor: Vec<ArmorRecord>,
    pub shields: Vec<ShieldRecord>,
    pub gear: Vec<GearRecord>,
    pub kits: Vec<KitRecord>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WeaponRecord {
    pub id: String,
    pub name: String,
    pub price_cp: u32,
    pub damage: Option<String>,
    pub bulk: String,
    pub hands: Option<String>,
    pub group: String,
    pub category: String,
    pub range: Option<String>,
    pub traits: Vec<String>,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ArmorRecord {
    pub id: String,
    pub name: String,
    pub price_cp: u32,
    pub ac_bonus: i32,
    pub dex_cap: i32,
    pub check_penalty: i32,
    pub speed_penalty: i32,
    pub str_req: i32,
    pub bulk: String,
    pub group: String,
    pub category: String,
    pub traits: Vec<String>,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ShieldRecord {
    pub id: String,
    pub name: String,
    pub price_cp: u32,
    pub ac_bonus: i32,
    pub speed_penalty: i32,
    pub bulk: String,
    pub hardness: u32,
    pub hp: u32,
    pub bt: u32,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GearRecord {
    pub id: String,
    pub name: String,
    pub price_cp: u32,
    pub bulk: String,
    pub text: String,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct KitRecord {
    pub id: String,
    pub name: String,
    pub class: String,
    pub price_cp: u32,
    pub contents: Vec<String>,
    pub options: Vec<KitOption>,
    pub source: SourceRef,
}

#[derive(Debug, Clone, Deserialize)]
pub struct KitOption {
    pub id: String,
    pub name: String,
    pub price_cp: u32,
    pub items: Vec<String>,
}

/// Mechanical effects a record can carry. Content stays data; the ruleset
/// interprets these few effect kinds.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    /// Heritage overrides the ancestry HP contribution (Unbreakable Goblin).
    AncestryHpOverride { value: u32 },
    /// Extra max HP per level (Toughness).
    HpPerLevel { value: u32 },
    /// Flat Speed increase (Nimble Elf, Fleet).
    SpeedBonus { value: i32 },
    /// Ignore armor's Speed reduction (Unburdened Iron).
    IgnoreArmorSpeedPenalty,
    /// Raises both Bulk limits, encumbered and maximum (Hefty Hauler).
    BulkLimit { value: i32 },
    /// Gain a sense (Cavern Elf darkvision), in place of a lesser one when
    /// `replaces` names it (Defy the Darkness).
    Sense {
        value: String,
        #[serde(default)]
        replaces: Option<String>,
    },
    /// Every time this feat is taken it teaches more languages (Nomadic
    /// Halfling and Multilingual).
    MoreLanguagesFrom { feat: String, count: u32 },
    /// Conditional sense upgrade (the Aiuvarin/Dromaar rule). Semantics:
    /// grants `otherwise` normally; when the base ancestry's own senses
    /// already include `otherwise`, grants `sense` instead; when they
    /// already include `sense`, grants nothing new. E.g. Dromaar's
    /// low-light vision is `{ "type": "sense_upgrade", "sense":
    /// "darkvision", "otherwise": "low-light vision" }`. Only the
    /// ancestry's *base* senses are consulted, never other effects.
    SenseUpgrade { sense: String, otherwise: String },
    /// An unarmed attack (Razortooth Goblin jaws). With `range` set it is
    /// a *ranged* unarmed attack (Seedpod): the attack roll uses Dex and
    /// no attribute is added to damage (it is not a thrown weapon). With
    /// `replaces_fist` it replaces the built-in Fist entry on the sheet
    /// instead of adding a new one (Iron Fists).
    UnarmedAttack {
        name: String,
        damage: String,
        traits: Vec<String>,
        #[serde(default)]
        range: Option<String>,
        #[serde(default)]
        replaces_fist: bool,
    },
    /// Become trained in these specific skills; collisions with existing
    /// training open replacement-skill slots (the PF2e replacement rule).
    GrantSkills {
        skills: Vec<String>,
        source_label: String,
        /// Gained instead of a replacement skill when already trained.
        #[serde(default)]
        or_feat: Option<AppliedFeat>,
    },
    /// Gain a Lore skill, which improves by one rank at each listed level.
    GrantLore {
        name: String,
        #[serde(default)]
        increases_at: Vec<u32>,
    },
    /// Gain a specific feat, whatever its prerequisites.
    GrantFeat {
        feat: String,
        /// What it applies to, when the grant decides that.
        #[serde(default)]
        applies_to: Option<String>,
    },
    /// Become trained in N skills of your choice (opens a chooser slot).
    /// A non-empty `from` restricts the choice to those skill IDs (the
    /// Hold Mark pattern); empty means any skill.
    ChooseSkills {
        count: u32,
        source_label: String,
        #[serde(default)]
        from: Vec<String>,
        /// The rank the skill reaches on its own, by level.
        #[serde(default)]
        rank: Option<ByLevel<Proficiency>>,
    },
    /// Gain a Lore skill the player names, which improves by one rank at
    /// each listed level.
    ChooseLore {
        source_label: String,
        #[serde(default)]
        increases_at: Vec<u32>,
        /// A feat gained with it, applying to that Lore.
        #[serde(default)]
        with_feat: Option<String>,
    },
    /// Choose a feat of up to `max_level`. An empty catalog makes the
    /// carrying option unavailable, with an explanation.
    ChooseFromCatalog {
        catalog: Catalog,
        count: u32,
        #[serde(default = "one")]
        max_level: u32,
        /// When set, only these feats.
        #[serde(default)]
        only: Vec<String>,
    },
    /// Choose a heritage of another ancestry and gain its benefits.
    InheritHeritage { ancestry: String },
    /// Feats of another ancestry join the ancestry-feat catalog.
    AdoptAncestry,
    /// Pick what a feat applies to. The sheet names it beside the feat;
    /// nothing else is calculated.
    Specialize { prompt: String, from: Specialty },
    /// Raise a proficiency to at least this rank. Never lowers one.
    ProficiencyOverride {
        target: ProficiencyTarget,
        rank: ByLevel<Proficiency>,
    },
    /// The player picks which of `targets` a ProficiencyOverride raises.
    ChooseProficiencyOverride {
        targets: Vec<ProficiencyTarget>,
        rank: ByLevel<Proficiency>,
        source_label: String,
    },
    /// Training in the lightest armor category not yet trained.
    ArmorTraining { rank: ByLevel<Proficiency> },
    /// The player picks a weapon group; simple and martial weapons and
    /// unarmed attacks in it reach `rank`, advanced ones `advanced_rank`.
    ChooseWeaponGroup {
        rank: Proficiency,
        advanced_rank: Proficiency,
    },
    /// Extra weapon and unarmed damage by proficiency rank.
    WeaponDamageByRank {
        expert: i32,
        master: i32,
        legendary: i32,
    },
    /// These weapons count as one proficiency category simpler.
    WeaponFamiliarity { weapons: Vec<String> },
    /// Untrained skill checks add the level plus this offset.
    UntrainedSkillBonus { level_plus: ByLevel<i32> },
    /// Another way to move. No `value` means the land Speed.
    Movement {
        mode: String,
        #[serde(default)]
        value: Option<i32>,
        #[serde(default)]
        requires: Option<Prerequisite>,
    },
    /// Learn languages of the player's choice, and one more when a skill
    /// reaches each rank in `more_at`.
    BonusLanguages {
        count: u32,
        #[serde(default)]
        more_at: Option<LanguageGrowth>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Catalog {
    GeneralFeats,
    ClassFeats,
    AncestryFeats,
    /// Only feats of the ancestry this same feat adopted.
    AdoptedAncestryFeats,
    ArcaneCantrips,
    PrimalCantrips,
    WellspringCantrips,
    MulticlassDedications,
    UncommonWeapons,
}

impl Catalog {
    /// How the catalog reads in a sentence, for ones this data version
    /// has nothing in.
    pub fn unshipped(self) -> Option<&'static str> {
        match self {
            Catalog::GeneralFeats
            | Catalog::ClassFeats
            | Catalog::AncestryFeats
            | Catalog::AdoptedAncestryFeats => None,
            Catalog::ArcaneCantrips => Some("arcane cantrips"),
            Catalog::PrimalCantrips => Some("primal cantrips"),
            Catalog::WellspringCantrips => Some("wellspring cantrips"),
            Catalog::MulticlassDedications => Some("multiclass dedications"),
            Catalog::UncommonWeapons => Some("uncommon weapons"),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Specialty {
    /// One of these names.
    OneOf(Vec<String>),
    /// A skill or Lore of at least this rank.
    SkillAt(Proficiency),
    /// One of these skills ("any-lore" for every Lore) at this rank, that
    /// a feat the build holds already applies to.
    SkillWith {
        rank: Proficiency,
        of: Vec<String>,
        feat: String,
    },
}

/// A feat gained with its own choice already made.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppliedFeat {
    pub feat: String,
    pub applies_to: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LanguageGrowth {
    pub skill: String,
    pub ranks: Vec<Proficiency>,
}

/// A proficiency an effect can raise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProficiencyTarget {
    Fortitude,
    Reflex,
    Will,
    Perception,
    ClassDc,
    /// Light, medium and heavy armor.
    Armor,
    UnarmoredDefense,
    SimpleWeapons,
    MartialWeapons,
    AdvancedWeapons,
    UnarmedAttacks,
}

impl ProficiencyTarget {
    pub const ALL: [ProficiencyTarget; 11] = [
        ProficiencyTarget::Fortitude,
        ProficiencyTarget::Reflex,
        ProficiencyTarget::Will,
        ProficiencyTarget::Perception,
        ProficiencyTarget::ClassDc,
        ProficiencyTarget::Armor,
        ProficiencyTarget::UnarmoredDefense,
        ProficiencyTarget::SimpleWeapons,
        ProficiencyTarget::MartialWeapons,
        ProficiencyTarget::AdvancedWeapons,
        ProficiencyTarget::UnarmedAttacks,
    ];
    pub fn name(self) -> &'static str {
        match self {
            ProficiencyTarget::Fortitude => "fortitude",
            ProficiencyTarget::Reflex => "reflex",
            ProficiencyTarget::Will => "will",
            ProficiencyTarget::Perception => "perception",
            ProficiencyTarget::ClassDc => "class DC",
            ProficiencyTarget::Armor => "armor",
            ProficiencyTarget::UnarmoredDefense => "unarmored defense",
            ProficiencyTarget::SimpleWeapons => "simple weapons",
            ProficiencyTarget::MartialWeapons => "martial weapons",
            ProficiencyTarget::AdvancedWeapons => "advanced weapons",
            ProficiencyTarget::UnarmedAttacks => "unarmed attacks",
        }
    }
    pub fn option_id(self) -> String {
        format!("prof.{}", self.name().replace(' ', "-"))
    }
    pub fn from_option_id(id: &str) -> Option<ProficiencyTarget> {
        Self::ALL.into_iter().find(|t| t.option_id() == id)
    }
}

fn one() -> u32 {
    1
}

fn default_spells_per_level() -> u32 {
    2
}

impl SpellcastingDef {
    /// Slots per rank at a character level (index 0 = rank 1).
    pub fn slots_at(&self, level: u32) -> Vec<u32> {
        match self.slots_by_level.get(&level) {
            Some(slots) => slots.clone(),
            None if level <= 1 => vec![self.rank1_slots],
            // Past the table: the highest level listed carries forward
            // (the lint keeps the table complete through the cap).
            None => self
                .slots_by_level
                .iter()
                .filter(|(l, _)| **l < level)
                .max_by_key(|(l, _)| **l)
                .map(|(_, s)| s.clone())
                .unwrap_or_else(|| vec![self.rank1_slots]),
        }
    }

    /// The highest spell rank with a slot at this level.
    pub fn max_rank_at(&self, level: u32) -> u32 {
        self.slots_at(level).len() as u32
    }
}

/// The weapon group of fists and other unarmed attacks.
pub const UNARMED_GROUP: &str = "Brawling";

/// The raw JSON file contents, as shipped.
pub struct RulesDataFiles<'a> {
    pub manifest: &'a str,
    pub ancestries: &'a str,
    pub heritages: &'a str,
    pub ancestry_feats: &'a str,
    pub backgrounds: &'a str,
    pub classes: &'a str,
    pub class_feats: &'a str,
    pub general_feats: &'a str,
    pub skills: &'a str,
    pub equipment: &'a str,
    pub spells: &'a str,
}

#[derive(Debug, Clone)]
pub struct RulesData {
    pub manifest: Manifest,
    pub ancestries: Vec<AncestryRecord>,
    pub heritages: Vec<HeritageRecord>,
    pub ancestry_feats: Vec<AncestryFeatRecord>,
    pub backgrounds: Vec<BackgroundRecord>,
    pub classes: Vec<ClassRecord>,
    pub class_feats: Vec<ClassFeatRecord>,
    pub general_feats: Vec<GeneralFeatRecord>,
    pub skills: Vec<SkillRecord>,
    pub equipment: EquipmentFile,
    pub spells: SpellsFile,
    index: Index,
}

/// Lookups a replay repeats too often to scan for. Built once by `parse`;
/// the records never change after it.
#[derive(Debug, Clone, Default)]
struct Index {
    ancestry_feats: BTreeMap<String, usize>,
    class_feats: BTreeMap<String, usize>,
    general_feats: BTreeMap<String, usize>,
    languages: BTreeSet<String>,
}

fn positions<'a>(ids: impl Iterator<Item = &'a String>) -> BTreeMap<String, usize> {
    ids.enumerate().map(|(at, id)| (id.clone(), at)).collect()
}

#[derive(Debug, thiserror::Error)]
pub enum DataError {
    #[error("rules data file '{file}' failed to parse: {message}")]
    Parse { file: &'static str, message: String },
    #[error("rules data integrity: {0}")]
    Integrity(String),
}

fn parse<T: serde::de::DeserializeOwned>(file: &'static str, s: &str) -> Result<T, DataError> {
    serde_json::from_str(s).map_err(|e| DataError::Parse {
        file,
        message: e.to_string(),
    })
}

impl RulesData {
    pub fn parse(files: &RulesDataFiles<'_>) -> Result<Self, DataError> {
        let mut data = RulesData {
            manifest: parse("manifest.json", files.manifest)?,
            ancestries: parse("ancestries.json", files.ancestries)?,
            heritages: parse("heritages.json", files.heritages)?,
            ancestry_feats: parse("ancestry-feats.json", files.ancestry_feats)?,
            backgrounds: parse("backgrounds.json", files.backgrounds)?,
            classes: parse("classes.json", files.classes)?,
            class_feats: parse("class-feats.json", files.class_feats)?,
            general_feats: parse("general-feats.json", files.general_feats)?,
            skills: parse("skills.json", files.skills)?,
            equipment: parse("equipment.json", files.equipment)?,
            spells: parse("spells.json", files.spells)?,
            index: Index::default(),
        };
        data.index = Index {
            ancestry_feats: positions(data.ancestry_feats.iter().map(|r| &r.id)),
            class_feats: positions(data.class_feats.iter().map(|r| &r.id)),
            general_feats: positions(data.general_feats.iter().map(|r| &r.id)),
            languages: (data.ancestries.iter())
                .flat_map(|a| a.languages.iter().chain(&a.additional_languages))
                .cloned()
                .collect(),
        };
        data.check_integrity()?;
        Ok(data)
    }

    /// The integrity rules the rules-data lint asserts: IDs unique and
    /// well-formed, every cross-reference resolvable.
    pub fn check_integrity(&self) -> Result<(), DataError> {
        let mut ids: BTreeSet<&str> = BTreeSet::new();
        let all_ids: Vec<&str> = self
            .ancestries
            .iter()
            .map(|r| r.id.as_str())
            .chain(self.heritages.iter().map(|r| r.id.as_str()))
            .chain(self.ancestry_feats.iter().map(|r| r.id.as_str()))
            .chain(self.backgrounds.iter().map(|r| r.id.as_str()))
            .chain(self.classes.iter().map(|r| r.id.as_str()))
            .chain(self.class_feats.iter().map(|r| r.id.as_str()))
            .chain(self.general_feats.iter().map(|r| r.id.as_str()))
            .chain(self.skills.iter().map(|r| r.id.as_str()))
            .chain(self.equipment.weapons.iter().map(|r| r.id.as_str()))
            .chain(self.equipment.armor.iter().map(|r| r.id.as_str()))
            .chain(self.equipment.shields.iter().map(|r| r.id.as_str()))
            .chain(self.equipment.gear.iter().map(|r| r.id.as_str()))
            .chain(self.equipment.kits.iter().map(|r| r.id.as_str()))
            .chain(self.spells.spells.iter().map(|r| r.id.as_str()))
            .chain(self.spells.theses.iter().map(|r| r.id.as_str()))
            .chain(self.spells.schools.iter().map(|r| r.id.as_str()))
            .collect();
        for id in &all_ids {
            if !ids.insert(id) {
                return Err(DataError::Integrity(format!("duplicate record id '{id}'")));
            }
            if id.trim().is_empty() || id.contains(char::is_whitespace) {
                return Err(DataError::Integrity(format!("malformed record id '{id}'")));
            }
        }

        // Feat catalog keys (see the convention on HeritageRecord): a key
        // is valid iff it is a full ancestry ID or a versatile heritage's
        // short key.
        let valid_catalog_key = |key: &str| {
            self.ancestries.iter().any(|a| a.id == key)
                || self
                    .heritages
                    .iter()
                    .any(|h| h.is_versatile() && h.short_key() == key)
        };
        for h in &self.heritages {
            // `ancestry: null` marks a versatile heritage — legal; a named
            // ancestry must resolve.
            if let Some(ancestry) = &h.ancestry {
                if !self.ancestries.iter().any(|a| &a.id == ancestry) {
                    return Err(DataError::Integrity(format!(
                        "heritage '{}' references unknown ancestry '{ancestry}'",
                        h.id
                    )));
                }
            }
            for key in &h.feat_ancestries {
                if !valid_catalog_key(key) {
                    return Err(DataError::Integrity(format!(
                        "heritage '{}' feat_ancestries key '{key}' is neither an \
                         ancestry ID nor a versatile heritage's short key",
                        h.id
                    )));
                }
            }
        }
        for f in &self.ancestry_feats {
            if !valid_catalog_key(&f.ancestry) {
                return Err(DataError::Integrity(format!(
                    "ancestry feat '{}' catalog key '{}' is neither an ancestry \
                     ID nor a versatile heritage's short key",
                    f.id, f.ancestry
                )));
            }
        }
        for a in &self.ancestries {
            for lang in &a.additional_languages {
                if lang.trim().is_empty() {
                    return Err(DataError::Integrity(format!(
                        "ancestry '{}' has an empty additional language",
                        a.id
                    )));
                }
                if a.languages.contains(lang) {
                    return Err(DataError::Integrity(format!(
                        "ancestry '{}' lists '{lang}' both as a starting and an \
                         additional language",
                        a.id
                    )));
                }
            }
        }
        for b in &self.backgrounds {
            if b.skill.is_empty() && b.skill_choice.is_empty() {
                return Err(DataError::Integrity(format!(
                    "background '{}' has neither a fixed skill nor a skill choice",
                    b.id
                )));
            }
            if !b.skill.is_empty() && !self.skills.iter().any(|s| s.id == b.skill) {
                return Err(DataError::Integrity(format!(
                    "background '{}' references unknown skill '{}'",
                    b.id, b.skill
                )));
            }
            for s in &b.skill_choice {
                if !self.skills.iter().any(|sk| sk.id == *s) {
                    return Err(DataError::Integrity(format!(
                        "background '{}' skill_choice references unknown skill '{s}'",
                        b.id
                    )));
                }
            }
            let feat_resolves = |id: &str| self.general_feats.iter().any(|f| f.id == id);
            if !b.skill_feat.is_empty() && !feat_resolves(&b.skill_feat) {
                return Err(DataError::Integrity(format!(
                    "background '{}' skill_feat '{}' does not resolve in \
                     general_feats",
                    b.id, b.skill_feat
                )));
            }
            if !b.skill_feat_display.is_empty() && b.skill_feat.is_empty() {
                return Err(DataError::Integrity(format!(
                    "background '{}' carries skill_feat_display without a \
                     skill_feat to display",
                    b.id
                )));
            }
            for (key, feat) in &b.skill_feat_by_choice {
                if !b.skill_choice.contains(key) {
                    return Err(DataError::Integrity(format!(
                        "background '{}' skill_feat_by_choice key '{key}' is not \
                         in its skill_choice list",
                        b.id
                    )));
                }
                if !feat_resolves(feat) {
                    return Err(DataError::Integrity(format!(
                        "background '{}' skill_feat_by_choice feat '{feat}' does \
                         not resolve in general_feats",
                        b.id
                    )));
                }
            }
            for key in b.skill_feat_display_by_choice.keys() {
                if !b.skill_feat_by_choice.contains_key(key) {
                    return Err(DataError::Integrity(format!(
                        "background '{}' skill_feat_display_by_choice key '{key}' \
                         has no matching skill_feat_by_choice entry",
                        b.id
                    )));
                }
            }
            if b.lore_player_named && !b.lore.is_empty() {
                return Err(DataError::Integrity(format!(
                    "background '{}' is lore_player_named but also carries a \
                     fixed lore '{}'",
                    b.id, b.lore
                )));
            }
        }
        for c in &self.classes {
            for s in &c.class_skill_choice {
                if !self.skills.iter().any(|sk| sk.id == *s) {
                    return Err(DataError::Integrity(format!(
                        "class '{}' references unknown skill '{s}'",
                        c.id
                    )));
                }
            }
            if c.quick_build_deferred {
                if c.suggested_build.is_some() {
                    return Err(DataError::Integrity(format!(
                        "class '{}' both defers quick build and carries a \
                         suggested_build — drop the flag",
                        c.id
                    )));
                }
            } else {
                self.check_suggested_build(c)?;
            }
            if let Some(sc) = &c.spellcasting {
                if sc.tradition != "arcane" {
                    return Err(DataError::Integrity(format!(
                        "class '{}' names unshipped tradition '{}'",
                        c.id, sc.tradition
                    )));
                }
            }
        }
        self.check_spells()?;
        for f in &self.class_feats {
            if !self.classes.iter().any(|c| c.id == f.class) {
                return Err(DataError::Integrity(format!(
                    "class feat '{}' references unknown class '{}'",
                    f.id, f.class
                )));
            }
        }
        let effect_carriers = self
            .heritages
            .iter()
            .map(|h| (h.id.as_str(), &h.effects))
            .chain(
                self.ancestry_feats
                    .iter()
                    .map(|f| (f.id.as_str(), &f.effects)),
            )
            .chain(
                self.general_feats
                    .iter()
                    .map(|f| (f.id.as_str(), &f.effects)),
            )
            .chain(self.class_feats.iter().map(|f| (f.id.as_str(), &f.effects)));
        for (id, effects) in effect_carriers {
            for e in effects {
                let skill_refs: &[String] = match e {
                    Effect::GrantSkills { skills, .. } => skills,
                    Effect::ChooseSkills { from, .. } => from,
                    _ => &[],
                };
                for s in skill_refs {
                    if !self.skills.iter().any(|sk| sk.id == *s) {
                        return Err(DataError::Integrity(format!(
                            "record '{id}' effect references unknown skill '{s}'"
                        )));
                    }
                }
                let feat = match e {
                    Effect::GrantFeat { feat, .. } => Some(feat),
                    Effect::GrantSkills {
                        or_feat: Some(f), ..
                    } => Some(&f.feat),
                    Effect::ChooseLore { with_feat, .. } => with_feat.as_ref(),
                    Effect::Specialize {
                        from: Specialty::SkillWith { feat, .. },
                        ..
                    } => Some(feat),
                    _ => None,
                };
                if let Some(feat) = feat.filter(|f| self.any_feat(f).is_none()) {
                    return Err(DataError::Integrity(format!(
                        "record '{id}' names unknown feat '{feat}'"
                    )));
                }
            }
        }
        let item_exists = |id: &str| {
            self.equipment.weapons.iter().any(|r| r.id == id)
                || self.equipment.armor.iter().any(|r| r.id == id)
                || self.equipment.shields.iter().any(|r| r.id == id)
                || self.equipment.gear.iter().any(|r| r.id == id)
        };
        for kit in &self.equipment.kits {
            if !self.classes.iter().any(|c| c.id == kit.class) {
                return Err(DataError::Integrity(format!(
                    "kit '{}' references unknown class '{}'",
                    kit.id, kit.class
                )));
            }
            for item in kit
                .contents
                .iter()
                .chain(kit.options.iter().flat_map(|o| o.items.iter()))
            {
                if !item_exists(item) {
                    return Err(DataError::Integrity(format!(
                        "kit '{}' references unknown item '{item}'",
                        kit.id
                    )));
                }
            }
        }
        Ok(())
    }

    /// Spell/thesis/school integrity: every cross-reference resolves to a
    /// shipped spell of the right rank and kind; heightening entries carry
    /// text; focus spells stay out of the spellbook catalogs by
    /// construction (the `focus` flag).
    fn check_spells(&self) -> Result<(), DataError> {
        for s in &self.spells.spells {
            if s.traditions.is_empty() {
                return Err(DataError::Integrity(format!(
                    "spell '{}' lists no traditions",
                    s.id
                )));
            }
            for h in &s.heightening {
                let (ok, what) = match h {
                    HeighteningEntry::PerRank { step, text } => {
                        (*step >= 1 && !text.trim().is_empty(), "per_rank")
                    }
                    HeighteningEntry::Fixed { rank, text } => {
                        (*rank > s.rank && !text.trim().is_empty(), "fixed")
                    }
                };
                if !ok {
                    return Err(DataError::Integrity(format!(
                        "spell '{}' has a malformed {what} heightening entry",
                        s.id
                    )));
                }
            }
        }
        let spell = |id: &str| self.spells.spells.iter().find(|s| s.id == id);
        for school in &self.spells.schools {
            for (list, rank) in [
                (&school.curriculum_cantrips, 0u32),
                (&school.curriculum_rank1, 1u32),
            ] {
                for id in list {
                    let Some(s) = spell(id) else {
                        return Err(DataError::Integrity(format!(
                            "school '{}' curriculum references unknown spell '{id}'",
                            school.id
                        )));
                    };
                    if s.rank != rank || s.focus {
                        return Err(DataError::Integrity(format!(
                            "school '{}' curriculum entry '{id}' is not a rank-{rank} \
                             non-focus spell",
                            school.id
                        )));
                    }
                }
            }
            match spell(&school.focus_spell) {
                Some(s) if s.focus => {}
                Some(_) => {
                    return Err(DataError::Integrity(format!(
                        "school '{}' focus_spell '{}' is not a focus spell",
                        school.id, school.focus_spell
                    )));
                }
                None => {
                    return Err(DataError::Integrity(format!(
                        "school '{}' focus_spell '{}' does not resolve",
                        school.id, school.focus_spell
                    )));
                }
            }
        }
        Ok(())
    }

    /// Suggested-build integrity: every class ships a block, every entry
    /// names a known slot, every candidate ID resolves (records, kit
    /// options, attribute/proficiency/language option IDs), and each entry
    /// is either candidates or text, never both. A dangling reference is a
    /// build-time refusal — runtime never discovers it.
    fn check_suggested_build(&self, c: &ClassRecord) -> Result<(), DataError> {
        let Some(block) = &c.suggested_build else {
            return Err(DataError::Integrity(format!(
                "class '{}' has no suggested_build block — every shipped class \
                 must carry one (quick build, spec req 7)",
                c.id
            )));
        };
        if block.entries.is_empty() {
            return Err(DataError::Integrity(format!(
                "class '{}' suggested_build has no entries",
                c.id
            )));
        }
        // Advancement tables: contiguous from level 2, feature IDs unique
        // and namespaced, spell slot tables contiguous through the cap.
        let mut feature_ids = std::collections::BTreeSet::new();
        for class in &self.classes {
            for (expected, adv) in (2..).zip(class.advancement.iter()) {
                if adv.level != expected {
                    return Err(DataError::Integrity(format!(
                        "class '{}' advancement table must run contiguously from level 2 (found level {} where {expected} was expected)",
                        class.id, adv.level
                    )));
                }
                for feature in &adv.features {
                    if !feature.id.starts_with("feature.")
                        || !feature_ids.insert(feature.id.clone())
                    {
                        return Err(DataError::Integrity(format!(
                            "class '{}' level {} feature '{}' must have a unique 'feature.' ID",
                            class.id, adv.level, feature.id
                        )));
                    }
                }
            }
            if let Some(sc) = &class.spellcasting {
                for level in 2..=class.level_cap() {
                    if !sc.slots_by_level.contains_key(&level) {
                        return Err(DataError::Integrity(format!(
                            "class '{}' spellcasting has no slot table entry for level {level}",
                            class.id
                        )));
                    }
                }
            }
        }
        let known_slots = crate::mechanics::known_slot_ids(self);
        let mut seen_slots: BTreeSet<&str> = BTreeSet::new();
        for entry in &block.entries {
            if !known_slots.contains(&entry.slot) {
                return Err(DataError::Integrity(format!(
                    "class '{}' suggested_build references unknown slot '{}'",
                    c.id, entry.slot
                )));
            }
            if !seen_slots.insert(&entry.slot) {
                return Err(DataError::Integrity(format!(
                    "class '{}' suggested_build has two entries for slot '{}'",
                    c.id, entry.slot
                )));
            }
            match &entry.text {
                Some(text) => {
                    if !entry.candidates.is_empty() {
                        return Err(DataError::Integrity(format!(
                            "class '{}' suggested_build entry for '{}' carries \
                             both text and candidates",
                            c.id, entry.slot
                        )));
                    }
                    if text.trim().is_empty() {
                        return Err(DataError::Integrity(format!(
                            "class '{}' suggested_build entry for '{}' has empty text",
                            c.id, entry.slot
                        )));
                    }
                }
                None => {
                    for candidate in &entry.candidates {
                        if !self.suggested_candidate_resolves(candidate) {
                            return Err(DataError::Integrity(format!(
                                "class '{}' suggested_build candidate '{candidate}' \
                                 (slot '{}') does not resolve to any shipped \
                                 record or option",
                                c.id, entry.slot
                            )));
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Whether a suggested-build candidate ID resolves in shipped content:
    /// a record ID, a kit-option ID, the no-kit sentinel, an attribute
    /// option (`attr.*`), a proficiency-target option (`prof.*`), or a
    /// language option (`lang.*`, name-derived from an ancestry's lists).
    fn suggested_candidate_resolves(&self, candidate: &str) -> bool {
        if candidate.starts_with("attr.") {
            return crate::mechanics::ALL_ATTRIBUTES
                .into_iter()
                .any(|a| a.option_id().as_str() == candidate);
        }
        if candidate.starts_with("prof.") {
            return ProficiencyTarget::from_option_id(candidate).is_some();
        }
        if candidate.starts_with("lang.") {
            return self.ancestries.iter().any(|a| {
                a.languages
                    .iter()
                    .chain(a.additional_languages.iter())
                    .any(|lang| crate::mechanics::lang_option_id(lang) == candidate)
            });
        }
        if candidate == "equipment.no-kit" {
            return true;
        }
        self.ancestries.iter().any(|r| r.id == candidate)
            || self.spells.spells.iter().any(|r| r.id == candidate)
            || self.spells.theses.iter().any(|r| r.id == candidate)
            || self.spells.schools.iter().any(|r| r.id == candidate)
            || self.heritages.iter().any(|r| r.id == candidate)
            || self.ancestry_feats.iter().any(|r| r.id == candidate)
            || self.backgrounds.iter().any(|r| r.id == candidate)
            || self.classes.iter().any(|r| r.id == candidate)
            || self.class_feats.iter().any(|r| r.id == candidate)
            || self.general_feats.iter().any(|r| r.id == candidate)
            || self.skills.iter().any(|r| r.id == candidate)
            || self.equipment.weapons.iter().any(|r| r.id == candidate)
            || self.equipment.armor.iter().any(|r| r.id == candidate)
            || self.equipment.shields.iter().any(|r| r.id == candidate)
            || self.equipment.gear.iter().any(|r| r.id == candidate)
            || self.equipment.kits.iter().any(|r| r.id == candidate)
            || self
                .equipment
                .kits
                .iter()
                .flat_map(|k| k.options.iter())
                .any(|o| o.id == candidate)
    }

    pub fn ancestry(&self, id: &str) -> Option<&AncestryRecord> {
        self.ancestries.iter().find(|r| r.id == id)
    }
    pub fn heritage(&self, id: &str) -> Option<&HeritageRecord> {
        self.heritages.iter().find(|r| r.id == id)
    }
    pub fn ancestry_feat(&self, id: &str) -> Option<&AncestryFeatRecord> {
        let at = self.index.ancestry_feats.get(id)?;
        self.ancestry_feats.get(*at)
    }
    pub fn background(&self, id: &str) -> Option<&BackgroundRecord> {
        self.backgrounds.iter().find(|r| r.id == id)
    }
    /// The highest level any shipped class's advancement table defines —
    /// the level slots the ruleset registers.
    pub fn max_advancement_level(&self) -> u32 {
        self.classes
            .iter()
            .map(|c| c.level_cap())
            .max()
            .unwrap_or(1)
    }

    pub fn class(&self, id: &str) -> Option<&ClassRecord> {
        self.classes.iter().find(|r| r.id == id)
    }
    pub fn class_feat(&self, id: &str) -> Option<&ClassFeatRecord> {
        let at = self.index.class_feats.get(id)?;
        self.class_feats.get(*at)
    }
    pub fn general_feat(&self, id: &str) -> Option<&GeneralFeatRecord> {
        let at = self.index.general_feats.get(id)?;
        self.general_feats.get(*at)
    }
    pub fn feat(&self, id: &str) -> Option<FeatRef<'_>> {
        self.general_feat(id)
            .map(GeneralFeatRecord::view)
            .or_else(|| self.ancestry_feat(id).map(AncestryFeatRecord::view))
            .or_else(|| self.class_feat(id).map(ClassFeatRecord::view))
    }
    /// Every feat, class feats first.
    pub fn feats(&self) -> impl Iterator<Item = FeatRef<'_>> {
        (self.class_feats.iter().map(ClassFeatRecord::view))
            .chain(self.ancestry_feats.iter().map(AncestryFeatRecord::view))
            .chain(self.general_feats.iter().map(GeneralFeatRecord::view))
    }
    pub fn repeatable(&self, id: &str) -> bool {
        self.feat(id).is_some_and(|f| f.repeatable)
    }
    /// Every language the ancestries publish, by name.
    pub fn languages(&self) -> &BTreeSet<String> {
        &self.index.languages
    }
    /// The name of whatever an option of a further choice stands for.
    pub fn choice_name(&self, id: &str) -> String {
        crate::mechanics::display_name(self, &types::OptionId::new(id))
    }
    /// The name, text and effects of a feat from any catalog.
    pub fn any_feat(&self, id: &str) -> Option<(&str, &str, &[Effect])> {
        if let Some(f) = self.general_feat(id) {
            return Some((&f.name, &f.text, &f.effects));
        }
        if let Some(f) = self.ancestry_feat(id) {
            return Some((&f.name, &f.text, &f.effects));
        }
        self.class_feat(id)
            .map(|f| (f.name.as_str(), f.text.as_str(), f.effects.as_slice()))
    }
    /// Whether a class opens this choice at this level.
    pub fn level_opens(&self, class: Option<&str>, level: u32, choice: LevelChoice) -> bool {
        class
            .and_then(|id| self.class(id))
            .and_then(|c| c.advancement_at(level))
            .is_some_and(|a| a.choices.contains(&choice))
    }
    /// Whether any shipped class opens this choice at this level.
    pub fn any_level_opens(&self, level: u32, choice: LevelChoice) -> bool {
        self.classes
            .iter()
            .any(|c| self.level_opens(Some(&c.id), level, choice))
    }
    /// Every weapon group a weapon or unarmed attack belongs to.
    pub fn weapon_groups(&self) -> Vec<String> {
        let mut groups: Vec<String> = self
            .equipment
            .weapons
            .iter()
            .filter(|w| w.damage.is_some())
            .map(|w| w.group.clone())
            .chain([UNARMED_GROUP.to_string()])
            .collect();
        groups.sort();
        groups.dedup();
        groups
    }
    pub fn skill(&self, id: &str) -> Option<&SkillRecord> {
        self.skills.iter().find(|r| r.id == id)
    }
    pub fn kit(&self, id: &str) -> Option<&KitRecord> {
        self.equipment.kits.iter().find(|r| r.id == id)
    }
    pub fn spell(&self, id: &str) -> Option<&SpellRecord> {
        self.spells.spells.iter().find(|r| r.id == id)
    }
    pub fn thesis(&self, id: &str) -> Option<&ThesisRecord> {
        self.spells.theses.iter().find(|r| r.id == id)
    }
    pub fn school(&self, id: &str) -> Option<&SchoolRecord> {
        self.spells.schools.iter().find(|r| r.id == id)
    }
}
