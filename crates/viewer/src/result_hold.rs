//! Results shown at the hit: the viewer holds each melee result of the
//! host's battle feed until the blow visibly lands, then presents it (its
//! battle log line, damage number, HP change and hit reaction).
//!
//! The original client starts an attack's routine when the action arrives
//! and applies the action's results only when that routine reaches its
//! result step: a swing routine (`ati?`) starts the system routine `dada`
//! at its contact tick, and `dada` (like `mdam` for magic and `ldad` for
//! ranged) runs the scheduler op that applies the next result of the
//! per-target action record (the message, the number, the HP change; read
//! from the owned data and the client's scheduler). The host resolves a
//! melee hit at its own impact tick (15 and 21 ticks into a round,
//! `world_core::practice`), which is earlier than the bodies' contacts: a
//! one-hand swing's contact is 30 to 44 ticks into its clip, a hand-to-hand
//! round's fists land at [`crate::fist_pair::FIRST_CONTACT`] and
//! [`crate::fist_pair::SECOND_CONTACT`], a monster's swing at its own
//! `ati0` contact. So this presentation:
//!
//! - gives each new feed entry a presentation tick: a player melee result
//!   its hand's landing on the player's body ([`player_hit_tick`]), a
//!   monster melee result its attacker's swing contact
//!   ([`monster_hit_tick`]); the result of a spell, a weapon skill or a
//!   monster's move the first result step of its own routine, at most
//!   [`ACTION_CAP`] later (a ranged hit's own routine starts at the host's
//!   tick, so it needs no hold); an entry of the same host tick ahead of a held
//!   result (its critical, added effect, counter line) takes that result's
//!   tick; any other entry its own host tick;
//! - keeps the feed's order: an entry is never shown before the one ahead
//!   of it, so a defeat line waits for its killing blow;
//! - bounds every melee hold at [`CAP`] ticks after the host's tick
//!   (ENGINE-AUTHORED, about a second);
//! - shows everything at once on a scene change, a knockout, or when the
//!   other party of a held melee result is no longer present.
//!
//! The held results' HP is added back to the shown HP (the player's and a
//! monster's) until they are shown, and a held defeat delays the monster's
//! death clip by as long as it was held. Presentation only: the host's
//! rules, timing and state never change.
use std::collections::VecDeque;
use world_core::battle::{Entry, Kind, Source};

/// ENGINE-AUTHORED: the longest a result is held after its host tick
/// (60 ticks, one second).
pub(crate) const CAP: u64 = 60;
/// ENGINE-AUTHORED: the longest the result of a spell or weapon skill is
/// held (two and a half seconds): the longest routines strike later than
/// that, and the log and the HP of a fight that goes on must not wait.
pub(crate) const ACTION_CAP: u64 = 150;
/// The world's tick of a monster's first impact in its swing
/// (`world_core::practice`).
pub(crate) const MONSTER_IMPACT: f32 = 15.;
/// How many defeat lags are remembered.
const MAX_DEATHS: usize = 16;

/// The player's swing round as the body presents it: its start on the host
/// clock, the world's hands, and the round tick at which each hand's blow
/// visibly lands on the body (`None` when it is not known).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct PlayerRound {
    pub start: u64,
    pub hands: u16,
    pub landings: [Option<f32>; 2],
}

/// The hand (0 or 1) of the player's `round` whose impact a player melee
/// result at host `tick` is; `None` outside the round's impacts.
pub(crate) fn round_hand(round: Option<PlayerRound>, tick: u64) -> Option<usize> {
    use crate::fist_pair::{FIRST_HIT, SECOND_HIT};
    let round = round?;
    let at = tick.checked_sub(round.start)? as f32;
    if round.hands >= 2 {
        // Between the two impacts (with a tick to spare either side) the
        // nearer one is the result's.
        (FIRST_HIT - 1. ..=SECOND_HIT + 1.)
            .contains(&at)
            .then_some(usize::from(at * 2. >= FIRST_HIT + SECOND_HIT))
    } else {
        (FIRST_HIT - 1. ..=FIRST_HIT + 1.)
            .contains(&at)
            .then_some(0)
    }
}

