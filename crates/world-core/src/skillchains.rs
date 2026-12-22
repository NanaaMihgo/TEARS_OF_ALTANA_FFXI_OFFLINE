//! Skillchains and magic bursts. Two weapon skills whose authored closing pair
//! matches the source open a 3-second burst window, and a damaging spell of the
//! chain's element that lands inside it is multiplied by the chain tier through
//! the existing `real_magic` damage path. The chain names, elements, levels, the
//! close/burst windows and the multipliers are authored policy; the pair table is
//! era-unverified and must be rebound to a dated chart before any retail claim
//! (docs/LEVEL75_LEDGER.md, "Skillchains and magic bursts"). No roll is drawn:
//! the saved melee stream is never touched, so this pack adds no RNG.
use crate::{
    jobs::Career,
    spellbook::{Effect, Spell},
    weapon_skills::Id,
};

pub const SOURCE: &str = include_str!("../content/campaign/skillchains.txt");
/// Independent appended skillchain extent. Never widens any frozen JAB/JAH/JAM/
/// JST/TRT/FAL/WSK/WSU/SKX extent.
pub const RECORD_SIZE: usize = 64;
/// Ticks a closing weapon skill may follow the previous step. Authored: a solo
/// player needs TP recovery between the two steps, so the window is longer than
/// the burst window; retail chains expect near-simultaneous actions.
pub const CLOSE_WINDOW: u16 = 1800;
/// Ticks the burst window stays open after a chain closes, unless the
/// session's rules say otherwise (`crate::session_rules::Rules::burst_ticks`).
pub const BURST_WINDOW: u16 = 180;
/// The longest window the session's rules can set.
pub const MAX_BURST_WINDOW: u16 = 60 * crate::session_rules::BURST_WINDOW_RANGE.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Chain {
    Transfixion = 1,
    Scission = 2,
    Liquefaction = 3,
    Impaction = 4,
    Detonation = 5,
    Compression = 6,
    Reverberation = 7,
    Induration = 8,
    Distortion = 9,
    Fusion = 10,
    Fragmentation = 11,
    Gravitation = 12,
    Light = 13,
    Darkness = 14,
}

impl Chain {
    pub const EVERY: [Self; 14] = [
        Self::Transfixion,
        Self::Scission,
        Self::Liquefaction,
        Self::Impaction,
        Self::Detonation,
        Self::Compression,
        Self::Reverberation,
        Self::Induration,
        Self::Distortion,
        Self::Fusion,
        Self::Fragmentation,
        Self::Gravitation,
        Self::Light,
        Self::Darkness,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::Transfixion => "transfixion",
            Self::Scission => "scission",
            Self::Liquefaction => "liquefaction",
            Self::Impaction => "impaction",
            Self::Detonation => "detonation",
            Self::Compression => "compression",
            Self::Reverberation => "reverberation",
            Self::Induration => "induration",
            Self::Distortion => "distortion",
            Self::Fusion => "fusion",
            Self::Fragmentation => "fragmentation",
            Self::Gravitation => "gravitation",
            Self::Light => "light",
            Self::Darkness => "darkness",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Transfixion => "Transfixion",
            Self::Scission => "Scission",
            Self::Liquefaction => "Liquefaction",
            Self::Impaction => "Impaction",
            Self::Detonation => "Detonation",
            Self::Compression => "Compression",
            Self::Reverberation => "Reverberation",
            Self::Induration => "Induration",
            Self::Distortion => "Distortion",
            Self::Fusion => "Fusion",
            Self::Fragmentation => "Fragmentation",
            Self::Gravitation => "Gravitation",
            Self::Light => "Light",
            Self::Darkness => "Darkness",
        }
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|c| c.key() == key)
    }
    pub fn decode(id: u8) -> Result<Self, String> {
        Self::EVERY
            .into_iter()
            .find(|c| *c as u8 == id)
            .ok_or_else(|| "Unknown skillchain row".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Element {
    Fire = 1,
    Ice = 2,
    Wind = 3,
    Earth = 4,
    Lightning = 5,
    Water = 6,
    Light = 7,
    Darkness = 8,
}

impl Element {
    pub const EVERY: [Self; 8] = [
        Self::Fire,
        Self::Ice,
        Self::Wind,
        Self::Earth,
        Self::Lightning,
        Self::Water,
        Self::Light,
        Self::Darkness,
    ];
    pub fn key(self) -> &'static str {
        match self {
            Self::Fire => "fire",
            Self::Ice => "ice",
            Self::Wind => "wind",
            Self::Earth => "earth",
            Self::Lightning => "lightning",
            Self::Water => "water",
            Self::Light => "light",
            Self::Darkness => "darkness",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Fire => "Fire",
            Self::Ice => "Ice",
            Self::Wind => "Wind",
            Self::Earth => "Earth",
            Self::Lightning => "Lightning",
            Self::Water => "Water",
            Self::Light => "Light",
            Self::Darkness => "Darkness",
        }
    }
    /// The element a damaging spell carries, or None for a spell that cannot
    /// burst. Light and Darkness have no supported damaging spell here.
    pub fn of_effect(effect: Effect) -> Option<Self> {
        match effect {
            Effect::FireDamage => Some(Self::Fire),
            Effect::IceDamage => Some(Self::Ice),
            Effect::WindDamage => Some(Self::Wind),
            Effect::EarthDamage => Some(Self::Earth),
            Effect::LightningDamage => Some(Self::Lightning),
            Effect::WaterDamage => Some(Self::Water),
            Effect::LightDamage => Some(Self::Light),
            _ => None,
        }
    }
    fn from_key(key: &str) -> Option<Self> {
        Self::EVERY.into_iter().find(|e| e.key() == key)
    }
}

/// The previous step a closing weapon skill combines with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Token {
    Weapon(Id),
    Chain(Chain),
}

