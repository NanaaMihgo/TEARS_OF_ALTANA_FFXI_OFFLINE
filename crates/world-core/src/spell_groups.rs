//! Each spell's magic type: the two letters that name its cast routines.
//!
//! In the original the server's cast-start message names the routine the
//! caster plays, `ca` + the magic type (`cawh`, `cabk`, `cabl`, `caso`,
//! `canj`, `casm`, `cage`, `cafa`), and its interrupt `sp` + the type; the
//! client holds no table of these names. LandSandBoat takes the type from the
//! spell's group, so the table is its `spell_list` groups
//! (`content/lsb/spell-groups.tsv`, GPL-3.0-or-later data; see its header).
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

/// The table: (spell id, type), sorted by id.
fn table() -> &'static [(u16, MagicType)] {
    static TABLE: OnceLock<Vec<(u16, MagicType)>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("spell group table"))
}

fn parse(source: &str) -> Result<Vec<(u16, MagicType)>, String> {
    let mut rows: Vec<(u16, MagicType)> = Vec::new();
    let mut header = false;
    for (n, line) in source.lines().enumerate() {
        if line.starts_with('#') || line.is_empty() {
            continue;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        if !header {
            if fields != ["id", "name", "type"] {
                return Err(format!("line {}: unexpected spell group header", n + 1));
            }
            header = true;
            continue;
        }
        let [id, name, kind] = fields[..] else {
            return Err(format!("line {}: expected three columns", n + 1));
        };
        let id: u16 = id
            .parse()
            .map_err(|_| format!("line {}: bad spell id", n + 1))?;
        if name.is_empty() || name.trim() != name {
            return Err(format!("line {}: bad spell name", n + 1));
        }
        let kind = MagicType::parse(kind)
            .ok_or_else(|| format!("line {}: unknown magic type {kind:?}", n + 1))?;
        if rows.last().is_some_and(|(last, _)| *last >= id) {
            return Err(format!("line {}: ids must ascend", n + 1));
        }
        rows.push((id, kind));
    }
    if rows.is_empty() {
        return Err("empty spell group table".into());
    }
    Ok(rows)
}

/// The magic type of spell `id`, if the table has it.
pub fn magic_type(id: u16) -> Option<MagicType> {
    let table = table();
    table
        .binary_search_by_key(&id, |(i, _)| *i)
        .ok()
        .map(|at| table[at].1)
}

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
        for t in MagicType::ALL {
            assert_eq!(
                MagicType::parse(std::str::from_utf8(&t.letters()).unwrap()),
                Some(t)
            );
        }
    }

    #[test]
    fn the_parser_refuses_what_it_does_not_understand() {
        let good = "# c\nid\tname\ttype\n1\tcure\twh\n2\tcure_ii\twh\n";
        assert_eq!(parse(good).unwrap().len(), 2);
        for bad in [
            "id\tname\n1\tcure\twh\n",
            "id\tname\ttype\n1\tcure\txx\n",
            "id\tname\ttype\n2\tcure\twh\n1\tcure\twh\n",
            "id\tname\ttype\n1\tcure\twh\n1\tcure\twh\n",
            "id\tname\ttype\n1\tcure\n",
            "id\tname\ttype\nx\tcure\twh\n",
            "id\tname\ttype\n1\t\twh\n",
            "id\tname\ttype\n",
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }
}
