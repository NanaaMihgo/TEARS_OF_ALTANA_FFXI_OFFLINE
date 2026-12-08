//! Chat-log combat lines in the original battle-message wording.
//!
//! With `FFXI_UI_BATTLEMSG` naming a baked [`BattleMessages`] cache, the
//! engine's battle events are written with the owned templates (hit 1, miss
//! 15, defeat 6 / 97, experience 8, start casting 3, spell damage 2, resist 85,
//! ability use 100 / 101 with weapon-skill damage 185 / 188, magic burst 252,
//! recovery 7 / 24, interruption 16, ranged 352 / 354, skillchain 288-301,
//! level up 9 / level down 11; re721: critical hit 67, parry 70, shield
//! block 69 with the damage taken 264).
//!
//! re721: a melee hit takes the facts the host pushed ahead of it
//! ([`world_core::battle::annotate`]): a critical is message 67 ("The Wild
//! Rabbit scores a critical hit! Roland takes 9 points of damage."), a
//! parry message 70 in place of the miss, a shield block message 69 and then
//! 264 (or 67) for the damage that passed. A guard has no owned line (the
//! original shows a guarded hit as an ordinary hit); its hit keeps message 1.
//! Joined facts write no line of their own.
//!
//! re723: a melee hit's added effect (an enspell's share, message 163 after
//! the hit with the hit's own share), the player's spikes (44) and counter
//! (33) or Retaliation (536) follow the hit's line. A field monster's spell
//! takes the owned casting lines: 327 (on a target) or 3 (on itself) at its
//! start, 16 at an interruption, 2 for damage, 7 for a heal, 85 when fully
//! resisted, 42 for an enfeeble that took hold and 75 for one that did not.
//! Events without an original counterpart, or without the values a template
//! needs, keep the engine's authored text.
//!
//! A skillchain arrives in the original as the additional effect of the
//! closing weapon skill, with its own damage ("Skillchain: Light." then
//! "The Wild Rabbit takes n points of damage."). The engine's chains deal no
//! damage of their own (they open the burst window), so only the first line
//! of the chain's message is written.
use asset_cache::ui_combat::BattleMessages;
use formats::battle_message::{render, Context, Entity, Param};
use std::sync::{Arc, OnceLock};
use world_core::battle::{Annotation, Entry, Kind, MeleeDetail, Source};
use world_core::melee_skills::Skill;
use world_core::monster_skills::Holder;
use world_core::practice::Opponent;

static TABLE: OnceLock<Option<Arc<BattleMessages>>> = OnceLock::new();

/// The owned table from `FFXI_UI_BATTLEMSG`, read once.
pub fn table() -> Option<&'static BattleMessages> {
    TABLE
        .get_or_init(|| {
            let path = std::env::var_os("FFXI_UI_BATTLEMSG")?;
            match asset_cache::ui_combat::read_messages(std::path::Path::new(&path)) {
                Ok(m) => {
                    log::info!(
                        "owned battle messages loaded: {} templates; source DAT reads disabled",
                        m.entries.len()
                    );
                    Some(Arc::new(m))
                }
                Err(e) => {
                    log::error!("battle messages: {e}; keeping the authored log text");
                    None
                }
            }
        })
        .as_deref()
}

/// Names the log needs from presentation state.
pub struct Names<'a> {
    pub player: &'a str,
    /// re721: the character's body takes the feminine pronoun.
    pub player_female: bool,
    /// Display name and whether it takes the article ("the Wild Rabbit").
    pub opponent: &'a dyn Fn(Opponent) -> (String, bool),
}

fn spell(source: Source) -> Option<&'static str> {
    matches!(source, Source::Real(_) | Source::Prototype(_)).then(|| source.label())
}
fn skill(source: Source) -> Option<&'static str> {
    matches!(
        source,
        Source::FastBlade
            | Source::HeavySwing
            | Source::WaspSting
            | Source::ThousandNeedles
            | Source::Combo
            | Source::WeaponSkill(_)
            | Source::Shadow(_)
            | Source::MonsterSkill(_)
    )
    .then(|| source.label())
}

/// re784: the client status id of a retail weapon skill's added effect
/// (LandSandBoat's `xi.effect` ids).
pub fn weapon_skill_status_id(status: world_core::retail_weapon_skills::Status) -> u16 {
    use world_core::retail_weapon_skills::Status as S;
    match status {
        S::Sleep => 2,
        S::Poison => 3,
        S::Paralysis => 4,
        S::Blindness => 5,
        S::Silence => 6,
        S::Stun => 10,
        S::Bind => 11,
        S::Weight => 12,
        S::Choke => 131,
        S::IntDown => 140,
        S::AccuracyDown => 146,
        S::AttackDown => 147,
        S::EvasionDown => 148,
        S::DefenseDown => 149,
        S::MagicAttackDown => 167,
        S::MagicDefenseDown => 168,
        S::MagicEvasionDown => 404,
        S::Plague => 31,
        S::CriticalEvasionDown => 298,
    }
}

/// re919: a craft's in-text skill name: the owned one (skill id 48 + the
/// craft, "leatherworking"), else the engine's lowercase name.
pub fn craft_name(table: &BattleMessages, craft: world_core::crafting::Craft) -> String {
    table
        .crafting
        .as_ref()
        .and_then(|c| c.name(48 + craft as usize))
        .map_or_else(|| craft.log_name().to_string(), str::to_string)
}

/// re919: the owned system line of a synthesis failure or cancel (rows 10,
/// 9, 13, 16 of `ROM/165/72`) or result (rows 160 synthesized, 164 lost of
/// `ROM/27/76`; ENGINE: a desynthesis takes 169 "You obtained", as no
/// owned desynthesis line was found), with the engine's item names;
/// `None` for the engine's own cancels (missing materials, no room) and
/// without a version 4 cache.
pub fn synthesis_line(table: &BattleMessages, kind: &Kind) -> Option<String> {
    use world_core::crafting::{item_name, Cancel};
    let text = table.crafting.as_ref()?;
    match *kind {
        Kind::Synthesized { item, count, .. } => {
            return text.result(160, u32::from(count), &item_name(item))
        }
        Kind::Desynthesized { item, count, .. } => {
            return text.result(169, u32::from(count), &item_name(item))
        }
        Kind::SynthesisLost { item } => return text.result(164, 1, &item_name(item)),
        _ => {}
    }
    let row = match kind {
        Kind::SynthesisFailed => 10,
        Kind::SynthesisCanceled(Cancel::BadRecipe) => 9,
        Kind::SynthesisCanceled(Cancel::SkillTooLow) => 13,
        Kind::SynthesisCanceled(Cancel::RareItem) => 16,
        _ => return None,
    };
    text.line(row).map(str::to_string)
}

