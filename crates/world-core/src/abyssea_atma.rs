//! re810: Abyssea's atma and lights (`crate::abyssea`'s second slice).
//!
//! The data is LandSandBoat's (`content/lsb/atma.tsv` and
//! `content/lsb/abyssea-lights.tsv`, GPL-3.0-or-later data; the atma key-item ids
//! from the owned key-item table); its scripts (`abyssea/atma.lua`,
//! `abyssea/lights.lua`, `globals/abyssea.lua`'s `giveNMDrops`,
//! `addPlayerLights` and the Cruor Prospectors) were read as a behaviour
//! reference; no code is copied. The rules:
//!
//! - **Atma** are key items a notorious monster yields: the character who
//!   defeats one (the claimer, offline) receives each atma it holds that the
//!   character lacks (LandSandBoat's `giveNMDrops`): the field
//!   notorious monsters (Adze, Hanuman, Hedjedjet, Cuijatender, Kur and the
//!   others the population places) and the notorious monsters the ??? of
//!   six areas call (`crate::abyssea_nms`).
//! - **Infusion.** The Atma Infusionist infuses a held atma for
//!   [`ATMA_PRICE`] cruor into a free slot; a character has one slot per
//!   Lunar Abyssite held (LandSandBoat's `getFreeAtmaSlot`), at most three,
//!   and the same atma is never infused twice. Without a Lunar Abyssite the
//!   Infusionist refuses (its owned line, `lines::NOT_CLEARED`).
//!   Purging all atma is free. Infused atma last for the visit (session
//!   state, lost when the character leaves Abyssea, LandSandBoat's
//!   `onEffectTick`).
//! - **Lunar Abyssites.** The first is the Cruor Prospector's ware in the
//!   Scars of Abyssea areas (Abyssea - Attohwa, Misareaux and Vunkerl) for
//!   [`LUNAR_PRICE`] cruor; the second and third are rewards of the area
//!   quests (`crate::abyssea::ZONE_REWARDS`), paid by the count of area
//!   quests completed.
//! - **Effects.** An infused atma's modifiers apply where the engine has the
//!   stat: STR ... CHR (`State::player_attributes`), attack, accuracy,
//!   evasion, defense and critical hit rate (`physical::player`). The rest
//!   (double and triple attack, Store TP, haste, regen, refresh, the
//!   elemental and status-resistance terms, ...) have no engine consumer
//!   and are listed, not applied ([`Effects::unapplied`]).
//! - **Lights.** A defeat in Abyssea can make the character's body emit a
//!   light, by how the killing blow landed: melee or ranged (pearlescent),
//!   magic (azure), a physical weapon skill (ruby) or a magical one
//!   (amber), in the amount LandSandBoat's table gives the monster (100 and
//!   50 drawn as LandSandBoat draws them), at its drop rate
//!   ([`light_drop`]); each light is capped (pearlescent 230, azure, ruby
//!   and amber 255). Lights last while visitant status does (session).
//!   Golden, silvery and ebon lights come from staggers and the Sturdy
//!   Pyxis, which are not served, so they stay 0. What lights do in retail
//!   (the Sturdy Pyxis' contents: temporary items, cruor, experience, time)
//!   needs the Sturdy Pyxis, which is not served: the lights are counted
//!   and shown (the Conflux Surveyor's lines, the owned "Visitant Light
//!   Intensity" text), not spent (gap).
use crate::attributes::Attribute;
use std::sync::OnceLock;

pub const ATMA_SOURCE: &str = include_str!("../content/lsb/atma.tsv");
pub const LIGHTS_SOURCE: &str = include_str!("../content/lsb/abyssea-lights.tsv");

/// The cruor an infusion costs (LandSandBoat's `atmaPrice`).
pub const ATMA_PRICE: u32 = 100;
/// The cruor the first Lunar Abyssite costs (LandSandBoat's Cruor
/// Prospectors of Abyssea - Attohwa, Misareaux and Vunkerl).
pub const LUNAR_PRICE: u32 = 100_000;
/// The areas whose Cruor Prospector sells it.
pub const LUNAR_ZONES: [u16; 3] = [215, 216, 217];
/// At most three atma slots (three Lunar Abyssites).
pub const SLOTS: usize = 3;
/// The atma the record can hold (bits).
pub const ATMA_BITS: usize = 160;

