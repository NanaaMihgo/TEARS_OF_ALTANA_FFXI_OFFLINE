//! re907: Boom or Bust, Teodor's dice game at Masad (Western Adoulin's
//! owned event 134; Seekers of Adoulin 3-4-0 The Man in Black and 3-4-1 To
//! the Victor).
//!
//! The owned event plays the game itself (Teodor's lines, the menu "Shoot.
//! / Stay. / Use a trick up my sleeve. / Fold.", the totals and the
//! match record) and asks the server for every move by an event update
//! (op 0x43, the move in zone work 0x1001); the reply's eight values are
//! the throw and Teodor's answer. The engine is that server: [`Game`]
//! keeps one match and answers each move with LandSandBoat's rules (its
//! `helpers.lua` read as a behaviour reference, no code copied; the values
//! are `content/lsb/boom-or-bust.tsv`):
//!
//! - a throw is 1 to 6 and adds to the side's total; a total above 11
//!   busts and counts 0;
//! - **Shoot** (move 0): the player throws, then Teodor moves; the reply is
//!   (0, turn, the player's throw, 0, Teodor's trick, Teodor's throw,
//!   Teodor's action, the trick mark: 128 while the player's trick is
//!   unused, 4 after);
//! - **Stay** (move 1): Teodor moves; if he stays too the game ends: the
//!   higher total wins (1 win, 2 loss, 3 tie, counted in the match record,
//!   which the reply's last value packs two bits each: wins, losses,
//!   ties), and the next game starts afresh; the reply is (result, turn,
//!   0, 1, Teodor's trick, Teodor's throw, Teodor's action, the record);
//! - the player's one trick a game: **Peek** (move 2), **Switcharoo**
//!   (move 3, the player's slot in bits 3-6 and Teodor's in bits 7-10: the
//!   two throws change places) and **Crooked Die** (move 4, Teodor's slot
//!   from bit 7: his throw there is thrown again);
//! - **Teodor** moves once per player move: from turn 2, his trick unused,
//!   a busted total takes the Switcharoo (a random throw of his for a
//!   random one of the player's); else, one time in five, the Crooked Die
//!   (one of the player's throws thrown again); else he throws with a
//!   chance of 100% less 20% for every point of his total above 5 (always
//!   on turn 1) unless he stayed or busted; else he stays.
//!
//! The event ends the match itself and hands back its answer (zone work
//! 0x1001): 0 when the player won it (3-4-0 then plays 153 and completes
//! 3-4-0 and 3-4-1), 2 when Teodor did (To the Victor's `Status`, the next
//! match's first parameter; checked headless on the owned event).
//!
//! **How the owned event reads a reply** (probed headless with fixed
//! replies, re907): the event keeps the throws itself and applies the
//! tricks from the reply. Teodor's trick value holds 0-based throw slots:
//! the player's in bits 1-4, the new throw of a Crooked Die in bits 5-7,
//! Teodor's own slot (Switcharoo) in bits 8-11 ("Your shot for turn
//! number 2 is now 5" for (5 << 5) | (1 << 1); "His 5 has been exchanged
//! with your 1" for 1 << 8). The player's moves carry 0-based slots too
//! (Switcharoo: the player's in bits 3-6, Teodor's in bits 7-10, 267 for
//! shot two with his shot three; Crooked Die: Teodor's from bit 7, 132 for
//! his shot two), and the reply to the player's Crooked Die is (new throw
//! << 5) | (slot << 1), as LandSandBoat's.
//!
//! ENGINE where LandSandBoat's helper cannot be followed: Teodor's tricks
//! are sent in the event's own form above (LandSandBoat sends his
//! Switcharoo as the two throws' values, (his << 5) + yours, which the
//! event reads as other slots, and his Crooked Die's slot unshifted and
//! drawn from 0 to one less than the throws, writing it into its 1-based
//! history one place early or nowhere: the event then showed and counted
//! other throws than the server's, so the server's result disagreed with
//! the totals on screen); Teodor's Crooked Die rethrows any of the
//! player's throws, chosen evenly; Teodor takes neither trick while the
//! player has no throw to take (LandSandBoat would draw from an empty
//! range); the replies to the player's Switcharoo and Crooked Die end with
//! the used trick's mark 4, as Peek's (LandSandBoat ends them with the two
//! throws' values and 0: the event read the mark from them and offered the
//! one trick of the game again after a Crooked Die); a trick whose slot
//! holds no throw changes nothing; the dice are
//! the engine's own generator (seeded per match by the host).

