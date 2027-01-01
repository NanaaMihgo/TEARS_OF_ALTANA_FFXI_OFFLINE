//! re846: earned titles.
//!
//! Title ids are LandSandBoat's (`xi.title`), which are the rows of the
//! client's own English title table (`formats::title_names`, logical slot
//! 55704: row n is title n; ids 1-1034 agree name for name with
//! LandSandBoat's enum). The names the engine draws come from that owned
//! table (a private `titles.ui` cache); without it a title is named from
//! the LandSandBoat enum ([`fallback_name`]).
//!
//! A character's titles are a set of ids plus the current one (retail:
//! earning a title also makes it current, LandSandBoat's `addTitle`). They
//! are never written into a save or journal (every byte of those is checked
//! by v117/v118); they ride in the `.extras` sidecar (`world_host::extras`)
//! and the titles implied by completed content are earned again on load
//! ([`awards`]), so a save rewritten by an older build keeps them all
//! except the choice of current title.

/// Highest title id kept (LandSandBoat's enum ends at 1149).
pub const MAX_ID: u16 = 1151;
const WORDS: usize = (MAX_ID as usize + 1) / 64;

/// LandSandBoat's title enum (`scripts/enum/title.lua`), as `NAME = id`.
pub const LSB_SOURCE: &str = include_str!("../content/lsb/titles.tsv");
/// LandSandBoat's title rewards of the content the engine serves.
pub const AWARD_SOURCE: &str = include_str!("../content/lsb/title-awards.tsv");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Titles {
    bits: [u64; WORDS],
    current: u16,
}

impl Titles {
    pub fn has(&self, id: u16) -> bool {
        id != 0 && id <= MAX_ID && self.bits[usize::from(id) / 64] & (1 << (id % 64)) != 0
    }
    /// Earn `id` and make it current; `true` when it was not yet earned.
    pub fn earn(&mut self, id: u16) -> bool {
        let new = self.add(id);
        if self.has(id) {
            self.current = id;
        }
        new
    }
    /// Earn `id` without changing the current title (unless none is set).
    pub fn add(&mut self, id: u16) -> bool {
        if id == 0 || id > MAX_ID || self.has(id) {
            return false;
        }
        self.bits[usize::from(id) / 64] |= 1 << (id % 64);
        if self.current == 0 {
            self.current = id;
        }
        true
    }
    /// The current title, if any.
    pub fn current(&self) -> Option<u16> {
        (self.current != 0).then_some(self.current)
    }
    /// Make an earned title current.
    pub fn set_current(&mut self, id: u16) -> bool {
        if !self.has(id) {
            return false;
        }
        self.current = id;
        true
    }
    pub fn is_empty(&self) -> bool {
        self.current == 0 && self.bits.iter().all(|w| *w == 0)
    }
    pub fn len(&self) -> usize {
        self.bits.iter().map(|w| w.count_ones() as usize).sum()
    }
    /// Earned ids, ascending.
    pub fn earned(&self) -> impl Iterator<Item = u16> + '_ {
        (1..=MAX_ID).filter(|id| self.has(*id))
    }
    /// Sidecar bytes: current (u16), count (u16), the ids ascending (u16).
    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(4 + self.len() * 2);
        b.extend_from_slice(&self.current.to_le_bytes());
        b.extend_from_slice(&(self.len() as u16).to_le_bytes());
        for id in self.earned() {
            b.extend_from_slice(&id.to_le_bytes());
        }
        b
    }
    /// Reads [`Self::encode`]'s bytes from the start of `b`; returns the
    /// titles and the bytes used.
    pub fn decode(b: &[u8]) -> Result<(Self, usize), String> {
        let word = |at: usize| {
            b.get(at..at + 2)
                .map(|w| u16::from_le_bytes([w[0], w[1]]))
                .ok_or_else(|| "titles extent".to_string())
        };
        let current = word(0)?;
        let count = usize::from(word(2)?);
        let mut t = Self::default();
        let mut last = 0;
        for n in 0..count {
            let id = word(4 + n * 2)?;
            if id <= last || id > MAX_ID {
                return Err("invalid title id".into());
            }
            t.bits[usize::from(id) / 64] |= 1 << (id % 64);
            last = id;
        }
        if current != 0 && !t.has(current) {
            return Err("current title not earned".into());
        }
        t.current = current;
        Ok((t, 4 + count * 2))
    }
}

