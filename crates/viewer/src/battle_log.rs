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
//! Skill-ups (38 / 53, with the cache's skill names), Chakra (102),
//! paralysis (29), afflictions (203, 160; removed 83 / 123 / 204), remedy
//! items (28), shadows (31), heals on party members (7), counters (33 /
//! 536), a Steal that took something (125) and limit / capacity points
//! (371, 50, 718, 719) take their owned lines too. [`system_notice`] gives
//! the client's wording to the engine refusal notices of [`NOTICES`]
//! (battle messages such as 94 "wait longer", and the system message
//! table's rows for the rare-item and Trust refusals); a discard takes
//! system message 180. The census (`play::message_census`) counts what
//! still falls back.
//!
//! The install-first pass: enhancing spells (230 with the status's owned
//! name), a cancelled job ability (206), a weapon skill's poison (277),
//! satchel items (28, then 24 / 25), an alter ego's actions
//! ([`companion_lines`]) and an enemy's drop (system rows 16, 18, 208)
//! take their owned lines; an encounter's start and stop write none (the
//! client has none). An alter ego's hit and a drop name the opponent the
//! party fights, the latest one an entry named ([`named_opponent`]);
//! without one they keep the engine's text.
//!
//! Pets and alter egos: a pet's melee round takes 1 / 15 with the pet by
//! its name ([`Names::pet`]; the engine's own text names it too, never by
//! the host's id), and an alter ego called, defeated or released takes 711
//! with its own line of the client's Trust message table (version 6 of
//! the cache; a character companion has none and keeps the engine's text).
//!
//! A skillchain arrives in the original as the additional effect of the
//! closing weapon skill, with its own damage ("Skillchain: Light." then
//! "The Wild Rabbit takes n points of damage."). The engine's chains deal no
//! damage of their own (they open the burst window), so only the first line
//! of the chain's message is written.
use asset_cache::ui_combat::BattleMessages;
use formats::battle_message::{render, Context, Entity, Param};
use std::sync::{Arc, OnceLock};
use viewer::log_colours::{Colours, Tone};
use world_core::battle::{Annotation, Entry, Kind, MeleeDetail, Source};
use world_core::melee_skills::Skill;
use world_core::monster_skills::Holder;
use world_core::practice::Opponent;

static TABLE: OnceLock<Option<Arc<BattleMessages>>> = OnceLock::new();

/// An authored line with each enemy it gives by id (`Opponent::label`'s
/// "Enemy 0106b17a") by its name instead; one no longer known here reads
/// "the enemy".
pub fn name_enemies(line: &str, name: impl Fn(u32) -> Option<String>) -> String {
    const TAG: &str = "Enemy ";
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(at) = rest.find(TAG) {
        let digits = &rest[at + TAG.len()..];
        let id = digits
            .get(..8)
            .filter(|d| d.bytes().all(|b| b.is_ascii_hexdigit()))
            .and_then(|d| u32::from_str_radix(d, 16).ok());
        let Some(id) = id else {
            out.push_str(&rest[..at + TAG.len()]);
            rest = digits;
            continue;
        };
        out.push_str(&rest[..at]);
        out.push_str(&name(id).unwrap_or_else(|| {
            if out.is_empty() {
                "The enemy".into()
            } else {
                "the enemy".into()
            }
        }));
        rest = &digits[8..];
    }
    out.push_str(rest);
    out
}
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

/// Where an engine notice's original line comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Original {
    /// A battle message (0x029) with the player as its actor; `target`:
    /// the current target is its target; `label`: the notice's "<label>:"
    /// prefix (a spell's name) is its first parameter.
    Battle { id: u16, target: bool, label: bool },
    /// A system message (0x053) of [`SYSTEM_MESSAGES`] without parameters.
    System(u16),
}

/// The engine's refusal notices that the client words with a message of
/// its own (LandSandBoat's `MsgBasic` / `MsgStd` ids as the reference for
/// which number a server sends), by the notice's text after an optional
/// "<label>: " prefix. A notice not listed keeps the engine's wording.
pub const NOTICES: [(&str, Original); 24] = {
    const fn b(id: u16) -> Original {
        Original::Battle {
            id,
            target: false,
            label: false,
        }
    }
    const fn far(id: u16) -> Original {
        Original::Battle {
            id,
            target: true,
            label: false,
        }
    }
    [
        // 94: the action is not ready yet.
        ("Ability cooldown", b(94)),
        ("Steal cooldown", b(94)),
        ("Weapon skill recovery", b(94)),
        ("Cooldown", b(94)),
        ("Ability recovering", b(94)),
        ("Shared special ability cooldown", b(94)),
        ("Shared one-hour ability is recovering", b(94)),
        // 192: <player> lacks the TP.
        ("Need 1000 TP", b(192)),
        ("Not enough TP", b(192)),
        // 34: <player> lacks the MP for <spell>.
        (
            "Not enough MP",
            Original::Battle {
                id: 34,
                target: false,
                label: true,
            },
        ),
        // 49: <player> cannot cast.
        ("You are silenced", b(49)),
        ("Silenced", b(49)),
        // 155: the action cannot be used on that target (LandSandBoat's
        // CannotOnThatTarget).
        ("Select a hostile target", b(155)),
        // 78: <target> is too far; 4: <target> is out of range.
        ("Attack target beyond 10m", far(78)),
        ("Steal target beyond4.4m", far(78)),
        ("Chi Blast target beyond the approximate reach", far(78)),
        ("Out of range/LOS", far(4)),
        // 356: the command fails on a full inventory.
        ("Make room in your bag first", b(356)),
        // 717 / 700: Trust magic refused here / now.
        ("You cannot call alter egos here", b(717)),
        ("You cannot call alter egos now", b(700)),
        // System 220: a rare item already owned.
        ("You already own this rare item", Original::System(220)),
        // System 298-300: the Trust call refusals.
        (
            "You cannot call more than three alter egos",
            Original::System(298),
        ),
        (
            "That alter ego is already in your party",
            Original::System(299),
        ),
        (
            "You cannot call alter egos while you have enmity",
            Original::System(300),
        ),
    ]
};

/// The original wording of an engine notice: the client's message for a
/// listed refusal ([`NOTICES`]; "You cannot call more than four / five
/// alter egos" share system 298), rendered with the player's name, the
/// current target (`target`) and the notice's label; `None` keeps the
/// engine's text (an unlisted notice, a message this install words
/// otherwise, or a slot the notice cannot fill).
pub fn system_notice(
    table: &BattleMessages,
    text: &str,
    names: &Names,
    target: Option<(&str, bool)>,
) -> Option<String> {
    let (label, core) = match text.split_once(": ") {
        Some((label, core)) if !label.is_empty() && label.len() <= 32 => (Some(label), core),
        _ => (None, text),
    };
    let core = core.trim_end_matches('.');
    let original = NOTICES
        .iter()
        .find(|(t, _)| *t == core)
        .map(|(_, o)| *o)
        .or_else(|| {
            matches!(
                core,
                "You cannot call more than four alter egos"
                    | "You cannot call more than five alter egos"
            )
            .then_some(Original::System(298))
        })?;
    let player = Entity {
        name: names.player,
        article: false,
        plural: false,
        female: names.player_female,
    };
    let lines = match original {
        Original::System(id) => render(
            table.system(id)?,
            &Context {
                actor: player,
                target: player,
                params: [Param::None; 4],
            },
        )?,
        Original::Battle {
            id,
            target: t,
            label: l,
        } => {
            let target = if t {
                let (name, article) = target?;
                Entity {
                    name,
                    article,
                    plural: false,
                    female: false,
                }
            } else {
                player
            };
            let first = if l { Param::Name(label?) } else { Param::None };
            render(
                table.entry(id)?,
                &Context {
                    actor: player,
                    target,
                    params: [first, Param::None, Param::None, Param::None],
                },
            )?
        }
    };
    Some(lines.join(" "))
}

/// The original system line of a discard (system 180, "You throw away
/// <n> <item>."), with the engine's item name.
pub fn discard_line(
    table: &BattleMessages,
    item: &str,
    count: u32,
    names: &Names,
) -> Option<String> {
    let player = Entity {
        name: names.player,
        article: false,
        plural: false,
        female: names.player_female,
    };
    let (plural, an) = item_param(item);
    render(
        table.system(180)?,
        &Context {
            actor: player,
            target: player,
            params: [
                Param::Item {
                    singular: item,
                    plural: &plural,
                    an,
                },
                Param::Number(count),
                Param::None,
                Param::None,
            ],
        },
    )
    .map(|l| l.join(" "))
}

/// Names the log needs from presentation state.
pub struct Names<'a> {
    pub player: &'a str,
    /// re721: the character's body takes the feminine pronoun.
    pub player_female: bool,
    /// Display name and whether it takes the article ("the Wild Rabbit").
    pub opponent: &'a dyn Fn(Opponent) -> (String, bool),
    /// A pet's display name and whether it takes the article (a charmed
    /// "Wild Rabbit", "Carbuncle"); [`generic_pet`] where no name is known.
    pub pet: &'a dyn Fn(world_core::pets::Recipient) -> (String, bool),
}

/// Every alter ego's called, fell and released line ("t<spell>-<offset>"),
/// for the tests' stand-in tables.
#[cfg(test)]
pub(crate) fn stand_in_trust_lines() -> Vec<asset_cache::ui_combat::TrustLine> {
    let mut lines: Vec<_> = world_core::trust::trusts()
        .iter()
        .flat_map(|t| {
            asset_cache::ui_combat::TRUST_OFFSETS.map(|offset| asset_cache::ui_combat::TrustLine {
                spell: t.spell,
                offset,
                text: format!("t{}-{offset}", t.spell).into_bytes(),
            })
        })
        .collect();
    lines.sort_by_key(|l| (l.spell, l.offset));
    lines
}

/// ENGINE: a pet without a known name: "the pet".
pub fn generic_pet(_: world_core::pets::Recipient) -> (String, bool) {
    ("pet".into(), true)
}

/// The display name of a friendly recipient (the player, a party member or
/// a pet) and whether it takes the article.
fn recipient_name(r: world_core::pets::Recipient, names: &Names) -> (String, bool) {
    use world_core::pets::Recipient;
    match r {
        Recipient::Player => (names.player.to_owned(), false),
        Recipient::Companion(m) => (world_core::party_battle::label(m).to_owned(), false),
        Recipient::PlayerPet { .. } | Recipient::HostilePet { .. } => (names.pet)(r),
    }
}

/// A pet's hit target's display name and article.
fn pet_target_name(t: world_core::pets::Target, names: &Names) -> (String, bool) {
    match t {
        world_core::pets::Target::Enemy(id) => (names.opponent)(Opponent::Area(id)),
        world_core::pets::Target::Friendly(r) => recipient_name(r, names),
    }
}

/// ENGINE: a pet's hit in the engine's wording with the pet and its target
/// by name (never the host's ids); `None` for another entry.
pub fn pet_hit_text(kind: &Kind, names: &Names) -> Option<String> {
    let Kind::PetHit {
        pet,
        target,
        amount,
        outgoing,
    } = *kind
    else {
        return None;
    };
    let named = |(name, article): (String, bool)| {
        if article {
            formats::battle_message::with_article("the", &name)
        } else {
            name
        }
    };
    // The engine's text speaks to the player ("you").
    let target = match target {
        world_core::pets::Target::Friendly(
            r @ (world_core::pets::Recipient::Player | world_core::pets::Recipient::Companion(_)),
        ) => r.label().into_owned(),
        t => named(pet_target_name(t, names)),
    };
    Some(world_core::battle::pet_hit_text(
        &named((names.pet)(pet)),
        &target,
        amount,
        outgoing,
    ))
}

fn spell(source: Source) -> Option<&'static str> {
    matches!(
        source,
        Source::Real(_) | Source::Lingering(_) | Source::Prototype(_)
    )
    .then(|| source.label())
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

/// The client status id of a friendly affliction (LandSandBoat's
/// `xi.effect`: poison 3, paralysis 4, blindness 5, silence 6).
pub fn affliction_status_id(effect: world_core::friendly_afflictions::Effect) -> u16 {
    use world_core::friendly_afflictions::Effect as E;
    match effect {
        E::Poison => 3,
        E::Paralyze => 4,
        E::Blind => 5,
        E::Silence => 6,
    }
}