/// re919: a crafting entry's line for the Synthesis window's notice: the
/// owned wording where the cache has it, else the engine's.
pub fn craft_notice(kind: &Kind) -> String {
    let Some(t) = table() else {
        return kind.line();
    };
    if let Some(l) = synthesis_line(t, kind) {
        return l;
    }
    match kind {
        Kind::CraftSkill(change) => {
            use world_core::crafting::Change;
            let craft = match change {
                Change::Gain { craft, .. }
                | Change::Level { craft, .. }
                | Change::Drop { craft, .. } => *craft,
            };
            kind.line().replace(craft.log_name(), &craft_name(t, craft))
        }
        _ => kind.line(),
    }
}

/// The original skillchain message of a chain (288 Light .. 301 Impaction;
/// 302 is a chain the engine does not form).
pub fn skillchain_message(chain: world_core::skillchains::Chain) -> u16 {
    use world_core::skillchains::Chain as C;
    match chain {
        C::Light => 288,
        C::Darkness => 289,
        C::Gravitation => 290,
        C::Fragmentation => 291,
        C::Distortion => 292,
        C::Fusion => 293,
        C::Compression => 294,
        C::Liquefaction => 295,
        C::Induration => 296,
        C::Reverberation => 297,
        C::Transfixion => 298,
        C::Scission => 299,
        C::Detonation => 300,
        C::Impaction => 301,
    }
}