/// One authored chain row: its tier and the element a burst must match.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub chain: Chain,
    pub level: u8,
    pub element: Element,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Pair {
    previous: Token,
    closing: Id,
    chain: Chain,
}

struct Tables {
    entries: Vec<Entry>,
    pairs: Vec<Pair>,
}

fn parse_body(text: &str) -> Result<Tables, String> {
    let mut lines = text.lines().filter(|l| !l.starts_with('#'));
    if lines.next() != Some("FFXI_SKILLCHAINS 1") {
        return Err("Unknown skillchain header".into());
    }
    let mut entries: Vec<Entry> = Vec::new();
    let mut pairs: Vec<Pair> = Vec::new();
    for line in lines.filter(|l| !l.is_empty()) {
        if line.starts_with("record ") || line.starts_with("policy ") {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        match fields.first().copied() {
            Some("chain") => {
                if fields.len() != 4 {
                    return Err("Malformed skillchain row".into());
                }
                let chain = Chain::from_key(fields[1]).ok_or("Unknown skillchain row")?;
                let level: u8 = fields[2].parse().map_err(|_| "Invalid skillchain level")?;
                if !(1..=3).contains(&level) {
                    return Err("Skillchain level outside 1-3".into());
                }
                let element = Element::from_key(fields[3]).ok_or("Unknown skillchain element")?;
                if entries.iter().any(|e| e.chain == chain) {
                    return Err("Duplicate skillchain row".into());
                }
                entries.push(Entry {
                    chain,
                    level,
                    element,
                });
            }
            Some("pair") => {
                if fields.len() != 4 {
                    return Err("Malformed skillchain pair".into());
                }
                let previous = match fields[1].parse::<u16>() {
                    Ok(id) => {
                        Token::Weapon(Id::from_id(id).map_err(|_| "Unknown skillchain pair step")?)
                    }
                    Err(_) => Token::Chain(
                        Chain::from_key(fields[1]).ok_or("Unknown skillchain pair step")?,
                    ),
                };
                let closing: u16 = fields[2].parse().map_err(|_| "Invalid skillchain pair")?;
                let closing = Id::from_id(closing).map_err(|_| "Unknown skillchain pair")?;
                let chain = Chain::from_key(fields[3]).ok_or("Unknown skillchain pair")?;
                if pairs
                    .iter()
                    .any(|p| p.previous == previous && p.closing == closing)
                {
                    return Err("Duplicate skillchain pair".into());
                }
                pairs.push(Pair {
                    previous,
                    closing,
                    chain,
                });
            }
            _ => return Err("Malformed skillchain row".into()),
        }
    }
    if entries.len() != Chain::EVERY.len()
        || Chain::EVERY
            .into_iter()
            .any(|c| !entries.iter().any(|e| e.chain == c))
    {
        return Err("Skillchain rows are incomplete".into());
    }
    let entry = |chain| {
        entries
            .iter()
            .find(|e| e.chain == chain)
            .expect("complete skillchain rows")
    };
    for pair in &pairs {
        // A pair's closing token kind must match the tier it opens: a tier-1
        // chain closes from a weapon skill, a tier-2 chain from a tier-1 chain,
        // a tier-3 chain from a tier-2 chain.
        let wanted = entry(pair.chain).level - 1;
        let found = match pair.previous {
            Token::Weapon(_) => 0,
            Token::Chain(chain) => entry(chain).level,
        };
        if found != wanted {
            return Err("Skillchain pair kind does not match its chain tier".into());
        }
    }
    for chain in Chain::EVERY {
        if !pairs.iter().any(|p| p.chain == chain) {
            return Err("Skillchain row has no closing pair".into());
        }
    }
    Ok(Tables { entries, pairs })
}

fn tables() -> &'static Tables {
    static DATA: std::sync::OnceLock<Tables> = std::sync::OnceLock::new();
    DATA.get_or_init(|| parse_body(SOURCE).expect("validated skillchain table"))
}