/// An item as a message parameter: the engine's item name (ENGINE: the
/// owned log names are not baked; the article follows the name's first
/// letter and the plural adds "s").
fn item_param(name: &str) -> (String, bool) {
    let an = name
        .chars()
        .next()
        .is_some_and(|c| "aeiouAEIOU".contains(c));
    (format!("{name}s"), an)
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
    lines_with(table, entry, next, names, Annotation::None, None)
}

/// The opponent an entry names, which a later entry without one (an
/// alter ego's hit, an enemy's drop) is taken to concern
/// ([`render_entries`] keeps the latest).
pub fn named_opponent(kind: &Kind) -> Option<Opponent> {
    match *kind {
        Kind::Hit { opponent, .. }
        | Kind::Won { opponent, .. }
        | Kind::Started(opponent)
        | Kind::MonsterReadies { opponent, .. } => Some(opponent),
        _ => None,
    }
}

/// [`lines`] with the entry's re721 melee annotation and the opponent the
/// party fights (`recent`, the latest [`named_opponent`]): the target of
/// an alter ego's action and the enemy an item drops from.
pub fn lines_with(
    table: &BattleMessages,
    entry: &Kind,
    next: Option<&Kind>,
    names: &Names,
    annotation: Annotation,
    recent: Option<Opponent>,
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
    // A friendly actor byte: 0 the player, else a party member.
    let friend = |actor: u8| -> Option<Entity> {
        if actor == 0 {
            return Some(player);
        }
        world_core::party::Member::decode(actor)
            .ok()
            .map(|m| Entity {
                name: world_core::party_battle::label(m),
                article: false,
                plural: false,
                female: false,
            })
    };
    let affliction =
        |e: world_core::friendly_afflictions::Effect| table.status(affliction_status_id(e));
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
                // An added affliction joined into the hit: 160
                // ("Additional effect: <status>.").
                if let Some(world_core::battle::AddedKind::Affliction(e)) = detail.added {
                    let (noun, predicate) = affliction(e)?;
                    extra.extend(one(
                        160,
                        actor,
                        target,
                        [none, none, Param::Status(noun, predicate), none],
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
            let pet = match event {
                Ev::Casting(SpellTarget::Pet(pet)) | Ev::Resisted(SpellTarget::Pet(pet)) => {
                    (names.pet)(pet)
                }
                _ => Default::default(),
            };
            let entity = |t: SpellTarget| match t {
                SpellTarget::Player => player,
                SpellTarget::Pet(_) => Entity {
                    name: &pet.0,
                    article: pet.1,
                    plural: false,
                    female: false,
                },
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
        // Chained, the experience is 253's line with the chain's number.
        Kind::Won {
            opponent,
            xp,
            chain,
            ..
        } => {
            let (name, article) = foe(opponent);
            let target = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            let mut l = one(6, player, target, [none; 4])?;
            if xp > 0 {
                let id = if chain > 0 { 253 } else { 8 };
                l.extend(one(
                    id,
                    player,
                    player,
                    [n(xp), n(chain.into()), none, none],
                )?);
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
        // <status>.") with the status's owned name (its parameter 1).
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
                [none, Param::Status(noun, predicate), none, none],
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
        Kind::JobKit {
            ability,
            target,
            amount,
        } => {
            let words = [s(ability.label()), n(amount.into()), none, none];
            let id = ability.message_for(amount);
            match target.map(foe) {
                Some((name, article)) => {
                    let target = Entity {
                        name: &name,
                        article,
                        plural: false,
                        female: false,
                    };
                    single(one(id, player, target, words))
                }
                None => single(one(id, player, player, words)),
            }
        }
        Kind::JobKitOff(effect) => {
            // "<player>'s <effect> effect wears off.", with the client's own
            // status name when the interface cache holds it.
            let (name, id) = effect.status();
            let what = table
                .status(id)
                .map_or_else(|| s(name), |(noun, form)| Param::Status(noun, form));
            single(one(206, player, player, [what, none, none, none]))
        }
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
        // A skill-up: 38 ("<player>'s <skill> skill rises 0.n points.")
        // with the owned skill name, then 53 when it reached a new level.
        rise @ (Kind::SkillUp { .. } | Kind::MagicSkillUp { .. }) => {
            let (skill, total, gain) = match rise {
                Kind::SkillUp { skill, total, gain } => (skill as u16, total, gain),
                Kind::MagicSkillUp { skill, total, gain } => (skill as u16, total, gain),
                _ => return None,
            };
            if gain == 0 || gain >= 10 {
                return None;
            }
            let name = table.skill(skill)?;
            let mut l = one(38, player, player, [s(name), n(gain.into()), none, none])?;
            if total / 10 > total.saturating_sub(gain) / 10 {
                l.extend(one(
                    53,
                    player,
                    player,
                    [s(name), n((total / 10).into()), none, none],
                )?);
            }
            Some((l, false))
        }
        // Chakra's recovery: 102 ("uses Chakra. <player> recovers n HP.").
        Kind::Chakra { healed } => single(one(
            102,
            player,
            player,
            [s("Chakra"), n(healed.into()), none, none],
        )),
        // Paralysis stopped an action: 29 ("<actor> is paralyzed.").
        Kind::Paralyzed { actor, .. } => {
            let actor = friend(actor)?;
            single(one(29, actor, actor, [none; 4]))
        }
        // An affliction took hold: 203 ("<target> is <status>.").
        Kind::Afflicted { actor, effect } => {
            let target = friend(actor)?;
            let (noun, predicate) = affliction(effect)?;
            single(one(
                203,
                target,
                target,
                [Param::Status(noun, predicate), none, none, none],
            ))
        }
        // A remedy item: 28 ("<actor> uses a <item>."), then 204
        // ("<actor> is no longer <status>.") when it removed one.
        Kind::MedicineUsed {
            actor,
            item,
            removed,
        } => {
            let actor = friend(actor)?;
            let (plural, an) = item_param(item.label());
            let it = Param::Item {
                singular: item.label(),
                plural: &plural,
                an,
            };
            let mut l = one(28, actor, actor, [none, it, none, none])?;
            if removed {
                let Some(world_core::medicine::RemedyEffect::Affliction(e)) =
                    world_core::medicine::effect(item)
                else {
                    return None;
                };
                let (noun, predicate) = affliction(e)?;
                l.extend(one(
                    204,
                    actor,
                    actor,
                    [Param::Status(noun, predicate), none, none, none],
                )?);
            }
            Some((l, false))
        }
        // A spell or ability removed an affliction: 83 ("casts <spell>.
        // <player> successfully removes <target>'s <status>.") / 123.
        Kind::StatusRemoved {
            actor,
            effect,
            spell,
        } => {
            let target = friend(actor)?;
            let (noun, _) = affliction(effect)?;
            single(one(
                83,
                player,
                target,
                [
                    s(spell.definition().label),
                    Param::Status(noun, noun),
                    none,
                    none,
                ],
            ))
        }
        Kind::AbilityRecovery {
            actor,
            ability,
            effect,
        } => {
            let target = friend(actor)?;
            let (noun, _) = affliction(effect)?;
            single(one(
                123,
                player,
                target,
                [
                    s(ability.definition().label),
                    Param::Status(noun, noun),
                    none,
                    none,
                ],
            ))
        }
        // A shadow took a hit: 31 ("1 of <player>'s shadows absorbs the
        // damage and disappears.").
        Kind::BlinkAbsorbed { .. } | Kind::UtsusemiAbsorbed { .. } => {
            single(one(31, player, player, [none, n(1), none, none]))
        }
        // A heal on a party member: 7 ("casts <spell>. <target> recovers n
        // HP.").
        Kind::FriendlyMagic {
            spell,
            member,
            amount,
            raised: false,
        } => {
            let target = member.map_or(player, |m| Entity {
                name: world_core::party_battle::label(m),
                article: false,
                plural: false,
                female: false,
            });
            single(one(
                7,
                player,
                target,
                [s(spell.definition().label), n(amount.into()), none, none],
            ))
        }
        // A counter that was not folded into its hit: 33 / 536.
        Kind::Counter {
            opponent,
            amount,
            retaliation,
        } => {
            let (name, article) = foe(opponent);
            let attacker = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            single(one(
                if retaliation { 536 } else { 33 },
                attacker,
                player,
                [none, none, none, n(amount.into())],
            ))
        }
        // A hit's added affliction not folded into its hit: 160
        // ("Additional effect: <status>.").
        Kind::AddedEffect {
            opponent,
            outgoing,
            effect: world_core::battle::AddedKind::Affliction(e),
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
            let (noun, predicate) = affliction(e)?;
            single(one(
                160,
                actor,
                target,
                [none, none, Param::Status(noun, predicate), none],
            ))
        }
        // A successful Steal: 125 ("uses Steal. <player> steals a <item>
        // from <target>.").
        Kind::Steal {
            target,
            result: world_core::steal::Attempt::Stolen(item),
        } => {
            let (name, article) = foe(Opponent::Area(target));
            let target = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            let (plural, an) = item_param(item.label());
            single(one(
                125,
                player,
                target,
                [
                    s("Steal"),
                    Param::Item {
                        singular: item.label(),
                        plural: &plural,
                        an,
                    },
                    none,
                    none,
                ],
            ))
        }
        // Limit points 371 (and a merit point 50); capacity points 718 (and
        // a job point 719).
        Kind::LimitPoints {
            points,
            merit_total,
            chain,
        } => {
            let id = if chain > 0 { 372 } else { 371 };
            let mut l = one(id, player, player, [n(points), n(chain.into()), none, none])?;
            if let Some(t) = merit_total {
                l.extend(one(50, player, player, [n(t.into()), none, none, none])?);
            }
            Some((l, false))
        }
        // Records of Eminence: progress 697 and 698; complete 690 (691: it repeats), the
        // experience 8, the sparks 707 (a first time) or 692; a bonus item
        // 693, no room for it 695.
        Kind::Eminence(event) => {
            use world_core::{objectives, roe, roe::Event};
            let counted = |name: &'static str, count: u32, goal: u32| {
                let mut l = one(697, player, player, [Param::Name(name), none, none, none])?;
                l.extend(one(698, player, player, [n(count), n(goal), none, none])?);
                Some(l)
            };
            let done = |name: &'static str, sparks: u32, total: u32, exp: u32, first: bool| {
                let mut l = one(690, player, player, [Param::Name(name), none, none, none])?;
                if exp > 0 {
                    l.extend(one(8, player, player, [n(exp), none, none, none])?);
                }
                if sparks > 0 {
                    let id = if first { 707 } else { 692 };
                    l.extend(one(id, player, player, [n(sparks), n(total), none, none])?);
                }
                Some(l)
            };
            single(match event {
                Event::Progress { day, count } => {
                    let o = roe::objective(day);
                    counted(o.name, count, o.goal)
                }
                Event::Counted { id, count } => {
                    let o = objectives::get(id)?;
                    counted(o.name, count, o.goal)
                }
                Event::Complete {
                    day,
                    sparks,
                    total,
                    exp,
                } => {
                    let o = roe::objective(day);
                    done(o.name, sparks, total, exp, sparks > o.sparks)
                }
                Event::Done {
                    id,
                    sparks,
                    total,
                    exp,
                } => {
                    let o = objectives::get(id)?;
                    let mut l = done(o.name, sparks, total, exp, sparks > o.sparks)?;
                    // 691: it may be repeated, and cancelled from the menu.
                    if o.often == objectives::Often::Repeat {
                        l.extend(one(691, player, player, [none; 4])?);
                    }
                    Some(l)
                }
                Event::Gift { item, count: 1 } => {
                    let name = world_core::quest_log::item_name(item);
                    let (plural, an) = item_param(&name);
                    let it = Param::Item {
                        singular: &name,
                        plural: &plural,
                        an,
                    };
                    one(693, player, player, [it, none, none, none])
                }
                Event::Waiting(id) => {
                    let o = objectives::get(id)?;
                    let mut l = one(690, player, player, [s(o.name), none, none, none])?;
                    l.extend(one(695, player, player, [none; 4])?);
                    Some(l)
                }
                _ => None,
            })
        }
        Kind::CapacityPoints {
            points,
            job_point_total,
            chain,
        } => {
            let id = if chain > 0 { 735 } else { 718 };
            let mut l = one(id, player, player, [n(points), n(chain.into()), none, none])?;
            if let Some(t) = job_point_total {
                l.extend(one(719, player, player, [n(t.into()), none, none, none])?);
            }
            Some((l, false))
        }
        // The client writes no line when a fight starts or stops (engaging
        // and disengaging are silent; LandSandBoat sends no message for
        // either), so the original wording has none.
        Kind::Started(_) | Kind::Stopped(_) => Some((Vec::new(), false)),
        // An enhancing spell: 230 ("casts <spell>. <target> gains the
        // effect of <status>.", LandSandBoat's MAGIC_GAIN_EFFECT) with the
        // status's owned name.
        Kind::SupportMagic { spell, member } => {
            let (noun, predicate) = table.status(support_status_id(spell)?)?;
            let target = member.map_or(player, |m| Entity {
                name: world_core::party_battle::label(m),
                article: false,
                plural: false,
                female: false,
            });
            single(one(
                230,
                player,
                target,
                [
                    s(spell.definition().label),
                    Param::Status(noun, predicate),
                    none,
                    none,
                ],
            ))
        }
        // A job ability's effect cancelled: 206 ("<player>'s <status>
        // effect wears off.", LandSandBoat's EFFECT_WEARS_OFF).
        Kind::JobAbility {
            ability,
            cancelled: true,
        } => {
            let (noun, predicate) = table.status(ability_status_id(ability)?)?;
            single(one(
                206,
                player,
                player,
                [Param::Status(noun, predicate), none, none, none],
            ))
        }
        // A weapon skill's poison: 277 ("<target> is poisoned.").
        Kind::Poisoned { opponent, .. } => {
            let (noun, predicate) = table.status(3)?;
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
                [none, Param::Status(noun, predicate), none, none],
            ))
        }
        // An enemy's drop: system 16 ("You find <item> on <enemy>."), then
        // 18 ("<player> obtains <item>.") when it went to the bag, or 208
        // (not obtained: the bag is full). ENGINE: the engine's pending
        // pool has no client line; its how-to and the lost drop keep the
        // engine's wording.
        Kind::EnemyDrop {
            item,
            count: 1,
            delivery,
        } => {
            use world_core::loot::Delivery;
            let (name, article) = foe(recent?);
            let enemy = Entity {
                name: &name,
                article,
                plural: false,
                female: false,
            };
            let (plural, an) = item_param(item.label());
            let it = Param::Item {
                singular: item.label(),
                plural: &plural,
                an,
            };
            let system = |id: u16, params: [Param; 4]| {
                render(
                    table.system(id)?,
                    &Context {
                        actor: player,
                        target: enemy,
                        params,
                    },
                )
            };
            let mut l = system(16, [it, none, none, none])?;
            match delivery {
                Delivery::Inventory => {
                    l.extend(system(18, [it, none, s(names.player), none])?);
                }
                Delivery::Pending => {
                    l.extend(system(208, [it, none, none, none])?);
                    l.push("I opens Inventory, U collects after making room.".into());
                }
                Delivery::Lost => l.push("Bag and ten-drop pool full; drop lost.".into()),
            }
            Some((l, false))
        }
        // A satchel item: 28 ("<player> uses a <item>."), then 24 / 25
        // (LandSandBoat's RECOVERS_HP / RECOVERS_MP, which its potion and
        // ether scripts send) for what it restored. A medicine that only
        // removed effects keeps the engine's text.
        Kind::SatchelUsed {
            item, ate, hp, mp, ..
        } if ate || hp > 0 || mp > 0 => {
            let name = world_core::crafting::item_name(item);
            let (plural, an) = item_param(&name);
            let it = Param::Item {
                singular: &name,
                plural: &plural,
                an,
            };
            let mut l = one(28, player, player, [none, it, none, none])?;
            if !ate && hp > 0 {
                l.extend(one(24, player, player, [none, n(hp.into()), none, none])?);
            }
            if !ate && mp > 0 {
                l.extend(one(25, player, player, [none, n(mp.into()), none, none])?);
            }
            Some((l, false))
        }
        // A used item: 28 and what it did (24, 25; 205 and 206 for a status
        // it gave; 204 for one it ended); the rest keeps the engine's text.
        Kind::Item(event) => {
            use world_core::item_uses::{self, Event};
            let status = |message, id| {
                let (noun, predicate) = table.status(id)?;
                let status = Param::Status(noun, predicate);
                one(message, player, player, [status, none, none, none])
            };
            let lines = match event {
                Event::Used(item) => {
                    let name = item_uses::label(item);
                    let (plural, an) = item_param(&name);
                    let it = Param::Item {
                        singular: &name,
                        plural: &plural,
                        an,
                    };
                    one(28, player, player, [none, it, none, none])?
                }
                Event::Recovered { hp, mp } => {
                    let mut l = Vec::new();
                    if hp > 0 {
                        l.extend(one(24, player, player, [none, n(hp.into()), none, none])?);
                    }
                    if mp > 0 {
                        l.extend(one(25, player, player, [none, n(mp.into()), none, none])?);
                    }
                    l
                }
                Event::Gained(id) => status(205, id)?,
                Event::WoreOff(id) => status(206, id)?,
                Event::Cured(id) => status(204, id)?,
                _ => return None,
            };
            Some((lines, false))
        }
        Kind::CompanionAbility { member, ability } => single(one(
            100,
            companion(member),
            companion(member),
            [s(ability.definition().label), none, none, none],
        )),
        // An alter ego's actions, with the opponent the party fights.
        Kind::CompanionAction(event) => {
            companion_lines(table, event, &companion, &friend, &|| recent.map(foe))
                .map(|l| (l, false))
        }
        // A pet's melee round: 1 for a hit, 15 for a miss, the pet the
        // actor when it hits and the target when it is hit (the messages
        // a player's hit takes; the client names the actor whatever it is).
        Kind::PetHit {
            pet,
            target,
            amount,
            outgoing,
        } => {
            let pet = (names.pet)(pet);
            let other = pet_target_name(target, names);
            fn entity((name, article): &(String, bool)) -> Entity<'_> {
                Entity {
                    name,
                    article: *article,
                    plural: false,
                    female: false,
                }
            }
            let (actor, target) = if outgoing {
                (entity(&pet), entity(&other))
            } else {
                (entity(&other), entity(&pet))
            };
            single(if amount == 0 {
                one(15, actor, target, [none; 4])
            } else {
                one(1, actor, target, [none, n(amount.into()), none, none])
            })
        }
        // A pet falls: 20 ("falls to the ground"), as the client words it.
        Kind::PetFell { profile } => {
            let d = world_core::pets::profile(profile).ok()?;
            let (name, article) = match d.kind {
                world_core::pets::Kind::Charmed => return None,
                world_core::pets::Kind::Wyvern | world_core::pets::Kind::Automaton => {
                    (d.kind.label(), true)
                }
                _ => (d.label, false),
            };
            let pet = Entity {
                name,
                article,
                plural: false,
                female: false,
            };
            single(one(20, pet, pet, [none; 4]))
        }
        // An alter ego called, fallen or released: 711 ("(<alter ego>)
        // <line>") with the Trust's own line from the Trust message table
        // (LandSandBoat's `xi.trust.message` offsets 1, 9 and 11). A
        // character companion has no line there; it keeps the engine's.
        Kind::Trust(event) => {
            use world_core::trust::{Event as T, MESSAGE_CALLED, MESSAGE_FELL, MESSAGE_RELEASED};
            let (name, offset) = match event {
                T::Called(n) => (n, MESSAGE_CALLED),
                T::Fell(n) => (n, MESSAGE_FELL),
                T::Released(n) => (n, MESSAGE_RELEASED),
                _ => return None,
            };
            let trust = world_core::trust::by_name(name)?;
            let text = formats::event::text::plain(table.trust_line(trust.spell, offset)?);
            let ego = Entity {
                name,
                article: false,
                plural: false,
                female: false,
            };
            single(one(711, ego, ego, [s(&text), none, none, none]))
        }
        _ => None,
    }
}