/// Service menu actions (`warp_network::Choice::Abyssea`), beside
/// `abyssea::ACTIONS`: infuse atma `ATMA_BASE + index` (1-based table
/// index), purge all, buy the Lunar Abyssite.
pub const ATMA_BASE: u8 = 0x20;
pub const PURGE: u8 = 0xF0;
pub const BUY_LUNAR: u8 = 0xF1;

/// Texts the atma lines show: LandSandBoat's `IDs.lua` quotes (the
/// key item, the lights, LandSandBoat's `ATMA_INFUSED` and
/// `ALL_ATMA_PURGED` said to the character).
pub mod text {
    pub const OBTAINED_KEY_ITEM: &str = "Obtained key item: {name}.";
    pub const INFUSED: &str = "You expend {n} cruor and are now infused with {name}!";
    pub const PURGED_ALL: &str = "You have been purged of all infused atma.";
    pub const LIGHTS_1: &str =
        "Visitant Light Intensity Pearlescent: {0} / Ebon: {1} Golden: {2} / Silvery: {3}";
    pub const LIGHTS_2: &str = "Azure: {0} / Ruby: {1} / Amber: {2}";
}

/// The owned lines of atma, by number (`crate::owned_text`), read from
/// Abyssea - Vunkerl's message file (the Scars of Abyssea areas give the
/// same lines).
pub mod lines {
    use crate::owned_text::Line;
    /// The area whose message file gives them.
    pub const AREA: u16 = 217;
    /// What the Lunar Abyssite does.
    pub const LUNAR: Line = Line::new(AREA, 7400, 0);
    pub const ALREADY: Line = Line::new(AREA, 7429, 0);
    /// At most that many atma (the number).
    pub const TOO_MANY: Line = Line::new(AREA, 7430, 1);
    pub const NOT_CLEARED: Line = Line::new(AREA, 7438, 0);
}

/// An owned atma line as shown ("" when hidden).
pub fn say(line: crate::owned_text::Line) -> String {
    crate::owned_text::text(line, &Default::default())
}

/// One atma: its owned key item, LandSandBoat's modifiers and the
/// notorious monsters that yield it.
#[derive(Clone, Debug, PartialEq)]
pub struct Atma {
    /// 1-based table index (LandSandBoat's Infusionist event index).
    pub index: u8,
    pub key_item: u16,
    pub group: u8,
    pub name: &'static str,
    pub mods: Vec<(&'static str, i32)>,
    pub sources: Vec<(u16, &'static str)>,
}

fn parse_atma(text: &'static str) -> Result<Vec<Atma>, String> {
    let mut out: Vec<Atma> = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&'static str> = line.split('\t').collect();
        let ["atma", ki, group, name, mods, sources] = f[..] else {
            return Err(format!("atma row: {line}"));
        };
        let ki = ki
            .parse::<u16>()
            .map_err(|_| format!("atma key item: {line}"))?;
        if out.last().is_some_and(|a| a.key_item >= ki) {
            return Err(format!("atma rows out of key-item order: {line}"));
        }
        let mut m = Vec::new();
        for pair in mods.split(';').filter(|p| *p != "-") {
            let (k, v) = pair.split_once('=').ok_or("atma modifier")?;
            m.push((k, v.parse::<i32>().map_err(|_| "atma modifier value")?));
        }
        let mut s = Vec::new();
        for pair in sources.split(';').filter(|p| *p != "-") {
            let (z, n) = pair.split_once(':').ok_or("atma source")?;
            s.push((z.parse::<u16>().map_err(|_| "atma source zone")?, n));
        }
        let index = u8::try_from(out.len() + 1).map_err(|_| "too many atma")?;
        out.push(Atma {
            index,
            key_item: ki,
            group: group.parse().map_err(|_| "atma group")?,
            name,
            mods: m,
            sources: s,
        });
    }
    if out.len() > ATMA_BITS || u32::from(ATMA_BASE) + out.len() as u32 >= u32::from(PURGE) {
        return Err("atma table exceeds the record or the menu codes".into());
    }
    Ok(out)
}

/// Every atma, in key-item order.
pub fn atmas() -> &'static [Atma] {
    static T: OnceLock<Vec<Atma>> = OnceLock::new();
    T.get_or_init(|| parse_atma(ATMA_SOURCE).expect("re810 atma table"))
}
/// The atma of 1-based `index`.
pub fn atma(index: u8) -> Option<&'static Atma> {
    atmas().get(usize::from(index).checked_sub(1)?)
}
/// The atma a notorious monster named `name` of `zone` yields.
pub fn yields(zone: u16, name: &str) -> impl Iterator<Item = &'static Atma> + '_ {
    atmas().iter().filter(move |a| {
        a.sources
            .iter()
            .any(|(z, n)| *z == zone && n.eq_ignore_ascii_case(name))
    })
}