/// LandSandBoat's enum name of `id` (`KNIGHT_OF_THE_SWIFTWING_GRIFFIN`).
pub fn lsb_name(id: u16) -> Option<&'static str> {
    LSB_SOURCE
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .filter_map(|l| l.split_once('\t'))
        .find(|(n, _)| n.parse() == Ok(id))
        .map(|(_, name)| name)
}

/// A title's name without the owned table: the LandSandBoat enum name in
/// words ("Knight Of The Swiftwing Griffin"), else "Title n".
pub fn fallback_name(id: u16) -> String {
    let Some(name) = lsb_name(id) else {
        return format!("Title {id}");
    };
    const SMALL: [&str; 9] = ["of", "the", "a", "an", "and", "in", "on", "to", "for"];
    name.split('_')
        .filter(|w| !w.is_empty())
        .enumerate()
        .map(|(i, w)| {
            let lower = w.to_ascii_lowercase();
            if i > 0 && SMALL.contains(&lower.as_str()) {
                return lower;
            }
            let mut c = lower.chars();
            let first = c.next().unwrap_or(' ').to_ascii_uppercase();
            format!("{first}{}", c.as_str())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What earns a title: a completed piece of content the engine serves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// A Crystal War quest (`crystal_war` quest id) completed.
    CrystalWar(u8),
    /// A Wings of the Goddess mission (`wotg` mission id) completed.
    Wotg(u8),
    /// A Seekers of Adoulin mission (`soa` mission id) completed.
    Soa(u8),
    /// Flavors of Our Lives completed.
    Flavors,
    /// A step of `mission_line::ZILART` (its index) completed.
    Zilart(u8),
    /// A step of `mission_line::PROMATHIA` completed.
    Promathia(u8),
    /// A step of `mission_line::AHT_URHGAN` completed.
    AhtUrhgan(u8),
    /// A nation mission (`nation_mission::Id` value) completed.
    Nation(u8),
    /// A limit-break quest (1 In Defiant Challenge .. 5 Shattering Stars).
    LimitBreak(u8),
    /// re847: a Bastok (1) or Windurst (2) line of `other_nations` /
    /// `nation_events` completed through this rank.
    OtherNation(u8, u8),
    /// A job quest of the quest log ([`JOB_QUESTS`]' index).
    JobQuest(u8),
    /// San d'Oria's last mission, The Heir to the Light, completed.
    RoyalHeir,
}

/// The job quests that reward a piece of equipment (LandSandBoat's quest
/// log and id): A Knight's Test, The Fanged One, Forge Your Destiny.
pub const JOB_QUESTS: [(u8, u16); 3] = [(0, 29), (2, 31), (5, 129)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Award {
    pub title: u16,
    pub source: Source,
    /// The content's name, as the rows carry it.
    pub content: &'static str,
}

/// Every title reward the engine serves ([`AWARD_SOURCE`]: `title`,
/// `kind`, `key`, `content` per row).
pub fn awards() -> &'static [Award] {
    static ROWS: std::sync::OnceLock<Vec<Award>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        AWARD_SOURCE
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(|l| parse_award(l).unwrap_or_else(|e| panic!("title award row {l:?}: {e}")))
            .collect()
    })
}

fn step_index(steps: &[crate::mission_line::Step], name: &str) -> Result<u8, String> {
    steps
        .iter()
        .position(|s| s.name == name)
        .map(|i| i as u8)
        .ok_or_else(|| format!("no step {name}"))
}

fn parse_award(line: &'static str) -> Result<Award, String> {
    let f: Vec<&'static str> = line.split('\t').collect();
    let [title, kind, key, content] = f[..] else {
        return Err("four fields".into());
    };
    let title: u16 = title.parse().map_err(|_| "title id")?;
    let source = parse_source(kind, key, content)?;
    if title == 0 || title > MAX_ID || lsb_name(title).is_none() {
        return Err("title not in LandSandBoat's enum".into());
    }
    Ok(Award {
        title,
        source,
        content,
    })
}