/// An alter ego's action in the original wording: a hit 1 (a miss 15),
/// a hit taken 1, a spell's damage 2 or heal 7, a heal 24, the start of a
/// cast 3, an ability 100, a weapon skill 185, paralysis 29, Third Eye 30,
/// Retaliation 33 and Stoneskin 230; `None` keeps the engine's text (no
/// opponent known, or an action without a client line here).
fn companion_lines<'a>(
    table: &BattleMessages,
    event: world_core::party_battle::Event,
    companion: &dyn Fn(world_core::party::Member) -> Entity<'static>,
    friend: &dyn Fn(u8) -> Option<Entity<'a>>,
    foe: &dyn Fn() -> Option<(String, bool)>,
) -> Option<Vec<String>> {
    use world_core::party_battle::Event as E;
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
    let none = Param::None;
    let n = Param::Number;
    let s = Param::Name;
    let enemy = foe;
    fn entity((name, article): &(String, bool)) -> Entity<'_> {
        Entity {
            name,
            article: *article,
            plural: false,
            female: false,
        }
    }
    match event {
        E::Hit(m, amount) => {
            let e = enemy()?;
            if amount == 0 {
                one(15, companion(m), entity(&e), [none; 4])
            } else {
                one(
                    1,
                    companion(m),
                    entity(&e),
                    [none, n(amount.into()), none, none],
                )
            }
        }
        E::Hurt(m, amount) => {
            let e = enemy()?;
            one(
                1,
                entity(&e),
                companion(m),
                [none, n(amount.into()), none, none],
            )
        }
        E::SpellHit(m, spell, amount) => {
            let e = enemy()?;
            one(
                2,
                companion(m),
                entity(&e),
                [s(spell.definition().label), n(amount.into()), none, none],
            )
        }
        E::SpellHeal(m, spell, t, amount) => one(
            7,
            companion(m),
            friend(t)?,
            [s(spell.definition().label), n(amount.into()), none, none],
        ),
        E::Heal(_, t, amount) => {
            let t = friend(t)?;
            one(24, t, t, [none, n(amount.into()), none, none])
        }
        E::Cast(m, spell) => one(
            3,
            companion(m),
            companion(m),
            [none, s(spell.definition().label), none, none],
        ),
        E::Ability(m, ability) => one(
            100,
            companion(m),
            companion(m),
            [s(ability.definition().label), none, none, none],
        ),
        E::TrustAbility(m, action) => one(
            100,
            companion(m),
            companion(m),
            [s(action.label()), none, none, none],
        ),
        E::Provoke(m) => one(
            100,
            companion(m),
            companion(m),
            [s("Provoke"), none, none, none],
        ),
        E::WeaponSkill(m, skill, amount) if skill != 0 => {
            let e = enemy()?;
            let label = world_core::trust::skill_name(skill);
            one(
                185,
                companion(m),
                entity(&e),
                [s(&label), n(amount.into()), none, none],
            )
        }
        E::Paralyzed(m, _) => one(29, companion(m), companion(m), [none; 4]),
        E::Anticipated(m) => one(30, companion(m), companion(m), [none; 4]),
        E::Counter(m, amount) => {
            let e = enemy()?;
            one(
                33,
                entity(&e),
                companion(m),
                [none, none, none, n(amount.into())],
            )
        }
        E::Barrier(m, _) => {
            let (noun, predicate) = table.status(37)?;
            one(
                230,
                companion(m),
                companion(m),
                [s("Stoneskin"), Param::Status(noun, predicate), none, none],
            )
        }
        _ => None,
    }
}

