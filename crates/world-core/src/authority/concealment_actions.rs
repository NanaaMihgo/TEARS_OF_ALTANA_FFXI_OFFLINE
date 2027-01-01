//! What ends Invisible, Sneak, Deodorize, Hide and Camouflage.
//!
//! The rules are the original's as LandSandBoat's effect flags tell them
//! (behavioural reference): three of them hide the body (Invisible, Hide and
//! Camouflage; the client draws all three the same way), and all five are
//! "detectable", lost in a fight.
//!
//! | What is done | What ends |
//! |---|---|
//! | A spell, song, ninjutsu or summoning begins | Invisible, Hide, Camouflage |
//! | It reaches an enemy | all five |
//! | A melee swing or weapon skill | all five |
//! | A shot is released | all five (Camouflage may hold; then only Sneak and Deodorize) |
//! | A job ability aimed at an enemy | all five; Assault only the three; Tame, Fight, Deploy and Gauge none |
//! | Any other job ability | the three; Trick Attack none |
//! | An item is used, a line is cast | the three |
//! | Somebody or something is spoken to, traded with or opened | Invisible |
//! | An enemy's blow, shot, spell or move damages the character, or its ailment takes hold | all five |
//!
//! Damage over time ends none of them, and neither does a swing that misses or
//! that a shadow takes; one that Stoneskin takes whole has landed. ENGINE:
//! LandSandBoat ends them for the main target of anything hostile, a miss too,
//! and for nobody else an area move hurts. LandSandBoat ends the three when a
//! cast finishes; the original does it as the cast begins, and so does the
//! engine. ENGINE: LandSandBoat refuses a trade while Invisible and leaves it
//! up when somebody is spoken to; here the interaction goes through and ends
//! it. ENGINE: a companion's own effects end by the same rules: what it did
//! is read from the log, what struck it ends them where the player's end
//! ([`struck`]).
use super::*;
use crate::battle::Kind;
use crate::complete_magic::slot;
use crate::spellbook::Spell;

/// The client's status ids, in the order [`Concealed`] holds them.
const STATUS: [u16; 5] = [69, 70, 71, 76, 77];

/// Which of the effects an action ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shed {
    /// The spell's effect alone.
    Invisible,
    /// Everything that hides the body.
    Unseen,
    /// Sneak and Deodorize.
    Quiet,
    /// All five.
    Detectable,
}
impl Shed {
    fn ends(self) -> [bool; 5] {
        match self {
            Self::Invisible => [true, false, false, false, false],
            Self::Unseen => [true, false, false, true, true],
            Self::Quiet => [false, true, true, false, false],
            Self::Detectable => [true; 5],
        }
    }
}

/// The ticks left of each effect the player has up (0: not up).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Concealed([u32; 5]);
impl Concealed {
    pub(super) fn of(s: &State) -> Self {
        Self([
            spell_left(s, 0, Spell::Invisible),
            spell_left(s, 0, Spell::Deodorize),
            spell_left(s, 0, Spell::Sneak),
            u32::from(s.thf.hidden_ticks()),
            s.ranger.remaining(crate::ranger::Ability::Camouflage),
        ])
    }
}

fn spell_left(s: &State, actor: u8, spell: Spell) -> u32 {
    let effects = &s.real_magic.additional.effects;
    if s.mixed.owners.used() {
        effects
            .expanded(&s.mixed.complete_magic)
            .at(u32::from(actor), slot(spell))
    } else {
        effects.at(u32::from(actor), slot(spell))
    }
    .map_or(0, |r| r.remaining)
}

#[cfg(test)]
impl State {
    /// The ticks left of Invisible, Sneak or Deodorize on the player.
    pub(super) fn concealed_by(&self, spell: Spell) -> u32 {
        spell_left(self, 0, spell)
    }
}

fn end_spell(s: &mut State, actor: u8, spell: Spell) {
    let (actor, slot) = (u32::from(actor), slot(spell));
    let effects = &mut s.real_magic.additional.effects;
    if s.mixed.owners.used() {
        effects
            .expanded_mut(&mut s.mixed.complete_magic)
            .remove(actor, slot)
            .expect("ending a held effect");
    } else {
        effects.remove(actor, slot);
    }
}

