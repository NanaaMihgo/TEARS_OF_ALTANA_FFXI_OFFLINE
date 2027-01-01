//! The log's text colours (ENGINE-AUTHORED): every line belongs to one kind
//! ([`Tone`]) and the player chooses each kind's colour in Settings >
//! Interface. A colour travels with its line as an inline colour code
//! (`ui::font::rgb_code`), so both interface styles draw and wrap it as they
//! do the client's own message colours.
use world_core::battle::Kind;

/// What a log line tells, by which the player colours it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    /// Local chat.
    Chat,
    /// The engine's notices kept in the battle log.
    Notice,
    /// Damage you or your pet deal.
    Dealt,
    /// Damage and ailments that reach you or your party.
    Taken,
    /// Attacks that miss or do nothing.
    Missed,
    /// HP restored.
    Healed,
    /// Enemy techniques and spells.
    Enemy,
    /// Experience, gil, items and what you earn.
    Reward,
    /// A key item obtained.
    KeyItem,
    /// What party members (the alter egos) say.
    Party,
}
impl Tone {
    pub const ALL: [Tone; 10] = [
        Self::Chat,
        Self::Notice,
        Self::Dealt,
        Self::Taken,
        Self::Missed,
        Self::Healed,
        Self::Enemy,
        Self::Reward,
        Self::KeyItem,
        Self::Party,
    ];
    /// Its key in `interface.toml`.
    pub fn id(self) -> &'static str {
        match self {
            Self::Chat => "log_color_chat",
            Self::Notice => "log_color_notice",
            Self::Dealt => "log_color_dealt",
            Self::Taken => "log_color_taken",
            Self::Missed => "log_color_missed",
            Self::Healed => "log_color_healed",
            Self::Enemy => "log_color_enemy",
            Self::Reward => "log_color_reward",
            Self::KeyItem => "log_color_keyitem",
            Self::Party => "log_color_party",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Chat => "Log color: chat",
            Self::Notice => "Log color: notices",
            Self::Dealt => "Log color: your hits",
            Self::Taken => "Log color: hits on you",
            Self::Missed => "Log color: misses",
            Self::Healed => "Log color: healing",
            Self::Enemy => "Log color: enemy skills",
            Self::Reward => "Log color: rewards",
            Self::KeyItem => "Log color: key items",
            Self::Party => "Log color: party chat",
        }
    }
    /// The kind of a battle log entry; `None` for a line no colour setting
    /// covers (it keeps the log's own colour).
    pub fn of(kind: &Kind) -> Option<Self> {
        use world_core::party_battle::Event as Party;
        let blow = |outgoing: bool, amount: u16| match (amount, outgoing) {
            (0, _) => Self::Missed,
            (_, true) => Self::Dealt,
            (_, false) => Self::Taken,
        };
        Some(match kind {
            Kind::Hit {
                outgoing, amount, ..
            }
            | Kind::PetHit {
                outgoing, amount, ..
            } => blow(*outgoing, *amount),
            Kind::Critical { outgoing, .. } => blow(*outgoing, 1),
            Kind::Counter { amount, .. }
            | Kind::Zanshin { amount, .. }
            | Kind::SamuraiBash { amount, .. }
            | Kind::Reprisal { amount, .. }
            | Kind::BlueMagicHit { amount, .. }
            | Kind::NinjutsuDamage { amount, .. }
            | Kind::HelixHit { amount, .. }
            | Kind::BardSongDamage { amount, .. } => blow(true, *amount),
            Kind::ChiBlast { damage, .. } | Kind::Mug { damage, .. } => blow(true, *damage),
            Kind::Afflicted { .. }
            | Kind::Paralyzed { .. }
            | Kind::FriendlyPoison { .. }
            | Kind::CompanionAction(Party::Hurt(..)) => Self::Taken,
            Kind::Healed { .. }
            | Kind::WaltzHealed { .. }
            | Kind::BlueMagicHealed { .. }
            | Kind::Chakra { .. }
            | Kind::CompanionAction(Party::Heal(..) | Party::SpellHeal(..)) => Self::Healed,
            Kind::FriendlyMagic { amount, .. } if *amount > 0 => Self::Healed,
            Kind::MonsterSkill { .. }
            | Kind::MonsterReadies { .. }
            | Kind::MonsterSkillInterrupted { .. }
            | Kind::MonsterSpell { .. }
            | Kind::EnemyMagic(_) => Self::Enemy,
            Kind::Won { .. }
            | Kind::LimitPoints { .. }
            | Kind::CapacityPoints { .. }
            | Kind::JobPointRaised { .. }
            | Kind::Level { .. }
            | Kind::SkillUp { .. }
            | Kind::MagicSkillUp { .. }
            | Kind::EnemyGil { .. }
            | Kind::EnemyDrop { .. }
            | Kind::LootCollected { .. }
            | Kind::RewardObtained { .. }
            | Kind::RewardWaiting(_)
            | Kind::HandedOver(..)
            | Kind::FieldDrop(_)
            | Kind::AhtUrhganItem(_)
            | Kind::ItemRecovered { .. }
            | Kind::TitleEarned(_)
            | Kind::TreasureFound(_)
            | Kind::QuestCompleted { .. }
            | Kind::Eminence(
                world_core::roe::Event::Complete { .. }
                | world_core::roe::Event::Bought { .. }
                | world_core::roe::Event::Done { .. }
                | world_core::roe::Event::Gift { .. },
            )
            | Kind::Synthesized { .. }
            | Kind::Desynthesized { .. }
            | Kind::CraftSkill(_)
            | Kind::CraftRank { .. }
            | Kind::CraftCapped { .. }
            | Kind::CraftTest { .. }
            | Kind::SynthesisRunEnded { .. }
            | Kind::RegimeComplete { .. }
            | Kind::Trust(world_core::trust::Event::Learned { .. }) => Self::Reward,
            // Their own lines: called, fallen, released.
            Kind::Trust(
                world_core::trust::Event::Called(_)
                | world_core::trust::Event::Fell(_)
                | world_core::trust::Event::Released(_),
            ) => Self::Party,
            _ => return None,
        })
    }
}