/// A service menu action code: whether it is one of this module's.
pub fn action(code: u8) -> bool {
    code == PURGE || code == BUY_LUNAR || code > ATMA_BASE && atma(code - ATMA_BASE).is_some()
}

/// What infused atma give, summed (engine stats only, see the notes).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    pub attributes: [i32; 7],
    pub attack: i32,
    pub accuracy: i32,
    pub evasion: i32,
    pub defense: i32,
    pub critical: i32,
}

impl Effects {
    /// The sum of the atma infused in `slots` (0: empty).
    pub fn of(slots: [u8; SLOTS]) -> Self {
        let mut e = Self::default();
        for a in slots.iter().filter_map(|i| atma(*i)) {
            for (k, v) in &a.mods {
                let attribute = |at: Attribute| at as usize;
                match *k {
                    "STR" => e.attributes[attribute(Attribute::Strength)] += v,
                    "DEX" => e.attributes[attribute(Attribute::Dexterity)] += v,
                    "VIT" => e.attributes[attribute(Attribute::Vitality)] += v,
                    "AGI" => e.attributes[attribute(Attribute::Agility)] += v,
                    "INT" => e.attributes[attribute(Attribute::Intelligence)] += v,
                    "MND" => e.attributes[attribute(Attribute::Mind)] += v,
                    "CHR" => e.attributes[attribute(Attribute::Charisma)] += v,
                    "ATT" => e.attack += v,
                    "ACC" => e.accuracy += v,
                    "EVA" => e.evasion += v,
                    "DEF" => e.defense += v,
                    "CRITHITRATE" => e.critical += v,
                    _ => {}
                }
            }
        }
        e
    }
    /// The modifiers of `a` the engine has no consumer for.
    pub fn unapplied(a: &Atma) -> Vec<&'static str> {
        a.mods
            .iter()
            .map(|(k, _)| *k)
            .filter(|k| {
                !matches!(
                    *k,
                    "STR"
                        | "DEX"
                        | "VIT"
                        | "AGI"
                        | "INT"
                        | "MND"
                        | "CHR"
                        | "ATT"
                        | "ACC"
                        | "EVA"
                        | "DEF"
                        | "CRITHITRATE"
                )
            })
            .collect()
    }
    /// `value` moved by `delta`, kept in `lo..=hi`.
    pub fn apply(value: u16, delta: i32, lo: u16, hi: u16) -> u16 {
        (i32::from(value) + delta).clamp(i32::from(lo), i32::from(hi)) as u16
    }
}

/// The seven lights, in LandSandBoat's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Pearlescent,
    Golden,
    Silvery,
    Ebon,
    Azure,
    Ruby,
    Amber,
}

