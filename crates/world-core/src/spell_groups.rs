//! Each spell's magic type: the two letters that name its cast routines.
//!
//! In the original the server's cast-start message names the routine the
//! caster plays, `ca` + the magic type (`cawh`, `cabk`, `cabl`, `caso`,
//! `canj`, `casm`, `cage`, `cafa`), and its interrupt `sp` + the type; the
//! client holds no table of these names. LandSandBoat takes the type from the
//! spell's group, so the table is its `spell_list` groups
//! (`content/lsb/spell-groups.tsv`, GPL-3.0-or-later data; see its header).
//! The same rows give the spell's effect file (`animation`): it is not the
//! spell's id for some 300 spells (Protectra, Sneak, Erase, the teleports).
//! It is presentation only: no rule reads it.
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/spell-groups.tsv");

/// A magic type, by the two letters of its cast routines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MagicType {
    /// `wh`: white magic.
    White,
    /// `bk`: black magic.
    Black,
    /// `sm`: summoning magic.
    Summoning,
    /// `nj`: ninjutsu.
    Ninjutsu,
    /// `so`: songs.
    Song,
    /// `bl`: blue magic.
    Blue,
    /// `ge`: geomancy.
    Geomancy,
    /// `fa`: Trust magic.
    Trust,
}
impl MagicType {
    pub const ALL: [Self; 8] = [
        Self::White,
        Self::Black,
        Self::Summoning,
        Self::Ninjutsu,
        Self::Song,
        Self::Blue,
        Self::Geomancy,
        Self::Trust,
    ];
    /// The two letters of the type's cast routines.
    pub fn letters(self) -> [u8; 2] {
        match self {
            Self::White => *b"wh",
            Self::Black => *b"bk",
            Self::Summoning => *b"sm",
            Self::Ninjutsu => *b"nj",
            Self::Song => *b"so",
            Self::Blue => *b"bl",
            Self::Geomancy => *b"ge",
            Self::Trust => *b"fa",
        }
    }
    fn parse(text: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|t| t.letters() == text.as_bytes())
    }
}

type Row = (u16, MagicType, u16);
/// The table: (spell id, type, effect number or 0), sorted by id.
fn table() -> &'static [Row] {
    static TABLE: OnceLock<Vec<Row>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("spell group table"))
}

fn parse(source: &str) -> Result<Vec<Row>, String> {
    let mut rows: Vec<Row> = Vec::new();
    let mut header = false;
    for (n, line) in source.lines().enumerate() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if !header {
            if fields != ["id", "name", "type", "animation"] {
                return Err(format!("line {}: unexpected spell group header", n + 1));
            }
            header = true;
            continue;
        }
        let [id, name, kind, animation] = fields[..] else {
            return Err(format!("line {}: expected four columns", n + 1));
        };
        let id: u16 = id
            .parse()
            .map_err(|_| format!("line {}: bad spell id", n + 1))?;
        if name.is_empty() || name.trim() != name {
            return Err(format!("line {}: bad spell name", n + 1));
        }
        let kind = MagicType::parse(kind)
            .ok_or_else(|| format!("line {}: unknown magic type {kind:?}", n + 1))?;
        if rows.last().is_some_and(|(last, _, _)| *last >= id) {
            return Err(format!("line {}: ids must ascend", n + 1));
        }
        let animation: u16 = animation
            .parse()
            .map_err(|_| format!("line {}: bad effect number", n + 1))?;
        rows.push((id, kind, animation));
    }
    if rows.is_empty() {
        return Err("empty spell group table".into());
    }
    Ok(rows)
}

fn row(id: u16) -> Option<Row> {
    let table = table();
    table
        .binary_search_by_key(&id, |(i, _, _)| *i)
        .ok()
        .map(|at| table[at])
}

/// The magic type of spell `id`, if the table has it.
pub fn magic_type(id: u16) -> Option<MagicType> {
    row(id).map(|(_, kind, _)| kind)
}

/// The effect number of spell `id`: its effect file is 2800 + this. `None`
/// for a spell without one.
pub fn animation(id: u16) -> Option<u16> {
    row(id).map(|(_, _, a)| a).filter(|a| *a != 0)
}