/// re847: a reward row's `kind`, `key` and `content` as a [`Source`] (the
/// title and item reward tables share them).
pub(crate) fn parse_source(kind: &str, key: &str, content: &str) -> Result<Source, String> {
    use crate::mission_line as ml;
    if kind == "other_nation" {
        let (nation, rank) = key.split_once(':').ok_or("nation:rank")?;
        let nation: u8 = nation.parse().map_err(|_| "nation")?;
        let rank: u8 = rank.parse().map_err(|_| "rank")?;
        if !(1..=2).contains(&nation) || !(1..=crate::other_nations::MAX_RANK).contains(&rank) {
            return Err("no such nation line".into());
        }
        return Ok(Source::OtherNation(nation, rank));
    }
    if kind == "quest" {
        let (log, id) = key.split_once(':').ok_or("log:id")?;
        let quest = (
            log.parse().map_err(|_| "log")?,
            id.parse().map_err(|_| "id")?,
        );
        let at = JOB_QUESTS.iter().position(|q| *q == quest);
        return Ok(Source::JobQuest(at.ok_or("no such job quest")? as u8));
    }
    let key: u8 = key.parse().map_err(|_| "key")?;
    let source = match kind {
        "crystal_war" => Source::CrystalWar(key),
        "wotg" => Source::Wotg(key),
        "soa" => Source::Soa(
            (0..=u8::MAX)
                .find(|m| crate::soa::mission_name(*m) == Some(content))
                .ok_or("no such soa mission")?,
        ),
        "soa_quest" if content == "Flavors of Our Lives" => Source::Flavors,
        "zilart" => Source::Zilart(step_index(&ml::ZILART, content)?),
        "cop" => Source::Promathia(step_index(&ml::PROMATHIA, content)?),
        "toau" => Source::AhtUrhgan(step_index(&ml::AHT_URHGAN, content)?),
        "nation" if (1..=12).contains(&key) => Source::Nation(key),
        "finale" if key == 10 => Source::RoyalHeir,
        "limit" if (1..=5).contains(&key) => Source::LimitBreak(key),
        _ => return Err(format!("kind {kind}")),
    };
    Ok(source)
}

/// What a character has completed, as the title rewards read it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Done {
    pub crystal_war: crate::crystal_war::Log,
    /// The current WotG mission (`wotg::Progress::mission`).
    pub wotg_mission: u8,
    pub soa_mission: u8,
    pub flavors: bool,
    /// Steps completed on each mission line.
    pub zilart: u8,
    pub promathia: u8,
    pub aht_urhgan: u8,
    pub nation: crate::nation_mission::Progress,
    /// San d'Oria's 9-2 is completed (`nation_mission::finale`).
    pub royal_heir: bool,
    /// In Defiant Challenge .. Shattering Stars completed.
    pub limit_break: [bool; 5],
    /// re847: the Bastok and Windurst lines (`other_nations`).
    pub other_nations: crate::other_nations::State,
    /// Which of [`JOB_QUESTS`] are completed.
    pub job_quests: [bool; JOB_QUESTS.len()],
}

impl Done {
    pub fn met(&self, source: Source) -> bool {
        use crate::crystal_war::Status;
        match source {
            Source::CrystalWar(q) => self.crystal_war.status(q) == Status::Completed,
            Source::Wotg(m) => self.wotg_mission > m,
            Source::Soa(m) => self.soa_mission > m,
            Source::Flavors => self.flavors,
            Source::Zilart(i) => self.zilart > i,
            Source::Promathia(i) => self.promathia > i,
            Source::AhtUrhgan(i) => self.aht_urhgan > i,
            Source::Nation(id) => nation_id(id).is_some_and(|id| self.nation.completed(id)),
            Source::RoyalHeir => self.royal_heir,
            Source::LimitBreak(n) => self.limit_break[usize::from(n - 1)],
            Source::JobQuest(n) => self.job_quests[usize::from(n)],
            Source::OtherNation(n, rank) => {
                let nation = match n {
                    1 => crate::other_nations::Nation::Bastok,
                    _ => crate::other_nations::Nation::Windurst,
                };
                self.other_nations.progress(nation).rank() >= rank
            }
        }
    }
}