/// The status an enhancing spell gives (LandSandBoat's `xi.effect` ids;
/// the spell's id is LandSandBoat's spell id): Protect 40, Shell 41, Regen
/// 42, Refresh 43, Haste 33, Blink 36, Stoneskin 37, Aquaveil 39, the
/// enspells 94-99 / 277-282, the bar-spells 100-112 / 286 and the effects of
/// `world_core::job_kit`; `None` for
/// a spell whose status the log does not name.
pub fn support_status_id(spell: world_core::spellbook::Spell) -> Option<u16> {
    let id = spell as u16;
    Some(match id {
        43..=47 | 125..=129 => 40,
        48..=52 | 130..=134 => 41,
        108 | 110 | 111 | 477 | 504 => 42,
        109 | 473 => 43,
        57 => 33,
        53 => 36,
        54 => 37,
        55 => 39,
        100..=105 => 94 + (id - 100),
        312..=317 => 277 + (id - 312),
        60..=65 => 100 + (id - 60),
        66..=71 => 100 + (id - 66),
        72..=78 => 106 + (id - 72),
        86..=92 => 106 + (id - 86),
        84 | 85 => 286,
        _ => world_core::job_kit::Effect::of_spell(spell)?.status().1,
    })
}

/// The status a job ability gives (LandSandBoat's `xi.effect` ids):
/// Berserk 56, Defender 57, Aggressor 58, Focus 59, Dodge 60,
/// Counterstance 61, Divine Seal 78, Boost 45; `None` for an instant one.
pub fn ability_status_id(ability: world_core::job_abilities::Ability) -> Option<u16> {
    use world_core::job_abilities::Ability as A;
    Some(match ability {
        A::Berserk => 56,
        A::Defender => 57,
        A::Aggressor => 58,
        A::Focus => 59,
        A::Dodge => 60,
        A::Counterstance => 61,
        A::DivineSeal => 78,
        A::Boost => 45,
        A::Chakra | A::Convert | A::ChiBlast => return None,
    })
}

/// Flattened log lines of `entries` (newest last): original wording where it
/// applies, `fallback` otherwise.
/// The original wording of an activity entry: the area's dialogue lines
/// `world_core::activity_lines` names, as `resolve` reads them from the
/// install; `None` (an entry it does not word, or a line this install does
/// not give) keeps the engine's line.
pub fn activity_original(
    kind: &Kind,
    resolve: &dyn Fn(world_core::owned_text::Line, &world_core::owned_text::Fill) -> Option<String>,
) -> Option<Vec<String>> {
    world_core::activity_lines::resolved(kind, resolve)
}

#[cfg(test)]
pub fn render_entries(
    table: Option<&BattleMessages>,
    entries: &[&Entry],
    names: &Names,
    fallback: &dyn Fn(&Entry) -> String,
) -> Vec<String> {
    render_coloured(table, entries, names, fallback, Colours::PLAIN)
}
/// [`render_entries`] with each line in its kind's colour.
pub fn render_coloured(
    table: Option<&BattleMessages>,
    entries: &[&Entry],
    names: &Names,
    fallback: &dyn Fn(&Entry) -> String,
    colours: Colours,
) -> Vec<String> {
    let mut out = Vec::new();
    // Each entry's kind and the first line it wrote.
    let mut tones: Vec<(Option<Tone>, usize)> = Vec::new();
    let mut skip = false;
    let mut recent = None;
    let annotations = world_core::battle::annotate(entries.iter().copied());
    let folds = fold_skill_hits(entries);
    for (i, entry) in entries.iter().enumerate() {
        recent = named_opponent(&entry.kind).or(recent);
        if std::mem::take(&mut skip) {
            continue;
        }
        // A weapon skill's further hits are told with its first.
        let (folded_entry, hits) = match folds[i] {
            Fold::Into => continue,
            Fold::Total { amount, hits } => {
                let mut e = **entry;
                if let Kind::Hit { amount: a, .. } = &mut e.kind {
                    *a = amount;
                }
                (e, hits)
            }
            Fold::None => (**entry, 0),
        };
        let entry = &&folded_entry;
        let from = out.len();
        tones.push((Tone::of(&entry.kind), from));
        // A mission talk speaks for itself: its event's words are in the log
        // (`PlayState::log_speech`), and the original adds none.
        if table.is_some() && matches!(entry.kind, Kind::MissionCue { .. }) {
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
        match table.and_then(|t| lines_with(t, &entry.kind, next, names, annotations[i], recent)) {
            Some((l, folded)) => {
                out.extend(l);
                skip = folded;
            }
            None => {
                // An activity line (Nyzul Isle, a battlefield) in the area's
                // own dialogue, read from the install
                // (`world_core::activity_lines`).
                if let Some(lines) = table
                    .and_then(|_| activity_original(&entry.kind, &world_core::owned_text::line))
                {
                    out.extend(lines);
                    continue;
                }
                // A line the install does not give (an owned line hidden) is
                // left out.
                let line = fallback(entry);
                if !line.is_empty() {
                    out.push(line);
                }
            }
        }
        // The key items a mission step hands over, each told by its name.
        if let Kind::MissionStep { nation, rank, step } = entry.kind {
            let step = world_core::nation_events::line(nation, rank)
                .and_then(|l| l.step(usize::from(step)));
            for k in step.iter().flat_map(|s| s.grant) {
                let named = format!("Obtained key item: {}.", k.label());
                if !out[from..].iter().any(|l| l.contains(k.label())) {
                    out.push(named);
                }
            }
        }
        // ENGINE-AUTHORED: the hits that landed, after the damage.
        if hits > 1 && out.len() > from {
            if let Some(last) = out.last_mut() {
                let body = last.strip_suffix('.').unwrap_or(last).to_string();
                *last = format!("{body} ({hits} hits).");
            }
        }
    }
    let mut told = Vec::with_capacity(out.len());
    let mut lines = out.into_iter();
    let mut at = 0;
    for (k, (tone, _)) in tones.iter().enumerate() {
        let to = tones.get(k + 1).map_or(usize::MAX, |t| t.1);
        for line in lines.by_ref().take(to - at) {
            at += 1;
            for line in viewer::log_colours::key_item_lines(line) {
                let tone = if viewer::log_colours::is_key_item(&line) {
                    Some(Tone::KeyItem)
                } else {
                    *tone
                };
                told.push(colours.paint(tone, line));
            }
        }
    }
    told
}

/// How a weapon skill's hits are told: the first carries the total and the
/// count of those that landed, the rest write nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fold {
    None,
    Total { amount: u16, hits: u8 },
    Into,
}