/// The original lines for `entry`, and whether `next` was folded into them
/// (unannotated: the tests' entry point).
#[cfg(test)]
pub fn lines(
    table: &BattleMessages,
    entry: &Kind,
    next: Option<&Kind>,
    names: &Names,
) -> Option<(Vec<String>, bool)> {
    lines_annotated(table, entry, next, names, Annotation::None)
}
/// [`lines`] with the entry's re721 melee annotation.
pub fn lines_annotated(
    table: &BattleMessages,
    entry: &Kind,
    next: Option<&Kind>,
    names: &Names,
    annotation: Annotation,
) -> Option<(Vec<String>, bool)> {
    let player = Entity {
        name: names.player,
        article: false,
        plural: false,
        female: names.player_female,
    };
    let foe = |o: Opponent| (names.opponent)(o);
    let one = |id: u16, actor: Entity, target: Entity, params: [Param; 4]| {
        render(
            table.entry(id)?,
            &Context {
                actor,
                target,
                params,
            },
        )
    };
    let n = Param::Number;
    let s = Param::Name;
    let none = Param::None;
    let single = |v: Option<Vec<String>>| v.map(|l| (l, false));
    // re768: a monster TP move's status holder, as a message entity.
    let companion = |m: world_core::party::Member| Entity {
        name: world_core::party_battle::label(m),
        article: false,
        plural: false,
        female: false,
    };
    let holder_name = |h: Holder| -> Option<(String, bool)> {
        match h {
            Holder::Friendly(0) => None,
            Holder::Friendly(m) => world_core::party::Member::decode(m)
                .ok()
                .map(|m| (world_core::party_battle::label(m).to_string(), false)),
            Holder::Monster(id) => Some(foe(Opponent::Area(id))),
        }
    };
    // The status a move's entry is followed by (same tick, owned names).
    let landed = |holder: Holder| match next {
        Some(&Kind::MonsterStatus {
            holder: h,
            status,
            gained: true,
        }) if h == holder => table.status(status.id()),
        _ => None,
    };
    match *entry {
        // re768: a monster TP move whose status took hold: 242 ("uses X.
        // Target is <status>.") when it dealt nothing, else its damage line
        // 185 and 277 ("Target is <status>."); a buff on itself 186 ("gains
        // the effect of <status>.").
        Kind::Hit {
            opponent,
            outgoing: false,
            amount,
            source: Source::MonsterSkill(skill),
            ..
        } if landed(Holder::Friendly(0)).is_some() => {
            let (noun, predicate) = landed(Holder::Friendly(0))?;
            let (name, article) = foe(opponent);
            let actor = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            let status = Param::Status(noun, predicate);
            let lines = if amount == 0 {
                one(242, actor, player, [s(skill.name()), status, none, none])?
            } else {
                let mut l = one(
                    185,
                    actor,
                    player,
                    [s(skill.name()), n(amount.into()), none, none],
                )?;
                l.extend(one(277, actor, player, [none, status, none, none])?);
                l
            };
            Some((lines, true))
        }
        Kind::MonsterSkill {
            opponent,
            skill,
            recipient,
            amount,
        } if landed(match recipient {
            world_core::monster_skills::Recipient::Companion(m) => Holder::Friendly(m as u8),
            world_core::monster_skills::Recipient::Itself => Holder::Monster(opponent.npc_id()),
        })
        .is_some() =>
        {
            let (name, article) = foe(opponent);
            let actor = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            let (target, holder) = match recipient {
                world_core::monster_skills::Recipient::Companion(m) => {
                    (companion(m), Holder::Friendly(m as u8))
                }
                world_core::monster_skills::Recipient::Itself => {
                    (actor, Holder::Monster(opponent.npc_id()))
                }
            };
            let (noun, predicate) = landed(holder)?;
            let status = Param::Status(noun, predicate);
            let lines = match recipient {
                world_core::monster_skills::Recipient::Itself => {
                    one(186, actor, target, [s(skill.name()), status, none, none])?
                }
                _ if amount == 0 => one(242, actor, target, [s(skill.name()), status, none, none])?,
                _ => {
                    let mut l = one(
                        185,
                        actor,
                        target,
                        [s(skill.name()), n(amount.into()), none, none],
                    )?;
                    l.extend(one(277, actor, target, [none, status, none, none])?);
                    l
                }
            };
            Some((lines, true))
        }
        // re768: a status that took hold without its move's line (277), or
        // wore off (206, also a Sleep broken by damage).
        Kind::MonsterStatus {
            holder,
            status,
            gained,
        } => {
            let (noun, predicate) = table.status(status.id())?;
            let named = holder_name(holder);
            let target = named.as_ref().map_or(player, |(name, article)| Entity {
                name,
                article: *article,
                plural: false,
                female: false,
            });
            let status = Param::Status(noun, predicate);
            single(if gained {
                one(277, target, target, [none, status, none, none])
            } else {
                one(206, target, target, [status, none, none, none])
            })
        }
        Kind::Hit {
            opponent,
            outgoing,
            amount,
            source,
            ..
        } => {
            let (name, article) = foe(opponent);
            let other = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            let (actor, target) = if outgoing {
                (player, other)
            } else {
                (other, player)
            };
            let detail = match annotation {
                Annotation::Melee(d) => d,
                _ => MeleeDetail::default(),
            };
            // re723: the hit's own share; an enspell's follows as message
            // 163, then the player's spikes and counter.
            let added = match detail.added {
                Some(world_core::battle::AddedKind::Damage { amount: a, .. })
                    if source == Source::Strike =>
                {
                    a.min(amount)
                }
                _ => 0,
            };
            let amount = amount - added;
            let landed = amount > 0 || added > 0;
            let mut extra = Vec::new();
            if source == Source::Strike {
                if added > 0 {
                    extra.extend(one(
                        163,
                        actor,
                        target,
                        [none, none, n(added.into()), none],
                    )?);
                }
                if let Some((_, spiked)) = detail.spikes {
                    extra.extend(one(
                        44,
                        actor,
                        target,
                        [none, none, none, n(spiked.into())],
                    )?);
                }
                if let Some((countered, retaliation)) = detail.counter {
                    extra.extend(one(
                        if retaliation { 536 } else { 33 },
                        actor,
                        target,
                        [none, none, none, n(countered.into())],
                    )?);
                }
            }
            let damage = [none, n(amount.into()), none, none];
            if source == Source::Strike && detail.defense == Some(Skill::Shield) {
                // The block, then the damage that passed (67 if critical).
                let mut l = one(69, actor, target, [none; 4])?;
                if landed {
                    l.extend(one(
                        if detail.critical { 67 } else { 264 },
                        actor,
                        target,
                        damage,
                    )?);
                }
                l.extend(extra);
                return Some((l, false));
            }
            let lines = match source {
                Source::Strike if detail.defense == Some(Skill::Parry) && !landed => {
                    one(70, actor, target, [none; 4])
                }
                Source::Strike if detail.critical && landed => one(67, actor, target, damage),
                Source::Strike => one(if landed { 1 } else { 15 }, actor, target, damage),
                Source::Ranged => one(
                    if landed { 352 } else { 354 },
                    actor,
                    target,
                    [none, n(amount.into()), none, none],
                ),
                // re778: a gaze the player avoided (189, LandSandBoat's
                // SKILL_NO_EFFECT), else the miss line.
                Source::MonsterSkill(m) if !landed && m.definition().gaze => {
                    one(189, actor, target, [s(m.name()), none, none, none])
                        .or_else(|| one(188, actor, target, [s(m.name()), n(0), none, none]))
                }
                _ if skill(source).is_some() => one(
                    if landed { 185 } else { 188 },
                    actor,
                    target,
                    [s(skill(source)?), n(amount.into()), none, none],
                ),
                _ if spell(source).is_some() && landed => one(
                    2,
                    actor,
                    target,
                    [s(spell(source)?), n(amount.into()), none, none],
                ),
                _ => None,
            };
            lines.map(|mut l| {
                l.extend(extra);
                (l, false)
            })
        }
        // re723: a field monster's spell, in the owned casting wording.
        Kind::MonsterSpell {
            opponent,
            spell,
            event,
        } => {
            use world_core::battle::{MonsterSpellEvent as Ev, SpellTarget};
            let (name, article) = foe(opponent);
            let caster = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            let entity = |t: SpellTarget| match t {
                SpellTarget::Player => player,
                SpellTarget::Itself => caster,
                SpellTarget::Companion(m) => Entity {
                    name: world_core::party_battle::label(m),
                    article: false,
                    plural: false,
                    female: false,
                },
            };
            let label = Source::Real(spell).label();
            single(match event {
                Ev::Casting(SpellTarget::Itself) => {
                    one(3, caster, caster, [none, s(label), none, none])
                }
                Ev::Casting(t) => one(327, caster, entity(t), [none, s(label), none, none]),
                Ev::Interrupted => one(16, caster, caster, [none; 4]),
                Ev::Resisted(t) => one(85, caster, entity(t), [s(label), none, none, none]),
                Ev::Enfeebled { target, applied } => one(
                    if applied { 42 } else { 75 },
                    caster,
                    entity(target),
                    [s(label), none, none, none],
                ),
                Ev::Healed(amount) => {
                    one(7, caster, caster, [s(label), n(amount.into()), none, none])
                }
                Ev::Damaged(m, amount) => one(
                    2,
                    caster,
                    entity(SpellTarget::Companion(m)),
                    [s(label), n(amount.into()), none, none],
                ),
            })
        }
        // re717: a monster TP move on a companion takes the weapon-skill
        // damage wording (185 / 188) with the companion as its target.
        Kind::MonsterSkill {
            opponent,
            skill,
            recipient: world_core::monster_skills::Recipient::Companion(m),
            amount,
        } => {
            let (name, article) = foe(opponent);
            let actor = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            let target = Entity {
                name: world_core::party_battle::label(m),
                article: false,
                plural: false,
                female: false,
            };
            // re778: a gaze the companion avoided takes 189.
            single(if amount == 0 && skill.definition().gaze {
                one(189, actor, target, [s(skill.name()), none, none, none])
                    .or_else(|| one(188, actor, target, [s(skill.name()), n(0), none, none]))
            } else {
                one(
                    if amount > 0 { 185 } else { 188 },
                    actor,
                    target,
                    [s(skill.name()), n(amount.into()), none, none],
                )
            })
        }
        Kind::Healed { amount, source } => single(match spell(source) {
            Some(label) => one(7, player, player, [s(label), n(amount.into()), none, none]),
            None => one(24, player, player, [none, n(amount.into()), none, none]),
        }),
        Kind::Casting(source) => single(one(
            3,
            player,
            player,
            [none, s(spell(source)?), none, none],
        )),
        Kind::Interrupted(source) => {
            spell(source)?;
            single(one(16, player, player, [none; 4]))
        }
        Kind::Won { opponent, xp, .. } => {
            let (name, article) = foe(opponent);
            let target = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            let mut l = one(6, player, target, [none; 4])?;
            if xp > 0 {
                l.extend(one(8, player, player, [n(xp), none, none, none])?);
            }
            Some((l, false))
        }
        // Stage S3k: level up 9 / level down 11 (the new level as param 0).
        Kind::Level { level, up, .. } => single(one(
            if up { 9 } else { 11 },
            player,
            player,
            [n(level.into()), none, none, none],
        )),
        // re876: a craft skill rose 38, reached a level 53, dropped 310
        // (the skill's name as parameter 0, the amount or level as 1).
        // re919: the skill's owned name (version 4 cache), else the
        // engine's.
        Kind::CraftSkill(change) => {
            use world_core::crafting::Change;
            let (id, craft, value) = match change {
                Change::Gain { craft, amount, .. } => (38, craft, u32::from(amount)),
                Change::Level { craft, level } => (53, craft, u32::from(level)),
                Change::Drop { craft, amount, .. } => (310, craft, u32::from(amount)),
            };
            single(one(
                id,
                player,
                player,
                [s(&craft_name(table, craft)), n(value), none, none],
            ))
        }
        // re919: the owned synthesis system lines (version 4 cache).
        Kind::SynthesisFailed
        | Kind::SynthesisCanceled(_)
        | Kind::Synthesized { .. }
        | Kind::Desynthesized { .. }
        | Kind::SynthesisLost { .. } => synthesis_line(table, entry).map(|l| (vec![l], false)),
        Kind::Lost(opponent) => {
            let (name, article) = foe(opponent);
            let actor = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            single(one(97, actor, player, [none; 4]))
        }
        Kind::MagicResisted {
            spell,
            opponent,
            divisor: 0,
        } => {
            let (name, article) = foe(opponent);
            let target = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            let label = Source::Real(spell).label();
            single(one(85, player, target, [s(label), none, none, none]))
        }
        Kind::MagicBurst {
            opponent, spell, ..
        } => {
            let Some(Kind::Hit {
                opponent: hit,
                outgoing: true,
                amount,
                source: Source::Real(cast),
                ..
            }) = next.copied()
            else {
                return None;
            };
            if hit != opponent || cast != spell || amount == 0 {
                return None;
            }
            let (name, article) = foe(opponent);
            let target = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            let label = Source::Real(spell).label();
            one(
                252,
                player,
                target,
                [s(label), n(amount.into()), none, none],
            )
            .map(|l| (l, true))
        }
        // re784: a retail close's own damage takes the whole owned message
        // ("Skillchain: Light." then "<target> takes n points of damage.").
        Kind::Skillchain {
            chain,
            opponent,
            damage,
        } if damage > 0 => {
            let (name, article) = foe(opponent);
            let target = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            single(one(
                skillchain_message(chain),
                player,
                target,
                [n(damage.into()), none, none, none],
            ))
        }
        // re784: a retail weapon skill's added effect: 277 ("<target> is
        // <status>.") with the status's owned name.
        Kind::WeaponSkillStatus {
            opponent, status, ..
        } => {
            let (noun, predicate) = table.status(weapon_skill_status_id(status))?;
            let (name, article) = foe(opponent);
            let target = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            single(one(
                277,
                player,
                target,
                [Param::Status(noun, predicate), none, none, none],
            ))
        }
        Kind::Skillchain { chain, .. } => {
            let entry = table.entry(skillchain_message(chain))?;
            let first = &entry[..=entry.iter().position(|c| *c == 0x07)?];
            single(render(
                first,
                &Context {
                    actor: player,
                    target: player,
                    params: [none; 4],
                },
            ))
        }
        // re765: a Steal that takes nothing (a failed roll or a target with
        // nothing to steal) is message 153; a Mug that lands 110 with its
        // damage, one that fails 244 (LandSandBoat's thief scripts send
        // these).
        Kind::Steal {
            target,
            result: world_core::steal::Attempt::Failed | world_core::steal::Attempt::NoItem,
        } => {
            let (name, article) = foe(Opponent::Area(target));
            let target = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            single(one(153, player, target, [s("Steal"), none, none, none]))
        }
        Kind::Mug { target, damage } => {
            let (name, article) = foe(Opponent::Area(target));
            let target = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            single(if damage == 0 {
                one(244, player, target, [none; 4])
            } else {
                one(
                    110,
                    player,
                    target,
                    [s("Mug"), n(damage.into()), none, none],
                )
            })
        }
        Kind::JobAbility {
            ability,
            cancelled: false,
        } => single(one(
            100,
            player,
            player,
            [s(ability.definition().label), none, none, none],
        )),
        // re830: a monster readies its TP move (LandSandBoat's category 7
        // start, message 43 "readies"), its target the party.
        Kind::MonsterReadies { opponent, skill } => {
            let (name, article) = foe(opponent);
            let actor = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            // re831: message 43 names the move in its second parameter.
            single(one(43, actor, player, [none, s(skill.name()), none, none]))
        }
        // re830: an alter ego readies its TP move (message 43 as well).
        Kind::CompanionAction(world_core::party_battle::Event::Readies(m, skill)) => {
            let name = world_core::party_battle::label(m);
            let actor = Entity {
                name,
                article: false,
                plural: false,
                female: false,
            };
            let label = world_core::trust::skill_name(skill);
            single(one(43, actor, actor, [none, s(&label), none, none]))
        }
        _ => None,
    }
}