impl Light {
    pub const ALL: [Self; 7] = [
        Self::Pearlescent,
        Self::Golden,
        Self::Silvery,
        Self::Ebon,
        Self::Azure,
        Self::Ruby,
        Self::Amber,
    ];
    pub fn word(self) -> &'static str {
        match self {
            Self::Pearlescent => "pearlescent",
            Self::Golden => "golden",
            Self::Silvery => "silvery",
            Self::Ebon => "ebon",
            Self::Azure => "azure",
            Self::Ruby => "ruby",
            Self::Amber => "amber",
        }
    }
    /// The owned intensity words of its message (`[a faint/a mild/a
    /// strong]`, `[a feeble/a faint/a mild/a strong/an intense]`).
    pub fn tier_word(self, tier: u8) -> &'static str {
        const THREE: [&str; 3] = ["a faint", "a mild", "a strong"];
        const FIVE: [&str; 5] = ["a feeble", "a faint", "a mild", "a strong", "an intense"];
        match self {
            Self::Azure | Self::Ruby | Self::Amber => FIVE[usize::from(tier.min(4))],
            _ => THREE[usize::from(tier.min(2))],
        }
    }
    fn key(self) -> &'static str {
        match self {
            Self::Pearlescent => "PEARL",
            Self::Golden => "GOLDEN",
            Self::Silvery => "SILVERY",
            Self::Ebon => "EBON",
            Self::Azure => "AZURE",
            Self::Ruby => "RUBY",
            Self::Amber => "AMBER",
        }
    }
    /// Its cap and highest message tier.
    pub fn cap(self) -> (u8, u8) {
        lights()
            .caps
            .iter()
            .find(|(k, _, _)| *k == self.key())
            .map_or((0, 0), |(_, c, t)| (*c, *t))
    }
}

/// How the killing blow landed (LandSandBoat's death types).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kill {
    Physical,
    Magical,
    WeaponSkill,
    MagicalWeaponSkill,
}

impl Kill {
    /// The light a defeat of this kind can give.
    pub fn light(self) -> Light {
        match self {
            Self::Physical => Light::Pearlescent,
            Self::Magical => Light::Azure,
            Self::WeaponSkill => Light::Ruby,
            Self::MagicalWeaponSkill => Light::Amber,
        }
    }
    /// The kind of a weapon skill's killing blow (by its retail id).
    pub fn of_weapon_skill(id: u16) -> Self {
        if lights().magical_ws.contains(&id) {
            Self::MagicalWeaponSkill
        } else {
            Self::WeaponSkill
        }
    }
}

struct Lights {
    rate: u8,
    caps: Vec<(&'static str, u8, u8)>,
    magical_ws: Vec<u16>,
    pearl_rare: Vec<&'static str>,
    azure_sure: Vec<&'static str>,
    /// zone, name, [azure, pearl, ruby, amber].
    rows: Vec<(u16, &'static str, [u8; 4])>,
}

fn parse_lights(text: &'static str) -> Result<Lights, String> {
    let mut t = Lights {
        rate: 0,
        caps: Vec::new(),
        magical_ws: Vec::new(),
        pearl_rare: Vec::new(),
        azure_sure: Vec::new(),
        rows: Vec::new(),
    };
    let n = |s: &str| s.parse::<u8>().map_err(|_| format!("lights number: {s}"));
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&'static str> = line.split('\t').collect();
        match f[..] {
            ["rate", r] => t.rate = n(r)?,
            ["cap", k, c, tier] => t.caps.push((k, n(c)?, n(tier)?)),
            ["magic-ws", ref ids @ ..] => {
                for id in ids {
                    t.magical_ws
                        .push(id.parse().map_err(|_| "lights weapon skill")?);
                }
            }
            ["pearl-2", name] => t.pearl_rare.push(name),
            ["azure-100", name] => t.azure_sure.push(name),
            ["light", z, name, azure, pearl, ruby, amber] => t.rows.push((
                z.parse().map_err(|_| "lights zone")?,
                name,
                [n(azure)?, n(pearl)?, n(ruby)?, n(amber)?],
            )),
            _ => return Err(format!("lights row: {line}")),
        }
    }
    if t.caps.len() != Light::ALL.len() || t.rate == 0 {
        return Err("lights table needs its rate and seven caps".into());
    }
    Ok(t)
}

fn lights() -> &'static Lights {
    static T: OnceLock<Lights> = OnceLock::new();
    T.get_or_init(|| parse_lights(LIGHTS_SOURCE).expect("re810 lights table"))
}

