//! What a build's picks add up to. Kind modules record picks; `resolve`
//! walks every place that can hold a feat, in one fixed order, and works
//! out the feats held, the further choices they ask for, the skills and
//! languages they train, and the effects derivation applies. Nothing here
//! judges eligibility and nothing here can fail: a pick that no longer
//! makes sense resolves to nothing and is reported by its validator.

use std::collections::{BTreeMap, BTreeSet};

use crate::data::{
    Catalog, Effect, LanguageGrowth, LevelChoice, ProficiencyTarget, RulesData, Specialty,
};
use crate::mechanics::{
    slot_level_ancestry_feat, slot_level_class_feat, slot_level_features, slot_level_general_feat,
    slot_level_skill_feat, Attribute, Pf2eState, Proficiency, SLOT_ANCESTRY_FEAT, SLOT_BACKGROUND,
    SLOT_CLASS_FEAT, SLOT_FEAT_GENERAL_FEAT, SLOT_FEAT_LORE, SLOT_FEAT_SKILLS, SLOT_HERITAGE,
    SLOT_HERITAGE_GENERAL_FEAT, SLOT_HERITAGE_SKILLS, SLOT_NATURAL_AMBITION,
    SLOT_PROFICIENCY_CHOICE, SLOT_TRAINED_SKILLS,
};

/// How many further choices one feat can ask for, following chains of
/// feats that grant feats. The data is checked against it.
pub const FOLLOWUPS: usize = 4;

/// A level's choice and the slot ID it lives in, by level.
type FeatSlot = (LevelChoice, fn(u32) -> String);

/// The kinds of feat a level can open, with the slot that holds each.
pub const FEAT_SLOTS: [FeatSlot; 4] = [
    (LevelChoice::ClassFeat, slot_level_class_feat),
    (LevelChoice::SkillFeat, slot_level_skill_feat),
    (LevelChoice::GeneralFeat, slot_level_general_feat),
    (LevelChoice::AncestryFeat, slot_level_ancestry_feat),
];

/// The answer to a further choice, and the level it was given at.
#[derive(Debug, Clone, Default)]
pub struct Answer {
    pub ids: Vec<String>,
    pub text: Option<String>,
    pub level: u32,
}

/// What a feat or feature asks the player.
#[derive(Debug, Clone)]
pub enum Question {
    Skills {
        count: u32,
        from: Vec<String>,
    },
    Lore,
    Feat {
        catalog: Catalog,
        max_level: u32,
        only: Vec<String>,
        /// The ancestry whose feats count, for adopted-ancestry feats.
        adopted: Option<String>,
    },
    Proficiency {
        targets: Vec<ProficiencyTarget>,
        rank: Proficiency,
    },
    WeaponGroup,
    Languages {
        count: u32,
    },
    Specialty {
        prompt: String,
        from: Specialty,
    },
    Ancestry,
    Heritage {
        ancestry: String,
    },
}

/// A further choice the build asks for.
#[derive(Debug, Clone)]
pub struct Asked {
    pub slot: String,
    /// The slot whose decision holds what asks.
    pub held_in: String,
    /// The level the choice belongs to.
    pub level: u32,
    pub question: Question,
    /// The feat, feature or heritage that asks.
    pub source: String,
    pub source_id: String,
    pub answer: Option<Answer>,
    /// Answered in a later level than it belongs to.
    pub late: bool,
}

/// A feat the build holds.
#[derive(Debug, Clone)]
pub struct Held {
    pub id: String,
    /// The slot whose decision holds it.
    pub slot: String,
    pub level: u32,
    /// How the build came by it, in the sheet's words.
    pub via: String,
    /// What it applies to, once chosen.
    pub applies_to: Vec<String>,
    /// What it applies to came with it; the player was never asked.
    pub settled: bool,
}

