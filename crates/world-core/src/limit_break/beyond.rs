//! re791: the Nomad Moogle's five limit breaks past 75 (Ru'Lude Gardens).
//!
//! Retail's New Worlds Await (75 -> 80), Expanding Horizons (80 -> 85),
//! Beyond the Stars (85 -> 90), Dormant Powers Dislodged (90 -> 95) and
//! Beyond Infinity (95 -> 99), authored in the engine's limit-break style:
//! each step is one validated transaction that changes only the career's
//! rules identity (`Career::unlock_beyond`), so the earned cap *is* the
//! saved progress and no new record exists. The requirements follow
//! LandSandBoat's quest scripts (reference only, re-expressed here):
//!
//! | Quest | Main level | Trade |
//! |---|---|---|
//! | New Worlds Await | 75 | 5 Kindred's Seals |
//! | Expanding Horizons | 76+ | 5 Kindred's Crests |
//! | Beyond the Stars | 81+ | 10 Kindred's Crests, then Maat's clash with Degenhard |
//! | Dormant Powers Dislodged | 86+ | 1 Kindred's Crest and the item the Moogle names, then the egg |
//! | Beyond Infinity | 91+ | 5 High Kindred's Crests for the soul gem clasp; win its trial at 95; report |
//!
//! re794: with retail merits active (`crate::retail_merits`), the steps take
//! LandSandBoat's merit points (New Worlds Await 3, Expanding Horizons 4,
//! Beyond the Stars 5, Dormant Powers Dislodged 10; Beyond Infinity's single
//! point pays a retry's warp to the battlefield, which the field trial has
//! no use for), and the first G at 75 without it gives the Limit Breaker key
//! item (LandSandBoat's event 10045 option 4) that New Worlds Await needs.
//!
//! Authored stand-ins (docs/research/provenance.md re791):
//! - Without active retail merits (an unconverted test state) no merit
//!   point is spent and the Limit Breaker is not required.
//! - Accepting and trading are one step: the Moogle's pages say what to
//!   bring, a trade of exactly that completes the step.
//! - Beyond the Stars' clash and Dormant Powers' egg are narrated, not
//!   played: the clash repeats until Maat wins (retail lets a lost round be
//!   replayed for free), the egg hatches glowing.
//! - Dormant Powers' item: retail draws one of ten; the engine names one of
//!   the five of those ten it carries ([`WANTED`]: Magicked Skull, Dhalmel
//!   Saliva, Yagudo Caulk, Orcish Axe, Quadav Backscale, all on
//!   LandSandBoat drop lists) from the main job, so the choice needs no saved
//!   state (ENGINE-AUTHORED pick).
//! - Beyond Infinity's fight (retail: Atori-Tutori's battlefield in Qu'Bia
//!   Arena) is authored as a field trial: holding the clasp at main level 95,
//!   defeat a creature that fights at your level or above; the clasp becomes
//!   the soul gem (both key items fit the existing record).
//! - Crests drop from creatures above 75 (`crest_drop_at`), as the seals
//!   drop from 50-69 ones; the rates are authored.
use crate::{
    inventory::{Bag, Item},
    jobs::Career,
    key_items::{KeyItem, KeyItems},
    retail_merits::Ledger,
};

/// The owned Nomad Moogle of Ru'Lude Gardens (LandSandBoat npc 0x010f3075,
/// entity row 0x075), beside Maat.
pub const NOMAD_MOOGLE: u32 = 0x010f3075;
/// Ru'Lude Gardens' zone number (owned message lines).
pub const ZONE: u16 = 243;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quest {
    pub id: u32,
    pub name: &'static str,
    pub from: u8,
    pub to: u8,
    /// The lowest main level the Moogle offers it at.
    pub gate: u8,
    /// The owned Ru'Lude Gardens line "Your level limit is now N!"
    /// (this install's numbers, found in the owned zone messages of v108's
    /// events cache: LandSandBoat's `IDs.lua` `YOUR_LEVEL_LIMIT_IS_NOW_N`
    /// less 30; Maat's 55-75 lines sit 29 lower).
    pub message: u32,
}