/// ENGINE-AUTHORED: a player's weapon skill of several hits (Combo) logs
/// one result per hit in one tick; the log tells them as one use with the
/// damage added up ("takes 28 points of damage (2 hits).").
fn fold_skill_hits(entries: &[&Entry]) -> Vec<Fold> {
    let mut out = vec![Fold::None; entries.len()];
    for i in 0..entries.len() {
        if out[i] != Fold::None {
            continue;
        }
        let Kind::Hit {
            opponent,
            outgoing: true,
            amount,
            source,
            ..
        } = entries[i].kind
        else {
            continue;
        };
        if skill(source).is_none() {
            continue;
        }
        let (mut total, mut landed, mut more) = (amount, u8::from(amount > 0), false);
        for j in i + 1..entries.len() {
            if entries[j].tick != entries[i].tick {
                break;
            }
            if let Kind::Hit {
                opponent: o,
                outgoing: true,
                amount: a,
                source: s,
                ..
            } = entries[j].kind
            {
                if o == opponent && s == source {
                    total = total.saturating_add(a);
                    landed = landed.saturating_add(u8::from(a > 0));
                    out[j] = Fold::Into;
                    more = true;
                }
            }
        }
        if more {
            out[i] = Fold::Total {
                amount: total,
                hits: landed,
            };
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ENGINE-AUTHORED fixtures: each template keeps the control codes of
    /// the client's entry (articles, verb pairs, plurals, slots, status
    /// codes, line ends) with this project's own wording, never the
    /// install's text.
    fn table() -> BattleMessages {
        let mut entries = vec![Vec::new(); formats::battle_message::ENTRIES];
        let set = |e: &mut Vec<Vec<u8>>, id: usize, s: &[u8]| e[id] = s.to_vec();
        set(&mut entries, 1, b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[strikes/strike] \x7f\x88\x01[the /]\x01\x01\x11: \x12\x01 dmg pt\x7f\x86\x01[/s].\x7f\x31\x00\x07");
        set(
            &mut entries,
            6,
            b"\x01\x01\x10 bests \x7f\x88\x01[the /]\x01\x01\x11.\x07",
        );
        set(
            &mut entries,
            8,
            b"\x01\x01\x10 earns \x12\x00 exp pt\x7f\x86\x00[/s].\x07",
        );
        set(
            &mut entries,
            43,
            b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[prepares/prepare] \x16\x01.\x7f\x31\x00\x07",
        );
        set(&mut entries, 185, b"\x7f\x88\x00[The /]\x01\x01\x10 performs \x10\x00.\x07\x7f\x88\x01[The /]\x01\x01\x11 suffers \x12\x01 dmg pt\x7f\x86\x01[/s].\x07");
        set(&mut entries, 252, b"\x01\x01\x10 chants \x10\x00.\x07Burst bonus! \x7f\x88\x01[The /]\x01\x01\x11 suffers \x12\x01 dmg pts.\x07");
        BattleMessages {
            entries,
            statuses: Vec::new(),
            crafting: None,
            system: Vec::new(),
            skills: Vec::new(),
            trust: Vec::new(),
        }
    }

    /// re765: Steal's and Mug's failures and Mug's damage take the owned
    /// templates 153, 244 and 110 (synthetic wording, with the control
    /// codes the owned table holds); a successful Steal keeps the authored line.
    #[test]
    fn steal_and_mug_results_take_their_owned_messages() {
        let mut t = table();
        t.entries[110] = b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[performs/perform] \x7f\x8f\x00.\x07\x7f\x84\x00\x7f\x88\x01[The /]\x01\x01\x11 \x7f\x87\x01[suffers/suffer] \x12\x01 dmg pt\x7f\x86\x01[/s].\x7f1\x00\x07".to_vec();
        t.entries[153] = b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[performs/perform] \x7f\x8f\x00.\x07\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[comes/come] away empty from \x7f\x88\x01[the /]\x01\x01\x11.\x7f1\x00\x07".to_vec();
        t.entries[244] = b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[misses/miss] the mug on \x7f\x88\x01[the /]\x01\x01\x11.\x7f1\x00\x07".to_vec();
        let foe = |_: Opponent| ("Orcish Fodder".to_string(), true);
        let names = Names {
            player: "Aldric",
            player_female: false,
            opponent: &foe,
            pet: &crate::battle_log::generic_pet,
        };
        let target = 0x0106_4046;
        let steal = |result| Kind::Steal { target, result };
        use world_core::steal::Attempt;
        for result in [Attempt::Failed, Attempt::NoItem] {
            assert_eq!(
                lines(&t, &steal(result), None, &names).unwrap().0,
                [
                    "Aldric performs Steal.",
                    "Aldric comes away empty from the Orcish Fodder."
                ]
            );
        }
        assert!(lines(&t, &steal(Attempt::Unavailable), None, &names).is_none());
        assert_eq!(
            lines(&t, &Kind::Mug { target, damage: 0 }, None, &names)
                .unwrap()
                .0,
            ["Aldric misses the mug on the Orcish Fodder."]
        );
        assert_eq!(
            lines(&t, &Kind::Mug { target, damage: 9 }, None, &names)
                .unwrap()
                .0,
            [
                "Aldric performs Mug.",
                "The Orcish Fodder suffers 9 dmg pts."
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
            pet: &crate::battle_log::generic_pet,
        };
        let foot = world_core::monster_skills::table().skills("rabbit")[0];
        let ready = Kind::MonsterReadies {
            opponent: Opponent::Area(0x0106_8046),
            skill: foot,
        };
        assert_eq!(
            lines(&t, &ready, None, &names).unwrap().0,
            [format!("The Orcish Fighter prepares {}.", foot.name())]
        );
        let ego = Kind::CompanionAction(world_core::party_battle::Event::Readies(
            world_core::party::Member::SanDoriaVanguard,
            3198,
        ));
        let line = &lines(&t, &ego, None, &names).unwrap().0[0];
        assert!(line.contains(" prepares ") && line.ends_with('.'), "{line}");
    }

    /// re768: a monster TP move's status: 242 when the move dealt nothing,
    /// 185 then 277 after damage, 186 for a buff on itself, each folding the
    /// status entry; 206 when it wears off (also on a companion and a
    /// monster). Synthetic wording with the owned codes; without the
    /// owned status names the authored text stays.
    #[test]
    fn move_statuses_take_their_owned_messages() {
        let mut t = table();
        t.entries[185] = b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[performs/perform] \x16\x00.\x07\x7f\x84\x00\x7f\x88\x01[The /]\x01\x01\x11 \x7f\x87\x01[suffers/suffer] \x12\x01 dmg pt\x7f\x86\x01[/s].\x7f1\x00\x07".to_vec();
        t.entries[186] = b"\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[performs/perform] \x16\x00.\x07\x7f\x84\x00\x7f\x88\x01[The /]\x01\x01\x11 \x7f\x87\x01[acquires/acquire] \x01\x05\x13\x82\x81\x80\x80.\x7f1\x00\x07".to_vec();
        t.entries[206] = b"\x7f\x88\x01[The /]\x01\x01\x11\x7f\x87\x01['s/'] \x01\x05\x13\x82\x80\x80\x80 ends.\x7f1\x00\x07".to_vec();
        t.entries[242] = b"\x7f\x84\x00\x7f\x88\x00[The /]\x01\x01\x10 \x7f\x87\x00[performs/perform] \x16\x00.\x07\x7f\x88\x01[The /]\x01\x01\x11 \x7f\x87\x01[is/are] now \x01\x05\x14\x82\x81\x80\x80.\x7f1\x00\x07".to_vec();
        t.entries[277] = b"\x7f\x88\x01[The /]\x01\x01\x11 \x7f\x87\x01[is/are] now \x01\x05\x14\x82\x81\x80\x80.\x7f1\x00\x07".to_vec();
        let plain = t.clone();
        use asset_cache::ui_combat::StatusName;
        use world_core::monster_skills::Status;
        t.statuses = asset_cache::ui_combat::status_ids()
            .into_iter()
            .map(|id| {
                let (noun, predicate) = match id {
                    2 => ("sleep", "dozing"),
                    10 => ("stun", "dazed"),
                    93 => ("Defense Boost", "guarded"),
                    141 => ("MND Down", "MND-weakened"),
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
            pet: &crate::battle_log::generic_pet,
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
                    "The Mandragora performs Dream Flower.".to_string(),
                    "Aldric is now dozing.".to_string()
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
                "The Mandragora performs Scream.".to_string(),
                format!("{companion} is now MND-weakened.")
            ]
        );
        let tail = find("lizard", "Tail Blow");
        let stun = status(Holder::Friendly(0), Status::Stun, true);
        assert_eq!(
            lines(&t, &hit(tail, 12), Some(&stun), &names).unwrap().0,
            [
                "The Mandragora performs Tail Blow.",
                "Aldric suffers 12 dmg pts.",
                "Aldric is now dazed."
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
                "The Mandragora performs Scissor Guard.",
                "The Mandragora acquires Defense Boost."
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
            ["Aldric's sleep ends."]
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
            ["The Mandragora's Defense Boost ends."]
        );
        // A status entry for another holder does not fold into the move.
        let other = status(Holder::Friendly(2), Status::Sleep, true);
        assert!(lines(&t, &hit(flower, 0), Some(&other), &names).is_none_or(|l| !l.1));
        // A version 1 cache (no status names) keeps the authored text.
        assert!(lines(&plain, &hit(flower, 0), Some(&sleep), &names).is_none_or(|l| !l.1));
        assert!(lines(&plain, &sleep, None, &names).is_none());
    }

    /// A weapon skill of several hits is told once: the damage added up
    /// and the hits that landed, in the original wording and the engine's.
    #[test]
    fn a_weapon_skills_hits_are_told_as_one_use() {
        let t = table();
        let foe = |_: Opponent| ("Wild Rabbit".to_string(), true);
        let names = Names {
            player: "Aldric",
            player_female: false,
            opponent: &foe,
            pet: &crate::battle_log::generic_pet,
        };
        let o = Opponent::Area(0x0100_0001);
        let hit = |tick, sequence, amount, source| Entry {
            presentation: None,
            sequence,
            tick,
            kind: Kind::Hit {
                opponent: o,
                outgoing: true,
                amount,
                source,
                braced: false,
            },
        };
        let combo = [
            hit(7, 0, 0, Source::Combo),
            hit(7, 1, 14, Source::Combo),
            hit(7, 2, 14, Source::Combo),
            // The next use, and an ordinary swing, stand apart.
            hit(9, 3, 5, Source::Combo),
            hit(9, 4, 3, Source::Strike),
            hit(9, 5, 4, Source::Strike),
        ];
        let refs: Vec<&Entry> = combo.iter().collect();
        for table in [Some(&t), None] {
            let out = render_entries(table, &refs, &names, &|e| e.kind.line());
            let total: Vec<_> = out.iter().filter(|l| l.contains("28")).collect();
            assert_eq!(total.len(), 1, "{out:?}");
            assert!(total[0].ends_with(" (2 hits)."), "{out:?}");
            assert!(!out.iter().any(|l| l.contains("14")), "{out:?}");
            assert_eq!(out.iter().filter(|l| l.contains("hits)")).count(), 1);
            // One use is one telling: the single hit and both swings keep
            // their own lines.
            let alone = render_entries(table, &refs[3..], &names, &|e| e.kind.line());
            let folded = render_entries(table, &refs[..3], &names, &|e| e.kind.line());
            assert_eq!(out.len(), folded.len() + alone.len(), "{out:?}");
            assert!(folded.len() < 3 * alone.len().max(1) + 3);
        }
        assert_eq!(
            fold_skill_hits(&refs),
            [
                Fold::Total {
                    amount: 28,
                    hits: 2
                },
                Fold::Into,
                Fold::Into,
                Fold::None,
                Fold::None,
                Fold::None
            ]
        );
    }

    #[test]
    fn engine_events_take_original_wording_and_fold_bursts() {
        let t = table();
        let foe = |_: Opponent| ("Wild Rabbit".to_string(), true);
        let names = Names {
            player: "Aldric",
            player_female: false,
            opponent: &foe,
            pet: &crate::battle_log::generic_pet,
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
                vec!["Aldric strikes the Wild Rabbit: 12 dmg pts.".to_string()],
                false
            )
        );
        assert_eq!(
            lines(&t, &hit(false, 1, Source::Strike), None, &names)
                .unwrap()
                .0,
            ["The Wild Rabbit strikes Aldric: 1 dmg pt."]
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
                "The Wild Rabbit performs Foot Kick.",
                "Aldric suffers 14 dmg pts."
            ]
        );
        let won = Kind::Won {
            opponent: o,
            xp: 30,
            job: None,
            chain: 0,
        };
        assert_eq!(
            lines(&t, &won, None, &names).unwrap().0,
            ["Aldric bests the Wild Rabbit.", "Aldric earns 30 exp pts."]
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
                "Aldric chants Stone.",
                "Burst bonus! The Wild Rabbit suffers 40 dmg pts.",
            ],
            "the client writes no line when a fight stops"
        );
        let plain = render_entries(None, &refs, &names, &|e| e.kind.line());
        assert_eq!(plain.len(), 3, "no cache: authored text for every event");
    }

    /// Activity entries (Nyzul Isle, battlefields): the engine wording keeps
    /// the engine's lines exactly; the original wording takes the area's
    /// lines where the install gives every one of them, else the engine's.
    #[test]
    fn activity_lines_keep_the_engine_wording_and_take_the_areas() {
        use world_core::battlefield::Event as Field;
        use world_core::nyzul::Event as Nyzul;
        let t = table();
        let foe = |_: Opponent| ("Wild Rabbit".to_string(), true);
        let names = Names {
            player: "Aldric",
            player_female: false,
            opponent: &foe,
            pet: &crate::battle_log::generic_pet,
        };
        let kinds = [
            Kind::Nyzul(Nyzul::Entered),
            Kind::Nyzul(Nyzul::Welcome(3)),
            Kind::Nyzul(Nyzul::Remaining(60)),
            Kind::Nyzul(Nyzul::Vigil(0)),
            Kind::OrbBattlefield(world_core::bcnm::Event::Entered(0)),
            Kind::OrbBattlefield(world_core::bcnm::Event::Won(0)),
            Kind::ZilartBattlefield {
                index: 1,
                event: Field::TimedOut,
            },
            Kind::WingsBattlefield(Field::Fell),
        ];
        let entries: Vec<Entry> = kinds
            .iter()
            .enumerate()
            .map(|(i, k)| Entry {
                presentation: None,
                sequence: i as u64,
                tick: i as u64,
                kind: *k,
            })
            .collect();
        let refs: Vec<&Entry> = entries.iter().collect();
        let engine: Vec<String> = kinds.iter().map(|k| k.line()).collect();
        // Engine wording: today's lines, one per entry.
        assert_eq!(
            render_entries(None, &refs, &names, &|e| e.kind.line()),
            engine
        );
        // Original wording without the area's lines (no resolver here):
        // the engine's lines too.
        assert_eq!(
            render_entries(Some(&t), &refs, &names, &|e| e.kind.line()),
            engine
        );
        // With a resolver, a worded entry gives one row per area line; a win
        // and a Vigil weapon keep the engine's line.
        let numbered = |l: world_core::owned_text::Line, f: &world_core::owned_text::Fill| {
            use world_core::owned_text::Resolver;
            world_core::owned_text::Numbered.line(l, f)
        };
        assert_eq!(activity_original(&kinds[0], &numbered).unwrap().len(), 2);
        assert_eq!(activity_original(&kinds[3], &numbered), None);
        assert_eq!(activity_original(&kinds[4], &numbered).unwrap().len(), 2);
        assert_eq!(activity_original(&kinds[5], &numbered), None);
        assert_eq!(activity_original(&kinds[6], &numbered).unwrap().len(), 1);
        assert_eq!(activity_original(&kinds[7], &numbered).unwrap().len(), 1);
    }

    #[test]
    fn skillchains_write_the_chain_line() {
        let mut t = table();
        t.entries[299] = b"Chain closes: Scission.\x07\x7f\x88\x01[The /]\x01\x01\x11 suffers \x12\x02 dmg pts.\x7f\x31\x00\x07".to_vec();
        let foe = |_: Opponent| ("Wild Rabbit".to_string(), true);
        let names = Names {
            player: "Aldric",
            player_female: false,
            opponent: &foe,
            pet: &crate::battle_log::generic_pet,
        };
        let chain = Kind::Skillchain {
            chain: world_core::skillchains::Chain::Scission,
            opponent: Opponent::Area(0x0100_0001),
            damage: 0,
        };
        assert_eq!(
            lines(&t, &chain, None, &names).unwrap(),
            (vec!["Chain closes: Scission.".to_string()], false)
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
            pet: &crate::battle_log::generic_pet,
        };
        let line = |c: Change| {
            lines(&t, &Kind::CraftSkill(c), None, &names)
                .unwrap()
                .0
                .iter()
                .map(|l| formats::text_codes::strip(l))
                .collect::<Vec<_>>()
        };
        let gain = line(Change::Gain {
            craft: Craft::Smithing,
            amount: 3,
            total: 1003,
        });
        let level = line(Change::Level {
            craft: Craft::Smithing,
            level: 101,
        });
        let drop = line(Change::Drop {
            craft: Craft::Cooking,
            amount: 1,
            total: 799,
        });
        ordered(&gain, &[&["Aldric", "smithing", "0.3"]]);
        ordered(&level, &[&["Aldric", "smithing", "101"]]);
        ordered(&drop, &[&["Aldric", "cooking", "0.1"]]);
        assert!(gain != level && gain[0].replace("smithing", "cooking") != drop[0]);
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
            pet: &crate::battle_log::generic_pet,
        };
        let level = |up| Kind::Level {
            job: Some(world_core::jobs::Job::Warrior),
            level: 12,
            up,
        };
        // re841: the owned line keeps its message colour (`1F 79`).
        let up = lines(&t, &level(true), None, &names).unwrap().0;
        assert!(up[0].starts_with('\u{E279}'), "{up:?}");
        ordered(&up, &[&["Aldric", "12"]]);
        let down = lines(&t, &level(false), None, &names).unwrap().0;
        ordered(&down, &[&["Aldric", "12"]]);
        assert_ne!(
            formats::text_codes::strip(&up[0]),
            formats::text_codes::strip(&down[0])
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
            pet: &crate::battle_log::generic_pet,
        };
        // Every chain's first line is one wording with the chain's name in
        // it, and no target or damage.
        let mut wording = std::collections::BTreeSet::new();
        for chain in world_core::skillchains::Chain::EVERY {
            let kind = Kind::Skillchain {
                chain,
                opponent: Opponent::Area(0x0100_0001),
                damage: 0,
            };
            let l = lines(&t, &kind, None, &names).unwrap().0;
            ordered(&l, &[&[chain.label()]]);
            assert!(!l[0].contains("Wild Rabbit"), "{l:?}");
            wording.insert(l[0].replace(chain.label(), "<chain>"));
        }
        assert_eq!(wording.len(), 1, "{wording:?}");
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
            pet: &crate::battle_log::generic_pet,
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
        let out = render_entries(Some(&t), &refs, &names, &fallback);
        assert_eq!(out[4], "authored: Shield blocks 3 damage.");
        let mut owned = out.clone();
        owned.remove(4);
        ordered(
            &owned,
            &[
                &["Ayame"],
                &["Wild Rabbit", "31"],
                &["Ayame", "Wild Rabbit", " her "],
                &["Wild Rabbit", "Ayame", " his "],
                &["Ayame", "Wild Rabbit", " her "],
                &["Ayame", "2"],
                &["Wild Rabbit", "Ayame", "1"],
                &["Wild Rabbit"],
                &["Ayame", "9"],
                &["Ayame", "Wild Rabbit"],
            ],
        );
        // The two criticals are one message; parry and shield block differ.
        assert_eq!(
            out[0].replace("Ayame", "<a>"),
            out[8].replace("The Wild Rabbit", "<a>")
        );
        assert_ne!(out[2], out[5]);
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
            pet: &crate::battle_log::generic_pet,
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
        let out = render_entries(Some(&t), &refs, &names, &fallback);
        ordered(
            &out,
            &[
                &["Roland", "Yagudo Scribe", "12"],
                &["5"],
                &["Yagudo Scribe", "Roland", "6"],
                &["Roland", "3", "Yagudo Scribe"],
                &["Yagudo Scribe", "Roland", "Yagudo Scribe", "8"],
                &["Yagudo Scribe", "Stone", "Roland"],
                &["Yagudo Scribe", "Stone"],
                &["Roland", "14"],
                &["Yagudo Scribe", "Water", "Roland"],
                &["Yagudo Scribe"],
                &["Yagudo Scribe", "Poison"],
                &["Roland"],
                &["Yagudo Scribe", "Blind", "Roland"],
                &["Yagudo Scribe", "Cure"],
                &["Yagudo Scribe", "Cure"],
                &["Yagudo Scribe", "12"],
            ],
        );
        // One casting-start message for each spell; one cast message.
        assert_eq!(out[5].replace("Stone", "Water"), out[8]);
        assert_eq!(out[6].replace("Stone", "Cure"), out[14]);
        assert!(!out[13].contains("Roland"), "{}", out[13]);
    }

    /// A table whose message n renders "m<n>" and system row n "s<n>",
    /// with names for the affliction statuses and the combat skills.
    fn numbered() -> BattleMessages {
        let entries: Vec<Vec<u8>> = (0..formats::battle_message::ENTRIES)
            .map(|i| format!("m{i}").into_bytes())
            .collect();
        BattleMessages {
            entries,
            statuses: asset_cache::ui_combat::status_ids()
                .into_iter()
                .map(|id| asset_cache::ui_combat::StatusName {
                    id,
                    noun: format!("n{id}").into_bytes(),
                    predicate: format!("p{id}").into_bytes(),
                })
                .collect(),
            crafting: None,
            system: asset_cache::ui_combat::SYSTEM_MESSAGES
                .iter()
                .map(|id| (*id, format!("s{id}").into_bytes()))
                .collect(),
            skills: asset_cache::ui_combat::COMBAT_SKILLS
                .iter()
                .map(|id| (*id, format!("k{id}").into_bytes()))
                .collect(),
            trust: stand_in_trust_lines(),
        }
    }

    /// Each newly worded entry kind takes the message number a server
    /// would send for it (LandSandBoat's `MsgBasic` ids as the reference).
    #[test]
    fn entry_kinds_take_their_message_numbers() {
        use world_core::battle::AddedKind;
        use world_core::friendly_afflictions::{Action, Effect};
        use world_core::inventory::Item;
        use world_core::melee_skills::Skill as S;
        use world_core::spellbook::Spell;
        let t = numbered();
        let foe = |_: Opponent| ("Fodder".to_string(), true);
        let names = Names {
            player: "Kit",
            player_female: false,
            opponent: &foe,
            pet: &crate::battle_log::generic_pet,
        };
        let o = Opponent::Area(0x0106_4046);
        let ally = world_core::party::Member::SanDoriaHealer;
        let cases: Vec<(Kind, &[&str])> = vec![
            (
                Kind::SkillUp {
                    skill: S::Evasion,
                    total: 33,
                    gain: 2,
                },
                &["m38"],
            ),
            // Crossing a whole level adds 53.
            (
                Kind::SkillUp {
                    skill: S::Sword,
                    total: 40,
                    gain: 1,
                },
                &["m38", "m53"],
            ),
            (Kind::Chakra { healed: 30 }, &["m102"]),
            (
                Kind::Paralyzed {
                    actor: 0,
                    action: Action::Melee,
                },
                &["m29"],
            ),
            (
                Kind::Afflicted {
                    actor: ally as u8,
                    effect: Effect::Poison,
                },
                &["m203"],
            ),
            (
                Kind::MedicineUsed {
                    actor: 0,
                    item: Item::Antidote,
                    removed: true,
                },
                &["m28", "m204"],
            ),
            (
                Kind::MedicineUsed {
                    actor: 0,
                    item: Item::Antidote,
                    removed: false,
                },
                &["m28"],
            ),
            (
                Kind::StatusRemoved {
                    actor: 0,
                    effect: Effect::Blind,
                    spell: Spell::Blindna,
                },
                &["m83"],
            ),
            (Kind::BlinkAbsorbed { remaining: 1 }, &["m31"]),
            (Kind::UtsusemiAbsorbed { remaining: 0 }, &["m31"]),
            (
                Kind::FriendlyMagic {
                    spell: Spell::Cure,
                    member: Some(ally),
                    amount: 20,
                    raised: false,
                },
                &["m7"],
            ),
            (
                Kind::Counter {
                    opponent: o,
                    amount: 4,
                    retaliation: false,
                },
                &["m33"],
            ),
            (
                Kind::Counter {
                    opponent: o,
                    amount: 4,
                    retaliation: true,
                },
                &["m536"],
            ),
            (
                Kind::AddedEffect {
                    opponent: o,
                    outgoing: true,
                    effect: AddedKind::Affliction(Effect::Poison),
                },
                &["m160"],
            ),
            (
                Kind::Steal {
                    target: 0x0106_4046,
                    result: world_core::steal::Attempt::Stolen(Item::Antidote),
                },
                &["m125"],
            ),
            (
                Kind::LimitPoints {
                    points: 50,
                    merit_total: Some(2),
                    chain: 0,
                },
                &["m371", "m50"],
            ),
            (
                Kind::LimitPoints {
                    points: 50,
                    merit_total: None,
                    chain: 2,
                },
                &["m372"],
            ),
            (
                Kind::CapacityPoints {
                    points: 50,
                    job_point_total: None,
                    chain: 0,
                },
                &["m718"],
            ),
            (
                Kind::CapacityPoints {
                    points: 50,
                    job_point_total: None,
                    chain: 1,
                },
                &["m735"],
            ),
        ];
        for (kind, expected) in cases {
            assert_eq!(
                lines(&t, &kind, None, &names).map(|l| l.0),
                Some(expected.iter().map(|s| s.to_string()).collect()),
                "{kind:?}"
            );
        }
        // A fight's start and stop write no line (the client has none);
        // poison and a cancelled ability take 277 and 206
        // (`install_first_kinds_take_their_message_numbers`).
        for kind in [Kind::Started(o), Kind::Stopped(o)] {
            assert_eq!(
                lines(&t, &kind, None, &names),
                Some((Vec::new(), false)),
                "{kind:?}"
            );
        }
        // Without a skill name or status name the line keeps the engine's
        // text.
        let mut bare = numbered();
        bare.skills.clear();
        bare.statuses.clear();
        for kind in [
            Kind::SkillUp {
                skill: S::Evasion,
                total: 31,
                gain: 1,
            },
            Kind::Afflicted {
                actor: 0,
                effect: Effect::Poison,
            },
        ] {
            assert!(lines(&bare, &kind, None, &names).is_none(), "{kind:?}");
        }
    }

    /// The new lines fill their slots: synthetic templates with the codes
    /// the client's use (ENGINE wording; not the install's text).
    #[test]
    fn new_lines_fill_names_items_skills_and_statuses() {
        use world_core::inventory::Item;
        use world_core::melee_skills::Skill as S;
        let mut t = numbered();
        let set = |t: &mut BattleMessages, id: usize, b: &[u8]| t.entries[id] = b.to_vec();
        set(
            &mut t,
            28,
            b"\x01\x01\x10 took \x01\x01\x01 \x01\x05\x27\x82\x81\x80\x80.\x07",
        );
        set(
            &mut t,
            204,
            b"\x01\x01\x11 lost \x01\x05\x14\x82\x80\x80\x80.\x07",
        );
        set(&mut t, 38, b"\x01\x01\x11: \x05\x00 +0.\x12\x01\x07");
        set(&mut t, 53, b"\x01\x01\x11: \x05\x00 = \x12\x01\x07");
        t.skills = vec![(29, b"dodging".to_vec())];
        t.statuses = vec![asset_cache::ui_combat::StatusName {
            id: 3,
            noun: b"venom".to_vec(),
            predicate: b"envenomed".to_vec(),
        }];
        let foe = |_: Opponent| ("Fodder".to_string(), true);
        let names = Names {
            player: "Kit",
            player_female: false,
            opponent: &foe,
            pet: &crate::battle_log::generic_pet,
        };
        assert_eq!(
            lines(
                &t,
                &Kind::MedicineUsed {
                    actor: 0,
                    item: Item::Antidote,
                    removed: true
                },
                None,
                &names
            )
            .unwrap()
            .0,
            ["Kit took an Antidote.", "Kit lost envenomed."]
        );
        assert_eq!(
            lines(
                &t,
                &Kind::SkillUp {
                    skill: S::Evasion,
                    total: 50,
                    gain: 3
                },
                None,
                &names
            )
            .unwrap()
            .0,
            ["Kit: dodging +0.3", "Kit: dodging = 5"]
        );
    }

    /// Engine refusal notices take the client's message where it has one
    /// (with the player, the current target or the notice's label), and
    /// keep the engine's text elsewhere.
    #[test]
    fn refusal_notices_take_their_message_numbers() {
        let mut t = numbered();
        t.entries[34] = b"\x01\x01\x10 lacks MP for \x10\x00.\x07".to_vec();
        t.entries[78] = b"\x7f\x88\x01[The /]\x01\x01\x11 is far.\x07".to_vec();
        let foe = |_: Opponent| (String::new(), false);
        let names = Names {
            player: "Kit",
            player_female: false,
            opponent: &foe,
            pet: &crate::battle_log::generic_pet,
        };
        let target = Some(("Fodder", true));
        let say = |text: &str, target| system_notice(&t, text, &names, target);
        assert_eq!(
            say("Berserk: Ability cooldown", None).as_deref(),
            Some("m94")
        );
        assert_eq!(say("Weapon skill recovery", None).as_deref(), Some("m94"));
        assert_eq!(say("Need 1000 TP", None).as_deref(), Some("m192"));
        assert_eq!(
            say("Stone: Not enough MP", None).as_deref(),
            Some("Kit lacks MP for Stone.")
        );
        // Without the spell's name the line keeps the engine's text.
        assert_eq!(say("Not enough MP", None), None);
        assert_eq!(
            say("Attack target beyond 10m", target).as_deref(),
            Some("The Fodder is far.")
        );
        assert_eq!(say("Attack target beyond 10m", None), None);
        assert_eq!(say("Out of range/LOS", target).as_deref(), Some("m4"));
        assert_eq!(
            say("Make room in your bag first", None).as_deref(),
            Some("m356")
        );
        assert_eq!(
            say("You cannot call alter egos here", None).as_deref(),
            Some("m717")
        );
        assert_eq!(
            say("You already own this rare item", None).as_deref(),
            Some("s220")
        );
        assert_eq!(
            say("You cannot call more than five alter egos", None).as_deref(),
            Some("s298")
        );
        assert_eq!(
            say("That alter ego is already in your party", None).as_deref(),
            Some("s299")
        );
        assert_eq!(say("Trade complete", None), None);
        assert_eq!(say("Learn the scroll first", None), None);
        // Every listed notice maps to a used battle message or a system row.
        for (text, original) in NOTICES {
            match original {
                Original::Battle { id, .. } => assert!(
                    asset_cache::ui_combat::USED_MESSAGES.contains(&id),
                    "{text}: {id}"
                ),
                Original::System(id) => assert!(
                    asset_cache::ui_combat::SYSTEM_MESSAGES.contains(&id),
                    "{text}: {id}"
                ),
            }
        }
        // A discard takes system 180 with the item and its count.
        t.system = vec![(
            180,
            b"Dropped \x01\x05\x04\x82\x81\x80\x80 \x01\x09\x2a\x82\x81\x80\x80\x82\x80\x80\x80.\x00".to_vec(),
        )];
        assert_eq!(
            discard_line(&t, "Antidote", 1, &names).as_deref(),
            Some("Dropped an Antidote.")
        );
        assert_eq!(
            discard_line(&t, "Antidote", 2, &names).as_deref(),
            Some("Dropped 2 Antidotes.")
        );
    }

    /// The install-first pass: each newly mapped entry kind takes its
    /// message or system row by number (LandSandBoat's message ids as the
    /// map), encounter starts and stops write nothing, and a cache baked
    /// before the pass (no buff status names, no rows 16 / 18 / 208) keeps
    /// the engine's text.
    #[test]
    fn pets_and_alter_egos_take_their_install_lines() {
        use world_core::pets::{Recipient, Target};
        use world_core::trust::Event as T;
        // ENGINE-AUTHORED fixtures with the control codes of the client's
        // rows 1, 15 and 711 (not the install's wording).
        let mut entries = vec![Vec::new(); formats::battle_message::ENTRIES];
        entries[1] = b"\x7f\x88\x00[The /]\x01\x01\x10 strikes \x7f\x88\x01[the /]\x01\x01\x11 for \x12\x01.\x07".to_vec();
        entries[15] =
            b"\x7f\x88\x00[The /]\x01\x01\x10 whiffs \x7f\x88\x01[the /]\x01\x01\x11.\x07".to_vec();
        entries[711] = b"(\x01\x01\x10) \x01\x05\x88\x82\x80\x80\x80\x7f\x31\x00\x07".to_vec();
        let line = |offset, text: &[u8]| asset_cache::ui_combat::TrustLine {
            spell: 896,
            offset,
            text: text.to_vec(),
        };
        let t = BattleMessages {
            entries,
            statuses: Vec::new(),
            crafting: None,
            system: Vec::new(),
            skills: Vec::new(),
            trust: vec![line(1, b"Hello."), line(9, b"Ouch."), line(11, b"Bye.")],
        };
        let foe = |_: Opponent| ("Fodder".to_string(), true);
        let pet = |r: Recipient| match r {
            Recipient::PlayerPet { .. } => ("Carbuncle".to_string(), false),
            _ => ("Wild Rabbit".to_string(), true),
        };
        let names = Names {
            player: "Kit",
            player_female: false,
            opponent: &foe,
            pet: &pet,
        };
        let say = |kind: Kind| lines(&t, &kind, None, &names).map(|(l, _)| l.join(" | "));
        let mine = Recipient::PlayerPet { generation: 1 };
        let hit = |pet, target, amount, outgoing| Kind::PetHit {
            pet,
            target,
            amount,
            outgoing,
        };
        let enemy = Target::Enemy(7);
        let cases = [
            (
                hit(mine, enemy, 20, true),
                "Carbuncle strikes the Fodder for 20.",
            ),
            (
                hit(mine, enemy, 20, false),
                "The Fodder strikes Carbuncle for 20.",
            ),
            (hit(mine, enemy, 0, true), "Carbuncle whiffs the Fodder."),
            (
                hit(
                    Recipient::HostilePet {
                        owner: 7,
                        generation: 2,
                    },
                    Target::Friendly(Recipient::Player),
                    5,
                    true,
                ),
                "The Wild Rabbit strikes Kit for 5.",
            ),
            (Kind::Trust(T::Called("Shantotto")), "(Shantotto) Hello."),
            (Kind::Trust(T::Fell("Shantotto")), "(Shantotto) Ouch."),
            (Kind::Trust(T::Released("Shantotto")), "(Shantotto) Bye."),
        ];
        for (kind, want) in cases {
            assert_eq!(say(kind).as_deref(), Some(want), "{kind:?}");
        }
        // A character companion, or an alter ego whose line this cache
        // lacks (a cache before version 6), keeps the engine's text.
        assert_eq!(say(Kind::Trust(T::Called("Tester"))), None);
        assert_eq!(say(Kind::Trust(T::Called("Kupipi"))), None);
        assert_eq!(say(Kind::Trust(T::Casting("Shantotto"))), None);
        // The engine's wording names the pet too.
        assert_eq!(
            pet_hit_text(&hit(mine, enemy, 20, true), &names).as_deref(),
            Some("Carbuncle hits the Fodder: 20 HP.")
        );
        assert_eq!(
            pet_hit_text(
                &hit(
                    Recipient::HostilePet {
                        owner: 7,
                        generation: 2
                    },
                    Target::Friendly(Recipient::Player),
                    5,
                    false
                ),
                &names
            )
            .as_deref(),
            Some("The Wild Rabbit takes 5 damage from you.")
        );
    }

    /// No battle-log line, original or the engine's, shows the host's ids
    /// of a pet ("PlayerPet { generation: 1 }"): every pet and target pair
    /// of a pet's hit, a blood pact, a ready move and a song, with and
    /// without names.
    #[test]
    fn no_log_line_shows_a_pet_id() {
        use world_core::pets::{Recipient, Target};
        let member = world_core::party::Member::SanDoriaHealer;
        let recipients = [
            Recipient::Player,
            Recipient::Companion(member),
            Recipient::PlayerPet { generation: 1 },
            Recipient::HostilePet {
                owner: 7,
                generation: 3,
            },
        ];
        let targets: Vec<Target> = std::iter::once(Target::Enemy(7))
            .chain(recipients.map(Target::Friendly))
            .collect();
        let table = crate::play::message_census::stand_in_table();
        let foe = |_: Opponent| ("Fodder".to_string(), true);
        let named = |_: Recipient| ("Carbuncle".to_string(), false);
        let generic = Names {
            player: "Kit",
            player_female: false,
            opponent: &foe,
            pet: &generic_pet,
        };
        let with_name = Names {
            pet: &named,
            ..generic
        };
        let clean = |l: &str| {
            !l.contains("{ generation")
                && !l.contains("PlayerPet")
                && !l.contains("HostilePet")
                && !l.contains("Enemy(")
        };
        let mut kinds = Vec::new();
        for pet in [recipients[2], recipients[3]] {
            for target in &targets {
                for (amount, outgoing) in [(0, true), (9, true), (9, false)] {
                    kinds.push(Kind::PetHit {
                        pet,
                        target: *target,
                        amount,
                        outgoing,
                    });
                }
            }
        }
        for target in &targets {
            kinds.push(Kind::BloodPact {
                id: world_core::summoner_pacts::Id::ALL[0],
                target: *target,
                amount: 9,
            });
            kinds.push(Kind::BardSongDamage {
                target: *target,
                amount: 9,
            });
        }
        for kind in &kinds {
            assert!(clean(&kind.line()), "{}", kind.line());
            for names in [&generic, &with_name] {
                for l in lines(&table, kind, None, names)
                    .map(|(l, _)| l)
                    .into_iter()
                    .flatten()
                    .chain(pet_hit_text(kind, names))
                {
                    assert!(clean(&l), "{l}");
                }
            }
        }
    }

    #[test]
    fn install_first_kinds_take_their_message_numbers() {
        use world_core::job_abilities::Ability;
        use world_core::loot::Delivery;
        use world_core::party_battle::Event as E;
        use world_core::spellbook::Spell;
        let t = numbered();
        let foe = |_: Opponent| ("Fodder".to_string(), true);
        let names = Names {
            player: "Kit",
            player_female: false,
            opponent: &foe,
            pet: &crate::battle_log::generic_pet,
        };
        let ally = world_core::party::Member::SanDoriaHealer;
        let recent = Some(Opponent::Area(7));
        let say = |t: &BattleMessages, kind: Kind| {
            lines_with(t, &kind, None, &names, Annotation::None, recent).map(|(l, _)| l)
        };
        let satchel = |ate, hp, mp| Kind::SatchelUsed {
            item: 4112,
            ate,
            hp,
            mp,
            removed: 0,
        };
        let drop = |delivery| Kind::EnemyDrop {
            item: world_core::inventory::Item::Antidote,
            count: 1,
            delivery,
        };
        let cases: Vec<(Kind, Vec<&str>)> = vec![
            (Kind::Started(Opponent::Area(7)), vec![]),
            (Kind::Stopped(Opponent::Area(7)), vec![]),
            (
                Kind::SupportMagic {
                    spell: Spell::Protect,
                    member: None,
                },
                vec!["m230"],
            ),
            (
                Kind::JobAbility {
                    ability: Ability::Berserk,
                    cancelled: true,
                },
                vec!["m206"],
            ),
            (
                Kind::Poisoned {
                    opponent: Opponent::Area(7),
                    ticks: 60,
                },
                vec!["m277"],
            ),
            (drop(Delivery::Inventory), vec!["s16", "s18"]),
            (
                drop(Delivery::Pending),
                vec![
                    "s16",
                    "s208",
                    "I opens Inventory, U collects after making room.",
                ],
            ),
            (
                drop(Delivery::Lost),
                vec!["s16", "Bag and ten-drop pool full; drop lost."],
            ),
            (
                Kind::CompanionAbility {
                    member: ally,
                    ability: Ability::Focus,
                },
                vec!["m100"],
            ),
            (Kind::CompanionAction(E::Hit(ally, 9)), vec!["m1"]),
            (Kind::CompanionAction(E::Hit(ally, 0)), vec!["m15"]),
            (Kind::CompanionAction(E::Hurt(ally, 9)), vec!["m1"]),
            (
                Kind::CompanionAction(E::SpellHit(ally, Spell::Stone, 9)),
                vec!["m2"],
            ),
            (
                Kind::CompanionAction(E::SpellHeal(ally, Spell::Cure, 0, 9)),
                vec!["m7"],
            ),
            (Kind::CompanionAction(E::Heal(ally, 0, 9)), vec!["m24"]),
            (
                Kind::CompanionAction(E::Cast(ally, Spell::Cure)),
                vec!["m3"],
            ),
            (
                Kind::CompanionAction(E::Ability(ally, Ability::Berserk)),
                vec!["m100"],
            ),
            (Kind::CompanionAction(E::Provoke(ally)), vec!["m100"]),
            (
                Kind::CompanionAction(E::Paralyzed(
                    ally,
                    world_core::friendly_afflictions::Action::Melee,
                )),
                vec!["m29"],
            ),
            (Kind::CompanionAction(E::Anticipated(ally)), vec!["m30"]),
            (Kind::CompanionAction(E::Counter(ally, 9)), vec!["m33"]),
            (Kind::CompanionAction(E::Barrier(ally, 9)), vec!["m230"]),
            (satchel(false, 50, 0), vec!["m28", "m24"]),
            (satchel(false, 0, 20), vec!["m28", "m25"]),
            (satchel(false, 50, 20), vec!["m28", "m24", "m25"]),
            (satchel(true, 0, 0), vec!["m28"]),
        ];
        for (kind, want) in &cases {
            let got = say(&t, *kind).unwrap_or_else(|| panic!("{kind:?}"));
            assert_eq!(got, *want, "{kind:?}");
        }
        // An alter ego's hit or an enemy's drop with no opponent named yet
        // keeps the engine's text.
        assert_eq!(
            lines(&t, &Kind::CompanionAction(E::Hit(ally, 9)), None, &names),
            None
        );
        assert_eq!(lines(&t, &drop(Delivery::Inventory), None, &names), None);
        // A medicine that only removed effects keeps the engine's text.
        let removed = Kind::SatchelUsed {
            item: 4112,
            ate: false,
            hp: 0,
            mp: 0,
            removed: 1,
        };
        assert_eq!(say(&t, removed), None);
        // A cache baked before the pass: the monster statuses only and the
        // first five system rows.
        let mut old = numbered();
        old.statuses
            .retain(|s| !asset_cache::ui_combat::LOG_STATUSES.contains(&s.id) || s.id == 37);
        old.system.retain(|(id, _)| ![16, 18, 208].contains(id));
        for kind in [
            Kind::SupportMagic {
                spell: Spell::Protect,
                member: None,
            },
            Kind::JobAbility {
                ability: Ability::Berserk,
                cancelled: true,
            },
            drop(Delivery::Inventory),
        ] {
            assert_eq!(say(&old, kind), None, "{kind:?}");
        }
        // The parameters land in the templates' slots: 230 the spell (0)
        // and the status noun (1), 206 the noun (0), 277 the predicate
        // (1), system 16 the item (0) and the enemy, 18 the player (2).
        let mut t = numbered();
        let status = |slot: u8, form: u8| [0x01, 0x05, form, 0x82, 0x80 + slot, 0x80, 0x80];
        let mut e230 = b"\x01\x01\x10: \x10\x00 > \x01\x01\x11 + ".to_vec();
        e230.extend(status(1, 0x13));
        t.entries[230] = e230;
        let mut e206 = b"\x01\x01\x11 - ".to_vec();
        e206.extend(status(0, 0x13));
        t.entries[206] = e206;
        let mut e277 = b"\x7f\x88\x01[The /]\x01\x01\x11 = ".to_vec();
        e277.extend(status(1, 0x14));
        t.entries[277] = e277;
        t.system = vec![
            (
                16,
                b"Got \x01\x01\x01 \x01\x05\x27\x82\x80\x80\x80 off \x7f\x88\x01[the /]\x01\x01\x11."
                    .to_vec(),
            ),
            (
                18,
                b"\x1c\x02 keeps \x01\x01\x01 \x01\x05\x27\x82\x80\x80\x80.".to_vec(),
            ),
        ];
        let one = |kind| say(&t, kind).unwrap().join(" | ");
        assert_eq!(
            one(Kind::SupportMagic {
                spell: Spell::ProtectII,
                member: Some(ally),
            }),
            format!(
                "Kit: Protect II > {} + n40",
                world_core::party_battle::label(ally)
            )
        );
        assert_eq!(
            one(Kind::JobAbility {
                ability: Ability::Defender,
                cancelled: true,
            }),
            "Kit - n57"
        );
        assert_eq!(
            one(Kind::Poisoned {
                opponent: Opponent::Area(7),
                ticks: 60,
            }),
            "The Fodder = p3"
        );
        assert_eq!(
            one(drop(Delivery::Inventory)),
            "Got an Antidote off the Fodder. | Kit keeps an Antidote."
        );
        // The statuses by number (LandSandBoat's `xi.effect` ids).
        for (spell, id) in [
            (Spell::Protect, 40),
            (Spell::ProtectraV, 40),
            (Spell::ShellIV, 41),
            (Spell::RegenII, 42),
            (Spell::Refresh, 43),
            (Spell::Haste, 33),
            (Spell::Blink, 36),
            (Spell::Stoneskin, 37),
            (Spell::Aquaveil, 39),
            (Spell::Enfire, 94),
            (Spell::EnwaterII, 282),
            (Spell::Barfira, 100),
            (Spell::Barwater, 105),
            (Spell::Barsleepra, 106),
            (Spell::Barvirus, 112),
            (Spell::Baramnesia, 286),
        ] {
            assert_eq!(support_status_id(spell), Some(id), "{spell:?}");
            assert!(asset_cache::ui_combat::status_ids().contains(&id), "{id}");
        }
        assert_eq!(support_status_id(Spell::Cure), None);
        for (ability, id) in [
            (Ability::Berserk, Some(56)),
            (Ability::Defender, Some(57)),
            (Ability::Aggressor, Some(58)),
            (Ability::Focus, Some(59)),
            (Ability::Dodge, Some(60)),
            (Ability::Counterstance, Some(61)),
            (Ability::DivineSeal, Some(78)),
            (Ability::Boost, Some(45)),
            (Ability::Chakra, None),
        ] {
            assert_eq!(ability_status_id(ability), id, "{ability:?}");
        }
    }

    /// The install's tables as the game build bakes them (version 6).
    fn owned_table(root: &std::path::Path) -> BattleMessages {
        use asset_cache::ui_combat as u;
        let read = |slot| u::read_slot(root, slot).unwrap();
        let mut m =
            u::convert_messages_with_statuses(&read(u::MESSAGES_SLOT), &read(u::STATUS_SLOT))
                .unwrap();
        m.crafting = Some(
            u::convert_craft_text(
                &read(u::SKILL_SLOT),
                &read(u::SYSTEM_SLOT),
                &read(u::RESULT_SLOT),
            )
            .unwrap(),
        );
        m.system = u::convert_system_rows(&read(u::RESULT_SLOT)).unwrap();
        m.skills = u::convert_skill_names(&read(u::SKILL_SLOT)).unwrap();
        m.trust = u::convert_trust_lines(&read(u::TRUST_SLOT)).unwrap();
        BattleMessages::decode(&m.encode().unwrap()).unwrap()
    }

    /// Owned lines checked without the install's wording in the tree: one
    /// line per `parts` entry, each clean, with its parts (names, numbers)
    /// in that order.
    fn ordered(lines: &[String], parts: &[&[&str]]) {
        assert_eq!(lines.len(), parts.len(), "{lines:?}");
        for (line, parts) in lines.iter().zip(parts) {
            assert!(clean(line), "{line}");
            let text = formats::text_codes::strip(line);
            let mut rest = text.as_str();
            for p in *parts {
                let at = rest
                    .find(p)
                    .unwrap_or_else(|| panic!("{p:?} not in order in {text:?}"));
                rest = &rest[at + p.len()..];
            }
        }
    }

    /// A rendered line with no raw code, unfilled slot or choice left.
    fn clean(line: &str) -> bool {
        let text = formats::text_codes::strip(line);
        !text.is_empty()
            && !text.contains(['?', '[', ']', '\u{1}'])
            && !text.contains("  ")
            && text.chars().all(|c| !c.is_control())
    }

    /// Owned contract: every message and system row the log and notices
    /// use is in this install's tables and renders every newly worded
    /// entry kind and refusal notice with no raw codes or unfilled slots;
    /// prints the census's fallback count with the install's wording.
    #[test]
    fn enemies_given_by_id_read_by_name() {
        let line = world_core::battle::Kind::MagicResisted {
            spell: world_core::spellbook::Spell::Stone,
            opponent: world_core::practice::Opponent::Area(0x0106_b17a),
            divisor: 8,
        }
        .line();
        let known = |id| (id == 0x0106_b17a).then(|| "Rock Lizard".to_string());
        assert_eq!(
            name_enemies(&line, known),
            "Stone is partially resisted by Rock Lizard (12.5% damage)."
        );
        assert_eq!(
            name_enemies("Enemy 0106b17a: Enemy levels", |_| None),
            "The enemy: Enemy levels"
        );
    }
    #[test]
    fn owned_tables_word_every_mapped_kind_and_notice() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let t = owned_table(std::path::Path::new(&root));
        for id in asset_cache::ui_combat::USED_MESSAGES {
            let entry = t
                .entry(id)
                .unwrap_or_else(|| panic!("message {id} missing"));
            assert!(formats::battle_message::supported(entry), "message {id}");
        }
        for id in asset_cache::ui_combat::SYSTEM_MESSAGES {
            let row = t
                .system(id)
                .unwrap_or_else(|| panic!("system {id} missing"));
            assert!(formats::battle_message::supported(row), "system {id}");
        }
        assert_eq!(t.skill(29), t.skill(29).filter(|n| clean(n)));
        let foe = |_: Opponent| ("Fodder".to_string(), true);
        let names = Names {
            player: "Kit",
            player_female: false,
            opponent: &foe,
            pet: &crate::battle_log::generic_pet,
        };
        let mut kinds = crate::play::message_census::constructed();
        kinds.push(Kind::SkillUp {
            skill: world_core::melee_skills::Skill::Evasion,
            total: 40,
            gain: 2,
        });
        kinds.push(Kind::Chakra { healed: 12 });
        let mut worded = 0;
        let recent = Some(Opponent::Area(1));
        for kind in &kinds {
            if let Some((l, _)) = lines_with(&t, kind, None, &names, Annotation::None, recent) {
                worded += 1;
                assert!(l.iter().all(|l| clean(l)), "{kind:?}: {l:?}");
            }
        }
        println!("owned wording: {worded} of {} sample kinds", kinds.len());
        // The install-first pass: each newly mapped kind is worded by the
        // install (a status name, a message or a system row it lacks would
        // leave it in the engine's text).
        for kind in &kinds {
            let started = matches!(kind, Kind::Started(_) | Kind::Stopped(_));
            let pass = matches!(
                kind,
                Kind::SupportMagic { .. }
                    | Kind::JobAbility {
                        cancelled: true,
                        ..
                    }
                    | Kind::Poisoned { .. }
                    | Kind::EnemyDrop { .. }
                    | Kind::CompanionAbility { .. }
                    | Kind::SatchelUsed { .. }
                    | Kind::PetHit { .. }
                    | Kind::Trust(_)
            ) || matches!(
                kind,
                Kind::CompanionAction(e) if !matches!(e, world_core::party_battle::Event::Readies(..))
            );
            if !(started || pass) {
                continue;
            }
            let (l, _) = lines_with(&t, kind, None, &names, Annotation::None, recent)
                .unwrap_or_else(|| panic!("{kind:?}: not worded by the install"));
            assert_eq!(l.is_empty(), started, "{kind:?}: {l:?}");
        }
        // Every enhancing spell and job ability the log names has its
        // status's owned name, and the status lines render with it.
        for spell in world_core::spellbook::Spell::SUPPORT_NEW {
            let id = support_status_id(spell).unwrap_or_else(|| panic!("{spell:?}"));
            let (noun, _) = t.status(id).unwrap_or_else(|| panic!("status {id}"));
            assert!(clean(noun), "{id}: {noun}");
        }
        for ability in world_core::job_abilities::Ability::EVERY {
            if let Some(id) = ability_status_id(ability) {
                let (noun, _) = t.status(id).unwrap_or_else(|| panic!("status {id}"));
                assert!(clean(noun), "{id}: {noun}");
            }
        }
        for id in asset_cache::ui_combat::LOG_STATUSES {
            let (noun, predicate) = t.status(id).unwrap_or_else(|| panic!("status {id}"));
            assert!(clean(noun) && clean(predicate), "{id}");
        }
        for (text, _) in NOTICES {
            let line = system_notice(
                &t,
                &format!("Stone: {text}"),
                &names,
                Some(("Fodder", true)),
            )
            .unwrap_or_else(|| panic!("{text}: no original line"));
            assert!(clean(&line), "{text}: {line}");
        }
        let thrown = discard_line(&t, "Antidote", 3, &names).unwrap();
        assert!(clean(&thrown), "{thrown}");
    }
}
