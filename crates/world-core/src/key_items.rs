//! Typed key items (`docs/ZILART_INVENTORY.md` foundation 2): a persisted set
//! distinct from inventory items. Codes are this engine's own stable ids, not
//! retail key-item ids (the key-item resource is not retained). Granting paths
//! belong to future mission content; nothing grants them yet.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyItem {
    MapOfNorg,
    SacrificialChamberKey,
    DarkFragment,
    EarthFragment,
    FireFragment,
    IceFragment,
    LightFragment,
    LightningFragment,
    WaterFragment,
    WindFragment,
    PrismaticFragment,
    CeruleanCrystal,
    ShardOfApathy,
    ShardOfArrogance,
    ShardOfCowardice,
    ShardOfEnvy,
    ShardOfRage,
    WhisperOfTheWyrmking,
    DemSliver,
    HollaSliver,
    MeaSliver,
    // Chains of Promathia (checkpoint 27B), appended in the spare KEY1 bits;
    // the 21 Rise of the Zilart codes above are unchanged.
    MysteriousAmulet,
    LightOfHolla,
    LightOfDem,
    LightOfMea,
    // Chapter 5 (checkpoint 27G): the Desires of Emptiness win.
    LightOfVahzl,
    // Chapter 7 (checkpoint 27I): The Warrior's Path win.
    LightOfAltaieu,
    // Treasures of Aht Urhgan (checkpoint 28B), appended in the spare KEY1
    // bits 27-29; every earlier code is unchanged.
    SuppliesPackage,
    PscWildcatBadge,
    RaillefalsLetter,
    // Checkpoint 28C (Westerly Winds), bit 30.
    RaillefalsNote,
    // Checkpoint 28D, bits 31-34: Undersea Scouting's compass, Royal
    // Puppeteer's acid (a field drop, standing in for BG-Wiki's tradeable
    // item) and vial, and Lost Kingdom's coin.
    AstralCompass,
    JodysAcid,
    VialOfSpectralScent,
    EphramadianGoldCoin,
    // Checkpoint 28G, bits 35-37: Prevalence of Pirates' Periqia permit,
    // Testing the Waters' percipient eye and Gaze of the Saboteur's
    // Luminian dagger.
    PeriqiaPermit,
    PercipientEye,
    LuminianDagger,
    // Checkpoint 28H, bits 38-40: Stirrings of War's Allied Council
    // Summons, Light of Judgment's Nyzul Isle route and Fangs of the Lion's
    // mythril mirror.
    AlliedCouncilSummons,
    NyzulIsleRoute,
    MythrilMirror,
    // Gate N2, bits 41-51: the Bastok and Windurst nation missions
    // (`nation_events`). The names are engine-authored from the owned
    // dialogue that hands each one over (the key-item resource is not
    // retained); every earlier code is unchanged.
    ZeruhnReport,
    DarkManaOrbs,
    GlowingManaOrbs,
    FoodOfferings,
    CrystalLineReport,
    LetterOfIntroduction,
    KindredReport,
    LapisCoral,
    HideoutKey,
    MagicDoll,
    ZubabasCharm,
    LetterToTheAmbassador,
    // Gate N3, bits 53-58: ranks 4 and 5 (Magicite and the Fei'Yin seal). Engine-authored names from the owned dialogue, as N2.
    ArchducalAudiencePermit,
    LetterToAldo,
    SilverBell,
    EmbassyDispatch,
    NewFeiYinSeal,
    BurntSeal,
    // Gate N5, bits 59-61: ranks 6 and 7. Engine-authored names from the
    // owned dialogue, as N2/N3: the moonpebble the Talekeeper claims to have
    // found (Bastok 6-1, 172/200 and 234/182, where the moonpebble's legend
    // is told), Werei's letter (Bastok 7-2, 237/766 and 234/177, where the
    // letter is named as Werei's) and the laboratory key (Windurst 6-1,
    // 240/456, where the key is handed over).
    AltepaMoonpebble,
    LetterFromWerei,
    LaboratoryKey,
    // Gate N6, codes 62-72: Windurst ranks 8-10. Engine-authored names from
    // the owned dialogue (the messages print each item through a parameter):
    // the magic doll Star Seeker (8-1, 238/752), the five ministers' rings
    // (8-2, 241/588), the forbidden glove Shantotto makes of them (239/397,
    // 239/399), Zonpa-Zippa's letter (9-1, 153/13) and the three verses
    // (9-2, 242/384). Codes 64 onward are carried by
    // the KEY2 record layout.
    StarSeeker,
    ManusteryRing,
    OrasteryRing,
    OptisteryRing,
    RhinosteryRing,
    AurasteryRing,
    ForbiddenGlove,
    LetterFromZonpaZippa,
    VerseOfRoMaeve,
    VerseOfTheOracles,
    VerseOfUggalepih,
    /// Owned key-item identity28, distinct from this stable engine code73.
    CrackedManaOrb,
    // Windurst1-2 individual owned identities; stable engine codes74..86.
    DarkManaOrbFirst,
    DarkManaOrbSecond,
    DarkManaOrbThird,
    DarkManaOrbFourth,
    DarkManaOrbFifth,
    DarkManaOrbSixth,
    GlowingManaOrbFirst,
    GlowingManaOrbSecond,
    GlowingManaOrbThird,
    GlowingManaOrbFourth,
    GlowingManaOrbFifth,
    GlowingManaOrbSixth,
    SoutheasternStarCharm,
    // re750: Wings of the Goddess, appended (code 87): the Cavernous Maw
    // unlock that opens the Shadowreign areas (`crate::shadowreign`).
    PureWhiteFeather,
    // re791: Beyond Infinity, appended (codes 88, 89): the clasp the Nomad
    // Moogle gives, and the gem it becomes once its trial is won.
    SoulGemClasp,
    SoulGem,
    // re794: retail merits, appended (code 90): the Nomad Moogle's Limit
    // Breaker, which lets a level-75+ main job switch to limit points.
    LimitBreaker,
    // re799: job points, appended (code 91): the Nomad Moogle's Job
    // Breaker, which lets a level-99 main job earn capacity points.
    JobBreaker,
    // Bastok 1-2: the device Cid lends, before and after the geyser; codes
    // 92 and 93 (KEY2).
    BlueAcidityTester,
    RedAcidityTester,
}
impl KeyItem {
    pub const ALL: [Self; 94] = [
        Self::MapOfNorg,
        Self::SacrificialChamberKey,
        Self::DarkFragment,
        Self::EarthFragment,
        Self::FireFragment,
        Self::IceFragment,
        Self::LightFragment,
        Self::LightningFragment,
        Self::WaterFragment,
        Self::WindFragment,
        Self::PrismaticFragment,
        Self::CeruleanCrystal,
        Self::ShardOfApathy,
        Self::ShardOfArrogance,
        Self::ShardOfCowardice,
        Self::ShardOfEnvy,
        Self::ShardOfRage,
        Self::WhisperOfTheWyrmking,
        Self::DemSliver,
        Self::HollaSliver,
        Self::MeaSliver,
        Self::MysteriousAmulet,
        Self::LightOfHolla,
        Self::LightOfDem,
        Self::LightOfMea,
        Self::LightOfVahzl,
        Self::LightOfAltaieu,
        Self::SuppliesPackage,
        Self::PscWildcatBadge,
        Self::RaillefalsLetter,
        Self::RaillefalsNote,
        Self::AstralCompass,
        Self::JodysAcid,
        Self::VialOfSpectralScent,
        Self::EphramadianGoldCoin,
        Self::PeriqiaPermit,
        Self::PercipientEye,
        Self::LuminianDagger,
        Self::AlliedCouncilSummons,
        Self::NyzulIsleRoute,
        Self::MythrilMirror,
        Self::ZeruhnReport,
        Self::DarkManaOrbs,
        Self::GlowingManaOrbs,
        Self::FoodOfferings,
        Self::CrystalLineReport,
        Self::LetterOfIntroduction,
        Self::KindredReport,
        Self::LapisCoral,
        Self::HideoutKey,
        Self::MagicDoll,
        Self::ZubabasCharm,
        Self::LetterToTheAmbassador,
        Self::ArchducalAudiencePermit,
        Self::LetterToAldo,
        Self::SilverBell,
        Self::EmbassyDispatch,
        Self::NewFeiYinSeal,
        Self::BurntSeal,
        Self::AltepaMoonpebble,
        Self::LetterFromWerei,
        Self::LaboratoryKey,
        Self::StarSeeker,
        Self::ManusteryRing,
        Self::OrasteryRing,
        Self::OptisteryRing,
        Self::RhinosteryRing,
        Self::AurasteryRing,
        Self::ForbiddenGlove,
        Self::LetterFromZonpaZippa,
        Self::VerseOfRoMaeve,
        Self::VerseOfTheOracles,
        Self::VerseOfUggalepih,
        Self::CrackedManaOrb,
        Self::DarkManaOrbFirst,
        Self::DarkManaOrbSecond,
        Self::DarkManaOrbThird,
        Self::DarkManaOrbFourth,
        Self::DarkManaOrbFifth,
        Self::DarkManaOrbSixth,
        Self::GlowingManaOrbFirst,
        Self::GlowingManaOrbSecond,
        Self::GlowingManaOrbThird,
        Self::GlowingManaOrbFourth,
        Self::GlowingManaOrbFifth,
        Self::GlowingManaOrbSixth,
        Self::SoutheasternStarCharm,
        Self::PureWhiteFeather,
        Self::SoulGemClasp,
        Self::SoulGem,
        Self::LimitBreaker,
        Self::JobBreaker,
        Self::BlueAcidityTester,
        Self::RedAcidityTester,
    ];
    /// re750: the Wings of the Goddess key items.
    pub const WINGS: [Self; 1] = [Self::PureWhiteFeather];
    /// re791: the Beyond Infinity key items (`limit_break::beyond`); re799:
    /// the Limit Breaker and the Job Breaker join them, so neither needs the
    /// Zilart policy.
    pub const BEYOND: [Self; 4] = [
        Self::SoulGemClasp,
        Self::SoulGem,
        Self::LimitBreaker,
        Self::JobBreaker,
    ];
    pub fn beyond(self) -> bool {
        Self::BEYOND.contains(&self)
    }
    pub fn wings(self) -> bool {
        Self::WINGS.contains(&self)
    }
    /// Gate N2: the Bastok and Windurst nation-mission key items.
    pub const NATION: [Self; 48] = [
        Self::ZeruhnReport,
        Self::DarkManaOrbs,
        Self::GlowingManaOrbs,
        Self::FoodOfferings,
        Self::CrystalLineReport,
        Self::LetterOfIntroduction,
        Self::KindredReport,
        Self::LapisCoral,
        Self::HideoutKey,
        Self::MagicDoll,
        Self::ZubabasCharm,
        Self::LetterToTheAmbassador,
        Self::ArchducalAudiencePermit,
        Self::LetterToAldo,
        Self::SilverBell,
        Self::EmbassyDispatch,
        Self::NewFeiYinSeal,
        Self::BurntSeal,
        Self::AltepaMoonpebble,
        Self::LetterFromWerei,
        Self::LaboratoryKey,
        Self::StarSeeker,
        Self::ManusteryRing,
        Self::OrasteryRing,
        Self::OptisteryRing,
        Self::RhinosteryRing,
        Self::AurasteryRing,
        Self::ForbiddenGlove,
        Self::LetterFromZonpaZippa,
        Self::VerseOfRoMaeve,
        Self::VerseOfTheOracles,
        Self::VerseOfUggalepih,
        Self::CrackedManaOrb,
        Self::DarkManaOrbFirst,
        Self::DarkManaOrbSecond,
        Self::DarkManaOrbThird,
        Self::DarkManaOrbFourth,
        Self::DarkManaOrbFifth,
        Self::DarkManaOrbSixth,
        Self::GlowingManaOrbFirst,
        Self::GlowingManaOrbSecond,
        Self::GlowingManaOrbThird,
        Self::GlowingManaOrbFourth,
        Self::GlowingManaOrbFifth,
        Self::GlowingManaOrbSixth,
        Self::SoutheasternStarCharm,
        Self::BlueAcidityTester,
        Self::RedAcidityTester,
    ];
    pub fn nation(self) -> bool {
        Self::NATION.contains(&self)
    }
    /// The Chains of Promathia key items; the rest belong to Rise of the Zilart.
    pub const PROMATHIA: [Self; 6] = [
        Self::MysteriousAmulet,
        Self::LightOfHolla,
        Self::LightOfDem,
        Self::LightOfMea,
        Self::LightOfVahzl,
        Self::LightOfAltaieu,
    ];
    pub fn promathia(self) -> bool {
        Self::PROMATHIA.contains(&self)
    }
    /// The Treasures of Aht Urhgan key items (28B; Raillefal's Note 28C;
    /// the compass, acid, vial and coin 28D; the permit, eye and dagger
    /// 28G; the summons, route and mirror 28H).
    pub const AHT_URHGAN: [Self; 14] = [
        Self::SuppliesPackage,
        Self::PscWildcatBadge,
        Self::RaillefalsLetter,
        Self::RaillefalsNote,
        Self::AstralCompass,
        Self::JodysAcid,
        Self::VialOfSpectralScent,
        Self::EphramadianGoldCoin,
        Self::PeriqiaPermit,
        Self::PercipientEye,
        Self::LuminianDagger,
        Self::AlliedCouncilSummons,
        Self::NyzulIsleRoute,
        Self::MythrilMirror,
    ];
    pub fn aht_urhgan(self) -> bool {
        Self::AHT_URHGAN.contains(&self)
    }
    fn bit(self) -> u128 {
        1 << (self as u8)
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::BlueAcidityTester => "Blue acidity tester",
            Self::RedAcidityTester => "Red acidity tester",
            Self::MapOfNorg => "Map of Norg",
            Self::SacrificialChamberKey => "Sacrificial Chamber Key",
            Self::DarkFragment => "Dark Fragment",
            Self::EarthFragment => "Earth Fragment",
            Self::FireFragment => "Fire Fragment",
            Self::IceFragment => "Ice Fragment",
            Self::LightFragment => "Light Fragment",
            Self::LightningFragment => "Lightning Fragment",
            Self::WaterFragment => "Water Fragment",
            Self::WindFragment => "Wind Fragment",
            Self::PrismaticFragment => "Prismatic Fragment",
            Self::CeruleanCrystal => "Cerulean Crystal",
            Self::ShardOfApathy => "Shard of Apathy",
            Self::ShardOfArrogance => "Shard of Arrogance",
            Self::ShardOfCowardice => "Shard of Cowardice",
            Self::ShardOfEnvy => "Shard of Envy",
            Self::ShardOfRage => "Shard of Rage",
            Self::WhisperOfTheWyrmking => "Whisper of the Wyrmking",
            Self::DemSliver => "Dem Sliver",
            Self::HollaSliver => "Holla Sliver",
            Self::MeaSliver => "Mea Sliver",
            Self::MysteriousAmulet => "Mysterious Amulet",
            Self::LightOfHolla => "Light of Holla",
            Self::LightOfDem => "Light of Dem",
            Self::LightOfMea => "Light of Mea",
            Self::LightOfVahzl => "Light of Vahzl",
            Self::LightOfAltaieu => "Light of Al'Taieu",
            Self::SuppliesPackage => "Supplies Package",
            Self::PscWildcatBadge => "PSC Wildcat Badge",
            Self::RaillefalsLetter => "Raillefal's Letter",
            Self::RaillefalsNote => "Raillefal's Note",
            Self::AstralCompass => "Astral Compass",
            Self::JodysAcid => "Jody's Acid",
            Self::VialOfSpectralScent => "Vial of Spectral Scent",
            Self::EphramadianGoldCoin => "Ephramadian Gold Coin",
            Self::PeriqiaPermit => "Periqia Assault Area Entry Permit",
            Self::PercipientEye => "Percipient Eye",
            Self::LuminianDagger => "Luminian Dagger",
            Self::AlliedCouncilSummons => "Allied Council Summons",
            Self::NyzulIsleRoute => "Nyzul Isle Route",
            Self::MythrilMirror => "Mythril Mirror",
            Self::ZeruhnReport => "Zeruhn Report",
            Self::DarkManaOrbs => "Dark Mana Orbs",
            Self::GlowingManaOrbs => "Glowing Mana Orbs",
            Self::FoodOfferings => "Food Offerings",
            Self::CrystalLineReport => "Crystal Line Report",
            Self::LetterOfIntroduction => "Letter of Introduction",
            Self::KindredReport => "Kindred Report",
            Self::LapisCoral => "Lapis Coral",
            Self::HideoutKey => "Hideout Key",
            Self::MagicDoll => "Magic Doll",
            Self::ZubabasCharm => "Zubaba's Charm",
            Self::LetterToTheAmbassador => "Letter to the Ambassador",
            Self::ArchducalAudiencePermit => "Archducal Audience Permit",
            Self::LetterToAldo => "Letter to Aldo",
            Self::SilverBell => "Silver Bell",
            Self::EmbassyDispatch => "Embassy Dispatch",
            Self::NewFeiYinSeal => "New Fei'Yin Seal",
            Self::BurntSeal => "Burnt Seal",
            Self::AltepaMoonpebble => "Altepa Moonpebble",
            Self::LetterFromWerei => "Letter from Werei",
            Self::LaboratoryKey => "Laboratory Key",
            Self::StarSeeker => "Star Seeker",
            Self::ManusteryRing => "Manustery Ring",
            Self::OrasteryRing => "Orastery Ring",
            Self::OptisteryRing => "Optistery Ring",
            Self::RhinosteryRing => "Rhinostery Ring",
            Self::AurasteryRing => "Aurastery Ring",
            Self::ForbiddenGlove => "Forbidden Glove",
            Self::LetterFromZonpaZippa => "Letter from Zonpa-Zippa",
            Self::VerseOfRoMaeve => "Verse of Ro'Maeve",
            Self::VerseOfTheOracles => "Verse of the Oracles",
            Self::VerseOfUggalepih => "Verse of Uggalepih",
            Self::CrackedManaOrb => "cracked Mana Orb",
            Self::DarkManaOrbFirst => "first dark Mana Orb",
            Self::DarkManaOrbSecond => "second dark Mana Orb",
            Self::DarkManaOrbThird => "third dark Mana Orb",
            Self::DarkManaOrbFourth => "fourth dark Mana Orb",
            Self::DarkManaOrbFifth => "fifth dark Mana Orb",
            Self::DarkManaOrbSixth => "sixth dark Mana Orb",
            Self::GlowingManaOrbFirst => "first glowing Mana Orb",
            Self::GlowingManaOrbSecond => "second glowing Mana Orb",
            Self::GlowingManaOrbThird => "third glowing Mana Orb",
            Self::GlowingManaOrbFourth => "fourth glowing Mana Orb",
            Self::GlowingManaOrbFifth => "fifth glowing Mana Orb",
            Self::GlowingManaOrbSixth => "sixth glowing Mana Orb",
            Self::SoutheasternStarCharm => "southeastern star charm",
            Self::PureWhiteFeather => "Pure White Feather",
            Self::SoulGemClasp => "soul gem clasp",
            Self::SoulGem => "soul gem",
            Self::LimitBreaker => "Limit Breaker",
            Self::JobBreaker => "Job Breaker",
        }
    }
}