/// The presentation tick of a player melee result at host `tick`: when its
/// hand's blow lands on the body, never earlier than `tick` and at most
/// [`CAP`] later.
pub(crate) fn player_hit_tick(round: Option<PlayerRound>, tick: u64) -> u64 {
    let landing = round_hand(round, tick).and_then(|hand| {
        let round = round?;
        let at = round.landings[hand]?;
        at.is_finite()
            .then(|| round.start + at.max(0.).round() as u64)
    });
    landing.map_or(tick, |at| at.clamp(tick, tick + CAP))
}

/// The presentation tick of a monster melee result at host `tick`: the
/// attacker's swing clip starts [`MONSTER_IMPACT`] ticks before the world's
/// impact and lands at its swing routine's contact (`contact`, routine
/// ticks); at most [`CAP`] later.
pub(crate) fn monster_hit_tick(contact: Option<f32>, tick: u64) -> u64 {
    let delay = contact
        .filter(|c| c.is_finite())
        .map_or(0., |c| (c - MONSTER_IMPACT).max(0.));
    tick + (delay.round() as u64).min(CAP)
}

/// Whose melee result an entry is: the player's (outgoing) or a monster's
/// (incoming, with its entity).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Melee {
    Player,
    Monster(u32),
}
pub(crate) fn melee(kind: &Kind) -> Option<Melee> {
    match *kind {
        Kind::Hit {
            opponent,
            outgoing,
            source: Source::Strike,
            ..
        } => Some(if outgoing {
            Melee::Player
        } else {
            Melee::Monster(opponent.npc_id())
        }),
        _ => None,
    }
}

/// What the hold needs to know this frame.
pub(crate) struct Inputs<'a> {
    /// The host clock.
    pub now: u64,
    /// The drawn scene (a change shows everything held).
    pub scene: Option<u64>,
    /// The player's swing round, as its body presents it (the latest one is
    /// kept after it ends).
    pub player: Option<PlayerRound>,
    /// A monster's swing contact (routine ticks), when known.
    pub monster_contact: &'a mut dyn FnMut(u32) -> Option<f32>,
    /// How long after its host tick the result of an action other than a
    /// melee blow shows (`crate::effects::Effects::result_delay`).
    pub action_delay: &'a mut dyn FnMut(&Entry) -> Option<u16>,
    /// Whether an entity is still present (a held result whose other party
    /// is gone is shown at once).
    pub present: &'a dyn Fn(u32) -> bool,
    /// The player is knocked out (everything held is shown).
    pub knocked_out: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Hold {
    primed: bool,
    seen: Option<u64>,
    scene: Option<u64>,
    /// Entries not shown yet, oldest first, with their presentation ticks.
    held: VecDeque<(u64, Entry)>,
    /// The shown feed (at most the host feed's capacity).
    shown: VecDeque<Entry>,
    last_due: u64,
    /// The player's latest round (kept for the results of a round that has
    /// just ended: the killing blow ends it).
    round: Option<PlayerRound>,
    /// Defeats shown later than the host made them: (monster, ticks).
    deaths: VecDeque<(u32, u64)>,
}