/// Flattened log lines of `entries` (newest last): original wording where it
/// applies, `fallback` otherwise.
pub fn render_entries(
    table: Option<&BattleMessages>,
    entries: &[&Entry],
    names: &Names,
    fallback: &dyn Fn(&Entry) -> String,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip = false;
    let annotations = world_core::battle::annotate(entries.iter().copied());
    for (i, entry) in entries.iter().enumerate() {
        if std::mem::take(&mut skip) {
            continue;
        }
        // re721: a fact joined into its hit writes nothing of its own; a
        // critical whose hit landed nothing has no original line either.
        if table.is_some()
            && (annotations[i] == Annotation::Joined || matches!(entry.kind, Kind::Critical { .. }))
        {
            continue;
        }
        let next = entries
            .get(i + 1)
            .filter(|n| n.tick == entry.tick)
            .map(|n| &n.kind);
        match table.and_then(|t| lines_annotated(t, &entry.kind, next, names, annotations[i])) {
            Some((l, folded)) => {
                out.extend(l);
                skip = folded;
            }
            // A line the install does not give (an owned line hidden) is
            // left out.
            None => {
                let line = fallback(entry);
                if !line.is_empty() {
                    out.push(line);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table() -> BattleMessages {
        let mut entries = vec![Vec::new(); formats::battle_message::ENTRIES];
        let set = |e: &mut Vec<Vec<u8>>, id: usize, s: &[u8]| e[id] = s.to_vec();
        set(&mut entries, 1, b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[hits/hit] \x7f\x88\x01[the /]\x01\x01\x11 for \x12\x01 point\x7f\x86\x01[/s] of damage.\x7f\x31\x00\x07");
        set(
            &mut entries,
            6,
            b"\x01\x01\x10 defeats \x7f\x88\x01[the /]\x01\x01\x11.\x07",
        );
        set(
            &mut entries,
            8,
            b"\x01\x01\x10 gains \x12\x00 experience point\x7f\x86\x00[/s].\x07",
        );
        set(
            &mut entries,
            43,
            b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[readies/ready] \x16\x01.\x7f\x31\x00\x07",
        );
        set(&mut entries, 185, b"\x7f\x88\x00[The /]\x01\x01\x10 uses \x10\x00.\x07\x7f\x88\x01[The /]\x01\x01\x11 takes \x12\x01 point\x7f\x86\x01[/s] of damage.\x07");
        set(&mut entries, 252, b"\x01\x01\x10 casts \x10\x00.\x07Magic Burst! \x7f\x88\x01[The /]\x01\x01\x11 takes \x12\x01 points of damage.\x07");
        BattleMessages {
            entries,
            statuses: Vec::new(),
            crafting: None,
        }
    }

    /// re765: Steal's and Mug's failures and Mug's damage take the owned
    /// templates 153, 244 and 110 (their control codes as the owned table
    /// holds them); a successful Steal keeps the authored line.
    #[test]
    fn steal_and_mug_results_take_their_owned_messages() {
        let mut t = table();
        t.entries[110] = b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[uses/use] \x7f\x8f\x00.\x07\x7f\x84\x00\x7f\x88\x01[The /]\x01\x01\x11 \x7f\x87\x01[takes/take] \x12\x01 point\x7f\x86\x01[/s] of damage.\x7f1\x00\x07".to_vec();
        t.entries[153] = b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[uses/use] \x7f\x8f\x00.\x07\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[fails/fail] to steal from \x7f\x88\x01[the /]\x01\x01\x11.\x7f1\x00\x07".to_vec();
        t.entries[244] = b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[fails/fail] to mug \x7f\x88\x01[the /]\x01\x01\x11.\x7f1\x00\x07".to_vec();
        let foe = |_: Opponent| ("Orcish Fodder".to_string(), true);
        let names = Names {
            player: "Aldric",
            player_female: false,
            opponent: &foe,
        };
        let target = 0x0106_4046;
        let steal = |result| Kind::Steal { target, result };
        use world_core::steal::Attempt;
        for result in [Attempt::Failed, Attempt::NoItem] {
            assert_eq!(
                lines(&t, &steal(result), None, &names).unwrap().0,
                [
                    "Aldric uses Steal.",
                    "Aldric fails to steal from the Orcish Fodder."
                ]
            );
        }
        assert!(lines(&t, &steal(Attempt::Unavailable), None, &names).is_none());
        assert_eq!(
            lines(&t, &Kind::Mug { target, damage: 0 }, None, &names)
                .unwrap()
                .0,
            ["Aldric fails to mug the Orcish Fodder."]
        );
        assert_eq!(
            lines(&t, &Kind::Mug { target, damage: 9 }, None, &names)
                .unwrap()
                .0,
            [
                "Aldric uses Mug.",
                "The Orcish Fodder takes 9 points of damage."
            ]
        );
    }

    /// re831: message 43 ("readies") names the move in its second
    /// parameter, for a monster and for an alter ego (re830 passed it first,
    /// so the owned line never rendered and the log fell back to the
    /// authored "Enemy 01068046 readies Howl.").
    #[test]
    fn readying_takes_owned_message_43() {
        let t = table();
        let foe = |_: Opponent| ("Orcish Fighter".to_string(), true);
        let names = Names {
            player: "Aldric",
            player_female: false,
            opponent: &foe,
        };
        let foot = world_core::monster_skills::table().skills("rabbit")[0];
        let ready = Kind::MonsterReadies {
            opponent: Opponent::Area(0x0106_8046),
            skill: foot,
        };
        assert_eq!(
            lines(&t, &ready, None, &names).unwrap().0,
            [format!("The Orcish Fighter readies {}.", foot.name())]
        );
        let ego = Kind::CompanionAction(world_core::party_battle::Event::Readies(
            world_core::party::Member::SanDoriaVanguard,
            3198,
        ));
        let line = &lines(&t, &ego, None, &names).unwrap().0[0];
        assert!(line.contains(" readies ") && line.ends_with('.'), "{line}");
    }

    /// re768: a monster TP move's status: 242 when the move dealt nothing,
    /// 185 then 277 after damage, 186 for a buff on itself, each folding the
    /// status entry; 206 when it wears off (also on a companion and a
    /// monster). The templates as the owned table holds them; without the
    /// owned status names the authored text stays.
    #[test]
    fn move_statuses_take_their_owned_messages() {
        let mut t = table();
        t.entries[185] = b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[uses/use] \x16\x00.\x07\x7f\x84\x00\x7f\x88\x01[The /]\x01\x01\x11 \x7f\x87\x01[takes/take] \x12\x01 point\x7f\x86\x01[/s] of damage.\x7f1\x00\x07".to_vec();
        t.entries[186] = b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[uses/use] \x16\x00.\x07\x7f\x84\x00\x7f\x88\x01[The /]\x01\x01\x11 \x7f\x87\x01[gains/gain] the effect of \x01\x05\x13\x82\x81\x80\x80.\x7f1\x00\x07".to_vec();
        t.entries[206] = b"\x7f\x88\x01[The /]\x01\x01\x11\x7f\x87\x01['s/'] \x01\x05\x13\x82\x80\x80\x80 effect wears off.\x7f1\x00\x07".to_vec();
        t.entries[242] = b"\x7f\x84\x00\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[uses/use] \x16\x00.\x07\x7f\x88\x01[The /]\x01\x01\x11 \x7f\x87\x01[is/are] \x01\x05\x14\x82\x81\x80\x80.\x7f1\x00\x07".to_vec();
        t.entries[277] = b"\x7f\x88\x01[The /]\x01\x01\x11 \x7f\x87\x01[is/are] \x01\x05\x14\x82\x81\x80\x80.\x7f1\x00\x07".to_vec();
        let plain = t.clone();
        use asset_cache::ui_combat::StatusName;
        use world_core::monster_skills::Status;
        t.statuses = asset_cache::ui_combat::status_ids()
            .into_iter()
            .map(|id| {
                let (noun, predicate) = match id {
                    2 => ("sleep", "asleep"),
                    10 => ("stun", "stunned"),
                    93 => ("Defense Boost", "defense-boosted"),
                    141 => ("MND Down", "afflicted with MND Down"),
                    _ => ("other", "othered"),
                };
                StatusName {
                    id,
                    noun: noun.into(),
                    predicate: predicate.into(),
                }
            })
            .collect();
        let foe = |_: Opponent| ("Mandragora".to_string(), true);
        let names = Names {
            player: "Aldric",
            player_female: false,
            opponent: &foe,
        };
        let o = Opponent::Area(0x0106_4006);
        let tm = world_core::monster_skills::table();
        let find = |family: &str, name: &str| {
            tm.skills(family)
                .into_iter()
                .find(|s| s.name() == name)
                .unwrap()
        };
        let hit = |skill, amount| Kind::Hit {
            opponent: o,
            outgoing: false,
            amount,
            source: Source::MonsterSkill(skill),
            braced: false,
        };
        let status = |holder, status, gained| Kind::MonsterStatus {
            holder,
            status,
            gained,
        };
        let flower = find("mandragora", "Dream Flower");
        let sleep = status(Holder::Friendly(0), Status::Sleep, true);
        assert_eq!(
            lines(&t, &hit(flower, 0), Some(&sleep), &names).unwrap(),
            (
                vec![
                    "The Mandragora uses Dream Flower.".to_string(),
                    "Aldric is asleep.".to_string()
                ],
                true
            )
        );
        let scream = find("mandragora", "Scream");
        let mnd = status(Holder::Friendly(1), Status::MndDown, true);
        let on_companion = Kind::MonsterSkill {
            opponent: o,
            skill: scream,
            recipient: world_core::monster_skills::Recipient::Companion(
                world_core::party::Member::ALL[0],
            ),
            amount: 0,
        };
        let companion = world_core::party_battle::label(world_core::party::Member::ALL[0]);
        assert_eq!(
            lines(&t, &on_companion, Some(&mnd), &names).unwrap().0,
            [
                "The Mandragora uses Scream.".to_string(),
                format!("{companion} is afflicted with MND Down.")
            ]
        );
        let tail = find("lizard", "Tail Blow");
        let stun = status(Holder::Friendly(0), Status::Stun, true);
        assert_eq!(
            lines(&t, &hit(tail, 12), Some(&stun), &names).unwrap().0,
            [
                "The Mandragora uses Tail Blow.",
                "Aldric takes 12 points of damage.",
                "Aldric is stunned."
            ]
        );
        let guard = find("crab", "Scissor Guard");
        let itself = Kind::MonsterSkill {
            opponent: o,
            skill: guard,
            recipient: world_core::monster_skills::Recipient::Itself,
            amount: 0,
        };
        let boost = status(Holder::Monster(o.npc_id()), Status::DefenseBoost, true);
        assert_eq!(
            lines(&t, &itself, Some(&boost), &names).unwrap().0,
            [
                "The Mandragora uses Scissor Guard.",
                "The Mandragora gains the effect of Defense Boost."
            ]
        );
        assert_eq!(
            lines(
                &t,
                &status(Holder::Friendly(0), Status::Sleep, false),
                None,
                &names
            )
            .unwrap()
            .0,
            ["Aldric's sleep effect wears off."]
        );
        assert_eq!(
            lines(
                &t,
                &status(Holder::Monster(o.npc_id()), Status::DefenseBoost, false),
                None,
                &names
            )
            .unwrap()
            .0,
            ["The Mandragora's Defense Boost effect wears off."]
        );
        // A status entry for another holder does not fold into the move.
        let other = status(Holder::Friendly(2), Status::Sleep, true);
        assert!(lines(&t, &hit(flower, 0), Some(&other), &names).is_none_or(|l| !l.1));
        // A version 1 cache (no status names) keeps the authored text.
        assert!(lines(&plain, &hit(flower, 0), Some(&sleep), &names).is_none_or(|l| !l.1));
        assert!(lines(&plain, &sleep, None, &names).is_none());
    }

    #[test]
    fn engine_events_take_original_wording_and_fold_bursts() {
        let t = table();
        let foe = |_: Opponent| ("Wild Rabbit".to_string(), true);
        let names = Names {
            player: "Aldric",
            player_female: false,
            opponent: &foe,
        };
        let o = Opponent::Area(0x0100_0001);
        let hit = |outgoing, amount, source| Kind::Hit {
            opponent: o,
            outgoing,
            amount,
            source,
            braced: false,
        };
        assert_eq!(
            lines(&t, &hit(true, 12, Source::Strike), None, &names).unwrap(),
            (
                vec!["Aldric hits the Wild Rabbit for 12 points of damage.".to_string()],
                false
            )
        );
        assert_eq!(
            lines(&t, &hit(false, 1, Source::Strike), None, &names)
                .unwrap()
                .0,
            ["The Wild Rabbit hits Aldric for 1 point of damage."]
        );
        assert!(
            lines(&t, &hit(true, 0, Source::Strike), None, &names).is_none(),
            "an empty template keeps the authored text"
        );
        // re717: a monster TP move takes the weapon-skill wording.
        let foot = world_core::monster_skills::table().skills("rabbit")[0];
        assert_eq!(
            lines(
                &t,
                &hit(false, 14, Source::MonsterSkill(foot)),
                None,
                &names
            )
            .unwrap()
            .0,
            [
                "The Wild Rabbit uses Foot Kick.",
                "Aldric takes 14 points of damage."
            ]
        );
        let won = Kind::Won {
            opponent: o,
            xp: 30,
            job: None,
        };
        assert_eq!(
            lines(&t, &won, None, &names).unwrap().0,
            [
                "Aldric defeats the Wild Rabbit.",
                "Aldric gains 30 experience points."
            ]
        );
        let spell = world_core::spellbook::Spell::Stone;
        let burst = Kind::MagicBurst {
            chain: world_core::skillchains::Chain::Scission,
            opponent: o,
            spell,
        };
        let entries = [
            Entry {
                presentation: None,
                sequence: 0,
                tick: 5,
                kind: burst,
            },
            Entry {
                presentation: None,
                sequence: 1,
                tick: 5,
                kind: hit(true, 40, Source::Real(spell)),
            },
            Entry {
                presentation: None,
                sequence: 2,
                tick: 6,
                kind: Kind::Stopped(o),
            },
        ];
        let refs: Vec<&Entry> = entries.iter().collect();
        let out = render_entries(Some(&t), &refs, &names, &|e| e.kind.line());
        assert_eq!(
            out,
            [
                "Aldric casts Stone.",
                "Magic Burst! The Wild Rabbit takes 40 points of damage.",
                &Kind::Stopped(o).line()
            ]
        );
        let plain = render_entries(None, &refs, &names, &|e| e.kind.line());
        assert_eq!(plain.len(), 3, "no cache: authored text for every event");
    }

    #[test]
    fn skillchains_write_the_chain_line() {
        let mut t = table();
        t.entries[299] = b"Skillchain: Scission.\x07\x7f\x88\x01[The /]\x01\x01\x11 takes \x12\x02 points of damage.\x7f\x31\x00\x07".to_vec();
        let foe = |_: Opponent| ("Wild Rabbit".to_string(), true);
        let names = Names {
            player: "Aldric",
            player_female: false,
            opponent: &foe,
        };
        let chain = Kind::Skillchain {
            chain: world_core::skillchains::Chain::Scission,
            opponent: Opponent::Area(0x0100_0001),
            damage: 0,
        };
        assert_eq!(
            lines(&t, &chain, None, &names).unwrap(),
            (vec!["Skillchain: Scission.".to_string()], false)
        );
        let light = Kind::Skillchain {
            chain: world_core::skillchains::Chain::Light,
            opponent: Opponent::Area(0x0100_0001),
            damage: 0,
        };
        assert!(
            lines(&t, &light, None, &names).is_none(),
            "empty 288 keeps the authored text"
        );
        let mut ids: Vec<u16> = world_core::skillchains::Chain::EVERY
            .iter()
            .map(|c| skillchain_message(*c))
            .collect();
        ids.sort();
        assert_eq!(ids, (288..=301).collect::<Vec<_>>());
    }

    /// re876: the craft skill lines take the owned messages 38, 53, 310
    /// with the craft's name.
    #[test]
    fn owned_craft_skill_messages_name_the_craft() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::crafting::{Change, Craft};
        let source = asset_cache::ui_combat::read_slot(
            std::path::Path::new(&root),
            asset_cache::ui_combat::MESSAGES_SLOT,
        )
        .unwrap();
        let t = asset_cache::ui_combat::convert_messages(&source).unwrap();
        let foe = |_: Opponent| ("Wild Rabbit".to_string(), true);
        let names = Names {
            player: "Aldric",
            player_female: false,
            opponent: &foe,
        };
        let line = |c: Change| {
            lines(&t, &Kind::CraftSkill(c), None, &names)
                .unwrap()
                .0
                .iter()
                .map(|l| formats::text_codes::strip(l))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            line(Change::Gain {
                craft: Craft::Smithing,
                amount: 3,
                total: 1003
            }),
            ["Aldric's smithing skill rises 0.3 points."]
        );
        assert_eq!(
            line(Change::Level {
                craft: Craft::Smithing,
                level: 101
            }),
            ["Aldric's smithing skill reaches level 101."]
        );
        assert_eq!(
            line(Change::Drop {
                craft: Craft::Cooking,
                amount: 1,
                total: 799
            }),
            ["Aldric's cooking skill drops 0.1 points!"]
        );
    }

    #[test]
    fn owned_level_messages_name_the_new_level() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let source = asset_cache::ui_combat::read_slot(
            std::path::Path::new(&root),
            asset_cache::ui_combat::MESSAGES_SLOT,
        )
        .unwrap();
        let t = asset_cache::ui_combat::convert_messages(&source).unwrap();
        let foe = |_: Opponent| ("Wild Rabbit".to_string(), true);
        let names = Names {
            player: "Aldric",
            player_female: false,
            opponent: &foe,
        };
        let level = |up| Kind::Level {
            job: Some(world_core::jobs::Job::Warrior),
            level: 12,
            up,
        };
        // re841: the owned line keeps its message colour (`1F 79`).
        assert_eq!(
            lines(&t, &level(true), None, &names).unwrap().0,
            ["\u{E279}Aldric attains level 12!"]
        );
        let down = lines(&t, &level(false), None, &names).unwrap().0;
        assert_eq!(
            down.iter()
                .map(|l| formats::text_codes::strip(l))
                .collect::<Vec<_>>(),
            ["Aldric falls to level 12."]
        );
    }

    #[test]
    fn owned_skillchain_messages_name_their_chain() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let source = asset_cache::ui_combat::read_slot(
            std::path::Path::new(&root),
            asset_cache::ui_combat::MESSAGES_SLOT,
        )
        .unwrap();
        let t = asset_cache::ui_combat::convert_messages(&source).unwrap();
        let foe = |_: Opponent| ("Wild Rabbit".to_string(), true);
        let names = Names {
            player: "Aldric",
            player_female: false,
            opponent: &foe,
        };
        for chain in world_core::skillchains::Chain::EVERY {
            let kind = Kind::Skillchain {
                chain,
                opponent: Opponent::Area(0x0100_0001),
                damage: 0,
            };
            assert_eq!(
                lines(&t, &kind, None, &names).unwrap().0,
                [format!("Skillchain: {}.", chain.label())]
            );
        }
    }

    /// re721: the host's melee facts take the owned critical, parry and
    /// shield-block wording; a guarded hit stays an ordinary hit and the
    /// joined facts write nothing of their own.
    #[test]
    fn owned_melee_results_name_criticals_parries_and_blocks() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::melee_skills::Skill;
        let source = asset_cache::ui_combat::read_slot(
            std::path::Path::new(&root),
            asset_cache::ui_combat::MESSAGES_SLOT,
        )
        .unwrap();
        let t = asset_cache::ui_combat::convert_messages(&source).unwrap();
        let foe = |_: Opponent| ("Wild Rabbit".to_string(), true);
        let names = Names {
            player: "Ayame",
            player_female: true,
            opponent: &foe,
        };
        let o = Opponent::Area(0x0106_4007);
        let hit = |outgoing, amount| Kind::Hit {
            opponent: o,
            outgoing,
            amount,
            source: Source::Strike,
            braced: false,
        };
        let kinds = [
            (
                1,
                Kind::Critical {
                    opponent: o,
                    outgoing: true,
                },
            ),
            (1, hit(true, 31)),
            (
                2,
                Kind::Defended {
                    opponent: o,
                    recipient: 0,
                    skill: Skill::Parry,
                },
            ),
            (2, hit(false, 0)),
            (
                3,
                Kind::Defended {
                    opponent: o,
                    recipient: o.npc_id(),
                    skill: Skill::Parry,
                },
            ),
            (3, hit(true, 0)),
            (
                4,
                Kind::ShieldBlocked {
                    opponent: o,
                    amount: 3,
                },
            ),
            (
                4,
                Kind::Defended {
                    opponent: o,
                    recipient: 0,
                    skill: Skill::Shield,
                },
            ),
            (4, hit(false, 2)),
            (
                5,
                Kind::Defended {
                    opponent: o,
                    recipient: 0,
                    skill: Skill::Guard,
                },
            ),
            (5, hit(false, 1)),
            (
                6,
                Kind::Critical {
                    opponent: o,
                    outgoing: false,
                },
            ),
            (6, hit(false, 9)),
            (7, hit(true, 0)),
        ];
        let entries: Vec<Entry> = kinds
            .iter()
            .enumerate()
            .map(|(i, (tick, kind))| Entry {
                sequence: i as u64,
                tick: *tick,
                kind: *kind,
                presentation: None,
            })
            .collect();
        let refs: Vec<&Entry> = entries.iter().collect();
        let fallback = |e: &Entry| format!("authored: {}", e.kind.line());
        assert_eq!(
            render_entries(Some(&t), &refs, &names, &fallback),
            [
                "Ayame scores a critical hit!",
                "The Wild Rabbit takes 31 points of damage.",
                "Ayame parries the Wild Rabbit's attack with her weapon.",
                "The Wild Rabbit parries Ayame's attack with his weapon.",
                "authored: Shield blocks 3 damage.",
                "Ayame blocks the Wild Rabbit's attack with her shield.",
                "Ayame takes 2 points of damage.",
                "The Wild Rabbit hits Ayame for 1 point of damage.",
                "The Wild Rabbit scores a critical hit!",
                "Ayame takes 9 points of damage.",
                "Ayame misses the Wild Rabbit.",
            ]
        );
    }

    /// re723: added effects, spikes, counters and field monster spells in
    /// the owned wording.
    #[test]
    fn owned_added_effects_spikes_counters_and_monster_spells() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        use world_core::battle::{AddedKind, MonsterSpellEvent as Ev, SpellTarget};
        use world_core::spellbook::Spell;
        let source = asset_cache::ui_combat::read_slot(
            std::path::Path::new(&root),
            asset_cache::ui_combat::MESSAGES_SLOT,
        )
        .unwrap();
        let t = asset_cache::ui_combat::convert_messages(&source).unwrap();
        let foe = |_: Opponent| ("Yagudo Scribe".to_string(), true);
        let names = Names {
            player: "Roland",
            player_female: false,
            opponent: &foe,
        };
        let o = Opponent::Area(0x0106_4007);
        let hit = |outgoing, amount, source| Kind::Hit {
            opponent: o,
            outgoing,
            amount,
            source,
            braced: false,
        };
        let spell = |spell, event| Kind::MonsterSpell {
            opponent: o,
            spell,
            event,
        };
        let kinds = [
            (
                1,
                Kind::AddedEffect {
                    opponent: o,
                    outgoing: true,
                    effect: AddedKind::Damage {
                        spell: Spell::Enfire,
                        amount: 5,
                    },
                },
            ),
            (1, hit(true, 17, Source::Strike)),
            (2, hit(false, 6, Source::Strike)),
            (
                2,
                Kind::Counter {
                    opponent: o,
                    amount: 8,
                    retaliation: false,
                },
            ),
            (2, hit(true, 3, Source::Real(Spell::BlazeSpikes))),
            (3, spell(Spell::Stone, Ev::Casting(SpellTarget::Player))),
            (4, hit(false, 14, Source::Real(Spell::Stone))),
            (5, spell(Spell::Water, Ev::Casting(SpellTarget::Player))),
            (6, spell(Spell::Water, Ev::Interrupted)),
            (7, spell(Spell::Poison, Ev::Resisted(SpellTarget::Player))),
            (
                8,
                spell(
                    Spell::Blind,
                    Ev::Enfeebled {
                        target: SpellTarget::Player,
                        applied: true,
                    },
                ),
            ),
            (9, spell(Spell::Cure, Ev::Casting(SpellTarget::Itself))),
            (10, spell(Spell::Cure, Ev::Healed(12))),
        ];
        let entries: Vec<Entry> = kinds
            .iter()
            .enumerate()
            .map(|(i, (tick, kind))| Entry {
                sequence: i as u64,
                tick: *tick,
                kind: *kind,
                presentation: None,
            })
            .collect();
        let refs: Vec<&Entry> = entries.iter().collect();
        let fallback = |e: &Entry| format!("authored: {}", e.kind.line());
        assert_eq!(
            render_entries(Some(&t), &refs, &names, &fallback),
            [
                "Roland hits the Yagudo Scribe for 12 points of damage.",
                "Additional effect: 5 points of damage.",
                "The Yagudo Scribe hits Roland for 6 points of damage.",
                "Roland's spikes deal 3 points of damage to the Yagudo Scribe.",
                "The Yagudo Scribe's attack is countered by Roland. The Yagudo Scribe takes 8 points of damage.",
                "The Yagudo Scribe starts casting Stone on Roland.",
                "The Yagudo Scribe casts Stone.",
                "Roland takes 14 points of damage.",
                "The Yagudo Scribe starts casting Water on Roland.",
                "The Yagudo Scribe's casting is interrupted.",
                "The Yagudo Scribe casts Poison.",
                "Roland resists the spell.",
                "The Yagudo Scribe casts Blind on Roland.",
                "The Yagudo Scribe starts casting Cure.",
                "The Yagudo Scribe casts Cure.",
                "The Yagudo Scribe recovers 12 HP.",
            ]
        );
    }
}