/// The table's amount of `light` for monster `name` of `zone` (0 none).
pub fn amount(zone: u16, name: &str, light: Light) -> u8 {
    lights()
        .rows
        .iter()
        .find(|(z, n, _)| *z == zone && n.eq_ignore_ascii_case(name))
        .map_or(0, |(_, _, a)| match light {
            Light::Azure => a[0],
            Light::Pearlescent => a[1],
            Light::Ruby => a[2],
            Light::Amber => a[3],
            _ => 0,
        })
}

/// The percent chance a defeat of monster `name` by `kill` gives its light
/// (LandSandBoat's drop rate: pearlescent at half rate, 2 % for five
/// monsters; azure always for five).
pub fn chance(name: &str, kill: Kill) -> u8 {
    let t = lights();
    match kill.light() {
        Light::Pearlescent if t.pearl_rare.iter().any(|n| n.eq_ignore_ascii_case(name)) => 2,
        Light::Pearlescent if t.rate > 10 => t.rate / 2,
        Light::Azure if t.azure_sure.iter().any(|n| n.eq_ignore_ascii_case(name)) => 100,
        _ => t.rate,
    }
}

/// The light a defeat gives: `draw(n)` is a uniform draw in `1..=n` (the
/// authority's seeded draws; a percent roll succeeds at `draw(100) <= p`,
/// as LandSandBoat's `math.randomInt(1, 100) <= rate`). `None` when the
/// monster gives none of that light or the roll fails.
pub fn light_drop(
    zone: u16,
    name: &str,
    kill: Kill,
    mut draw: impl FnMut(u8) -> u8,
) -> Option<(Light, u8)> {
    let light = kill.light();
    let amount = match amount(zone, name, light) {
        0 => return None,
        100 => {
            if draw(100) <= 20 {
                16 * draw(4)
            } else {
                16 * draw(2)
            }
        }
        50 => 16 * draw(2),
        a => a,
    };
    (draw(100) <= chance(name, kill)).then_some((light, amount))
}

/// The message tier of a gain (LandSandBoat's `addPlayerLights`).
pub fn tier(light: Light, amount: u8) -> u8 {
    let t = match amount {
        0..=8 => 0,
        9..=16 => 1,
        17..=32 => 2,
        33..=64 => 3,
        _ => 4,
    };
    t.min(light.cap().1)
}

/// Add `amount` of `light` to `lights` (capped); the new value.
pub fn add(lights: &mut [u8; 7], light: Light, amount: u8) -> u8 {
    let i = Light::ALL.iter().position(|l| *l == light).unwrap_or(0);
    lights[i] = lights[i].saturating_add(amount).min(light.cap().0);
    lights[i]
}