/// How a line that names a key item obtained begins.
const KEY_ITEM: &str = "Received Key Item: ";
/// `line` with every key item it says was obtained on a line of its own, as
/// "Received Key Item: Zeruhn Report" (the testers' wording); what else it says keeps its order.
pub fn key_item_lines(line: String) -> Vec<String> {
    const SAID: [&str; 5] = [
        "Obtained key item: ",
        "Key item obtained: ",
        "key item obtained: ",
        "obtained key item: ",
        "Obtained key items: ",
    ];
    let mut out = Vec::new();
    let mut rest = line.as_str();
    while let Some((at, said)) = SAID
        .iter()
        .filter_map(|s| rest.find(s).map(|at| (at, s)))
        .min()
    {
        let before = rest[..at].trim().trim_end_matches([':', ',']);
        if !before.is_empty() {
            out.push(if before.ends_with(['.', '!', '?', ')']) {
                before.to_owned()
            } else {
                format!("{before}.")
            });
        }
        let name = &rest[at + said.len()..];
        // The name ends at its sentence's end.
        let end = name
            .match_indices('.')
            .map(|(i, _)| i)
            .find(|i| name[i + 1..].is_empty() || name[i + 1..].starts_with(' '))
            .unwrap_or(name.len());
        out.push(format!("{KEY_ITEM}{}", name[..end].trim()));
        rest = name[end..].trim_start_matches('.').trim_start();
    }
    if out.is_empty() {
        return vec![line];
    }
    if !rest.is_empty() {
        out.push(rest.to_owned());
    }
    out
}
/// Whether `line` tells of a key item obtained.
pub fn is_key_item(line: &str) -> bool {
    line.starts_with(KEY_ITEM)
}

/// The colours a kind of line can take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Colour {
    /// The log's own colour.
    #[default]
    Normal,
    White,
    Red,
    Orange,
    Yellow,
    Green,
    Cyan,
    Blue,
    Violet,
    Pink,
    Grey,
    Teal,
}
impl Colour {
    pub const ALL: [Colour; 12] = [
        Self::Normal,
        Self::White,
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Cyan,
        Self::Blue,
        Self::Violet,
        Self::Pink,
        Self::Grey,
        Self::Teal,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::White => "White",
            Self::Red => "Red",
            Self::Orange => "Orange",
            Self::Yellow => "Yellow",
            Self::Green => "Green",
            Self::Cyan => "Cyan",
            Self::Blue => "Blue",
            Self::Violet => "Violet",
            Self::Pink => "Pink",
            Self::Grey => "Grey",
            Self::Teal => "Teal",
        }
    }
    /// Its value in `interface.toml`.
    pub fn id(self) -> String {
        self.label().to_ascii_lowercase()
    }
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.id() == id)
    }
    /// The next (or previous) colour, round the list.
    pub fn step(self, forward: bool) -> Self {
        let n = Self::ALL.len();
        let at = Self::ALL.iter().position(|c| *c == self).unwrap_or(0);
        Self::ALL[(at + if forward { 1 } else { n - 1 }) % n]
    }
    pub fn rgb(self) -> Option<[u8; 3]> {
        Some(match self {
            Self::Normal => return None,
            Self::White => [255, 255, 255],
            Self::Red => [255, 112, 104],
            Self::Orange => [255, 172, 88],
            Self::Yellow => [255, 232, 120],
            Self::Green => [136, 232, 136],
            Self::Cyan => [128, 232, 232],
            Self::Blue => [136, 180, 255],
            Self::Violet => [200, 160, 255],
            Self::Pink => [255, 160, 208],
            Self::Grey => [168, 168, 168],
            Self::Teal => [43, 251, 227],
        })
    }
}