pub const QUESTS: [Quest; 5] = [
    Quest {
        id: 9,
        name: "New Worlds Await",
        from: 75,
        to: 80,
        gate: 75,
        message: 12188,
    },
    Quest {
        id: 10,
        name: "Expanding Horizons",
        from: 80,
        to: 85,
        gate: 76,
        message: 12236,
    },
    Quest {
        id: 11,
        name: "Beyond the Stars",
        from: 85,
        to: 90,
        gate: 81,
        message: 12335,
    },
    Quest {
        id: 12,
        name: "Dormant Powers Dislodged",
        from: 90,
        to: 95,
        gate: 86,
        message: 12436,
    },
    Quest {
        id: 13,
        name: "Beyond Infinity",
        from: 95,
        to: 99,
        gate: 91,
        message: 12516,
    },
];

/// re799: the Moogle's Job Breaker talk (LandSandBoat's event 10240,
/// option 28): once the level limit is 99 and the main job reaches 99, G
/// gives the Job Breaker key item that job points need.
pub const JOB_BREAKER: u32 = 14;

/// re799: whether G at the Moogle gives the Job Breaker now (retail merits
/// active, level limit and main job 99, no Job Breaker yet).
pub fn job_breaker_due(c: Career, keys: KeyItems, merits: Ledger) -> bool {
    crate::campaign::nation_play(c.campaign())
        && merits.active()
        && current(c).is_none()
        && cap(c).is_some_and(|cap| cap >= 99)
        && level(c) >= 99
        && !keys.has(KeyItem::JobBreaker)
}

/// re799: the Moogle's offer: the current limit break, else the Job Breaker.
pub fn offer(c: Career, keys: KeyItems, merits: Ledger) -> Option<u32> {
    current(c)
        .map(|q| q.id)
        .or_else(|| job_breaker_due(c, keys, merits).then_some(JOB_BREAKER))
}

/// re799: G for the Job Breaker; `false` when it is not due.
pub fn give_job_breaker(c: Career, keys: &mut KeyItems, merits: Ledger) -> bool {
    job_breaker_due(c, *keys, merits) && keys.grant(KeyItem::JobBreaker)
}

pub fn quest(id: u32) -> Option<&'static Quest> {
    QUESTS.iter().find(|q| q.id == id)
}

fn cap(c: Career) -> Option<u8> {
    crate::job_content::rules_for(c).ok().map(|r| r.level_cap())
}

fn level(c: Career) -> u8 {
    crate::melee_skills::career_level(c)
}

/// The quest the Moogle offers this career now (none below 75 or at 99).
pub fn current(c: Career) -> Option<&'static Quest> {
    if !crate::campaign::nation_play(c.campaign()) {
        return None;
    }
    let cap = cap(c)?;
    QUESTS.iter().find(|q| q.from == cap)
}

/// The items of LandSandBoat's Dormant Powers Dislodged draw (its
/// `itemWantedTable`, in that order) that the engine carries: entries 3, 4,
/// 5, 8 and 9 of ten. Valkurm Sunsand, the Faded Crystal, Orcish Plate
/// Armor, the Siren's Tear and the Dangruf Stone are not engine items.
pub const WANTED: [Item; 5] = [
    Item::MagickedSkull,
    Item::DhalmelSaliva,
    Item::YagudoCaulk,
    Item::OrcishAxe,
    Item::QuadavBackscale,
];

/// What Dormant Powers Dislodged asks for, from the main job (stand-in for
/// retail's saved draw of one of ten; ENGINE-AUTHORED).
pub fn wanted_item(c: Career) -> Item {
    WANTED[usize::from(c.main().map_or(0, |j| j as u8)) % WANTED.len()]
}

/// The exact trade a step takes: (item, count) pairs.
pub fn trade(c: Career, q: &Quest, keys: KeyItems) -> Vec<(Item, u16)> {
    match q.id {
        9 => vec![(Item::KindredSeal, 5)],
        10 => vec![(Item::KindredsCrest, 5)],
        11 => vec![(Item::KindredsCrest, 10)],
        12 => vec![(Item::KindredsCrest, 1), (wanted_item(c), 1)],
        _ if keys.has(KeyItem::SoulGemClasp) || keys.has(KeyItem::SoulGem) => vec![],
        _ => vec![(Item::HighKindredsCrest, 5)],
    }
}