#[derive(Debug, Clone)]
pub struct Sourced {
    pub effect: Effect,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct Lore {
    pub name: String,
    pub source: String,
    pub rank: Proficiency,
    /// Skill increases the player spent on it.
    pub increases: u32,
}

#[derive(Debug, Clone)]
pub struct WeaponGroup {
    pub group: String,
    pub rank: Proficiency,
    pub advanced_rank: Proficiency,
    pub source: String,
}

#[derive(Debug, Clone)]
pub struct TrainedSkill {
    pub rank: Proficiency,
    pub source: String,
    pub increases: u32,
}

/// Extra skill picks earned at a level, with what earned them.
#[derive(Debug, Clone, Default)]
pub struct Earned {
    pub count: u32,
    pub because: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Build {
    pub held: Vec<Held>,
    pub asked: Vec<Asked>,
    pub effects: Vec<Sourced>,
    pub skills: BTreeMap<String, TrainedSkill>,
    pub lores: Vec<Lore>,
    pub weapon_groups: Vec<WeaponGroup>,
    /// Languages chosen through feats.
    pub languages: Vec<String>,
    /// Ancestries whose feats are open besides the character's own.
    pub adopted: Vec<String>,
    /// Extra trained picks creation earns: a grant that landed on a skill
    /// already trained. Entries name the redundant source.
    pub creation_extra: Vec<String>,
    pub creation_languages: u32,
    /// Skill picks earned at levels after creation.
    pub level_skills: BTreeMap<u32, Earned>,
    pub level_languages: BTreeMap<u32, u32>,
    /// Player picks that landed on a skill something else trains:
    /// (slot, skill, owner).
    pub duplicates: Vec<(String, String, String)>,
}

impl Build {
    pub fn asked_at(&self, slot: &str) -> Option<&Asked> {
        self.asked.iter().find(|a| a.slot == slot)
    }
    pub fn effects(&self) -> impl Iterator<Item = &Effect> {
        self.effects.iter().map(|s| &s.effect)
    }
    /// The first further choice of this feat that nobody has made.
    pub fn unanswered(&self, source_id: &str, level: u32) -> bool {
        self.asked
            .iter()
            .any(|a| a.source_id == source_id && a.level == level && a.answer.is_none())
    }
}

/// The generic follow-up slot of a holder, counted from 1.
pub fn followup_slot(holder: &str, index: usize) -> String {
    format!("{holder}.choice.{index}")
}
/// Where a follow-up is answered once its own level is finished.
pub fn late_slot(slot: &str) -> String {
    format!("{slot}.late")
}

/// A training event, in the order the build gains them.
enum Training {
    Grant {
        skill: String,
        source: String,
        /// Held instead when the skill is already trained.
        instead: Option<Held>,
    },
    Pick {
        slot: String,
        skills: Vec<String>,
        source: String,
        /// Ranks the skill reaches on its own, if any.
        effect: Option<Effect>,
    },
}

impl Asked {
    /// Whether the decision in `slot` is what asks, itself or through
    /// something it brought.
    pub fn belongs_to(&self, slot: &str) -> bool {
        let within = self.slot.strip_prefix(slot);
        self.held_in == slot || within.is_some_and(|x| x.is_empty() || x.starts_with('.'))
    }
}

/// The holder being walked.
struct At<'a> {
    holder: &'a str,
    /// The slot whose decision holds it.
    slot: &'a str,
    level: u32,
    source: &'a str,
    source_id: &'a str,
}

struct Walk<'a> {
    data: &'a RulesData,
    state: &'a Pf2eState,
    build: Build,
    training: Vec<(u32, Training)>,
    growth: Vec<(u32, LanguageGrowth)>,
    lores: Vec<(String, String, Vec<u32>)>,
    used: BTreeSet<String>,
    generic: BTreeMap<String, usize>,
}