pub fn validate_definition() -> Result<(), String> {
    parse_body(SOURCE).map(|_| ())
}

pub fn identity() -> u64 {
    let mut bytes = b"own-skillchains-v1".to_vec();
    bytes.extend(SOURCE.as_bytes());
    bytes.extend(crate::weapon_skills::identity().to_le_bytes());
    bytes.extend(crate::melee_skills::identity().to_le_bytes());
    crate::area::fingerprint(&bytes)
}

pub fn entry(chain: Chain) -> &'static Entry {
    tables()
        .entries
        .iter()
        .find(|e| e.chain == chain)
        .expect("validated skillchain row")
}

pub fn level(chain: Chain) -> u8 {
    entry(chain).level
}

pub fn element(chain: Chain) -> Element {
    entry(chain).element
}

/// The career level a chain's tier requires, per its authored acquisition gate.
pub fn gate(chain: Chain) -> u8 {
    match level(chain) {
        1 => 1,
        2 => 30,
        _ => 60,
    }
}

/// The most skillchains in a row a burst counts.
pub const MAX_LINKS: u8 = 5;
/// The burst multiplier in percent of older builds, 1.0 / 1.5 / 2.0 by tier:
/// kept because the table's identity, which saves hold, names it. Casts use
/// `crate::magic_hit::burst_percent`.
pub fn burst_percent(chain: Chain) -> u16 {
    match level(chain) {
        1 => 100,
        2 => 150,
        _ => 200,
    }
}

pub fn scale(base: u16, percent: u16) -> u16 {
    ((u32::from(base) * u32::from(percent)) / 100).min(u32::from(u16::MAX)) as u16
}

/// The element `spell` bursts, from the campaign catalog's damage effect.
pub fn spell_element(spell: Spell) -> Option<Element> {
    Element::of_effect(spell.definition().effect)
}

/// The outcome of one weapon skill on the chain path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closing {
    /// The two steps match no authored pair; nothing opens.
    NoPair,
    /// The authored pair exists but the career has not reached its tier gate.
    NotYetEarned { chain: Chain },
    /// The pair closed `chain` and opened its burst window.
    Closed { chain: Chain },
}

/// Runtime chain state, saved as the SC1 save104/journal r90 record so the
/// discovered chains and the open close/burst windows round-trip.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    discovered: u16,
    previous: Option<Token>,
    close_remaining: u16,
    burst: Option<Chain>,
    burst_remaining: u16,
    /// How many skillchains in a row the open window ends (1 to 5; 0 in a
    /// save from before it was kept).
    links: u8,
}