/// Every kind's colour, in [`Tone::ALL`] order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours([Colour; 10]);
impl Default for Colours {
    fn default() -> Self {
        Self([
            Colour::Normal,
            Colour::Normal,
            Colour::Normal,
            Colour::Red,
            Colour::Grey,
            Colour::Green,
            Colour::Orange,
            Colour::Yellow,
            Colour::Blue,
            Colour::Teal,
        ])
    }
}
impl Colours {
    /// Every kind in the log's own colour.
    pub const PLAIN: Self = Self([Colour::Normal; 10]);
    pub fn get(self, tone: Tone) -> Colour {
        self.0[tone as usize]
    }
    pub fn set(&mut self, tone: Tone, colour: Colour) {
        self.0[tone as usize] = colour;
    }
    /// `line` in its kind's colour. The line's own colour codes (an item's
    /// name) stay; the code that returns to the plain colour returns to the
    /// kind's.
    pub fn paint(self, tone: Option<Tone>, line: String) -> String {
        let Some(code) = tone.and_then(|t| self.get(t).rgb()).map(ui::font::rgb_code) else {
            return line;
        };
        let body = line.trim_start_matches(ui::font::is_colour_code);
        std::iter::once(code)
            .chain(body.chars().map(|c| {
                if ui::font::code_dword(c) == Some(None) {
                    code
                } else {
                    c
                }
            }))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::{battle::Source, practice::Opponent};

    #[test]
    fn a_key_item_has_a_line_of_its_own() {
        let split = |s: &str| key_item_lines(s.to_owned());
        assert_eq!(split("A hit."), ["A hit."]);
        assert_eq!(
            split("Obtained key item: Zeruhn Report."),
            ["Received Key Item: Zeruhn Report"]
        );
        assert_eq!(
            split("Mission done. Key item obtained: Annals of Truth. Return to the throne."),
            [
                "Mission done.",
                "Received Key Item: Annals of Truth",
                "Return to the throne."
            ]
        );
        assert!(is_key_item("Received Key Item: Zeruhn Report"));
    }
    #[test]
    fn blows_take_their_kind_and_the_players_colour() {
        let hit = |outgoing, amount| Kind::Hit {
            opponent: Opponent::Scout,
            outgoing,
            amount,
            source: Source::Strike,
            braced: false,
        };
        assert_eq!(Tone::of(&hit(false, 12)), Some(Tone::Taken));
        assert_eq!(Tone::of(&hit(true, 12)), Some(Tone::Dealt));
        assert_eq!(Tone::of(&hit(false, 0)), Some(Tone::Missed));
        assert_eq!(Tone::of(&Kind::Started(Opponent::Scout)), None);
        let mut c = Colours::default();
        let line = c.paint(Some(Tone::Taken), "Ow.".into());
        let code = line.chars().next().unwrap();
        let [r, g, b] = ui::font::code_colour(code).unwrap().unwrap();
        assert!(r > 240 && g < 130 && b < 130, "red: {r} {g} {b}");
        assert_eq!(&line[code.len_utf8()..], "Ow.");
        c.set(Tone::Taken, Colour::Normal);
        assert_eq!(c.paint(Some(Tone::Taken), "Ow.".into()), "Ow.");
        assert_eq!(c.paint(None, "x".into()), "x");
        for colour in Colour::ALL {
            assert_eq!(Colour::from_id(&colour.id()), Some(colour));
            assert_eq!(colour.step(true).step(false), colour);
        }
    }
}