impl Walk<'_> {
    /// The slot that asks this question. Creation keeps the slots it has
    /// always used for the first question of each sort.
    fn slot_for(&mut self, at: &At, question: &Question) -> Option<String> {
        let holder = at.holder;
        // Rules before 0.5 kept a later level's answer in the creation
        // slot too; one given at that level or after still counts.
        let ours = |slot: &str| {
            let answer = self.state.answers.get(slot);
            at.level == 1 || answer.is_some_and(|a| a.level >= at.level)
        };
        let named = match question {
            Question::Lore if ours(SLOT_FEAT_LORE) => Some(SLOT_FEAT_LORE),
            Question::Proficiency { .. } if ours(SLOT_PROFICIENCY_CHOICE) => {
                Some(SLOT_PROFICIENCY_CHOICE)
            }
            Question::Skills { .. } if holder == SLOT_HERITAGE => Some(SLOT_HERITAGE_SKILLS),
            Question::Skills { .. } if holder == SLOT_ANCESTRY_FEAT => Some(SLOT_FEAT_SKILLS),
            Question::Feat { catalog, .. } => match (catalog, holder) {
                (Catalog::GeneralFeats, SLOT_HERITAGE) => Some(SLOT_HERITAGE_GENERAL_FEAT),
                (Catalog::GeneralFeats, SLOT_ANCESTRY_FEAT) => Some(SLOT_FEAT_GENERAL_FEAT),
                (Catalog::ClassFeats, SLOT_ANCESTRY_FEAT) => Some(SLOT_NATURAL_AMBITION),
                _ => None,
            },
            _ => None,
        };
        if let Some(slot) = named {
            if self.used.insert(slot.to_string()) {
                return Some(slot.to_string());
            }
        }
        let index = self.generic.entry(holder.to_string()).or_default();
        *index += 1;
        (*index <= FOLLOWUPS).then(|| followup_slot(holder, *index))
    }

    /// Ask a question: record it, and return where it was asked with its
    /// answer and the level the answer counts from.
    fn ask(&mut self, at: &At, question: Question) -> Option<(String, Answer, u32)> {
        let slot = self.slot_for(at, &question)?;
        let on_time = self.state.answers.get(&slot);
        let late = self.state.answers.get(&late_slot(&slot));
        let answer = on_time.or(late).cloned();
        self.build.asked.push(Asked {
            slot: slot.clone(),
            held_in: at.slot.to_string(),
            level: at.level,
            question,
            source: at.source.to_string(),
            source_id: at.source_id.to_string(),
            late: on_time.is_none() && late.is_some(),
            answer: answer.clone(),
        });
        let answer = answer?;
        let level = at.level.max(answer.level);
        let answered = if on_time.is_some() {
            slot
        } else {
            late_slot(&slot)
        };
        Some((answered, answer, level))
    }

    fn hold(&mut self, holder: &str, slot: &str, level: u32, id: &str, via: String) {
        let again = self.build.held.iter().any(|h| h.id == id);
        let Some((name, _, effects)) = self.data.any_feat(id) else {
            return;
        };
        self.build.held.push(Held {
            id: id.to_string(),
            slot: slot.to_string(),
            level,
            via,
            applies_to: Vec::new(),
            settled: false,
        });
        // A second copy does nothing unless the feat says it can repeat.
        if again && !self.data.repeatable(id) {
            return;
        }
        let at = At {
            holder,
            slot,
            level,
            source: name,
            source_id: id,
        };
        self.effects(&at, effects);
    }

    fn applies_to(&mut self, at: &At, what: Vec<String>) {
        if let Some(h) = self
            .build
            .held
            .iter_mut()
            .rev()
            .find(|h| h.id == at.source_id)
        {
            h.applies_to.extend(what);
        }
    }

    fn effects(&mut self, at: &At, effects: &[Effect]) {
        let adopted_before = self.build.adopted.len();
        for effect in effects {
            match effect {
                Effect::GrantSkills {
                    skills,
                    source_label,
                    or_feat,
                } => {
                    let instead = or_feat.as_ref().map(|f| Held {
                        id: f.feat.clone(),
                        slot: at.holder.to_string(),
                        level: at.level,
                        via: format!("granted by {}", at.source),
                        applies_to: vec![f.applies_to.clone()],
                        settled: true,
                    });
                    for skill in skills {
                        self.training.push((
                            at.level,
                            Training::Grant {
                                skill: skill.clone(),
                                source: source_label.clone(),
                                instead: instead.clone(),
                            },
                        ));
                    }
                }
                Effect::GrantLore { name, increases_at } => {
                    self.lores
                        .push((name.clone(), at.source.to_string(), increases_at.clone()));
                }
                Effect::GrantFeat {
                    feat,
                    applies_to: Some(what),
                } => self.build.held.push(Held {
                    id: feat.clone(),
                    slot: at.holder.to_string(),
                    level: at.level,
                    via: format!("granted by {}", at.source),
                    applies_to: vec![what.clone()],
                    settled: true,
                }),
                Effect::GrantFeat { feat, .. } => {
                    if !self.build.held.iter().any(|h| h.id == *feat) {
                        let via = format!("granted by {}", at.source);
                        self.hold(at.holder, at.holder, at.level, feat, via);
                    }
                }
                Effect::ChooseSkills { count, from, .. } => {
                    let question = Question::Skills {
                        count: *count,
                        from: from.clone(),
                    };
                    if let Some((slot, answer, level)) = self.ask(at, question) {
                        let named = answer
                            .ids
                            .iter()
                            .filter_map(|id| self.data.skill(id))
                            .map(|s| s.name.clone())
                            .collect();
                        self.applies_to(at, named);
                        self.training.push((
                            level,
                            Training::Pick {
                                slot,
                                skills: answer.ids,
                                source: at.source.to_string(),
                                effect: Some(effect.clone()),
                            },
                        ));
                    }
                }
                Effect::ChooseLore {
                    increases_at,
                    with_feat,
                    ..
                } => {
                    if let Some((_, answer, _)) = self.ask(at, Question::Lore) {
                        if let Some(name) = answer.text {
                            self.applies_to(at, vec![name.clone()]);
                            if let Some(id) = with_feat {
                                self.build.held.push(Held {
                                    id: id.clone(),
                                    slot: at.holder.to_string(),
                                    level: at.level,
                                    via: format!("granted by {}", at.source),
                                    applies_to: vec![name.clone()],
                                    settled: true,
                                });
                            }
                            self.lores
                                .push((name, at.source.to_string(), increases_at.clone()));
                        }
                    }
                }
                Effect::ChooseFromCatalog {
                    catalog,
                    max_level,
                    only,
                    ..
                } => {
                    let adopted = (*catalog == Catalog::AdoptedAncestryFeats)
                        .then(|| {
                            // Adopted earlier by another feat: that ancestry.
                            let all = &self.build.adopted;
                            all.get(adopted_before).or(all.last()).cloned()
                        })
                        .flatten();
                    // Nothing to choose from until the ancestry is known.
                    if *catalog == Catalog::AdoptedAncestryFeats && adopted.is_none() {
                        continue;
                    }
                    let question = Question::Feat {
                        catalog: *catalog,
                        max_level: *max_level,
                        only: only.clone(),
                        adopted,
                    };
                    if let Some((slot, answer, level)) = self.ask(at, question) {
                        if let Some(id) = answer.ids.first() {
                            let kind = match catalog {
                                Catalog::ClassFeats => "class feat",
                                Catalog::GeneralFeats => "general feat",
                                _ => "ancestry feat",
                            };
                            let via = format!("{kind} ({})", at.source);
                            self.hold(at.holder, &slot, level, id, via);
                        }
                    }
                }
                Effect::AdoptAncestry => {
                    if let Some((_, answer, _)) = self.ask(at, Question::Ancestry) {
                        if let Some(id) = answer.ids.first() {
                            let name = self.data.ancestry(id).map(|a| a.name.clone());
                            self.applies_to(at, name.into_iter().collect());
                            self.build.adopted.push(id.clone());
                        }
                    }
                }
                Effect::InheritHeritage { ancestry } => {
                    let question = Question::Heritage {
                        ancestry: ancestry.clone(),
                    };
                    if let Some((_, answer, level)) = self.ask(at, question) {
                        let record = answer.ids.first().and_then(|id| self.data.heritage(id));
                        if let Some(h) = record {
                            self.applies_to(at, vec![h.name.clone()]);
                            let inner = At {
                                holder: at.holder,
                                slot: at.slot,
                                level,
                                source: &h.name,
                                source_id: &h.id,
                            };
                            self.effects(&inner, &h.effects);
                        }
                    }
                }
                Effect::Specialize { prompt, from } => {
                    let question = Question::Specialty {
                        prompt: prompt.clone(),
                        from: from.clone(),
                    };
                    if let Some((_, answer, _)) = self.ask(at, question) {
                        let named = answer
                            .ids
                            .iter()
                            .map(|id| self.data.choice_name(id))
                            .collect();
                        self.applies_to(at, named);
                    }
                }
                Effect::ChooseProficiencyOverride { targets, rank, .. } => {
                    let question = Question::Proficiency {
                        targets: targets.clone(),
                        rank: rank
                            .at(self.state.level() as u32)
                            .unwrap_or(Proficiency::Untrained),
                    };
                    if let Some((_, answer, _)) = self.ask(at, question) {
                        let target = answer
                            .ids
                            .first()
                            .and_then(|id| ProficiencyTarget::from_option_id(id));
                        if let Some(target) = target {
                            self.applies_to(at, vec![crate::mechanics::capitalize(target.name())]);
                            self.build.effects.push(Sourced {
                                effect: Effect::ProficiencyOverride {
                                    target,
                                    rank: rank.clone(),
                                },
                                source: at.source.to_string(),
                            });
                        }
                    }
                }
                Effect::ChooseWeaponGroup {
                    rank,
                    advanced_rank,
                } => {
                    if let Some((_, answer, _)) = self.ask(at, Question::WeaponGroup) {
                        if let Some(id) = answer.ids.first() {
                            self.build.weapon_groups.push(WeaponGroup {
                                group: id.trim_start_matches(GROUP).to_string(),
                                rank: *rank,
                                advanced_rank: *advanced_rank,
                                source: at.source.to_string(),
                            });
                        }
                    }
                }
                Effect::BonusLanguages { count, more_at } => {
                    if let Some(more) = more_at {
                        self.growth.push((at.level, more.clone()));
                    }
                    let more = self.build.effects().filter_map(|e| match e {
                        Effect::MoreLanguagesFrom { feat, count } if feat == at.source_id => {
                            Some(*count)
                        }
                        _ => None,
                    });
                    let count = *count + more.sum::<u32>();
                    let in_creation_picker =
                        at.holder == SLOT_HERITAGE || at.holder == SLOT_ANCESTRY_FEAT;
                    if in_creation_picker {
                        self.build.creation_languages += count;
                    } else if let Some((_, answer, _)) = self.ask(at, Question::Languages { count })
                    {
                        let named = answer.ids.iter().map(|id| self.data.choice_name(id));
                        self.build.languages.extend(named);
                    }
                }
                Effect::AncestryHpOverride { .. }
                | Effect::HpPerLevel { .. }
                | Effect::SpeedBonus { .. }
                | Effect::IgnoreArmorSpeedPenalty
                | Effect::Sense { .. }
                | Effect::BulkLimit { .. }
                | Effect::MoreLanguagesFrom { .. }
                | Effect::SenseUpgrade { .. }
                | Effect::UnarmedAttack { .. }
                | Effect::ProficiencyOverride { .. }
                | Effect::ArmorTraining { .. }
                | Effect::WeaponDamageByRank { .. }
                | Effect::WeaponFamiliarity { .. }
                | Effect::UntrainedSkillBonus { .. }
                | Effect::Movement { .. } => self.build.effects.push(Sourced {
                    effect: effect.clone(),
                    source: at.source.to_string(),
                }),
            }
        }
    }

    fn holders(&mut self) {
        let (data, state) = (self.data, self.state);
        if let Some(h) = state.heritage.as_ref().and_then(|id| data.heritage(id)) {
            let at = At {
                holder: SLOT_HERITAGE,
                slot: SLOT_HERITAGE,
                level: 1,
                source: &h.name,
                source_id: &h.id,
            };
            self.effects(&at, &h.effects);
        }
        if let Some(id) = &state.ancestry_feat {
            let slot = SLOT_ANCESTRY_FEAT;
            self.hold(slot, slot, 1, id, "ancestry feat".into());
        }
        if let Some(id) = &state.class_feat {
            let slot = SLOT_CLASS_FEAT;
            self.hold(slot, slot, 1, id, "class feat".into());
        }
        if let Some(b) = state.background.as_ref().and_then(|id| data.background(id)) {
            let choice = state.background_skill_choice.as_deref();
            let by_choice = choice.and_then(|s| b.skill_feat_by_choice.get(s));
            let id = by_choice.unwrap_or(&b.skill_feat).clone();
            let fixed = !b.skill_feat_display.is_empty()
                || choice.is_some_and(|s| b.skill_feat_display_by_choice.contains_key(s));
            let slot = SLOT_BACKGROUND;
            let via = format!("skill feat — {}", b.name);
            if fixed {
                // The background already says what the feat applies to.
                let shown = match choice {
                    Some(s) if by_choice.is_some() => b.skill_feat_label_for_choice(data, s),
                    _ => b.skill_feat_label(data),
                };
                let applies_to = shown
                    .as_deref()
                    .and_then(|s| s.split_once(" ("))
                    .map(|(_, rest)| rest.trim_end_matches(')').to_string());
                self.build.held.push(Held {
                    id,
                    slot: slot.into(),
                    level: 1,
                    via,
                    applies_to: applies_to.into_iter().collect(),
                    settled: true,
                });
            } else {
                self.hold(slot, slot, 1, &id, via);
            }
        }
        let class = state.class.as_ref().and_then(|id| data.class(id));
        for level in 2..=state.level() as u32 {
            let features = class.and_then(|c| c.advancement_at(level));
            let slot = slot_level_features(level);
            for f in features.iter().flat_map(|a| &a.features) {
                let at = At {
                    holder: &slot,
                    slot: &slot,
                    level,
                    source: &f.name,
                    source_id: &f.id,
                };
                self.effects(&at, &f.effects);
            }
            for (choice, slot_of) in FEAT_SLOTS {
                if let Some(id) = state.level_feats.get(&(level, choice)) {
                    let slot = slot_of(level);
                    let via = format!("{} (level {level})", choice.label());
                    self.hold(&slot, &slot, level, id, via);
                }
            }
        }
    }

    /// Replay training level by level: what trains a skill first owns it,
    /// a grant that lands on a trained skill earns another pick, and a
    /// player's pick that does is theirs to change.
    fn train(&mut self) {
        let (data, state) = (self.data, self.state);
        let total = data.skills.len() as u32;
        let mut scaling: Vec<(String, Effect)> = Vec::new();
        let mut reached: BTreeMap<(String, Proficiency), u32> = BTreeMap::new();
        let training = std::mem::take(&mut self.training);
        let background = state.background_skill(data);
        for level in 1..=state.level() as u32 {
            let b = &mut self.build;
            for (skill, effect) in &scaling {
                if let Effect::ChooseSkills { rank: Some(r), .. } = effect {
                    if let (Some(now), Some(s)) = (r.step(level), b.skills.get_mut(skill)) {
                        s.rank = s.rank.max(now);
                    }
                }
            }
            let mut extra: Vec<String> = Vec::new();
            let mut grant = |b: &mut Build, skill: &str, source: String| {
                if b.skills.contains_key(skill) {
                    extra.push(source);
                } else {
                    b.skills.insert(skill.into(), trained(source));
                }
            };
            if level == 1 {
                if let Some((skill, source)) = &background {
                    grant(b, skill, source.clone());
                }
            }
            for (at, event) in &training {
                if let (
                    true,
                    Training::Grant {
                        skill,
                        source,
                        instead,
                    },
                ) = (*at == level, event)
                {
                    match instead {
                        Some(feat) if b.skills.contains_key(skill) => b.held.push(feat.clone()),
                        _ => grant(b, skill, source.clone()),
                    }
                }
            }
            if level == 1 {
                if let Some(skill) = &state.class_skill_choice {
                    let source = state.class_name.clone().unwrap_or_else(|| "Class".into());
                    grant(b, skill, source);
                }
            }
            for (at, event) in &training {
                if let (
                    true,
                    Training::Pick {
                        slot,
                        skills,
                        source,
                        effect,
                    },
                ) = (*at == level, event)
                {
                    pick(b, slot, skills, source);
                    if let Some(effect @ Effect::ChooseSkills { rank: Some(r), .. }) = effect {
                        for skill in skills {
                            if let (Some(now), Some(s)) = (r.at(level), b.skills.get_mut(skill)) {
                                s.rank = s.rank.max(now);
                            }
                            scaling.push((skill.clone(), effect.clone()));
                        }
                    }
                }
            }
            if level == 1 {
                let source = state.class_name.clone().unwrap_or_else(|| "Class".into());
                pick(b, SLOT_TRAINED_SKILLS, &state.trained_skills, &source);
                b.creation_extra = extra;
            } else {
                // A Lore is raised in `lores`, where its rank is kept.
                let raised = state.increases.get(&level);
                if let Some(skill) = raised.filter(|id| !id.starts_with(LORE)) {
                    let s = b.skills.entry(skill.clone()).or_insert(TrainedSkill {
                        rank: Proficiency::Untrained,
                        source: String::new(),
                        increases: 0,
                    });
                    s.rank = s.rank.next();
                    s.increases += 1;
                }
                let gained = (state.build_modifier(Attribute::Int, level)
                    - state.build_modifier(Attribute::Int, level - 1))
                .max(0) as u32;
                let untrained = total.saturating_sub(b.skills.len() as u32);
                let count = (extra.len() as u32 + gained).min(untrained);
                if gained > 0 {
                    extra.push(Attribute::Int.name().to_string());
                }
                if count > 0 {
                    let earned = Earned {
                        count,
                        because: extra,
                    };
                    b.level_skills.insert(level, earned);
                }
                if let Some(picked) = state.level_skills.get(&level) {
                    let slot = crate::mechanics::slot_level_skills(level);
                    pick(b, &slot, picked, &format!("Level {level}"));
                }
            }
            for (skill, s) in &b.skills {
                for rank in [
                    Proficiency::Expert,
                    Proficiency::Master,
                    Proficiency::Legendary,
                ] {
                    if s.rank >= rank {
                        reached.entry((skill.clone(), rank)).or_insert(level);
                    }
                }
            }
        }
        // Never ask for more skills than are left to train.
        let left = total.saturating_sub(self.build.skills.len() as u32);
        self.build.asked.retain_mut(|a| {
            let picked = a.answer.as_ref().map_or(0, |x| x.ids.len() as u32);
            if let Question::Skills { count, .. } = &mut a.question {
                *count = (*count).min(picked + left);
                return *count > 0;
            }
            true
        });
        self.languages(&reached);
    }

    fn languages(&mut self, reached: &BTreeMap<(String, Proficiency), u32>) {
        let state = self.state;
        let mut need: BTreeMap<u32, u32> = BTreeMap::new();
        for level in 2..=state.level() as u32 {
            let int = |l| state.build_modifier(Attribute::Int, l).max(0);
            let gained = (int(level) - int(level - 1)).max(0) as u32;
            if gained > 0 {
                *need.entry(level).or_default() += gained;
            }
        }
        for (from, growth) in &self.growth {
            for rank in &growth.ranks {
                if let Some(level) = reached.get(&(growth.skill.clone(), *rank)) {
                    *need.entry((*level).max(*from)).or_default() += 1;
                }
            }
        }
        let own = state.ancestry.as_ref().and_then(|a| self.data.ancestry(a));
        let mut known: BTreeSet<&String> = own.iter().flat_map(|a| &a.languages).collect();
        known.extend(&state.chosen_languages);
        known.extend(&self.build.languages);
        known.extend(state.level_languages.values().flatten());
        let left = self.data.languages().len().saturating_sub(known.len()) as u32;
        // Never ask for more languages than are left to learn.
        for (level, count) in need {
            let picked = state.level_languages.get(&level).map_or(0, Vec::len) as u32;
            let count = count.min(picked + left);
            if count > 0 {
                self.build.level_languages.insert(level, count);
            }
        }
        self.build.asked.retain_mut(|a| {
            let picked = a.answer.as_ref().map_or(0, |x| x.ids.len() as u32);
            if let Question::Languages { count } = &mut a.question {
                *count = (*count).min(picked + left);
                return *count > 0;
            }
            true
        });
    }
}