pub const RECORD_SIZE: usize = 16;
/// The original layout: eight magic bytes and a `u64` of codes 0-63.
const MAGIC: &[u8; 8] = b"FFXIKEY1";
/// Gate N6: the extended layout, chosen only while a code of 64 or above is
/// held: four magic bytes and 96 code bits (codes 0-95) in the same 16-byte
/// extent. Every set whose codes all fit in 0-63 keeps its exact KEY1 bytes,
/// so no save written before N6 changes and the save layout is untouched.
const MAGIC2: &[u8; 4] = b"FKY2";
/// The highest code count the extent can carry (KEY2).
pub const CAPACITY: usize = 96;
const _: () = assert!(KeyItem::ALL.len() <= CAPACITY);
const MASK: u128 = (1 << KeyItem::ALL.len()) - 1;
const LOW: u128 = u64::MAX as u128;

/// A key item held, of either of the character's two records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Held {
    /// One of [`KeyItems`].
    Own(KeyItem),
    /// One of the quest log's, by its retail number.
    Quest(u16),
}
impl Held {
    pub fn name(self) -> String {
        match self {
            Self::Own(k) => k.label().to_owned(),
            Self::Quest(k) => crate::quest_log::key_item_name(k),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyItems {
    held: u128,
}
impl KeyItems {
    pub fn used(&self) -> bool {
        self.held != 0
    }
    pub fn has(&self, k: KeyItem) -> bool {
        self.held & k.bit() != 0
    }
    /// `false` if already held.
    pub fn grant(&mut self, k: KeyItem) -> bool {
        if self.has(k) {
            return false;
        }
        self.held |= k.bit();
        true
    }
    /// `false` if not held.
    pub fn take(&mut self, k: KeyItem) -> bool {
        if !self.has(k) {
            return false;
        }
        self.held &= !k.bit();
        true
    }
    /// Whether any Chains of Promathia key item is held.
    pub fn promathia_used(&self) -> bool {
        self.held().any(KeyItem::promathia)
    }
    /// Whether any Rise of the Zilart key item is held (Gate N2: the
    /// nation-mission key items are their own family).
    pub fn zilart_used(&self) -> bool {
        self.held()
            .any(|k| !k.promathia() && !k.aht_urhgan() && !k.nation() && !k.wings() && !k.beyond())
    }
    /// Gate N2: whether any Bastok/Windurst nation-mission key item is held.
    pub fn nation_used(&self) -> bool {
        self.held().any(KeyItem::nation)
    }
    /// Whether any Treasures of Aht Urhgan key item is held (28B).
    pub fn aht_urhgan_used(&self) -> bool {
        self.held().any(KeyItem::aht_urhgan)
    }
    /// Only the Treasures of Aht Urhgan key items of this set.
    pub fn aht_urhgan_only(&self) -> Self {
        let mut out = Self::default();
        for k in self.held().filter(|k| k.aht_urhgan()) {
            out.grant(k);
        }
        out
    }
    pub fn held(&self) -> impl Iterator<Item = KeyItem> + '_ {
        KeyItem::ALL.into_iter().filter(|k| self.has(*k))
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.held & !MASK != 0 {
            return Err("Unknown key item".into());
        }
        Ok(())
    }
    /// All zero while none are held; KEY1 while every held code is below 64,
    /// else (Gate N6) KEY2.
    pub fn encode(&self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if self.held & !LOW == 0 {
            if self.used() {
                b[..8].copy_from_slice(MAGIC);
                b[8..16].copy_from_slice(&(self.held as u64).to_le_bytes());
            }
        } else {
            b[..4].copy_from_slice(MAGIC2);
            b[4..16].copy_from_slice(&self.held.to_le_bytes()[..12]);
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid key item record extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        let held = if &b[..8] == MAGIC {
            u128::from(u64::from_le_bytes(b[8..16].try_into().unwrap()))
        } else if &b[..4] == MAGIC2 {
            let mut wide = [0; 16];
            wide[..12].copy_from_slice(&b[4..16]);
            u128::from_le_bytes(wide)
        } else {
            return Err("Invalid key item record header".into());
        };
        let out = Self { held };
        // Canonical only: a KEY2 record must hold a code of 64 or above.
        if out.encode()? != b {
            return Err("Noncanonical key item record".into());
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn key_items_grant_take_and_round_trip_canonically() {
        let mut k = KeyItems::default();
        assert_eq!(k.encode().unwrap(), [0; RECORD_SIZE]);
        assert!(k.grant(KeyItem::MapOfNorg));
        assert!(!k.grant(KeyItem::MapOfNorg));
        assert!(k.grant(KeyItem::MeaSliver));
        assert_eq!(
            k.held().collect::<Vec<_>>(),
            vec![KeyItem::MapOfNorg, KeyItem::MeaSliver]
        );
        assert_eq!(KeyItems::decode(&k.encode().unwrap()).unwrap(), k);
        assert!(k.take(KeyItem::MapOfNorg));
        assert!(!k.take(KeyItem::MapOfNorg));
        // Gate N6: code 63 is a key item now (every KEY1 bit is used); an
        // unknown code is refused in the KEY2 layout (see the KEY2 test).
        let mut top = k.encode().unwrap();
        top[15] = 0x80;
        assert!(KeyItems::decode(&top).unwrap().has(KeyItem::ManusteryRing));
        let labels: std::collections::BTreeSet<_> =
            KeyItem::ALL.iter().map(|k| k.label()).collect();
        assert_eq!(labels.len(), KeyItem::ALL.len());
    }
    #[test]
    fn promathia_key_items_use_the_spare_bits_and_keep_zilart_codes() {
        // The Zilart codes are unchanged; Promathia's follow in bits 21-24.
        assert_eq!(KeyItem::MeaSliver as u8, 20);
        assert_eq!(KeyItem::MysteriousAmulet as u8, 21);
        assert_eq!(KeyItem::LightOfMea as u8, 24);
        assert_eq!(KeyItem::LightOfVahzl as u8, 25);
        assert!(KeyItem::LightOfVahzl.promathia());
        let mut k = KeyItems::default();
        assert!(k.grant(KeyItem::MapOfNorg));
        assert!(k.zilart_used() && !k.promathia_used());
        assert!(k.grant(KeyItem::LightOfDem));
        assert!(k.promathia_used());
        let bytes = k.encode().unwrap();
        assert_eq!(bytes[8..16], ((1u64 << 0) | (1 << 23)).to_le_bytes());
        assert_eq!(KeyItems::decode(&bytes).unwrap(), k);
        // Bit 25 is the Light of Vahzl (27G), bit 26 the Light of Al'Taieu
        // (27I); bits 27-29 belong to Treasures of Aht Urhgan (28B).
        let mut ok = bytes;
        ok[11] |= 0x06;
        let ok = KeyItems::decode(&ok).unwrap();
        assert!(ok.has(KeyItem::LightOfVahzl) && ok.has(KeyItem::LightOfAltaieu));
        assert_eq!(KeyItem::LightOfAltaieu as u8, 26);
        assert!(KeyItem::PROMATHIA.iter().all(|k| k.promathia()));
        assert_eq!(KeyItem::ALL.iter().filter(|k| k.promathia()).count(), 6);
    }
    #[test]
    fn aht_urhgan_key_items_take_bits_27_to_29_and_keep_every_earlier_code() {
        assert_eq!(KeyItem::SuppliesPackage as u8, 27);
        assert_eq!(KeyItem::PscWildcatBadge as u8, 28);
        assert_eq!(KeyItem::RaillefalsLetter as u8, 29);
        assert_eq!(KeyItem::RaillefalsNote as u8, 30);
        assert!(KeyItem::RaillefalsNote.aht_urhgan());
        let mut k = KeyItems::default();
        assert!(k.grant(KeyItem::SuppliesPackage));
        assert!(k.aht_urhgan_used() && !k.zilart_used() && !k.promathia_used());
        let bytes = k.encode().unwrap();
        assert_eq!(bytes[8..16], (1u64 << 27).to_le_bytes());
        assert_eq!(KeyItems::decode(&bytes).unwrap(), k);
        assert!(k.grant(KeyItem::MapOfNorg) && k.grant(KeyItem::LightOfDem));
        assert!(k.zilart_used() && k.promathia_used());
        let only = k.aht_urhgan_only();
        assert_eq!(
            only.held().collect::<Vec<_>>(),
            vec![KeyItem::SuppliesPackage]
        );
        // Bit 30 is Raillefal's Note (28C), bits 31-34 the 28D items, bits
        // 35-37 the 28G items, bits 38-40 the 28H items, bits 41-52 the
        // N2 nation items, bits 53-58 the N3 nation items, bits 59-61 the
        // N5 nation items; (Gate N6) bits 62-63 the first N6 items, still in
        // the KEY1 layout.
        let mut note = bytes;
        note[11] |= 0x40;
        assert!(KeyItems::decode(&note)
            .unwrap()
            .has(KeyItem::RaillefalsNote));
        assert_eq!(KeyItem::AstralCompass as u8, 31);
        assert_eq!(KeyItem::JodysAcid as u8, 32);
        assert_eq!(KeyItem::VialOfSpectralScent as u8, 33);
        assert_eq!(KeyItem::EphramadianGoldCoin as u8, 34);
        let mut coin = bytes;
        coin[11] |= 0x80;
        coin[12] |= 0x07;
        let held = KeyItems::decode(&coin).unwrap();
        assert!(held.has(KeyItem::AstralCompass) && held.has(KeyItem::EphramadianGoldCoin));
        assert_eq!(KeyItem::PeriqiaPermit as u8, 35);
        assert_eq!(KeyItem::PercipientEye as u8, 36);
        assert_eq!(KeyItem::LuminianDagger as u8, 37);
        let mut g = bytes;
        g[12] |= 0x38;
        let held = KeyItems::decode(&g).unwrap();
        assert!(held.has(KeyItem::PeriqiaPermit) && held.has(KeyItem::LuminianDagger));
        assert_eq!(KeyItem::AlliedCouncilSummons as u8, 38);
        assert_eq!(KeyItem::NyzulIsleRoute as u8, 39);
        assert_eq!(KeyItem::MythrilMirror as u8, 40);
        let mut h = bytes;
        h[12] |= 0xc0;
        h[13] |= 0x01;
        let held = KeyItems::decode(&h).unwrap();
        assert!(held.has(KeyItem::AlliedCouncilSummons) && held.has(KeyItem::MythrilMirror));
        let mut nation = bytes;
        nation[13] |= 0x02;
        assert!(KeyItems::decode(&nation)
            .unwrap()
            .has(KeyItem::ZeruhnReport));
        let mut n3 = bytes;
        n3[14] |= 0x20;
        assert!(KeyItems::decode(&n3)
            .unwrap()
            .has(KeyItem::ArchducalAudiencePermit));
        let mut n5 = bytes;
        n5[15] |= 0x08;
        assert!(KeyItems::decode(&n5)
            .unwrap()
            .has(KeyItem::AltepaMoonpebble));
        let mut n6 = bytes;
        n6[15] |= 0xc0;
        let held = KeyItems::decode(&n6).unwrap();
        assert!(held.has(KeyItem::StarSeeker) && held.has(KeyItem::ManusteryRing));
        assert!(KeyItem::AHT_URHGAN
            .iter()
            .all(|k| k.aht_urhgan() && !k.promathia()));
    }
    #[test]
    fn nation_key_items_take_bits_41_to_52_and_are_not_zilart() {
        assert_eq!(KeyItem::ZeruhnReport as u8, 41);
        assert_eq!(KeyItem::LetterToTheAmbassador as u8, 52);
        let mut k = KeyItems::default();
        assert!(k.grant(KeyItem::LetterOfIntroduction));
        assert!(k.nation_used());
        assert!(!k.zilart_used() && !k.promathia_used() && !k.aht_urhgan_used());
        assert_eq!(KeyItems::decode(&k.encode().unwrap()).unwrap(), k);
        assert!(KeyItem::NATION
            .iter()
            .all(|k| k.nation() && !k.aht_urhgan()));
        assert_eq!(KeyItem::ALL.iter().filter(|k| k.nation()).count(), 48);
        // Gate N3: bits 53-58.
        assert_eq!(KeyItem::ArchducalAudiencePermit as u8, 53);
        assert_eq!(KeyItem::BurntSeal as u8, 58);
        // Gate N5: bits 59-61.
        assert_eq!(KeyItem::AltepaMoonpebble as u8, 59);
        assert_eq!(KeyItem::LaboratoryKey as u8, 61);
        // Gate N6: codes 62-72.
        assert_eq!(KeyItem::StarSeeker as u8, 62);
        assert_eq!(KeyItem::ManusteryRing as u8, 63);
        assert_eq!(KeyItem::OrasteryRing as u8, 64);
        assert_eq!(KeyItem::VerseOfUggalepih as u8, 72);
    }
    #[test]
    fn key2_extends_the_record_past_code_63_and_keeps_every_key1_byte() {
        // Gate N6: every set of codes 0-63 encodes exactly as KEY1 did.
        let mut k = KeyItems::default();
        for item in KeyItem::ALL.iter().filter(|k| (**k as u8) < 64) {
            k.grant(*item);
        }
        let bytes = k.encode().unwrap();
        assert_eq!(&bytes[..8], b"FFXIKEY1");
        assert_eq!(KeyItems::decode(&bytes).unwrap(), k);
        // A KEY2 record carries 96 code bits after a four-byte magic and
        // round-trips; it is chosen only while a code of 64 or above is held.
        let wide = (1u128 << 64) | (1 << 3);
        let mut raw = [0; RECORD_SIZE];
        raw[..4].copy_from_slice(b"FKY2");
        raw[4..16].copy_from_slice(&wide.to_le_bytes()[..12]);
        let decoded = KeyItems { held: wide };
        assert_eq!(KeyItems::decode(&raw).unwrap(), decoded);
        assert_eq!(decoded.encode().unwrap(), raw);
        // A KEY2 record of low codes only is noncanonical (KEY1 is canonical).
        let mut low = [0; RECORD_SIZE];
        low[..4].copy_from_slice(b"FKY2");
        low[4] = 0x08;
        assert!(KeyItems::decode(&low).is_err());
        // Codes beyond the table and beyond the extent are refused.
        let mut beyond = [0; RECORD_SIZE];
        beyond[..4].copy_from_slice(b"FKY2");
        beyond[15] = 0x80;
        assert!(KeyItems::decode(&beyond).is_err());
        const { assert!(KeyItem::ALL.len() <= CAPACITY) };
        assert!(KeyItem::ALL
            .iter()
            .enumerate()
            .all(|(i, k)| *k as usize == i));
        // Code 63 is the last KEY1 code; code 64 switches the record to KEY2
        // and taking it back returns the exact KEY1 bytes.
        let mut k = KeyItems::default();
        k.grant(KeyItem::ManusteryRing);
        let key1 = k.encode().unwrap();
        assert_eq!(&key1[..8], b"FFXIKEY1");
        assert_eq!(key1[15], 0x80);
        k.grant(KeyItem::OrasteryRing);
        let key2 = k.encode().unwrap();
        assert_eq!(&key2[..4], b"FKY2");
        assert_eq!(KeyItems::decode(&key2).unwrap(), k);
        assert!(k.has(KeyItem::OrasteryRing) && k.nation_used());
        k.take(KeyItem::OrasteryRing);
        assert_eq!(k.encode().unwrap(), key1);
        // A code above the table (94, 95) is refused in KEY2.
        let mut unknown = key2;
        unknown[4 + 11] |= 0x40; // code 94
        assert!(KeyItems::decode(&unknown).is_err());
    }
    #[test]
    fn windurst_experiment_cracked_key_appends_without_changing_legacy_key_bytes() {
        let mut keys = KeyItems::default();
        for item in KeyItem::ALL.into_iter().take(73) {
            keys.grant(item);
        }
        let mut expected = [0; RECORD_SIZE];
        expected[..4].copy_from_slice(b"FKY2");
        expected[4..16].copy_from_slice(&((1u128 << 73) - 1).to_le_bytes()[..12]);
        assert_eq!(keys.encode().unwrap(), expected);
        assert_eq!(KeyItem::CrackedManaOrb as u8, 73);
        assert!(keys.grant(KeyItem::CrackedManaOrb));
        assert!(KeyItem::CrackedManaOrb.nation());
        assert!(!KeyItem::CrackedManaOrb.promathia() && !KeyItem::CrackedManaOrb.aht_urhgan());
        assert_eq!(KeyItems::decode(&keys.encode().unwrap()).unwrap(), keys);
        assert!(keys.take(KeyItem::CrackedManaOrb));
        assert_eq!(keys.encode().unwrap(), expected);
    }

    #[test]
    fn windurst_orb_keys_append_without_changing_existing_records() {
        assert_eq!(KeyItem::CrackedManaOrb as u8, 73);
        assert_eq!(KeyItem::DarkManaOrbFirst as u8, 74);
        assert_eq!(KeyItem::DarkManaOrbSixth as u8, 79);
        assert_eq!(KeyItem::GlowingManaOrbFirst as u8, 80);
        assert_eq!(KeyItem::GlowingManaOrbSixth as u8, 85);
        assert_eq!(KeyItem::SoutheasternStarCharm as u8, 86);
        let mut keys = KeyItems::default();
        keys.grant(KeyItem::DarkManaOrbs);
        let before = keys.encode().unwrap();
        assert!(keys.grant(KeyItem::DarkManaOrbFirst));
        assert_eq!(KeyItems::decode(&keys.encode().unwrap()).unwrap(), keys);
        assert!(keys.take(KeyItem::DarkManaOrbFirst));
        assert_eq!(keys.encode().unwrap(), before);
    }
}