/// The two owned "Visitant Light Intensity" lines.
pub fn intensity_lines(lights: [u8; 7]) -> [String; 2] {
    let [pearl, golden, silvery, ebon, azure, ruby, amber] = lights;
    [
        text::LIGHTS_1
            .replace("{0}", &pearl.to_string())
            .replace("{1}", &ebon.to_string())
            .replace("{2}", &golden.to_string())
            .replace("{3}", &silvery.to_string()),
        text::LIGHTS_2
            .replace("{0}", &azure.to_string())
            .replace("{1}", &ruby.to_string())
            .replace("{2}", &amber.to_string()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_atma_table_follows_the_owned_key_items_and_its_monsters() {
        assert_eq!(atmas().len(), 145);
        let lion = atma(1).unwrap();
        assert_eq!((lion.key_item, lion.name), (1279, "Atma of the Lion"));
        assert_eq!(lion.sources, vec![(132, "Hadhayosh")]);
        assert_eq!(atmas()[99].key_item, 1378);
        assert_eq!(atmas()[100].key_item, 1655);
        assert_eq!(atmas().last().unwrap().key_item, 1699);
        // The five atma of the notorious monsters the population carries.
        for (zone, nm, name) in [
            (45, "Adze", "Atma of Calamity"),
            (217, "Hanuman", "Atma of the Avaricious Ape"),
            (218, "Hedjedjet", "Atma of the Scorpion Queen"),
            (218, "Cuijatender", "Atma of a Thousand Needles"),
            (253, "Kur", "Atma of Blighted Breath"),
        ] {
            let a: Vec<_> = yields(zone, nm).collect();
            assert_eq!(a.len(), 1, "{nm}");
            assert_eq!(a[0].name, name);
        }
        assert!(action(ATMA_BASE + 1) && action(ATMA_BASE + 145) && !action(ATMA_BASE + 146));
        assert!(action(PURGE) && action(BUY_LUNAR) && !action(ATMA_BASE));
        assert!(!crate::abyssea::ACTIONS.iter().any(|a| action(*a)));
    }

    #[test]
    fn infused_atma_sum_their_engine_stats_and_list_the_rest() {
        let stout = atmas()
            .iter()
            .find(|a| a.name == "Atma of the Stout Arm")
            .unwrap();
        let cloak = atmas()
            .iter()
            .find(|a| a.name == "Atma of Cloak and Dagger")
            .unwrap();
        let e = Effects::of([stout.index, cloak.index, 0]);
        assert_eq!(e.attributes[Attribute::Strength as usize], 40);
        assert_eq!((e.attack, e.accuracy, e.evasion), (50, 40, 40));
        assert_eq!(Effects::unapplied(stout), vec!["RATT"]);
        assert_eq!(Effects::of([0; SLOTS]), Effects::default());
        assert_eq!(Effects::apply(10, -40, 1, 999), 1);
    }

    #[test]
    fn lights_follow_the_killing_blow_and_their_caps() {
        assert_eq!(Kill::Physical.light(), Light::Pearlescent);
        assert_eq!(Kill::of_weapon_skill(19), Kill::MagicalWeaponSkill);
        assert_eq!(Kill::of_weapon_skill(32), Kill::WeaponSkill);
        // Konschtat's Ab Xzomit: pearlescent 5 at 2 %, ruby 16.
        assert_eq!(amount(15, "Ab xzomit", Light::Pearlescent), 5);
        assert_eq!(chance("Ab xzomit", Kill::Physical), 2);
        assert_eq!(chance("Deep Eye", Kill::Physical), 40);
        assert_eq!(chance("Deep Eye", Kill::Magical), 80);
        let got = light_drop(15, "Ab xzomit", Kill::WeaponSkill, |_| 1);
        assert_eq!(got, Some((Light::Ruby, 16)));
        assert_eq!(light_drop(15, "Ab xzomit", Kill::WeaponSkill, |n| n), None);
        // A random amount (100): 16 x 1..4 on a 20 % roll, else 16 x 1..2.
        let mut draws = [1, 4, 1].into_iter();
        let got = light_drop(15, "Ephemeral Clionid", Kill::Magical, |_| {
            draws.next().unwrap()
        });
        assert_eq!(got, Some((Light::Azure, 64)));
        assert_eq!(light_drop(15, "Nobody", Kill::Magical, |_| 1), None);
        let mut l = [0; 7];
        for _ in 0..30 {
            add(&mut l, Light::Pearlescent, 16);
            add(&mut l, Light::Azure, 64);
        }
        assert_eq!((l[0], l[4]), (230, 255));
        assert_eq!(tier(Light::Pearlescent, 64), 2);
        assert_eq!(tier(Light::Azure, 64), 3);
        assert_eq!(
            format!(
                "{} {} light",
                Light::Azure.tier_word(0),
                Light::Azure.word()
            ),
            "a feeble azure light"
        );
        assert_eq!(
            intensity_lines(l)[1],
            "Azure: 255 / Ruby: 0 / Amber: 0".to_string()
        );
    }
}