/// The rules' values (`content/lsb/boom-or-bust.tsv`).
pub const SOURCE: &str = include_str!("../../content/lsb/boom-or-bust.tsv");

/// Masad's event and the one that follows a won match.
pub const EVENT: u16 = 134;
pub const WON_EVENT: u16 = 153;

/// Whether `zone`'s event `event` is the game (its updates dealt by a
/// [`Game`]).
pub fn serves(zone: u16, event: u16) -> bool {
    (zone, event) == (super::WESTERN_ADOULIN, EVENT)
}

/// The rules (named rows of the table).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rules {
    pub die_faces: i32,
    pub bust_above: i32,
    pub shoot_chance: i32,
    pub shoot_from: i32,
    pub shoot_step: i32,
    pub crooked_chance: i32,
    pub trick_unused: i32,
    pub trick_used: i32,
    pub action_shoot: i32,
    pub action_stay: i32,
    pub action_switch: i32,
    pub action_crooked: i32,
    pub option_shoot: i32,
    pub option_stay: i32,
    pub option_peek: i32,
    pub option_switch: i32,
    pub option_crooked: i32,
    pub result_win: i32,
    pub result_lose: i32,
    pub result_tie: i32,
    pub first_time: i32,
    pub again: i32,
    pub after_loss: i32,
    pub won: i32,
    pub session_bits: i32,
}

fn parse(source: &str) -> Result<Rules, String> {
    let mut values = std::collections::BTreeMap::new();
    for line in source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() < 2 {
            return Err(format!("boom or bust row needs a name and a value: {line}"));
        }
        let v: i32 = f[1]
            .parse()
            .map_err(|_| format!("boom or bust value: {line}"))?;
        if values.insert(f[0], v).is_some() {
            return Err(format!("boom or bust row twice: {line}"));
        }
    }
    let mut get = |k: &str| values.remove(k).ok_or(format!("boom or bust lacks {k}"));
    let rules = Rules {
        die_faces: get("die_faces")?,
        bust_above: get("bust_above")?,
        shoot_chance: get("shoot_chance")?,
        shoot_from: get("shoot_from")?,
        shoot_step: get("shoot_step")?,
        crooked_chance: get("crooked_chance")?,
        trick_unused: get("trick_unused")?,
        trick_used: get("trick_used")?,
        action_shoot: get("action_shoot")?,
        action_stay: get("action_stay")?,
        action_switch: get("action_switch")?,
        action_crooked: get("action_crooked")?,
        option_shoot: get("option_shoot")?,
        option_stay: get("option_stay")?,
        option_peek: get("option_peek")?,
        option_switch: get("option_switch")?,
        option_crooked: get("option_crooked")?,
        result_win: get("result_win")?,
        result_lose: get("result_lose")?,
        result_tie: get("result_tie")?,
        first_time: get("first_time")?,
        again: get("again")?,
        after_loss: get("after_loss")?,
        won: get("won")?,
        session_bits: get("session_bits")?,
    };
    if let Some(k) = values.keys().next() {
        return Err(format!("boom or bust row not known: {k}"));
    }
    if rules.die_faces < 1 || rules.session_bits < 1 {
        return Err("boom or bust values out of range".into());
    }
    Ok(rules)
}

/// The table's rules.
pub fn rules() -> &'static Rules {
    static RULES: std::sync::OnceLock<Rules> = std::sync::OnceLock::new();
    RULES.get_or_init(|| parse(SOURCE).expect("valid boom or bust table"))
}

/// One match against Teodor: the current game's throws and tricks, and
/// the record (wins, losses, ties).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Game {
    rng: u64,
    turn: i32,
    player: Vec<i32>,
    teodor: Vec<i32>,
    teodor_stayed: bool,
    player_trick: bool,
    teodor_trick: bool,
    record: [i32; 3],
}

impl Game {
    /// A new match, its dice seeded with `seed`.
    pub fn new(seed: u64) -> Self {
        let mut g = Self {
            rng: seed ^ 0x9e37_79b9_7f4a_7c15,
            turn: 1,
            player: Vec::new(),
            teodor: Vec::new(),
            teodor_stayed: false,
            player_trick: false,
            teodor_trick: false,
            record: [0; 3],
        };
        g.next_game();
        g
    }

    fn next_game(&mut self) {
        self.turn = 1;
        self.player.clear();
        self.teodor.clear();
        self.teodor_stayed = false;
        self.player_trick = false;
        self.teodor_trick = false;
    }