fn trained(source: String) -> TrainedSkill {
    TrainedSkill {
        rank: Proficiency::Trained,
        source,
        increases: 0,
    }
}

fn pick(b: &mut Build, slot: &str, skills: &[String], source: &str) {
    for skill in skills {
        if let Some(owner) = b.skills.get(skill) {
            let owner = if owner.source.is_empty() {
                "a skill increase".to_string()
            } else {
                owner.source.clone()
            };
            b.duplicates.push((slot.to_string(), skill.clone(), owner));
        } else {
            b.skills.insert(skill.clone(), trained(source.to_string()));
        }
    }
}

/// Prefix of a weapon-group option ID; the rest is the group's name.
pub const GROUP: &str = "group:";
/// Prefix of a named specialty's option ID.
pub const PICK: &str = "pick:";
/// Prefix of a Lore's option ID.
pub const LORE: &str = "lore:";

pub fn resolve(state: &Pf2eState, data: &RulesData) -> Build {
    let mut walk = Walk {
        data,
        state,
        build: Build::default(),
        training: Vec::new(),
        growth: Vec::new(),
        lores: Vec::new(),
        used: BTreeSet::new(),
        generic: BTreeMap::new(),
    };
    if let Some((name, source)) = state.background_lore(data) {
        walk.lores.push((name, source, Vec::new()));
    }
    walk.holders();
    walk.train();
    walk.build.lores = raised_lores(state, std::mem::take(&mut walk.lores));
    walk.build
}