/// The retail ids of the spells, songs, ninjutsu, Blue Magic, Geomancy,
/// helices and summons the engine casts.
pub fn castable() -> Vec<u16> {
    let mut ids: Vec<u16> = crate::spellbook::Spell::SHARED
        .iter()
        .map(|s| *s as u16)
        .chain(crate::bard_catalog::SongId::ALL.iter().map(|s| s.native()))
        .chain(crate::ninja_catalog::NINJUTSU.iter().map(|n| n.native))
        .chain(crate::blue_catalog::BLUE_MAGIC.iter().map(|b| b.native))
        .chain(crate::geomancy::spells().iter().map(|s| s.id))
        .chain([crate::rune_fencer::FOIL_SPELL, SUMMON])
        .chain(crate::scholar::HELIX.iter().map(|h| h.0))
        .chain(crate::dark_magic::Spell::EVERY.iter().map(|s| s.native()))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}
/// A summoning spell (Carbuncle): every summon has the same effect.
pub const SUMMON: u16 = 296;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses_and_types_the_spell_kinds() {
        assert!(table().len() > 800);
        assert_eq!(magic_type(1), Some(MagicType::White), "Cure");
        assert_eq!(magic_type(144), Some(MagicType::Black), "Fire");
        assert_eq!(magic_type(296), Some(MagicType::Summoning), "Carbuncle");
        assert_eq!(magic_type(338), Some(MagicType::Ninjutsu), "Utsusemi: Ichi");
        assert_eq!(magic_type(389), Some(MagicType::Song));
        assert_eq!(magic_type(577), Some(MagicType::Blue));
        assert_eq!(magic_type(768), Some(MagicType::Geomancy), "Indi-Regen");
        assert_eq!(magic_type(896), Some(MagicType::Trust));
        // Where the id range and the group differ, the group decides.
        assert_eq!(magic_type(355), Some(MagicType::Summoning), "Siren");
        assert_eq!(magic_type(356), Some(MagicType::White), "Paralyga");
        assert_eq!(magic_type(474), Some(MagicType::White), "Cura II");
        assert_eq!(magic_type(496), Some(MagicType::Black), "Firaja");
        assert_eq!(magic_type(505), Some(MagicType::Ninjutsu), "Gekka: Ichi");
        assert_eq!(magic_type(828), Some(MagicType::Black), "Fira");
        assert_eq!(magic_type(0), None);
        assert_eq!(magic_type(u16::MAX), None);
        for id in super::castable() {
            assert!(magic_type(id).is_some(), "{id}");
        }
        for t in MagicType::ALL {
            assert_eq!(
                MagicType::parse(std::str::from_utf8(&t.letters()).unwrap()),
                Some(t)
            );
        }
    }

    /// The effect file is not always the spell's id.
    #[test]
    fn a_spell_names_its_own_effect_file() {
        for (id, effect, name) in [
            (144, 144, "Fire"),
            (165, 165, "Thunder II"),
            (125, 127, "Protectra"),
            (137, 499, "Sneak"),
            (136, 498, "Invisible"),
            (143, 138, "Erase"),
            (274, 270, "Sleepga II"),
            (278, 784, "Geohelix"),
            (338, 338, "Utsusemi: Ichi"),
            (296, 288, "Carbuncle"),
            (524, 631, "Sandspin"),
        ] {
            assert_eq!(animation(id), Some(effect), "{name}");
        }
        assert_eq!(animation(287), None, "Klimaform has none");
        let none: Vec<u16> = castable()
            .into_iter()
            .filter(|id| animation(*id).is_none())
            .collect();
        assert!(none.len() < 12, "{none:?}");
    }

    #[test]
    fn the_parser_refuses_what_it_does_not_understand() {
        let good = "# c\nid\tname\ttype\tanimation\n1\tcure\twh\t1\n2\tcure_ii\twh\t1\n";
        assert_eq!(parse(good).unwrap().len(), 2);
        for bad in [
            "id\tname\n1\tcure\twh\t1\n",
            "id\tname\ttype\tanimation\n1\tcure\txx\t1\n",
            "id\tname\ttype\tanimation\n2\tcure\twh\t1\n1\tcure\twh\t1\n",
            "id\tname\ttype\tanimation\n1\tcure\twh\t1\n1\tcure\twh\t1\n",
            "id\tname\ttype\tanimation\n1\tcure\n",
            "id\tname\ttype\tanimation\nx\tcure\twh\t1\n",
            "id\tname\ttype\tanimation\n1\t\twh\t1\n",
            "id\tname\ttype\tanimation\n",
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }
}