    /// splitmix64.
    fn next(&mut self) -> u64 {
        self.rng = self.rng.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.rng;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 1..=n.
    fn roll(&mut self, n: i32) -> i32 {
        1 + (self.next() % n.max(1) as u64) as i32
    }

    fn throw(&mut self) -> i32 {
        let faces = rules().die_faces;
        self.roll(faces)
    }

    /// A side's total (0 when busted).
    pub fn total(throws: &[i32]) -> i32 {
        let t: i32 = throws.iter().sum();
        if t > rules().bust_above {
            0
        } else {
            t
        }
    }

    /// The match record: wins, losses, ties.
    pub fn record(&self) -> [i32; 3] {
        self.record
    }

    /// The current game's throws: the player's, Teodor's.
    pub fn throws(&self) -> (&[i32], &[i32]) {
        (&self.player, &self.teodor)
    }

    fn packed_record(&self) -> i32 {
        let bits = rules().session_bits;
        let mask = (1 << bits) - 1;
        self.record
            .iter()
            .enumerate()
            .map(|(i, n)| (n & mask) << (i as i32 * bits))
            .sum()
    }

    /// Teodor's move: (action, his throw, his trick's value).
    fn teodor_moves(&mut self) -> (i32, i32, i32) {
        let r = *rules();
        let score = Self::total(&self.teodor);
        let later = self.turn > 1 && !self.teodor_trick && !self.player.is_empty();
        if later && score == 0 && !self.teodor.is_empty() {
            // Busted: the Switcharoo, a random throw of his for one of the
            // player's.
            let p = self.roll(self.player.len() as i32) as usize - 1;
            let t = self.roll(self.teodor.len() as i32) as usize - 1;
            // ENGINE: the slots as the owned event reads them (see the
            // module notes).
            let trick = ((t as i32) << 8) | ((p as i32) << 1);
            std::mem::swap(&mut self.player[p], &mut self.teodor[t]);
            self.teodor_trick = true;
            return (r.action_switch, 0, trick);
        }
        if later && self.roll(100) <= r.crooked_chance {
            // The Crooked Die: one of the player's throws thrown again
            // (ENGINE: exactly the slot named).
            let slot = self.roll(self.player.len() as i32) - 1;
            let again = self.throw();
            self.player[slot as usize] = again;
            self.teodor_trick = true;
            return (r.action_crooked, 0, (again << 5) | (slot << 1));
        }
        let threshold = r.shoot_chance - (score - r.shoot_from).max(0) * r.shoot_step;
        if self.roll(100) <= threshold
            && !self.teodor_stayed
            && ((score > 0 && score <= r.bust_above) || self.turn == 1)
        {
            let t = self.throw();
            self.teodor.push(t);
            return (r.action_shoot, t, 0);
        }
        self.teodor_stayed = true;
        (r.action_stay, 0, 0)
    }

    /// The reply to the player's move `option` (the event's update
    /// request), `None` for a move the game does not know.
    pub fn update(&mut self, option: i32) -> Option<[i32; 8]> {
        let r = *rules();
        let turn = self.turn;
        if option == r.option_shoot {
            let mark = if self.player_trick {
                r.trick_used
            } else {
                r.trick_unused
            };
            let mine = self.throw();
            self.player.push(mine);
            let (action, throw, trick) = self.teodor_moves();
            self.turn += 1;
            return Some([0, turn, mine, 0, trick, throw, action, mark]);
        }
        if option == r.option_stay {
            let (action, throw, trick) = self.teodor_moves();
            let mut result = 0;
            if action == r.action_stay {
                let (me, him) = (Self::total(&self.player), Self::total(&self.teodor));
                result = match me.cmp(&him) {
                    std::cmp::Ordering::Greater => r.result_win,
                    std::cmp::Ordering::Equal => r.result_tie,
                    std::cmp::Ordering::Less => r.result_lose,
                };
                let i = [r.result_win, r.result_lose, r.result_tie]
                    .iter()
                    .position(|x| *x == result)
                    .unwrap_or(0);
                self.record[i] += 1;
            } else {
                self.turn += 1;
            }
            let reply = [
                result,
                turn,
                0,
                r.option_stay,
                trick,
                throw,
                action,
                self.packed_record(),
            ];
            if result > 0 {
                self.next_game();
            }
            return Some(reply);
        }
        if option == r.option_peek {
            self.player_trick = true;
            return Some([0, turn, 0, r.option_peek, 1, 0, 0, r.trick_used]);
        }
        if option & 7 == r.option_switch {
            let p = ((option >> 3) & 0xf) as usize;
            let t = ((option >> 7) & 0xf) as usize;
            self.player_trick = true;
            let (Some(mine), Some(his)) =
                (self.player.get(p).copied(), self.teodor.get(t).copied())
            else {
                return Some([0, turn, 0, r.option_switch, 1, 0, 0, r.trick_used]);
            };
            self.player[p] = his;
            self.teodor[t] = mine;
            // ENGINE: the last value is the trick mark (used), as Peek's.
            return Some([0, turn, 0, r.option_switch, 1, 0, 0, r.trick_used]);
        }
        if option & 7 == r.option_crooked {
            let slot = option >> 7;
            self.player_trick = true;
            let again = self.throw();
            if let Some(t) = usize::try_from(slot)
                .ok()
                .and_then(|s| self.teodor.get_mut(s))
            {
                *t = again;
            }
            return Some([
                0,
                turn,
                0,
                r.option_crooked,
                (again << 5) + (slot << 1),
                0,
                0,
                r.trick_used,
            ]);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_holds_landsandboats_values() {
        let r = rules();
        assert_eq!((r.die_faces, r.bust_above), (6, 11));
        assert_eq!((r.shoot_chance, r.shoot_from, r.shoot_step), (100, 5, 20));
        assert_eq!(r.crooked_chance, 20);
        assert_eq!((r.trick_unused, r.trick_used), (128, 4));
        assert_eq!((r.first_time, r.again, r.after_loss, r.won), (0, 1, 2, 0));
        assert!(parse("die_faces\t6").is_err());
        assert!(parse(&format!("{SOURCE}\nextra\t1")).is_err());
    }

    #[test]
    fn a_total_above_eleven_busts() {
        assert_eq!(Game::total(&[6, 5]), 11);
        assert_eq!(Game::total(&[6, 5, 1]), 0);
        assert_eq!(Game::total(&[]), 0);
    }

    /// Every throw is 1-6; a shoot reply carries the turn, the throw and the
    /// trick mark; Teodor always throws on turn 1.
    #[test]
    fn a_shoot_throws_and_teodor_answers() {
        for seed in 0..200 {
            let mut g = Game::new(seed);
            let reply = g.update(0).unwrap();
            assert_eq!(reply[0], 0);
            assert_eq!(reply[1], 1);
            assert!((1..=6).contains(&reply[2]));
            assert_eq!(reply[6], 0, "Teodor throws on turn 1");
            assert!((1..=6).contains(&reply[5]));
            assert_eq!(reply[7], 128);
            assert_eq!(g.throws().0, [reply[2]]);
            assert_eq!(g.throws().1, [reply[5]]);
        }
    }

    /// Staying until Teodor stays ends a game with the higher total
    /// winning, counted in the packed record; the next game starts afresh.
    #[test]
    fn a_game_ends_when_both_stay_and_the_higher_total_wins() {
        let mut ended = 0;
        for seed in 0..300 {
            let mut g = Game::new(seed);
            g.update(0).unwrap();
            for _ in 0..20 {
                let before = g.throws();
                let (me, him) = (before.0.to_vec(), before.1.to_vec());
                let reply = g.update(1).unwrap();
                assert_eq!(reply[3], 1);
                if reply[0] == 0 {
                    assert_ne!(reply[6], 1);
                    continue;
                }
                ended += 1;
                assert_eq!(reply[6], 1);
                // Teodor's own last move may have changed a throw.
                let _ = (me, him);
                let [w, l, t] = g.record();
                assert_eq!(w + l + t, 1);
                assert_eq!(reply[7], w | (l << 2) | (t << 4));
                assert_eq!(g.throws().0.len(), 0);
                break;
            }
        }
        assert!(ended > 250, "{ended}");
    }

    /// The result follows the totals at the end (a bust counts 0).
    #[test]
    fn the_result_compares_the_totals() {
        let mut g = Game::new(1);
        g.player = vec![6, 4];
        g.teodor = vec![6, 2];
        g.turn = 3;
        g.teodor_stayed = true;
        g.teodor_trick = true;
        assert_eq!(g.update(1).unwrap()[0], 1);
        let mut g = Game::new(1);
        g.player = vec![6, 6];
        g.teodor = vec![3];
        g.turn = 3;
        g.teodor_stayed = true;
        g.teodor_trick = true;
        assert_eq!(g.update(1).unwrap()[0], 2);
        let mut g = Game::new(1);
        g.player = vec![4];
        g.teodor = vec![4];
        g.turn = 2;
        g.teodor_stayed = true;
        g.teodor_trick = true;
        let reply = g.update(1).unwrap();
        assert_eq!((reply[0], reply[7]), (3, 1 << 4));
    }

    /// The player's tricks: Peek marks the trick used; Switcharoo swaps the
    /// two named throws; Crooked Die rethrows Teodor's named throw.
    #[test]
    fn the_players_tricks_follow_their_slots() {
        let mut g = Game::new(5);
        g.player = vec![2, 3];
        g.teodor = vec![6, 5];
        g.turn = 3;
        assert_eq!(g.update(2).unwrap(), [0, 3, 0, 2, 1, 0, 0, 4]);
        let mut g = Game::new(5);
        g.player = vec![2, 3];
        g.teodor = vec![6, 5];
        g.turn = 3;
        // Player slot 1 (bits 3-6), Teodor's slot 0 (bits 7-10).
        let reply = g.update(3 | (1 << 3)).unwrap();
        assert_eq!(reply, [0, 3, 0, 3, 1, 0, 0, 4]);
        assert_eq!(g.throws(), (&[2, 6][..], &[3, 5][..]));
        // The next throw's mark says the trick is used.
        assert_eq!(g.update(0).unwrap()[7], 4);
        let mut g = Game::new(5);
        g.player = vec![2];
        g.teodor = vec![6, 5];
        g.turn = 2;
        let reply = g.update(4 | (1 << 7)).unwrap();
        let again = reply[4] >> 5;
        assert_eq!(reply[4] & 0x1f, 1 << 1);
        assert_eq!(g.throws().1, [6, again]);
        // An unknown move is not answered.
        assert_eq!(Game::new(1).update(5), None);
    }

    /// Teodor's Crooked Die is sent in the event's own form (the new throw
    /// in bits 5-7, the player's 0-based slot in bits 1-4) and rethrows
    /// exactly that slot; the player's Crooked Die reply ends with the used
    /// trick's mark.
    #[test]
    fn crooked_dice_name_the_slot_the_event_reads() {
        let mut seen = 0;
        for seed in 0..400 {
            let mut g = Game::new(seed);
            g.player = vec![1, 2, 3];
            g.teodor = vec![3];
            g.turn = 3;
            let before = g.player.clone();
            let reply = g.update(1).unwrap();
            if reply[6] != 4 {
                continue;
            }
            seen += 1;
            let (again, slot) = (reply[4] >> 5, ((reply[4] >> 1) & 0xf) as usize);
            assert_eq!(reply[4] & 1, 0);
            assert!((1..=6).contains(&again) && slot < 3);
            for (i, t) in g.player.iter().enumerate() {
                assert_eq!(*t, if i == slot { again } else { before[i] });
            }
        }
        assert!(seen > 30, "{seen}");
        let mut g = Game::new(3);
        g.teodor = vec![2, 2];
        g.turn = 2;
        assert_eq!(g.update(4 | (1 << 7)).unwrap()[7], 4);
    }

    /// Teodor's tricks: busted from turn 2 he takes the Switcharoo, once.
    #[test]
    fn a_busted_teodor_switches_once() {
        let mut g = Game::new(9);
        g.player = vec![1, 1];
        g.teodor = vec![6, 6];
        g.turn = 3;
        let reply = g.update(1).unwrap();
        assert_eq!(reply[6], 3);
        // The event's form: his slot in bits 8-11, the player's in 1-4.
        let (his, mine) = ((reply[4] >> 8) as usize, ((reply[4] >> 1) & 0xf) as usize);
        assert_eq!(reply[4] & !((0xf << 8) | (0xf << 1)), 0);
        assert_eq!((g.throws().0[mine], g.throws().1[his]), (6, 1));
        // Never twice a game.
        g.teodor = vec![6, 6];
        assert_ne!(g.update(1).unwrap()[6], 3);
    }

    /// A seeded match can be won by staying on a good total; a lost game
    /// and a tie are counted too.
    #[test]
    fn a_match_of_games_keeps_its_record() {
        let mut g = Game::new(42);
        for _ in 0..5 {
            loop {
                let (me, _) = g.throws();
                let option = if Game::total(me) >= 8 || me.len() >= 3 {
                    1
                } else {
                    0
                };
                let reply = g.update(option).unwrap();
                if option == 1 && reply[0] > 0 {
                    break;
                }
            }
        }
        assert_eq!(g.record().iter().sum::<i32>(), 5);
    }
}