fn end(s: &mut State, actor: u8, ends: [bool; 5]) {
    for (spell, _) in [Spell::Invisible, Spell::Deodorize, Spell::Sneak]
        .into_iter()
        .zip(ends)
        .filter(|(spell, end)| *end && spell_left(s, actor, *spell) > 0)
        .collect::<Vec<_>>()
    {
        end_spell(s, actor, spell);
    }
    if actor == 0 {
        if ends[3] {
            s.thf.break_hide();
        }
        if ends[4] {
            s.ranger.break_camouflage();
        }
    }
}

/// End what `shed` names on the player. The line in the log comes from
/// [`announce`], once per command or step.
pub(super) fn shed(s: &mut State, shed: Shed) {
    end(s, 0, shed.ends());
}

/// An enemy's blow landed on friendly `actor` (0 the player, 1-6 a companion):
/// it is found out, whatever gave it the effects (a spell, Silent Oil, Prism
/// Powder, Spectral Jig).
pub(super) fn struck(s: &mut State, actor: u8) {
    end(s, actor, Shed::Detectable.ends());
}

/// What an accepted command ends at once; what ends later (a shot, an item's
/// use, a spell that reaches its target) is ended where that happens.
pub(super) fn of_command(command: &Command) -> Option<Shed> {
    use crate::expansion_runtime::Intent as Expansion;
    Some(match command {
        Command::FastBlade | Command::HeavySwing | Command::WaspSting | Command::Combo => {
            Shed::Detectable
        }
        Command::UseWeaponSkill(id) if crate::ranged_weapon_skills::is_ranged(*id) => return None,
        Command::UseWeaponSkill(_) => Shed::Detectable,
        Command::CastBardSong { .. }
        | Command::CastNinjutsu(_)
        | Command::SummonAvatar(_)
        | Command::ExpansionJob(Expansion::Cast(_) | Expansion::Foil)
        | Command::Trust(
            trust_actions::Intent::Call(_) | trust_actions::Intent::CallCharacter { .. },
        )
        | Command::Fish(fishing_actions::Intent::Cast { .. })
        | Command::UseSalve
        | Command::UseEchoDrops
        | Command::UseInstantWarp => Shed::Unseen,
        Command::UseTemporaryItem(id) if *id != 0 => Shed::Unseen,
        // One with a time to use it ends them when it is used
        // ([`item_use_actions`]).
        Command::UseMedicine(_) => Shed::Unseen,
        Command::Interact | Command::Trade { .. } | Command::OpenShop(_) => Shed::Invisible,
        _ => match crate::ability_effects::used_ability(command) {
            Some(name) => return of_ability(name),
            None => match aggro_actions::noticed(command) {
                (false, false) => return None,
                _ => Shed::Unseen,
            },
        },
    })
}

/// LandSandBoat's rule for a job ability, by the side it is aimed at.
fn of_ability(name: &str) -> Option<Shed> {
    let row = crate::lsb_battle::tables().ability(name);
    match crate::lsb_battle::snake(name).as_str() {
        "tame" | "fight" | "deploy" | "gauge" | "trick_attack" => None,
        "assault" => Some(Shed::Unseen),
        _ if row.is_some_and(|r| r.at_enemy()) => Some(Shed::Detectable),
        _ => Some(Shed::Unseen),
    }
}

/// What the player had before a command, for [`commanded`].
#[derive(Clone, Copy, Debug)]
pub(super) struct Before {
    up: Concealed,
    talking: bool,
    last: Option<(u64, Kind)>,
}
impl Before {
    pub(super) fn up(self) -> Concealed {
        self.up
    }
}
fn last(s: &State) -> Option<(u64, Kind)> {
    s.battle.entries().back().map(|e| (e.tick, e.kind))
}
pub(super) fn before(s: &State) -> Before {
    Before {
        up: Concealed::of(s),
        talking: s.conversation.is_open(),
        last: last(s),
    }
}