impl State {
    pub fn discovered(self, chain: Chain) -> bool {
        self.discovered & (1u16 << (chain as u16 - 1)) != 0
    }
    /// Learn a real closure discovered on an independently addressed pet without
    /// borrowing that recipient's previous step, close clock or burst window.
    pub fn note_discovery(&mut self, chain: Chain) -> bool {
        let before = self.discovered;
        self.discovered |= 1u16 << (chain as u16 - 1);
        before != self.discovered
    }
    pub fn previous_weapon_skill(self) -> Option<Id> {
        match self.previous {
            Some(Token::Weapon(id)) => Some(id),
            _ => None,
        }
    }
    /// Historical discoveries survive level changes; live windows require the
    /// current career's tier and a real previously discovered closure.
    pub fn validate_career(self, career: Career) -> Result<(), String> {
        self.validate_without_career()?;
        let level = crate::melee_skills::career_level(career);
        for chain in [
            self.burst,
            match self.previous {
                Some(Token::Chain(c)) => Some(c),
                _ => None,
            },
        ]
        .into_iter()
        .flatten()
        {
            if level < gate(chain) || !self.discovered(chain) {
                return Err("Skillchain window is not earned by this career".into());
            }
        }
        Ok(())
    }
    pub fn discovered_count(self) -> u8 {
        self.discovered.count_ones() as u8
    }
    pub fn burst_chain(self) -> Option<Chain> {
        self.burst
    }
    pub fn burst_remaining(self) -> u16 {
        self.burst_remaining
    }
    /// One landed weapon skill on the chain path.
    pub fn samurai_rows_used(self) -> bool {
        matches!(self.previous,Some(Token::Weapon(id)) if crate::samurai_weapon_skills::index(id).is_some())
    }
    /// re784: whether the open previous step is an already-closed chain (the
    /// next close continues it).
    pub fn continues_chain(self) -> bool {
        self.close_remaining > 0 && matches!(self.previous, Some(Token::Chain(_)))
    }
    pub fn closing(&mut self, career: Career, skilling: Id) -> Closing {
        let previous = self.previous.filter(|_| self.close_remaining > 0);
        // re784: a retail closing row on a retail opening row or an open chain
        // forms LandSandBoat's chain from their properties; the authored pair
        // table stays for the old authored rows a save may still name.
        let retail = |id: Id| {
            crate::retail_weapon_skills::row(id)
                .map(|r| r.chains.as_slice())
                .filter(|c| !c.is_empty())
        };
        if let (Some(closing), Some(previous)) = (retail(skilling), previous) {
            let resonance = match previous {
                Token::Weapon(id) => retail(id).map(<[Chain]>::to_vec),
                Token::Chain(chain) => Some(vec![chain]),
            };
            if let Some(resonance) = resonance {
                return match crate::retail_weapon_skills::form(&resonance, closing) {
                    Some(chain) => self.close(career, skilling, chain),
                    None => {
                        self.previous = Some(Token::Weapon(skilling));
                        self.close_remaining = CLOSE_WINDOW;
                        Closing::NoPair
                    }
                };
            }
        }
        let pair = previous.and_then(|previous| {
            tables()
                .pairs
                .iter()
                .find(|p| p.previous == previous && p.closing == skilling)
                .copied()
                .or_else(|| {
                    let (weapon, chain) = match previous {
                        Token::Weapon(id) => (Some(id), None),
                        Token::Chain(c) => (None, Some(c)),
                    };
                    crate::samurai_weapon_skills::closing(weapon, chain, skilling).map(|chain| {
                        Pair {
                            previous,
                            closing: skilling,
                            chain,
                        }
                    })
                })
        });
        let Some(pair) = pair else {
            self.previous = Some(Token::Weapon(skilling));
            self.close_remaining = CLOSE_WINDOW;
            return Closing::NoPair;
        };
        self.close(career, skilling, pair.chain)
    }
    /// re788: Wild Flourish's Chainbound: the landing retail weapon skill
    /// closes against LandSandBoat's Chainbound resonance (the five level-1
    /// properties Liquefaction, Induration, Reverberation, Impaction and
    /// Compression), whatever step was open before; a skill with no retail
    /// properties opens as usual.
    pub fn chainbound_closing(&mut self, career: Career, skilling: Id) -> Closing {
        const RESONANCE: [Chain; 5] = [
            Chain::Liquefaction,
            Chain::Induration,
            Chain::Reverberation,
            Chain::Impaction,
            Chain::Compression,
        ];
        let Some(closing) = crate::retail_weapon_skills::row(skilling)
            .map(|r| r.chains.as_slice())
            .filter(|c| !c.is_empty())
        else {
            return self.closing(career, skilling);
        };
        match crate::retail_weapon_skills::form(&RESONANCE, closing) {
            Some(chain) => self.close(career, skilling, chain),
            None => {
                self.previous = Some(Token::Weapon(skilling));
                self.close_remaining = CLOSE_WINDOW;
                Closing::NoPair
            }
        }
    }
    fn close(&mut self, career: Career, skilling: Id, chain: Chain) -> Closing {
        if crate::melee_skills::career_level(career) < gate(chain) {
            self.previous = Some(Token::Weapon(skilling));
            self.close_remaining = CLOSE_WINDOW;
            return Closing::NotYetEarned { chain };
        }
        self.discovered |= 1u16 << (chain as u16 - 1);
        self.links = if self.continues_chain() {
            (self.links.max(1) + 1).min(MAX_LINKS)
        } else {
            1
        };
        self.previous = Some(Token::Chain(chain));
        self.close_remaining = CLOSE_WINDOW;
        self.burst = Some(chain);
        self.burst_remaining = BURST_WINDOW;
        Closing::Closed { chain }
    }
    /// Gives the window a skillchain has just opened its length in ticks.
    pub fn set_burst_window(&mut self, ticks: u16) {
        if self.burst.is_some() {
            self.burst_remaining = ticks.clamp(1, MAX_BURST_WINDOW);
        }
    }
    /// Decrements both windows once per engine tick.
    pub fn tick(&mut self) {
        self.close_remaining = self.close_remaining.saturating_sub(1);
        if self.close_remaining == 0 {
            self.previous = None;
        }
        self.burst_remaining = self.burst_remaining.saturating_sub(1);
        if self.burst_remaining == 0 {
            self.burst = None;
        }
        if self.close_remaining == 0 && self.burst_remaining == 0 {
            self.links = 0;
        }
    }
    /// How many skillchains in a row the open window ends, at least 1.
    pub fn links(self) -> u8 {
        self.links.max(1)
    }
    /// Resets every discovered chain and both windows to the default.
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    /// The chain whose element `spell` matches while its window is open. What
    /// the burst adds is `crate::magic_hit::burst_percent`'s.
    pub fn burst(self, spell: Spell) -> Option<Chain> {
        let chain = self.burst.filter(|_| self.burst_remaining > 0)?;
        let wanted = spell_element(spell)?;
        // re784: the retail burst elements (Light: fire, wind, lightning,
        // light; Gravitation: earth, darkness ...).
        crate::retail_weapon_skills::burst_elements(chain)
            .contains(&wanted)
            .then_some(chain)
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        b[..4].copy_from_slice(b"SCB1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16..18].copy_from_slice(&self.discovered.to_le_bytes());
        let (kind, value) = match self.previous {
            None => (0u8, 0u16),
            Some(Token::Weapon(id)) => (1, id.id()),
            Some(Token::Chain(chain)) => (2, u16::from(chain as u8)),
        };
        b[18] = kind;
        b[19..21].copy_from_slice(&value.to_le_bytes());
        b[21..23].copy_from_slice(&self.close_remaining.to_le_bytes());
        b[23] = self.burst.map_or(0, |chain| chain as u8);
        b[24..26].copy_from_slice(&self.burst_remaining.to_le_bytes());
        b[26] = self.links;
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        validate_definition()?;
        if b.len() != RECORD_SIZE {
            return Err("Unknown skillchain extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"SCB1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[27..].iter().any(|v| *v != 0)
        {
            return Err("Unknown skillchain revision/padding; preserve save".into());
        }
        let word = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        let previous = match (b[18], word(19)) {
            (0, 0) => None,
            (1, id) => Some(Token::Weapon(
                Id::from_id(id).map_err(|_| "Unknown skillchain step; preserve save")?,
            )),
            (2, chain) => Some(Token::Chain(
                Chain::decode(u8::try_from(chain).map_err(|_| "Unknown skillchain step")?)
                    .map_err(|_| "Unknown skillchain step; preserve save")?,
            )),
            _ => return Err("Unknown skillchain step; preserve save".into()),
        };
        let burst = match b[23] {
            0 => None,
            id => Some(Chain::decode(id).map_err(|_| "Unknown skillchain burst; preserve save")?),
        };
        let state = Self {
            discovered: word(16),
            previous,
            close_remaining: word(21),
            burst,
            burst_remaining: word(24),
            links: b[26],
        };
        state.validate_without_career()?;
        Ok(state)
    }
    fn validate_without_career(self) -> Result<(), String> {
        if self.discovered & !((1u16 << Chain::EVERY.len()) - 1) != 0
            || self.close_remaining > CLOSE_WINDOW
            || self.burst_remaining > MAX_BURST_WINDOW
            || self.links > MAX_LINKS
            || (self.previous.is_some() != (self.close_remaining > 0))
            || (self.burst.is_some() != (self.burst_remaining > 0))
        {
            return Err("Skillchain state out of range; preserve save".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::Job;

    fn career(level: u8) -> Career {
        let mut c =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        c.unlock_first_limit_break().unwrap();
        c.unlock_mountains().unwrap();
        c.unlock_crests().unwrap();
        c.unlock_clouds().unwrap();
        c.unlock_stars().unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(level)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }

    fn shipped_rows() -> Vec<String> {
        let rows = Chain::EVERY
            .iter()
            .map(|c| format!("chain {} {} {}", c.key(), level(*c), element(*c).key()));
        let pairs = tables().pairs.iter().map(|p| match p.previous {
            Token::Weapon(id) => format!("pair {} {} {}", id.id(), p.closing.id(), p.chain.key()),
            Token::Chain(chain) => {
                format!("pair {} {} {}", chain.key(), p.closing.id(), p.chain.key())
            }
        });
        rows.chain(pairs).collect()
    }

    fn parse(lines: &[String]) -> Result<(), String> {
        parse_body(&format!("FFXI_SKILLCHAINS 1\n{}\n", lines.join("\n"))).map(|_| ())
    }

    #[test]
    fn definition_is_strict_and_pins_the_authored_policy() {
        validate_definition().unwrap();
        let tables = tables();
        assert_eq!(tables.entries.len(), Chain::EVERY.len());
        assert_eq!(tables.pairs.len(), 28);
        assert_eq!(
            Chain::EVERY.map(level),
            [1, 1, 1, 1, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3]
        );
        assert_eq!(
            Chain::EVERY.map(burst_percent),
            [100, 100, 100, 100, 100, 100, 100, 100, 150, 150, 150, 150, 200, 200]
        );
        assert_eq!(
            Chain::EVERY.map(gate),
            [1, 1, 1, 1, 1, 1, 1, 1, 30, 30, 30, 30, 60, 60]
        );
        assert_eq!(element(Chain::Liquefaction), Element::Fire);
        assert_eq!(element(Chain::Distortion), Element::Ice);
        assert_eq!(element(Chain::Light), Element::Light);
        // The source's policy lines carry the same constants the code uses.
        for needle in [
            "pair-table-era-unverified",
            "rebind-to-a-dated-chart-before-any-retail-claim",
            "close-window1800ticks",
            "burst-window180ticks",
            "gate-level2-30",
            "gate-level3-60",
            "burst-percent100-150-200",
        ] {
            assert!(SOURCE.contains(needle), "missing policy {needle}");
        }
        assert_eq!((CLOSE_WINDOW, BURST_WINDOW), (1800, 180));
    }

    #[test]
    fn parser_accepts_the_shipped_rows_and_rejects_every_malformed_shape() {
        let shipped = shipped_rows();
        parse(&shipped).unwrap();
        let appended = |line: &str| {
            let mut next = shipped.clone();
            next.push(line.into());
            next
        };
        let without = |line: &str| -> Vec<String> {
            shipped
                .iter()
                .filter(|l| l.as_str() != line)
                .cloned()
                .collect()
        };
        // Malformed rows.
        assert!(parse(&["chain".into()]).is_err());
        assert!(parse(&["chain transfixion".into()]).is_err());
        assert!(parse(&["entry transfixion 1 light".into()]).is_err());
        // Unknown chain, element, weapon skill and previous step.
        assert!(parse(&appended("chain unknownchain 1 light")).is_err());
        assert!(parse(&appended("chain transfixion 1 unknown")).is_err());
        assert!(parse(&appended("pair 999999 48 liquefaction")).is_err());
        assert!(parse(&appended("pair unknownstep 48 liquefaction")).is_err());
        assert!(parse(&appended("pair 48 999999 liquefaction")).is_err());
        assert!(parse(&appended("pair 48 42003 unknownchain")).is_err());
        // Out-of-range tier.
        assert!(parse(&appended("chain transfixion 4 light")).is_err());
        assert!(parse(&appended("chain transfixion 0 light")).is_err());
        // A duplicate row and a duplicate closing pair.
        assert!(parse(&appended("chain transfixion 1 light")).is_err());
        assert!(parse(&appended("pair 48 42003 liquefaction")).is_err());
        // A missing row, and a chain with no closing pair, are gaps.
        assert!(parse(&without("chain darkness 3 darkness")).is_err());
        let no_compression: Vec<String> = shipped
            .iter()
            .filter(|l| !l.ends_with(" compression"))
            .cloned()
            .collect();
        assert!(parse(&no_compression).is_err());
        // A pair's previous step kind must match the tier it opens.
        assert!(parse(&appended("pair 48 42003 distortion")).is_err());
        assert!(parse(&appended("pair fusion 48 liquefaction")).is_err());
        assert!(parse(&appended("pair light 48 light")).is_err());
        // A wrong header is not this source.
        assert!(parse_body("FFXI_SKILLCHAINS 2\n").is_err());
    }

    #[test]
    fn one_positive_chain_forms_at_each_tier() {
        let warrior = career(65);
        let mut state = State::default();
        let mut closed = Vec::new();
        // re784: retail rows form LandSandBoat's chains from their properties:
        // Fast Blade (Scission) > Burning Blade (Liquefaction) = Liquefaction;
        // > Raging Axe (Detonation, Impaction) = Fusion; > Savage Blade
        // (Fragmentation, Scission) = Light.
        for id in [
            Id::FastBlade,
            Id::BurningBlade,
            Id::RagingAxe,
            Id::SavageBlade,
        ] {
            if let Closing::Closed { chain } = state.closing(warrior, id) {
                closed.push(chain);
            }
        }
        assert_eq!(closed, [Chain::Liquefaction, Chain::Fusion, Chain::Light]);
        assert_eq!(state.discovered_count(), 3);
        assert!(state.discovered(Chain::Fusion));
        assert!(!state.discovered(Chain::Darkness));
        assert_eq!(state.burst_chain(), Some(Chain::Light));
        // The authored pair table stays for the old rows a save may name.
        let mut old = State::default();
        old.closing(warrior, Id::HardSlash);
        assert_eq!(
            old.closing(warrior, Id::SecondGreatSword),
            Closing::Closed {
                chain: Chain::Liquefaction
            }
        );
    }

    #[test]
    fn a_wrong_pair_and_an_unearned_tier_are_refused() {
        let warrior = career(65);
        let mut state = State::default();
        assert_eq!(state.closing(warrior, Id::HardSlash), Closing::NoPair);
        // Hard Slash (Scission) then Double Thrust (Transfixion) forms no
        // chain (LandSandBoat has Transfixion > Scission, not the reverse).
        assert_eq!(state.closing(warrior, Id::DoubleThrust), Closing::NoPair);
        assert_eq!(state.discovered_count(), 0);
        assert_eq!(state.burst_chain(), None);
        // The tier-1 chain closes at level 29; the tier-2 one is refused there.
        let low = career(29);
        let mut state = State::default();
        assert_eq!(state.closing(low, Id::FastBlade), Closing::NoPair);
        assert_eq!(
            state.closing(low, Id::BurningBlade),
            Closing::Closed {
                chain: Chain::Liquefaction
            }
        );
        assert_eq!(
            state.closing(low, Id::RagingAxe),
            Closing::NotYetEarned {
                chain: Chain::Fusion
            }
        );
        assert_eq!(state.burst_chain(), Some(Chain::Liquefaction));
        assert_eq!(state.discovered_count(), 1);
    }

    #[test]
    fn burst_inside_multiplies_and_burst_outside_does_not() {
        use crate::spellbook::Spell;
        let warrior = career(65);
        let mut state = State::default();
        state.closing(warrior, Id::FastBlade);
        state.closing(warrior, Id::BurningBlade);
        assert_eq!(
            state.burst(Spell::Fire),
            Some(Chain::Liquefaction),
            "a tier-1 chain bursts at its authored 1.0"
        );
        assert_eq!(state.burst(Spell::Blizzard), None, "wrong element");
        assert_eq!(state.burst(Spell::Cure), None, "non-damaging spell");
        assert_eq!(scale(55, 100), 55);
        // The next tier-2 window multiplies the same spell by 1.5; re784:
        // Fusion takes the retail Fire and Light.
        state.closing(warrior, Id::RagingAxe);
        assert_eq!(state.burst(Spell::Fire), Some(Chain::Fusion));
        assert_eq!(state.burst(Spell::Banish), Some(Chain::Fusion));
        assert_eq!(state.burst(Spell::Water), None);
        assert_eq!(scale(55, 150), 82);
        // re784: Light bursts the retail Fire, Wind, Lightning and Light.
        state.closing(warrior, Id::SavageBlade);
        assert_eq!(state.burst_chain(), Some(Chain::Light));
        assert_eq!(state.burst(Spell::Fire), Some(Chain::Light));
        assert_eq!(state.burst(Spell::Thunder), Some(Chain::Light));
        assert_eq!(state.burst(Spell::Stone), None);
        // One tick short of the window still bursts; one past it does not.
        let mut timed = State::default();
        timed.closing(warrior, Id::FastBlade);
        timed.closing(warrior, Id::BurningBlade);
        for _ in 0..BURST_WINDOW - 1 {
            timed.tick();
        }
        assert_eq!(timed.burst(Spell::Fire), Some(Chain::Liquefaction));
        timed.tick();
        assert_eq!(timed.burst_chain(), None);
        assert_eq!(timed.burst(Spell::Fire), None);
        assert_eq!(timed.burst_remaining(), 0);
    }

    #[test]
    fn the_close_window_expires_the_previous_step() {
        let warrior = career(65);
        let mut state = State::default();
        state.closing(warrior, Id::HardSlash);
        assert_eq!(state.close_remaining, CLOSE_WINDOW);
        for _ in 0..CLOSE_WINDOW {
            state.tick();
        }
        assert_eq!(state.close_remaining, 0);
        // A stale first step closes nothing even on the authored pair.
        assert_eq!(
            state.closing(warrior, Id::SecondGreatSword),
            Closing::NoPair
        );
    }

    #[test]
    fn the_record_round_trips_and_rejects_malformed_state() {
        let warrior = career(65);
        let mut state = State::default();
        state.closing(warrior, Id::HardSlash);
        state.closing(warrior, Id::SecondGreatSword);
        state.tick();
        assert_eq!(State::decode(&state.encode()).unwrap(), state);
        assert_eq!(State::decode(&[0; RECORD_SIZE]).unwrap(), State::default());
        assert_eq!(
            State::decode(&State::default().encode()).unwrap(),
            State::default()
        );
        let mut bad = state.encode();
        bad[18] = 9;
        assert!(State::decode(&bad).is_err());
        let mut bad = state.encode();
        bad[23] = 15;
        assert!(State::decode(&bad).is_err());
        let mut bad = state.encode();
        bad[16..18].copy_from_slice(&0x8000u16.to_le_bytes());
        assert!(State::decode(&bad).is_err());
        let mut bad = state.encode();
        bad[21..23].copy_from_slice(&(CLOSE_WINDOW + 1).to_le_bytes());
        assert!(State::decode(&bad).is_err());
        let mut bad = state.encode();
        bad[24..26].copy_from_slice(&0u16.to_le_bytes());
        assert!(State::decode(&bad).is_err());
        let mut bad = state.encode();
        bad[32] = 1;
        assert!(State::decode(&bad).is_err());
        let mut bad = state.encode();
        bad[0] = b'X';
        assert!(State::decode(&bad).is_err());
        // An open close window without a previous step is inconsistent.
        let mut bad = State::default().encode();
        bad[21..23].copy_from_slice(&1u16.to_le_bytes());
        assert!(State::decode(&bad).is_err());
        let mut cleared = state;
        cleared.clear();
        assert_eq!(cleared, State::default());
    }

    #[test]
    fn the_chain_path_never_touches_the_saved_melee_stream() {
        let warrior = career(65);
        let before = crate::tactical::Tactical::start(warrior)
            .unwrap()
            .skills
            .encode();
        let mut state = State::default();
        state.closing(warrior, Id::HardSlash);
        state.closing(warrior, Id::SecondGreatSword);
        for _ in 0..BURST_WINDOW {
            state.tick();
        }
        state.burst(crate::spellbook::Spell::Fire);
        let after = crate::tactical::Tactical::start(warrior)
            .unwrap()
            .skills
            .encode();
        assert_eq!(after, before, "the chain path drew a roll");
    }
    #[test]
    fn skillchains_discovery_only_merge_does_not_import_another_recipient_window() {
        let mut s = State::default();
        let chain = Chain::decode(1).unwrap();
        let before = s.encode();
        assert!(s.note_discovery(chain));
        assert!(!s.note_discovery(chain));
        let after = s.encode();
        assert_eq!(&before[..16], &after[..16]);
        assert_eq!(&before[18..], &after[18..]);
        assert_eq!(s.burst_remaining(), 0);
        assert_eq!(State::decode(&after).unwrap(), s);
    }
    #[test]
    fn skillchains_element_lookup_uses_typed_legacy_and_sidecar_spell_metadata() {
        assert_eq!(spell_element(Spell::Drain), None);
        assert_eq!(spell_element(Spell::Aspir), None);
        assert_eq!(spell_element(Spell::Sleep), None);
        assert_eq!(spell_element(Spell::Cure), None);
        assert_eq!(spell_element(Spell::Stone), Some(Element::Earth));
        assert_eq!(spell_element(Spell::Fire), Some(Element::Fire));
        for spell in Spell::CONTROL_CATALOG {
            let _ = spell_element(spell);
        }
    }
}