impl Hold {
    /// Whether the hold has been updated (it then stands for the feed).
    pub fn primed(&self) -> bool {
        self.primed
    }
    /// The newest entry taken in.
    pub fn seen(&self) -> Option<u64> {
        self.seen
    }
    /// The feed as shown: every entry up to the first held one.
    pub fn shown(&self) -> &VecDeque<Entry> {
        &self.shown
    }
    /// The entries still held, oldest first.
    pub fn held(&self) -> impl Iterator<Item = &Entry> {
        self.held.iter().map(|(_, e)| e)
    }
    /// Take in the host feed's new entries and show those whose tick has
    /// come. The first call, a feed that went backwards (a new session) and
    /// a scene change show the host feed as it stands.
    pub fn update(&mut self, entries: &VecDeque<Entry>, inputs: Inputs<'_>) {
        if inputs.player.is_some() {
            self.round = inputs.player;
        }
        let last = entries.back().map(|e| e.sequence);
        if !self.primed || last < self.seen || inputs.scene != self.scene {
            self.primed = true;
            self.scene = inputs.scene;
            self.rebase(entries, inputs.now);
            return;
        }
        let since = self.seen;
        self.seen = last;
        let fresh: Vec<&Entry> = entries
            .iter()
            .filter(|e| since.is_none_or(|s| e.sequence > s))
            .collect();
        // Each entry's own presentation tick, then an entry of the same host
        // tick ahead of a melee result takes that result's tick.
        let mut due: Vec<u64> = fresh
            .iter()
            .map(|e| match melee(&e.kind) {
                Some(Melee::Player) => player_hit_tick(self.round, e.tick),
                Some(Melee::Monster(id)) => monster_hit_tick((inputs.monster_contact)(id), e.tick),
                None => {
                    let delay = (inputs.action_delay)(e).map_or(0, u64::from);
                    e.tick + delay.min(ACTION_CAP)
                }
            })
            .collect();
        for i in (0..fresh.len()).rev() {
            if melee(&fresh[i].kind).is_none()
                && i + 1 < fresh.len()
                && fresh[i + 1].tick == fresh[i].tick
            {
                due[i] = due[i].max(due[i + 1]);
            }
        }
        for (entry, due) in fresh.into_iter().zip(due) {
            // In order, and never past the cap.
            let due = due.max(self.last_due.min(entry.tick + ACTION_CAP));
            self.last_due = due;
            self.held.push_back((due, *entry));
        }
        let flush = inputs.knocked_out
            || self.held.iter().any(|(_, e)| {
                matches!(e.kind, Kind::Lost(_))
                    || matches!(melee(&e.kind), Some(Melee::Monster(id)) if !(inputs.present)(id))
                    || matches!(
                        e.kind,
                        Kind::Hit { opponent, outgoing: true, .. }
                            if !(inputs.present)(opponent.npc_id())
                    )
            });
        self.release(if flush { u64::MAX } else { inputs.now }, inputs.now);
    }
    fn rebase(&mut self, entries: &VecDeque<Entry>, now: u64) {
        self.seen = entries.back().map(|e| e.sequence);
        self.held.clear();
        self.shown = entries.clone();
        self.last_due = now;
        self.deaths.clear();
    }
    fn release(&mut self, until: u64, now: u64) {
        while self.held.front().is_some_and(|(due, _)| *due <= until) {
            let (_, entry) = self.held.pop_front().unwrap();
            if let Kind::Won { opponent, .. } = entry.kind {
                let id = opponent.npc_id();
                self.deaths.retain(|(d, _)| *d != id);
                if self.deaths.len() == MAX_DEATHS {
                    self.deaths.pop_front();
                }
                self.deaths
                    .push_back((id, now.saturating_sub(entry.tick).min(ACTION_CAP)));
            }
            self.shown.push_back(entry);
        }
        while self.shown.len() > world_core::battle::CAPACITY {
            self.shown.pop_front();
        }
    }
    /// HP the held results will take from the player (damage less
    /// recovery), to add back to the shown HP until they are shown.
    pub fn held_player_damage(&self) -> i32 {
        self.held().fold(0, |sum, e| match e.kind {
            Kind::Hit {
                outgoing: false,
                amount,
                ..
            } => sum + i32::from(amount),
            Kind::Healed { amount, .. } => sum - i32::from(amount),
            _ => sum,
        })
    }
    /// HP the held results will take from monster `id`.
    pub fn held_enemy_damage(&self, id: u32) -> i32 {
        self.held().fold(0, |sum, e| match e.kind {
            Kind::Hit {
                opponent,
                outgoing: true,
                amount,
                ..
            } if opponent.npc_id() == id => sum + i32::from(amount),
            Kind::MonsterWard {
                opponent, amount, ..
            } if opponent.npc_id() == id => sum - i32::from(amount),
            _ => sum,
        })
    }
    /// How many ticks later than the host the defeat of monster `id` is
    /// shown: `None` while its defeat is still held (not shown yet).
    pub fn death_lag(&self, id: u32) -> Option<u64> {
        if self
            .held()
            .any(|e| matches!(e.kind, Kind::Won { opponent, .. } if opponent.npc_id() == id))
        {
            return None;
        }
        Some(
            self.deaths
                .iter()
                .rev()
                .find(|(d, _)| *d == id)
                .map_or(0, |(_, lag)| *lag),
        )
    }
}