/// An accepted command ends what it gives away. What the command itself gave
/// (Hide, Camouflage, Spectral Jig) stays.
pub(super) fn commanded(s: &mut State, command: &Command, before: Before) {
    let Some(shed) = of_command(command) else {
        return;
    };
    // Reading on in an open dialogue is no new interaction.
    if shed == Shed::Invisible && before.talking {
        return;
    }
    // The use of an item is under way; it ends them when it is done.
    if matches!(command, Command::UseMedicine(_)) && s.item_run.busy() {
        return;
    }
    // Paralysed: nothing was done.
    let now = last(s);
    if now != before.last && matches!(now, Some((_, Kind::Paralyzed { actor: 0, .. }))) {
        return;
    }
    let after = Concealed::of(s);
    let mut ends = shed.ends();
    for (end, (was, is)) in ends.iter_mut().zip(before.up.0.into_iter().zip(after.0)) {
        *end &= was > 0 && is <= was;
    }
    end(s, 0, ends);
}

/// The install's wear-off line for each effect that was up at `before` and no
/// longer is, however it ended. Nothing is said of a character that fell or
/// went to another area.
pub(super) fn announce(s: &mut State, before: Concealed, scene: Option<u64>) {
    if s.health.hp == 0 || self::scene(s) != scene {
        return;
    }
    let after = Concealed::of(s);
    for ((was, is), id) in before.0.into_iter().zip(after.0).zip(STATUS) {
        if was > 0 && is == 0 {
            s.battle.push(
                s.clock.ticks(),
                Kind::Item(crate::item_uses::Event::WoreOff(id)),
            );
        }
    }
}
/// The area a comparison holds in.
pub(super) fn scene(s: &State) -> Option<u64> {
    s.area.as_ref().map(|a| a.binding().scene)
}

/// One host tick: what it began with.
pub(super) struct Step {
    /// The log's first entry of it.
    first: u64,
    /// What Stoneskin could still take, by friendly actor, where it had more
    /// than this tick left.
    skins: [u16; 7],
}
impl Step {
    pub(super) fn begin(s: &State) -> Self {
        Self {
            first: s.battle.entries().back().map_or(0, |e| e.sequence + 1),
            skins: std::array::from_fn(|i| {
                let skin = s.party_battle.absorption.at(i as u8);
                if skin.remaining > 1 {
                    skin.capacity
                } else {
                    0
                }
            }),
        }
    }
    /// At its end: a blow Stoneskin took has landed, and what each companion
    /// did ends its own effects.
    pub(super) fn end(self, s: &mut State) {
        for (actor, had) in (0u8..).zip(self.skins) {
            if s.party_battle.absorption.at(actor).capacity < had {
                struck(s, actor);
            }
        }
        for (m, shed) in done(s, self.first) {
            end(s, m as u8, shed.ends());
        }
    }
}
/// What the log says the companions did from its entry `first` on.
fn done(s: &State, first: u64) -> Vec<(crate::party::Member, Shed)> {
    use crate::party_battle::Event as E;
    s.battle
        .entries()
        .iter()
        .rev()
        .take_while(|e| e.sequence >= first)
        .filter_map(|e| {
            let Kind::CompanionAction(event) = e.kind else {
                return None;
            };
            Some(match event {
                E::Cast(m, _) | E::SongBegin(m, _) | E::Ability(m, _) | E::TrustAbility(m, _) => {
                    (m, Shed::Unseen)
                }
                E::Hit(m, _)
                | E::SpellHit(m, ..)
                | E::Enfeeble(m, _)
                | E::Provoke(m)
                | E::WeaponSkill(m, ..)
                | E::Counter(m, _) => (m, Shed::Detectable),
                // A swing that landed.
                E::Hurt(m, n) if n > 0 => (m, Shed::Detectable),
                _ => return None,
            })
        })
        .collect()
}

impl State {
    /// Whether friendly actor `actor` (0 the player, 1-6 a companion) is out
    /// of sight: Invisible, Hide or Camouflage, the three the client draws
    /// alike.
    pub fn unseen(&self, actor: u8) -> bool {
        spell_left(self, actor, Spell::Invisible) > 0
            || actor == 0 && (self.thf.hidden() || self.ranger.hidden())
    }
}