/// re794: the merit points a step takes (LandSandBoat's quest scripts).
pub fn merit_cost(q: &Quest) -> u8 {
    match q.id {
        9 => 3,
        10 => 4,
        11 => 5,
        12 => 10,
        _ => 0,
    }
}

/// Why the Moogle's step cannot complete now (`None`: G completes it).
pub fn hand_in_blocker(c: Career, bag: Bag, keys: KeyItems) -> Option<&'static str> {
    hand_in_blocker_merits(c, bag, keys, Ledger::default())
}

/// re794: [`hand_in_blocker`] with the character's retail merits.
pub fn hand_in_blocker_merits(
    c: Career,
    bag: Bag,
    keys: KeyItems,
    merits: Ledger,
) -> Option<&'static str> {
    let Some(q) = current(c) else {
        return Some(if cap(c).is_some_and(|cap| cap >= 99) {
            "Your level limit is already 99"
        } else {
            "Complete Maat's Shattering Stars (level limit 75) first"
        });
    };
    if level(c) < q.gate {
        return Some(match q.id {
            9 => "New Worlds Await: reach main job level 75 first",
            10 => "Expanding Horizons: reach main job level 76 first",
            11 => "Beyond the Stars: reach main job level 81 first",
            12 => "Dormant Powers Dislodged: reach main job level 86 first",
            _ => "Beyond Infinity: reach main job level 91 first",
        });
    }
    if q.id == 13 && keys.has(KeyItem::SoulGemClasp) {
        return Some(
            "Win the soul gem's trial: at main level 95, defeat a creature that fights at your level or above",
        );
    }
    if q.id == 13 && keys.has(KeyItem::SoulGem) {
        return None;
    }
    if merits.active() && q.id == 9 && !keys.has(KeyItem::LimitBreaker) {
        // G takes the Limit Breaker first.
        return None;
    }
    if trade(c, q, keys)
        .into_iter()
        .any(|(item, n)| bag.count(item) < n)
    {
        return Some(match q.id {
            9 => "New Worlds Await: bring 5 Kindred's Seals in your bag",
            10 => "Expanding Horizons: bring 5 Kindred's Crests in your bag",
            11 => "Beyond the Stars: bring 10 Kindred's Crests in your bag",
            12 => "Dormant Powers Dislodged: bring 1 Kindred's Crest and the item the Moogle names (F4)",
            _ => "Beyond Infinity: bring 5 High Kindred's Crests in your bag",
        });
    }
    if merits.active() && merits.points() < merit_cost(q) {
        return Some(match q.id {
            9 => "New Worlds Await: the Moogle also takes 3 merit points",
            10 => "Expanding Horizons: the Moogle also takes 4 merit points",
            11 => "Beyond the Stars: the Moogle also takes 5 merit points",
            _ => "Dormant Powers Dislodged: the Moogle also takes 10 merit points",
        });
    }
    None
}

/// One narrated line of a completed step (kept `Copy` for the battle log).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Text(&'static str),
    /// Beyond the Stars: a round of Maat's clash (colours 0 red, 1 blue,
    /// 2 green).
    Clash {
        round: u8,
        maat: u8,
        degenhard: u8,
    },
}
impl Line {
    /// The battle-log line (static, so the log stays `Copy`).
    pub fn text(self) -> &'static str {
        const CLASH: [[&str; 3]; 3] = [
            [
                "Maat shows red, Degenhard red: a draw.",
                "Maat shows red, Degenhard blue: Maat wins.",
                "Maat shows red, Degenhard green: Degenhard wins.",
            ],
            [
                "Maat shows blue, Degenhard red: Degenhard wins.",
                "Maat shows blue, Degenhard blue: a draw.",
                "Maat shows blue, Degenhard green: Maat wins.",
            ],
            [
                "Maat shows green, Degenhard red: Maat wins.",
                "Maat shows green, Degenhard blue: Degenhard wins.",
                "Maat shows green, Degenhard green: a draw.",
            ],
        ];
        match self {
            Self::Text(t) => t,
            Self::Clash {
                maat, degenhard, ..
            } => CLASH[usize::from(maat % 3)][usize::from(degenhard % 3)],
        }
    }
}