/// `hp` with `held` damage added back, within `0..=max`.
pub(crate) fn shown_hp(hp: u16, held: i32, max: u16) -> u16 {
    (i32::from(hp) + held).clamp(0, i32::from(max.max(hp))) as u16
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fist_pair::{FIRST_CONTACT, FIRST_HIT, SECOND_CONTACT, SECOND_HIT};
    use world_core::practice::Opponent;

    const MONSTER: u32 = 0x0100_0001;

    fn entry(sequence: u64, tick: u64, kind: Kind) -> Entry {
        Entry {
            sequence,
            tick,
            kind,
            presentation: None,
        }
    }
    fn hit(sequence: u64, tick: u64, outgoing: bool, amount: u16) -> Entry {
        entry(
            sequence,
            tick,
            Kind::Hit {
                opponent: Opponent::Area(MONSTER),
                outgoing,
                amount,
                source: Source::Strike,
                braced: false,
            },
        )
    }
    fn won(sequence: u64, tick: u64) -> Entry {
        entry(
            sequence,
            tick,
            Kind::Won {
                opponent: Opponent::Area(MONSTER),
                xp: 10,
                job: None,
                chain: 0,
            },
        )
    }
    /// A hold driven frame by frame (one frame per host tick).
    struct Rig {
        hold: Hold,
        feed: VecDeque<Entry>,
        round: Option<PlayerRound>,
        contact: Option<f32>,
        present: bool,
        knocked_out: bool,
        scene: Option<u64>,
        action: Option<u16>,
    }
    impl Rig {
        fn new() -> Self {
            let mut rig = Self {
                hold: Hold::default(),
                feed: VecDeque::new(),
                round: None,
                contact: None,
                present: true,
                knocked_out: false,
                scene: Some(1),
                action: None,
            };
            rig.step(0);
            rig
        }
        fn step(&mut self, now: u64) {
            let contact = self.contact;
            let present = self.present;
            let action = self.action;
            self.hold.update(
                &self.feed,
                Inputs {
                    now,
                    scene: self.scene,
                    player: self.round,
                    monster_contact: &mut |_| contact,
                    action_delay: &mut |e| action.filter(|_| !matches!(e.kind, Kind::Won { .. })),
                    present: &|_| present,
                    knocked_out: self.knocked_out,
                },
            );
        }
        fn shown(&self) -> Vec<u64> {
            self.hold.shown().iter().map(|e| e.sequence).collect()
        }
    }

    #[test]
    fn a_weapon_skill_shows_at_its_routines_result_step() {
        let mut rig = Rig::new();
        for (delay, shown_at) in [(70, 70), (400, ACTION_CAP)] {
            let start = 1000 + u64::from(delay) * 10;
            let first = start * 2;
            rig.action = Some(delay);
            rig.step(start - 1);
            let mut skill = hit(first, start, true, 40);
            if let Kind::Hit { source, .. } = &mut skill.kind {
                *source = Source::FastBlade;
            }
            rig.feed.push_back(skill);
            rig.feed.push_back(won(first + 1, start));
            rig.step(start);
            // The enemy keeps its HP and stands until the blow.
            assert_eq!(rig.hold.held_enemy_damage(MONSTER), 40);
            assert_eq!(rig.hold.death_lag(MONSTER), None);
            rig.step(start + shown_at - 1);
            assert!(!rig.shown().contains(&first));
            rig.step(start + shown_at);
            assert!(rig.shown().ends_with(&[first, first + 1]));
            assert_eq!(rig.hold.held_enemy_damage(MONSTER), 0);
            assert_eq!(rig.hold.death_lag(MONSTER), Some(shown_at));
        }
    }

    #[test]
    fn a_hand_to_hand_round_shows_each_hit_at_its_own_fist() {
        let mut rig = Rig::new();
        let start = 100;
        rig.round = Some(PlayerRound {
            start,
            hands: 2,
            landings: [Some(FIRST_CONTACT), Some(SECOND_CONTACT)],
        });
        let first = start + FIRST_HIT as u64;
        let second = start + SECOND_HIT as u64;
        for now in start..start + 80 {
            if now == first {
                rig.feed.push_back(hit(1, first, true, 7));
            }
            if now == second {
                rig.feed.push_back(hit(2, second, true, 9));
            }
            rig.step(now);
            let shown = rig.shown();
            let want: Vec<u64> = [
                (now >= start + FIRST_CONTACT as u64).then_some(1),
                (now >= start + SECOND_CONTACT as u64).then_some(2),
            ]
            .into_iter()
            .flatten()
            .collect();
            assert_eq!(shown, want, "tick {now}");
            // The target's HP keeps the held damage until it is shown.
            let held: i32 = [(1, 7), (2, 9)]
                .into_iter()
                .filter(|(s, _)| rig.feed.iter().any(|e| e.sequence == *s) && !shown.contains(s))
                .map(|(_, a)| a)
                .sum();
            assert_eq!(rig.hold.held_enemy_damage(MONSTER), held, "tick {now}");
        }
    }

    #[test]
    fn a_one_hand_result_waits_for_the_swing_contact() {
        let start = 200;
        let base = PlayerRound {
            start,
            hands: 1,
            landings: [Some(36.), None],
        };
        let round = Some(base);
        let impact = start + FIRST_HIT as u64;
        assert_eq!(player_hit_tick(round, impact), start + 36);
        // Outside the round's impact, or with no known contact: at once.
        assert_eq!(player_hit_tick(round, impact + 5), impact + 5);
        assert_eq!(player_hit_tick(None, impact), impact);
        let unknown = Some(PlayerRound {
            landings: [None, None],
            ..base
        });
        assert_eq!(player_hit_tick(unknown, impact), impact);
        // A contact before the world's impact never shows a result early.
        let early = Some(PlayerRound {
            landings: [Some(5.), None],
            ..base
        });
        assert_eq!(player_hit_tick(early, impact), impact);
    }

    #[test]
    fn every_hold_is_bounded() {
        let round = Some(PlayerRound {
            start: 0,
            hands: 1,
            landings: [Some(500.), None],
        });
        assert_eq!(player_hit_tick(round, 15), 15 + CAP);
        assert_eq!(monster_hit_tick(Some(900.), 40), 40 + CAP);
        assert_eq!(monster_hit_tick(Some(27.), 40), 52);
        assert_eq!(monster_hit_tick(Some(10.), 40), 40);
        assert_eq!(monster_hit_tick(None, 40), 40);
        assert_eq!(monster_hit_tick(Some(f32::NAN), 40), 40);
    }

    #[test]
    fn a_monster_hit_and_its_lines_wait_for_the_swing_and_keep_their_order() {
        let mut rig = Rig::new();
        rig.contact = Some(27.);
        rig.feed.push_back(entry(
            1,
            10,
            Kind::Critical {
                opponent: Opponent::Area(MONSTER),
                outgoing: false,
            },
        ));
        rig.feed.push_back(hit(2, 10, false, 30));
        // A later line with no hold of its own stays behind them.
        rig.feed.push_back(entry(3, 11, Kind::LearnedCombo));
        rig.step(10);
        assert!(rig.shown().is_empty());
        assert_eq!(rig.hold.held_player_damage(), 30);
        assert_eq!(shown_hp(70, rig.hold.held_player_damage(), 100), 100);
        rig.step(21);
        assert!(rig.shown().is_empty());
        rig.step(22);
        assert_eq!(rig.shown(), vec![1, 2, 3]);
        assert_eq!(rig.hold.held_player_damage(), 0);
    }

    #[test]
    fn nothing_is_lost_and_the_order_holds() {
        let mut rig = Rig::new();
        rig.contact = Some(40.);
        let mut sequence = 0;
        for now in 1..400u64 {
            if now % 7 == 0 {
                sequence += 1;
                rig.feed.push_back(hit(sequence, now, now % 2 == 0, 1));
            }
            if now % 11 == 0 {
                sequence += 1;
                rig.feed.push_back(entry(sequence, now, Kind::LearnedCombo));
            }
            while rig.feed.len() > world_core::battle::CAPACITY {
                rig.feed.pop_front();
            }
            rig.step(now);
            let shown = rig.shown();
            assert!(shown.windows(2).all(|w| w[1] == w[0] + 1), "{shown:?}");
            // Held entries follow the shown ones without a gap.
            let next = shown.last().map_or_else(
                || rig.hold.held().next().map_or(0, |e| e.sequence),
                |s| s + 1,
            );
            for (i, e) in rig.hold.held().enumerate() {
                assert_eq!(e.sequence, next + i as u64);
                assert!(now < e.tick + CAP);
            }
        }
        rig.step(1000);
        assert_eq!(
            rig.shown().last().copied(),
            rig.feed.back().map(|e| e.sequence)
        );
    }

    #[test]
    fn a_defeat_waits_for_its_last_blow() {
        let mut rig = Rig::new();
        rig.round = Some(PlayerRound {
            start: 100,
            hands: 2,
            landings: [Some(FIRST_CONTACT), Some(SECOND_CONTACT)],
        });
        rig.feed.push_back(hit(1, 121, true, 20));
        rig.feed.push_back(won(2, 121));
        rig.step(121);
        assert_eq!(rig.hold.death_lag(MONSTER), None);
        rig.step(159);
        assert!(rig.shown().is_empty());
        assert_eq!(rig.hold.death_lag(MONSTER), None);
        rig.step(160);
        assert_eq!(rig.shown(), vec![1, 2]);
        // The death clip starts as late as the defeat was held.
        assert_eq!(rig.hold.death_lag(MONSTER), Some(39));
        assert_eq!(rig.hold.death_lag(MONSTER + 1), Some(0));
    }

    #[test]
    fn a_knockout_a_despawn_and_a_scene_change_show_everything_at_once() {
        for case in 0..4 {
            let mut rig = Rig::new();
            rig.contact = Some(50.);
            rig.feed.push_back(hit(1, 10, false, 5));
            rig.feed.push_back(hit(2, 12, false, 5));
            rig.step(12);
            assert!(rig.shown().is_empty(), "case {case}");
            match case {
                0 => rig.knocked_out = true,
                1 => rig.present = false,
                2 => rig.scene = Some(2),
                _ => rig
                    .feed
                    .push_back(entry(3, 13, Kind::Lost(Opponent::Area(MONSTER)))),
            }
            rig.step(13);
            let want = if case == 3 { vec![1, 2, 3] } else { vec![1, 2] };
            assert_eq!(rig.shown(), want, "case {case}");
            assert_eq!(rig.hold.held().count(), 0, "case {case}");
        }
    }

    #[test]
    fn the_first_update_and_a_new_session_never_hold_history() {
        let mut hold = Hold::default();
        let mut feed: VecDeque<Entry> = (1..=3).map(|s| hit(s, 10, false, 1)).collect();
        let mut contact = |_| Some(60.);
        let mut update = |hold: &mut Hold, feed: &VecDeque<Entry>, now| {
            hold.update(
                feed,
                Inputs {
                    now,
                    scene: Some(1),
                    player: None,
                    monster_contact: &mut contact,
                    action_delay: &mut |_| None,
                    present: &|_| true,
                    knocked_out: false,
                },
            )
        };
        update(&mut hold, &feed, 10);
        assert_eq!(hold.shown().len(), 3);
        feed = (1..=2).map(|s| hit(s, 20, false, 1)).collect();
        update(&mut hold, &feed, 20);
        assert_eq!(hold.shown().len(), 2);
        assert_eq!(hold.held().count(), 0);
    }
}