/// The rank a Lore reaches on its own, one step at each listed level.
pub fn lore_rank(increases_at: &[u32], level: u32) -> Proficiency {
    let steps = increases_at.iter().filter(|l| **l <= level).count();
    (0..steps).fold(Proficiency::Trained, |rank, _| rank.next())
}

/// Each Lore once, at the rank its sources and the player's skill increases
/// bring it to, level by level.
fn raised_lores(state: &Pf2eState, sources: Vec<(String, String, Vec<u32>)>) -> Vec<Lore> {
    let mut lores: Vec<(Lore, Vec<Vec<u32>>)> = Vec::new();
    for (name, source, increases_at) in sources {
        let known = lores
            .iter_mut()
            .find(|(l, _)| l.name.eq_ignore_ascii_case(&name));
        match known {
            Some((_, on_its_own)) => on_its_own.push(increases_at),
            None => {
                let lore = Lore {
                    name,
                    source,
                    rank: Proficiency::Trained,
                    increases: 0,
                };
                lores.push((lore, vec![increases_at]));
            }
        }
    }
    let raise = |(mut lore, on_its_own): (Lore, Vec<Vec<u32>>)| {
        for level in 1..=state.level() as u32 {
            for at in &on_its_own {
                lore.rank = lore.rank.max(lore_rank(at, level));
            }
            let raised = state.increases.get(&level);
            if raised.is_some_and(|id| lore.is(id)) {
                lore.rank = lore.rank.next();
                lore.increases += 1;
            }
        }
        lore
    };
    lores.into_iter().map(raise).collect()
}

impl Lore {
    pub fn option_id(&self) -> String {
        format!("{LORE}{}", self.name)
    }

    /// Whether this option ID names this Lore, however it was typed.
    pub fn is(&self, option: &str) -> bool {
        let name = option.strip_prefix(LORE);
        name.is_some_and(|n| n.eq_ignore_ascii_case(&self.name))
    }
}