fn nation_id(v: u8) -> Option<crate::nation_mission::Id> {
    use crate::nation_mission::Id;
    [
        Id::SmashTheOrcishScouts,
        Id::BatHunt,
        Id::SaveTheChildren,
        Id::RescueDrill,
        Id::DavoiReport,
        Id::JourneyAbroad,
        Id::InfiltrateDavoi,
        Id::CrystalSpring,
        Id::AppointmentToJeuno,
        Id::Magicite,
        Id::RuinsOfFeiYin,
        Id::ShadowLord,
    ]
    .into_iter()
    .find(|id| *id as u8 == v)
}

/// The titles `done` implies, in [`awards`] order (a title named by more
/// than one row once).
pub fn implied(done: &Done) -> Vec<u16> {
    let mut out: Vec<u16> = Vec::new();
    for a in awards() {
        if done.met(a.source) && !out.contains(&a.title) {
            out.push(a.title);
        }
    }
    out
}

/// The titles a character holds: those earned (kept beside the save) and
/// those its completed content implies (content completed before titles
/// were kept, or a save an older build rewrote). The current title is the
/// earned one, else the last implied.
pub fn shown(titles: &Titles, done: &Done) -> Titles {
    let mut t = *titles;
    let implied = implied(done);
    for id in &implied {
        t.add(*id);
    }
    if titles.current().is_none() {
        if let Some(last) = implied.last() {
            t.current = *last;
        }
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_earn_set_and_round_trip() {
        let mut t = Titles::default();
        assert!(t.is_empty() && t.current().is_none());
        assert!(t.add(850));
        assert_eq!(t.current(), Some(850));
        assert!(t.earn(601));
        assert_eq!(t.current(), Some(601));
        assert!(!t.earn(601));
        assert!(t.add(610));
        assert_eq!(t.current(), Some(601));
        assert!(t.set_current(610));
        assert!(!t.set_current(1));
        assert!(!t.add(0) && !t.add(MAX_ID + 1));
        assert_eq!(t.earned().collect::<Vec<_>>(), [601, 610, 850]);
        let b = t.encode();
        assert_eq!(Titles::decode(&b).unwrap(), (t, b.len()));
        let mut bad = b.clone();
        bad[0] = 2; // current 2, not earned
        assert!(Titles::decode(&bad).is_err());
        assert!(Titles::decode(&b[..b.len() - 1]).is_err());
        assert_eq!(
            Titles::decode(&Titles::default().encode()).unwrap().0,
            Titles::default()
        );
    }

    #[test]
    fn lsb_names_and_awards_read() {
        assert_eq!(lsb_name(1), Some("FODDERCHIEF_FLAYER"));
        assert_eq!(lsb_name(601), Some("KNIGHT_OF_THE_SWIFTWING_GRIFFIN"));
        assert_eq!(fallback_name(850), "Potation Pathfinder");
        assert_eq!(fallback_name(601), "Knight of the Swiftwing Griffin");
        assert_eq!(fallback_name(9999), "Title 9999");
        let a = awards();
        // re870: and Blood of Heroes' House Aurchiat Retainer; re871: Sunshine Cadet;
        // re907: Boomy and Busty; re906: Burden of Suspicion's Assistant
        // Detective, Fire in the Hole's Mythril Musketeer No. 6; Seekers of
        // Adoulin 4-2's Knower of Untruths and 4-3's Ulbukan Understudy.
        // And the eleven of the nations' missions, the mission battlefields'
        // and Transient Dreamer.
        assert_eq!(a.len(), 82);
        let rank = |title, n, r| {
            a.iter()
                .any(|a| a.title == title && a.source == Source::OtherNation(n, r))
        };
        assert!(rank(296, 1, 10) && rank(294, 2, 10) && rank(207, 1, 2));
        assert!(a.contains(&Award {
            title: 610,
            source: Source::Wotg(crate::wotg::A_NATION_ON_THE_BRINK),
            content: "A Nation on the Brink",
        }));
        for w in a {
            assert!(lsb_name(w.title).is_some(), "{w:?}");
        }
    }
}
