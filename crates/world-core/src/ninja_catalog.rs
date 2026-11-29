//! Ninjutsu candidate dictionary (`docs/NINJA_CENSUS.md`): the 33 retained
//! rows at NIN level 75 or below. Pure data plus validation; no runtime,
//! learning or admission. Ninja stays gated. Levels, names and elements are
//! retained native metadata leads; casting/recast values are deliberately
//! absent (they belong to the later runtime contract).

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Katon,
    Hyoton,
    Huton,
    Doton,
    Raiton,
    Suiton,
    Utsusemi,
    Jubaku,
    Hojo,
    Kurayami,
    Dokumori,
    Tonko,
    Monomi,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Elemental,
    Shadows,
    Enfeebling,
    Utility,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Element {
    Fire,
    Ice,
    Wind,
    Earth,
    Lightning,
    Water,
    Light,
    Dark,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ninjutsu {
    pub native: u16,
    pub level: u8,
    pub name: &'static str,
    pub family: Family,
    pub tier: u8,
    pub element: Element,
    /// Exact-name scroll item in the retained item resource; 0 when absent
    /// (an acquisition-qualified lead, not proof of non-release).
    pub scroll: u16,
}
const fn row(
    native: u16,
    level: u8,
    name: &'static str,
    family: Family,
    tier: u8,
    element: Element,
    scroll: u16,
) -> Ninjutsu {
    Ninjutsu {
        native,
        level,
        name,
        family,
        tier,
        element,
        scroll,
    }
}
pub const NINJUTSU: [Ninjutsu; 33] = [
    row(353, 9, "Tonko: Ichi", Family::Tonko, 1, Element::Wind, 4961),
    row(
        338,
        12,
        "Utsusemi: Ichi",
        Family::Utsusemi,
        1,
        Element::Wind,
        4946,
    ),
    row(
        320,
        15,
        "Katon: Ichi",
        Family::Katon,
        1,
        Element::Fire,
        4928,
    ),
    row(
        323,
        15,
        "Hyoton: Ichi",
        Family::Hyoton,
        1,
        Element::Ice,
        4931,
    ),
    row(
        326,
        15,
        "Huton: Ichi",
        Family::Huton,
        1,
        Element::Wind,
        4934,
    ),
    row(
        329,
        15,
        "Doton: Ichi",
        Family::Doton,
        1,
        Element::Earth,
        4937,
    ),
    row(
        332,
        15,
        "Raiton: Ichi",
        Family::Raiton,
        1,
        Element::Lightning,
        4940,
    ),
    row(
        335,
        15,
        "Suiton: Ichi",
        Family::Suiton,
        1,
        Element::Water,
        4943,
    ),
    row(
        347,
        19,
        "Kurayami: Ichi",
        Family::Kurayami,
        1,
        Element::Dark,
        4955,
    ),
    row(344, 23, "Hojo: Ichi", Family::Hojo, 1, Element::Earth, 4952),
    row(
        318,
        25,
        "Monomi: Ichi",
        Family::Monomi,
        1,
        Element::Wind,
        4964,
    ),
    row(
        350,
        27,
        "Dokumori: Ichi",
        Family::Dokumori,
        1,
        Element::Water,
        4958,
    ),
    row(
        341,
        30,
        "Jubaku: Ichi",
        Family::Jubaku,
        1,
        Element::Ice,
        4949,
    ),
    row(354, 34, "Tonko: Ni", Family::Tonko, 2, Element::Wind, 4962),
    row(
        339,
        37,
        "Utsusemi: Ni",
        Family::Utsusemi,
        2,
        Element::Wind,
        4947,
    ),
    row(321, 40, "Katon: Ni", Family::Katon, 2, Element::Fire, 4929),
    row(324, 40, "Hyoton: Ni", Family::Hyoton, 2, Element::Ice, 4932),
    row(327, 40, "Huton: Ni", Family::Huton, 2, Element::Wind, 4935),
    row(330, 40, "Doton: Ni", Family::Doton, 2, Element::Earth, 4938),
    row(
        333,
        40,
        "Raiton: Ni",
        Family::Raiton,
        2,
        Element::Lightning,
        4941,
    ),
    row(
        336,
        40,
        "Suiton: Ni",
        Family::Suiton,
        2,
        Element::Water,
        4944,
    ),
    row(
        348,
        44,
        "Kurayami: Ni",
        Family::Kurayami,
        2,
        Element::Dark,
        4956,
    ),
    row(345, 48, "Hojo: Ni", Family::Hojo, 2, Element::Earth, 4953),
    row(
        351,
        52,
        "Dokumori: Ni",
        Family::Dokumori,
        2,
        Element::Water,
        0,
    ),
    row(342, 55, "Jubaku: Ni", Family::Jubaku, 2, Element::Ice, 0),
    row(
        349,
        69,
        "Kurayami: San",
        Family::Kurayami,
        3,
        Element::Dark,
        0,
    ),
    row(346, 73, "Hojo: San", Family::Hojo, 3, Element::Earth, 0),
    row(322, 75, "Katon: San", Family::Katon, 3, Element::Fire, 4930),
    row(
        325,
        75,
        "Hyoton: San",
        Family::Hyoton,
        3,
        Element::Ice,
        4933,
    ),
    row(328, 75, "Huton: San", Family::Huton, 3, Element::Wind, 4936),
    row(
        331,
        75,
        "Doton: San",
        Family::Doton,
        3,
        Element::Earth,
        4939,
    ),
    row(
        334,
        75,
        "Raiton: San",
        Family::Raiton,
        3,
        Element::Lightning,
        4942,
    ),
    row(
        337,
        75,
        "Suiton: San",
        Family::Suiton,
        3,
        Element::Water,
        4945,
    ),
];
impl Family {
    pub fn kind(self) -> Kind {
        match self {
            Self::Katon => Kind::Elemental,
            Self::Hyoton => Kind::Elemental,
            Self::Huton => Kind::Elemental,
            Self::Doton => Kind::Elemental,
            Self::Raiton => Kind::Elemental,
            Self::Suiton => Kind::Elemental,
            Self::Utsusemi => Kind::Shadows,
            Self::Jubaku => Kind::Enfeebling,
            Self::Hojo => Kind::Enfeebling,
            Self::Kurayami => Kind::Enfeebling,
            Self::Dokumori => Kind::Enfeebling,
            Self::Tonko => Kind::Utility,
            Self::Monomi => Kind::Utility,
        }
    }
    /// The typed tool item consumed at payment. Ids and exact names are
    /// verified against the retained item resource (stack 99).
    pub fn tool_item(self) -> crate::inventory::Item {
        crate::inventory::Item::decode(u32::from(self.tool())).expect("validated Ninja tool")
    }
    /// Conventional per-family tool item (native id). A census lead.
    pub fn tool(self) -> u16 {
        match self {
            Self::Katon => 1161,
            Self::Hyoton => 1164,
            Self::Huton => 1167,
            Self::Doton => 1170,
            Self::Raiton => 1173,
            Self::Suiton => 1176,
            Self::Utsusemi => 1179,
            Self::Jubaku => 1182,
            Self::Hojo => 1185,
            Self::Kurayami => 1188,
            Self::Dokumori => 1191,
            Self::Tonko => 1194,
            Self::Monomi => 2553,
        }
    }
}
pub fn by_native(native: u16) -> Option<&'static Ninjutsu> {
    NINJUTSU.iter().find(|n| n.native == native)
}
/// The typed scroll item teaching this row; `None` for the four rows without
/// an exact-name retained scroll (acquisition-qualified).
pub fn scroll_item(n: &Ninjutsu) -> Option<crate::inventory::Item> {
    (n.scroll != 0).then(|| {
        crate::inventory::Item::decode(u32::from(n.scroll)).expect("validated ninjutsu scroll")
    })
}
/// The row a typed scroll teaches.
pub fn by_scroll(item: crate::inventory::Item) -> Option<&'static Ninjutsu> {
    NINJUTSU
        .iter()
        .find(|n| n.scroll != 0 && u32::from(n.scroll) == item as u32)
}
pub fn index(native: u16) -> Option<usize> {
    NINJUTSU.iter().position(|n| n.native == native)
}
pub fn validate_definition() -> Result<(), String> {
    let mut seen = std::collections::BTreeSet::new();
    for (i, n) in NINJUTSU.iter().enumerate() {
        if !seen.insert(n.native)
            || n.level == 0
            || n.level > 75
            || !(1..=3).contains(&n.tier)
            || i > 0 && (NINJUTSU[i - 1].level, NINJUTSU[i - 1].native) >= (n.level, n.native)
        {
            return Err(format!("Invalid ninjutsu row {}", n.native));
        }
        let prefix = n.name.split(':').next().unwrap_or("");
        if prefix != format!("{:?}", n.family) {
            return Err(format!("Ninjutsu family differs from {}", n.name));
        }
        if crate::inventory::Item::decode(u32::from(n.family.tool()))
            .map(|t| t as u32 != u32::from(n.family.tool()))
            .unwrap_or(true)
        {
            return Err(format!("Ninjutsu tool is not a typed item for {}", n.name));
        }
    }
    for n in &NINJUTSU {
        if n.scroll != 0
            && crate::inventory::Item::decode(u32::from(n.scroll))
                .map(|i| i.label() != n.name)
                .unwrap_or(true)
        {
            return Err(format!("Ninjutsu scroll differs for {}", n.name));
        }
    }
    let tools: std::collections::BTreeSet<_> = NINJUTSU
        .iter()
        .map(|n| n.family.tool_item().label())
        .collect();
    if tools.len() != 13 {
        return Err("Ninjutsu tool census differs".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ninjutsu_dictionary_is_the_census_and_validates() {
        validate_definition().unwrap();
        assert_eq!(NINJUTSU.len(), 33);
        assert_eq!(NINJUTSU.iter().filter(|n| n.scroll == 0).count(), 4);
        let ni = by_native(crate::ninja_shadows::NI).unwrap();
        assert_eq!((ni.family, ni.tier, ni.level), (Family::Utsusemi, 2, 37));
        assert_eq!(by_native(crate::ninja_shadows::ICHI).unwrap().level, 12);
        assert_eq!(by_native(320).unwrap().family.kind(), Kind::Elemental);
        assert_eq!(by_native(320).unwrap().element, Element::Fire);
        assert_eq!(Family::Utsusemi.tool(), 1179);
        assert!(by_native(340).is_none(), "Utsusemi: San is level 100");
    }
}