/// What one completed step reports.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub quest: &'static Quest,
    /// True when the limit rose (false: Beyond Infinity's clasp was given).
    pub raised: bool,
    /// The narrated lines, in order.
    pub lines: Vec<Line>,
}

fn mix(seed: u64) -> u64 {
    let mut n = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    n = (n ^ (n >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    n = (n ^ (n >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    n ^ (n >> 31)
}

/// Beyond the Stars' clash, narrated: Maat picks, Degenhard answers (red
/// beats blue, blue beats green, green beats red); rounds repeat until Maat
/// wins, at most nine (the ninth is his by authored rule).
pub fn clash(seed: u64) -> Vec<Line> {
    let mut out = Vec::new();
    let mut n = seed;
    for round in 1..=9u8 {
        n = mix(n);
        let maat = (n % 3) as u8;
        let degenhard = if round == 9 {
            (maat + 1) % 3
        } else {
            ((n >> 8) % 3) as u8
        };
        out.push(Line::Clash {
            round,
            maat,
            degenhard,
        });
        if (maat + 1) % 3 == degenhard {
            break;
        }
    }
    out
}

/// The line the raised limit prints (retail's Ru'Lude Gardens message).
pub fn limit_line(to: u8) -> &'static str {
    match to {
        80 => "Your level limit is now 80!",
        85 => "Your level limit is now 85!",
        90 => "Your level limit is now 90!",
        95 => "Your level limit is now 95!",
        _ => "Your level limit is now 99!",
    }
}

/// Complete the Moogle's current step atomically: the trade, the narration,
/// the key item or the raised limit. `Ok(None)`: blocked, nothing changed.
pub fn hand_in(
    c: &mut Career,
    bag: &mut Bag,
    keys: &mut KeyItems,
    seed: u64,
) -> Result<Option<Outcome>, String> {
    hand_in_merits(c, bag, keys, &mut Ledger::default(), seed)
}

/// re794: [`hand_in`] with the character's retail merits: the Limit Breaker
/// first, then the step's merit points with its trade.
pub fn hand_in_merits(
    c: &mut Career,
    bag: &mut Bag,
    keys: &mut KeyItems,
    merits: &mut Ledger,
    seed: u64,
) -> Result<Option<Outcome>, String> {
    if hand_in_blocker_merits(*c, *bag, *keys, *merits).is_some() {
        return Ok(None);
    }
    let q = current(*c).ok_or("No limit break to complete")?;
    if merits.active() && q.id == 9 && !keys.has(KeyItem::LimitBreaker) {
        keys.grant(KeyItem::LimitBreaker);
        return Ok(Some(Outcome {
            quest: q,
            raised: false,
            lines: vec![Line::Text("Key item obtained: Limit Breaker.")],
        }));
    }
    let mut nm = *merits;
    if nm.active() {
        nm.spend_points(merit_cost(q))?;
    }
    let (mut nc, mut nb, mut nk) = (*c, *bag, *keys);
    for (item, n) in trade(*c, q, *keys) {
        if !nb.remove(item, n) {
            return Err("Limit-break trade changed during the hand-in".into());
        }
    }
    let mut lines = Vec::new();
    let raised = match q.id {
        13 if !nk.has(KeyItem::SoulGem) => {
            nk.grant(KeyItem::SoulGemClasp);
            lines.push(Line::Text("Key item obtained: soul gem clasp."));
            false
        }
        _ => {
            if q.id == 11 {
                lines.extend(clash(seed));
            }
            if q.id == 12 {
                lines.push(Line::Text(
                    "You push the button at the right moment: the egg glows.",
                ));
            }
            if q.id == 13 {
                nk.take(KeyItem::SoulGem);
            }
            nc.unlock_beyond(q.to)?;
            lines.push(Line::Text(limit_line(q.to)));
            true
        }
    };
    *c = nc;
    *bag = nb;
    *keys = nk;
    *merits = nm;
    Ok(Some(Outcome {
        quest: q,
        raised,
        lines,
    }))
}

/// Beyond Infinity's trial (authored): with the clasp at main level 95, a
/// defeated creature that fought at the player's level or above turns the
/// clasp into the soul gem. Returns whether it did.
pub fn trial_victory(
    c: Career,
    keys: &mut KeyItems,
    enemy: &crate::enemies::Definition,
    player_level: u8,
) -> bool {
    if current(c).is_none_or(|q| q.id != 13)
        || !keys.has(KeyItem::SoulGemClasp)
        || player_level < 95
        || crate::post75::scaled_level(enemy.level, player_level) < player_level
        || enemy.reward(player_level) == 0
    {
        return false;
    }
    keys.take(KeyItem::SoulGemClasp);
    keys.grant(KeyItem::SoulGem);
    true
}

/// Crests from creatures that fight above 75 (authored rates): a Kindred's
/// Crest one in five, from 91 a High Kindred's Crest instead one in six.
/// Only an EXP-positive kill by a campaign character past 75 rolls.
pub fn crest_drop_at(
    rules: crate::session_rules::Rules,
    enemy: &crate::enemies::Definition,
    player_level: u8,
    clock: u64,
    wins: u32,
    actor: u32,
) -> Option<Item> {
    let level = crate::post75::scaled_level(enemy.level, player_level);
    if player_level <= 75 || level <= 75 || enemy.reward(player_level) == 0 {
        return None;
    }
    let n = mix(clock ^ (u64::from(wins) << 32) ^ u64::from(actor) ^ 0x6372_6573_7473);
    if level >= 91 && rules.one_in(n, 6) {
        Some(Item::HighKindredsCrest)
    } else if rules.one_in(n >> 16, 5) {
        Some(Item::KindredsCrest)
    } else {
        None
    }
}

/// The Moogle's pages (and the F4 journal's).
pub fn pages(c: Career, bag: Bag, keys: KeyItems) -> Vec<String> {
    pages_merits(c, bag, keys, Ledger::default())
}

/// re794: [`pages`] with the character's retail merits.
pub fn pages_merits(c: Career, bag: Bag, keys: KeyItems, merits: Ledger) -> Vec<String> {
    let Some(q) = current(c) else {
        if job_breaker_due(c, keys, merits) {
            return vec![
                "Nomad Moogle: You've reached level 99, kupo! Press G and I'll give you the Job Breaker, so you can earn capacity points and job points (Abilities, J).".into(),
            ];
        }
        return vec![if cap(c).is_some_and(|cap| cap >= 99) {
            if keys.has(KeyItem::JobBreaker) {
                "Nomad Moogle: Your level limit is 99 and you hold the Job Breaker, kupo. Spend your job points well!".into()
            } else {
                "Nomad Moogle: Your level limit is 99, kupo. There is nothing more I can break for you! Reach level 99 and I'll give you the Job Breaker.".into()
            }
        } else {
            "Nomad Moogle: Once Maat has raised your level limit to 75, come back and I'll help you go beyond it, kupo.".into()
        }];
    };
    let need = trade(c, q, keys)
        .iter()
        .map(|(i, n)| format!("{n} {}", i.label()))
        .collect::<Vec<_>>()
        .join(" and ");
    let what = match q.id {
        9 => "Trade me five Kindred's Seals, kupo, and your limit will reach 80.".to_string(),
        10 => "Kindred's Crests drop from foes that fight above level 75. Five of them, kupo!"
            .to_string(),
        11 => "Ten Kindred's Crests, and then Maat and Degenhard settle it their way.".to_string(),
        12 => format!(
            "One Kindred's Crest and a {}, kupo. Then push at the right moment!",
            wanted_item(c).label()
        ),
        _ if keys.has(KeyItem::SoulGem) => {
            "The gem glows! Show it to me and your limit reaches 99.".to_string()
        }
        _ if keys.has(KeyItem::SoulGemClasp) => {
            "Hold the clasp at level 95 and defeat a foe that fights at your level or above, kupo."
                .to_string()
        }
        _ => "Five High Kindred's Crests (from foes above level 90) for the soul gem clasp, kupo."
            .to_string(),
    };
    let mut out = vec![format!("{} (limit {} -> {}): {what}", q.name, q.from, q.to)];
    if merits.active() && q.id == 9 && !keys.has(KeyItem::LimitBreaker) {
        out.push(
            "First, kupo: press G and I'll give you the Limit Breaker, so you can earn limit points instead of EXP (merit menu)."
                .into(),
        );
        return out;
    }
    if merits.active() && merit_cost(q) > 0 {
        out.push(format!(
            "It also takes {} merit points (you have {}).",
            merit_cost(q),
            merits.points()
        ));
    }
    out.push(match hand_in_blocker_merits(c, bag, keys, merits) {
        Some(reason) => reason.into(),
        None if need.is_empty() => "Press G to report to the Nomad Moogle.".into(),
        None => format!("Press G to trade {need}."),
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::campaign::{self, Campaign};
    use crate::jobs::Job;

    fn at(cap: u8, level: u8, job: Job) -> Career {
        let mut c = Career::start_campaign_encounters(job, Campaign::Bastok).unwrap();
        c.unlock_first_limit_break().unwrap();
        c.unlock_mountains().unwrap();
        c.unlock_crests().unwrap();
        c.unlock_clouds().unwrap();
        c.unlock_stars().unwrap();
        for q in QUESTS.iter().filter(|q| q.to <= cap) {
            c.unlock_beyond(q.to).unwrap();
        }
        let r = crate::job_content::rules_for(c).unwrap();
        let xp = campaign::progression_99()
            .unwrap()
            .threshold(level)
            .unwrap();
        c.award(xp, r).unwrap();
        c
    }

    #[test]
    fn dormant_powers_names_each_carried_item_and_each_drops() {
        let mut named = std::collections::BTreeSet::new();
        for job in Job::ALL {
            let c = at(90, 90, job);
            let item = wanted_item(c);
            assert!(WANTED.contains(&item), "{job:?}");
            named.insert(item as u16);
            // The trade is that item and one Kindred's Crest.
            assert_eq!(
                trade(c, quest(12).unwrap(), KeyItems::default()),
                vec![(Item::KindredsCrest, 1), (item, 1)]
            );
        }
        assert_eq!(named.len(), WANTED.len());
        for item in WANTED {
            assert!(crate::field_drops::yields(item as u16), "{item:?}");
        }
    }

    #[test]
    fn the_five_steps_climb_from_seventy_five_to_ninety_nine() {
        let mut c = at(75, 75, Job::Warrior);
        let mut bag = Bag::default();
        let mut keys = KeyItems::default();
        assert_eq!(current(c).unwrap().id, 9);
        assert!(hand_in_blocker(c, bag, keys).is_some());
        assert!(hand_in(&mut c, &mut bag, &mut keys, 1).unwrap().is_none());
        assert!(bag.add(Item::KindredSeal, 5));
        let o = hand_in(&mut c, &mut bag, &mut keys, 1).unwrap().unwrap();
        assert!(o.raised && o.lines.last().unwrap().text().contains("80"));
        assert_eq!(cap(c), Some(80));
        assert_eq!(bag.count(Item::KindredSeal), 0);
        // Expanding Horizons opens at 76.
        assert!(hand_in_blocker(c, bag, keys).unwrap().contains("76"));
        let r = crate::job_content::rules_for(c).unwrap();
        let xp = campaign::progression_99().unwrap().threshold(80).unwrap();
        c.award(xp - c.xp_of(Job::Warrior), r).unwrap();
        assert!(bag.add(Item::KindredsCrest, 16));
        assert!(
            hand_in(&mut c, &mut bag, &mut keys, 2)
                .unwrap()
                .unwrap()
                .raised
        );
        assert_eq!(cap(c), Some(85));
        let r = crate::job_content::rules_for(c).unwrap();
        let xp = campaign::progression_99().unwrap().threshold(85).unwrap();
        c.award(xp - c.xp_of(Job::Warrior), r).unwrap();
        let o = hand_in(&mut c, &mut bag, &mut keys, 3).unwrap().unwrap();
        assert!(o.lines.iter().any(|l| l.text().contains("Maat wins")));
        assert_eq!(cap(c), Some(90));
        let r = crate::job_content::rules_for(c).unwrap();
        let xp = campaign::progression_99().unwrap().threshold(90).unwrap();
        c.award(xp - c.xp_of(Job::Warrior), r).unwrap();
        // Warrior (id 1): Dhalmel Saliva.
        assert_eq!(wanted_item(c), Item::DhalmelSaliva);
        assert!(hand_in_blocker(c, bag, keys).is_some());
        assert!(bag.add(Item::DhalmelSaliva, 1));
        assert!(
            hand_in(&mut c, &mut bag, &mut keys, 4)
                .unwrap()
                .unwrap()
                .raised
        );
        assert_eq!(cap(c), Some(95));
        assert_eq!(bag.count(Item::KindredsCrest), 0);
        let r = crate::job_content::rules_for(c).unwrap();
        let xp = campaign::progression_99().unwrap().threshold(95).unwrap();
        c.award(xp - c.xp_of(Job::Warrior), r).unwrap();
        assert!(bag.add(Item::HighKindredsCrest, 5));
        let o = hand_in(&mut c, &mut bag, &mut keys, 5).unwrap().unwrap();
        assert!(!o.raised && keys.has(KeyItem::SoulGemClasp));
        assert!(hand_in_blocker(c, bag, keys).is_some());
        // The trial: a creature of catalog 75 fights at 95 against a 95.
        let enemies = crate::enemies::builtin().unwrap();
        let mut foe = enemies.actor(0x01064006).unwrap().clone();
        foe.level = 70;
        assert!(!trial_victory(c, &mut keys, &foe, 95));
        foe.level = 75;
        foe.base_exp = 3000;
        assert!(trial_victory(c, &mut keys, &foe, 95));
        assert!(keys.has(KeyItem::SoulGem) && !keys.has(KeyItem::SoulGemClasp));
        let o = hand_in(&mut c, &mut bag, &mut keys, 6).unwrap().unwrap();
        assert!(o.raised);
        assert_eq!(cap(c), Some(99));
        assert!(!keys.has(KeyItem::SoulGem));
        assert!(current(c).is_none());
        assert!(hand_in_blocker(c, bag, keys).unwrap().contains("99"));
        // The career round-trips at 99 and plays to 99.
        let r = crate::job_content::rules_for(c).unwrap();
        c.award(5_000_000, r).unwrap();
        assert_eq!(c.progress(Job::Warrior, r).unwrap().level, 99);
        assert_eq!(Career::decode(&c.encode(r).unwrap(), r).unwrap(), c);
    }

    #[test]
    fn the_clash_ends_with_maat_and_crests_need_a_kill_above_seventy_five() {
        for seed in 0..200 {
            let lines = clash(seed);
            assert!(
                lines.last().unwrap().text().ends_with("Maat wins."),
                "{seed}"
            );
            assert!(lines.len() <= 9);
        }
        let enemies = crate::enemies::builtin().unwrap();
        let mut foe = enemies.actor(0x01064006).unwrap().clone();
        foe.level = 72;
        foe.base_exp = 3000;
        let rules = crate::session_rules::Rules::DEFAULT;
        let drops = |foe: &crate::enemies::Definition, player| {
            (0..400)
                .filter_map(|t| crest_drop_at(rules, foe, player, t, 1, 7))
                .collect::<Vec<_>>()
        };
        assert!(drops(&foe, 75).is_empty());
        let at80 = drops(&foe, 80);
        assert!(!at80.is_empty() && at80.len() < 400);
        assert!(at80.iter().all(|i| *i == Item::KindredsCrest));
        assert!(drops(&foe, 95).contains(&Item::HighKindredsCrest));
        // A creature below the scaling floor never pays above 75.
        foe.level = 60;
        assert!(drops(&foe, 90).is_empty());
    }
}
