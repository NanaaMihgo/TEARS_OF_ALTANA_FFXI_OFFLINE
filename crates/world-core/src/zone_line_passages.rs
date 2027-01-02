//! Typed passages for the client's zone lines into typed-passage zones (re706).
//!
//! re701 bound walking links to the owned zone lines; re703 added the client
//! lines that had no authored link as plain walking rows, except 36 lines
//! (ten two-way links) that touch a zone whose exits and entries must be
//! exactly its typed passages (the Zilart, Chains of Promathia and Aht Urhgan
//! zone validators). Here those ten links become typed passages:
//!
//! - Northern San d'Oria ↔ Carpenters' Landing
//! - North Gustaberg ↔ Oldton Movalpolos
//! - Meriphataud Mountains ↔ The Sanctuary of Zi'Tah
//! - Yhoator Jungle ↔ Den of Rancor
//! - Ru'Aun Gardens ↔ La'Loff Amphitheater
//! - Tavnazian Safehold ↔ Misareaux Coast, and ↔ Phomiuna Aqueducts
//! - Pso'Xja ↔ The Shrouded Maw
//! - Newton Movalpolos ↔ Mine Shaft #2716
//! - Caedarva Mire ↔ Talacca Cove
//!
//! and, with the original and Zilart dungeons that joined the catalog later,
//! four more: Norg ↔ Sea Serpent Grotto, The Sanctuary of Zi'Tah ↔ Dragon's
//! Aery, Oldton Movalpolos ↔ Gusgen Mines and Attohwa Chasm ↔ Maze of
//! Shakhrami; and, with the Cloister of Tides, Den of Rancor ↔ Cloister of
//! Tides; and, with Halvung and Mamook, Halvung ↔ Wajaom Woodlands, Bhaflau
//! Thickets, Aydeewa Subterrane and Mount Zhayolm, and Mamook ↔ Wajaom
//! Woodlands and Bhaflau Thickets; and, with Ve'Lugannon Palace and the
//! Shrine of Ru'Avitau, Ru'Aun Gardens ↔ Ve'Lugannon Palace and ↔ The Shrine
//! of Ru'Avitau. (The Shrine's owned lines to and from The Celestial Nexus
//! are left out: the Nexus keeps only its Zilart passages to and from
//! Ru'Aun Gardens.) And, with Temenos (`crate::limbus`), Al'Taieu ↔
//! Temenos.
//!
//! **Identity.** A passage here is its directed pair of areas. Unlike the
//! other typed passages, its geometry is not authored in source: the
//! connections row for the pair is baked from the owned zone files
//! (`asset-cache`'s `bake_zone_lines` candidate: a plane through the client
//! trigger box, an approach on supported ground and the client marker's
//! arrival, facing in), and with `FFXI_ZONE_LINES` the link is crossed only
//! through the client's trigger boxes and arrives at the client marker of the
//! line taken (re701). The zone validators admit these passages all together
//! or not at all, and each one as exactly one walking row for its pair.
//!
//! **Gates.** Each passage keeps exactly the gate its zone's existing typed
//! passage of the same kind enforces ([`Passage::keeps`], [`blocker`]):
//!
//! - La'Loff Amphitheater and The Shrouded Maw are battlefield arenas. The
//!   engine opens each only through its existing entrance's battlefield (Hall
//!   of the Gods' Shimmering Circle, the Maw's Tahrongi entrance) and has no
//!   faithful rule for the client's other entrance (the client gates those
//!   server-side).
//!   So the way in keeps the existing inward passage's blocker (refused on
//!   foot, always), and the way out keeps the existing outward passage's
//!   (refused while that arena's battlefield is open). The host's own
//!   battlefield transfers still use the existing passages only.
//! - Mine Shaft #2716's arenas open through the Rusty Lever in Oldton. Its
//!   lines from Newton Movalpolos lead into its two corridors instead (the
//!   Shaft Entrance stands in one), so they are an open walk; the way out is
//!   refused while A Century of Hardship is open.
//! - Every other existing passage into these zones is an open walk (the Road
//!   Forks, Movalpolos, Zi'Tah, Den of Rancor, Tavnazian and Aht Urhgan
//!   walking rows carry no blocker), so these passages are open walks too.
use crate::battlefield::{Ledger, Record};
use crate::mission_line::Promathia;
use crate::promathia_zones::{self as pz, MawPassage, ShaftPassage};
use crate::zilart_zones::{self as zz, ArenaPassage};

/// The existing typed passage whose gate a client-line passage keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keeps {
    /// An open walk, like every existing passage into its zone.
    Walk,
    /// A Zilart battlefield arena passage (La'Loff Amphitheater).
    Arena(ArenaPassage),
    /// The Shrouded Maw's arena passage.
    Maw(MawPassage),
    /// Mine Shaft #2716's arena passage.
    Shaft(ShaftPassage),
}

/// Both directions of the ten client-line links.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passage {
    NorthernToCarpenters,
    CarpentersToNorthern,
    GustabergToOldton,
    OldtonToGustaberg,
    MeriphataudToZitah,
    ZitahToMeriphataud,
    YhoatorToRancor,
    RancorToYhoator,
    RuAunToLaLoff,
    LaLoffToRuAun,
    SafeholdToMisareaux,
    MisareauxToSafehold,
    SafeholdToPhomiuna,
    PhomiunaToSafehold,
    PsoxjaToMaw,
    MawToPsoxja,
    NewtonToShaft,
    ShaftToNewton,
    CaedarvaToTalacca,
    TalaccaToCaedarva,
    // The dungeons that joined the catalog later, where their owned zone
    // lines touch a typed-passage zone; open walks.
    NorgToGrotto,
    GrottoToNorg,
    ZitahToAery,
    AeryToZitah,
    OldtonToGusgen,
    GusgenToOldton,
    AttohwaToShakhrami,
    ShakhramiToAttohwa,
    // The Cloister of Tides, whose owned zone lines lead to the Den of
    // Rancor; open walks.
    RancorToTides,
    TidesToRancor,
    // Halvung and Mamook, whose owned zone lines lead to the Aht Urhgan
    // zones; open walks.
    WajaomToHalvung,
    HalvungToWajaom,
    BhaflauToHalvung,
    HalvungToBhaflau,
    AydeewaToHalvung,
    HalvungToAydeewa,
    ZhayolmToHalvung,
    HalvungToZhayolm,
    WajaomToMamook,
    MamookToWajaom,
    BhaflauToMamook,
    MamookToBhaflau,
    // Ve'Lugannon Palace and the Shrine of Ru'Avitau, whose owned zone lines
    // lead to Ru'Aun Gardens; open walks.
    RuAunToPalace,
    PalaceToRuAun,
    RuAunToShrine,
    ShrineToRuAun,
    // Temenos, whose owned zone lines lead to Al'Taieu; an open walk.
    AltaieuToTemenos,
    TemenosToAltaieu,
}

/// Area ordinals of the passages' ends.
pub const NORTHERN_SANDORIA: u16 = 231;
pub const NORTH_GUSTABERG: u16 = 106;
pub const MERIPHATAUD_MOUNTAINS: u16 = 119;
pub const YHOATOR_JUNGLE: u16 = 124;

impl Passage {
    pub const ALL: [Self; 48] = [
        Self::NorthernToCarpenters,
        Self::CarpentersToNorthern,
        Self::GustabergToOldton,
        Self::OldtonToGustaberg,
        Self::MeriphataudToZitah,
        Self::ZitahToMeriphataud,
        Self::YhoatorToRancor,
        Self::RancorToYhoator,
        Self::RuAunToLaLoff,
        Self::LaLoffToRuAun,
        Self::SafeholdToMisareaux,
        Self::MisareauxToSafehold,
        Self::SafeholdToPhomiuna,
        Self::PhomiunaToSafehold,
        Self::PsoxjaToMaw,
        Self::MawToPsoxja,
        Self::NewtonToShaft,
        Self::ShaftToNewton,
        Self::CaedarvaToTalacca,
        Self::TalaccaToCaedarva,
        Self::NorgToGrotto,
        Self::GrottoToNorg,
        Self::ZitahToAery,
        Self::AeryToZitah,
        Self::OldtonToGusgen,
        Self::GusgenToOldton,
        Self::AttohwaToShakhrami,
        Self::ShakhramiToAttohwa,
        Self::RancorToTides,
        Self::TidesToRancor,
        Self::WajaomToHalvung,
        Self::HalvungToWajaom,
        Self::BhaflauToHalvung,
        Self::HalvungToBhaflau,
        Self::AydeewaToHalvung,
        Self::HalvungToAydeewa,
        Self::ZhayolmToHalvung,
        Self::HalvungToZhayolm,
        Self::WajaomToMamook,
        Self::MamookToWajaom,
        Self::BhaflauToMamook,
        Self::MamookToBhaflau,
        Self::RuAunToPalace,
        Self::PalaceToRuAun,
        Self::RuAunToShrine,
        Self::ShrineToRuAun,
        Self::AltaieuToTemenos,
        Self::TemenosToAltaieu,
    ];
    /// (source, destination) area ordinals.
    pub fn areas(self) -> (u16, u16) {
        use crate::landscapes as l;
        match self {
            Self::NorthernToCarpenters => (NORTHERN_SANDORIA, l::CARPENTERS_LANDING),
            Self::GustabergToOldton => (NORTH_GUSTABERG, l::OLDTON_MOVALPOLOS),
            Self::MeriphataudToZitah => (MERIPHATAUD_MOUNTAINS, l::SANCTUARY_OF_ZITAH),
            Self::YhoatorToRancor => (YHOATOR_JUNGLE, l::DEN_OF_RANCOR),
            Self::RuAunToLaLoff => (l::RU_AUN_GARDENS, l::LALOFF_AMPHITHEATER),
            Self::SafeholdToMisareaux => (l::TAVNAZIAN_SAFEHOLD, l::MISAREAUX_COAST),
            Self::SafeholdToPhomiuna => (l::TAVNAZIAN_SAFEHOLD, l::PHOMIUNA_AQUEDUCTS),
            Self::PsoxjaToMaw => (l::PSOXJA, l::SHROUDED_MAW),
            Self::NewtonToShaft => (l::NEWTON_MOVALPOLOS, l::MINE_SHAFT),
            Self::CaedarvaToTalacca => (l::CAEDARVA_MIRE, l::TALACCA_COVE),
            Self::NorgToGrotto => (l::NORG, l::SEA_SERPENT_GROTTO),
            Self::ZitahToAery => (l::SANCTUARY_OF_ZITAH, l::DRAGONS_AERY),
            Self::OldtonToGusgen => (l::OLDTON_MOVALPOLOS, l::GUSGEN_MINES),
            Self::AttohwaToShakhrami => (l::ATTOHWA_CHASM, l::MAZE_OF_SHAKHRAMI),
            Self::RancorToTides => (l::DEN_OF_RANCOR, l::CLOISTER_OF_TIDES),
            Self::WajaomToHalvung => (l::WAJAOM_WOODLANDS, l::HALVUNG),
            Self::BhaflauToHalvung => (l::BHAFLAU_THICKETS, l::HALVUNG),
            Self::AydeewaToHalvung => (l::AYDEEWA_SUBTERRANE, l::HALVUNG),
            Self::ZhayolmToHalvung => (l::MOUNT_ZHAYOLM, l::HALVUNG),
            Self::WajaomToMamook => (l::WAJAOM_WOODLANDS, l::MAMOOK),
            Self::BhaflauToMamook => (l::BHAFLAU_THICKETS, l::MAMOOK),
            Self::RuAunToPalace => (l::RU_AUN_GARDENS, l::VELUGANNON_PALACE),
            Self::RuAunToShrine => (l::RU_AUN_GARDENS, l::SHRINE_OF_RUAVITAU),
            Self::AltaieuToTemenos => (l::AL_TAIEU, l::TEMENOS),
            back => {
                let (s, d) = back.reverse().areas();
                (d, s)
            }
        }
    }
    pub fn reverse(self) -> Self {
        let i = Self::ALL.iter().position(|p| *p == self).unwrap();
        Self::ALL[i ^ 1]
    }
    /// The way into the typed zone (the first of each pair), or out of it.
    pub fn inward(self) -> bool {
        Self::ALL.iter().position(|p| *p == self).unwrap() % 2 == 0
    }
    pub fn source_area(self) -> u16 {
        self.areas().0
    }
    pub fn destination_area(self) -> u16 {
        self.areas().1
    }
    pub fn source_scene(self) -> u64 {
        scene(self.source_area())
    }
    pub fn destination_scene(self) -> u64 {
        scene(self.destination_area())
    }
    /// Passages touching `scene` at either end.
    pub fn touching(scene: u64) -> impl Iterator<Item = Self> {
        Self::ALL
            .into_iter()
            .filter(move |p| p.source_scene() == scene || p.destination_scene() == scene)
    }
    /// The passage from `source` to `destination`, if any.
    pub fn between(source: u64, destination: u64) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|p| p.source_scene() == source && p.destination_scene() == destination)
    }
    /// The client zone-line triggers (tags in the source zone file) that
    /// carry this link; the bake binds each of them to the pair's row.
    pub fn client_lines(self) -> &'static [&'static str] {
        match self {
            Self::NorthernToCarpenters => &["z6fa"],
            Self::CarpentersToNorthern => &["z024"],
            Self::GustabergToOldton => &["z2yc", "z2ye"],
            Self::OldtonToGustaberg => &["z0b0", "z0b2"],
            Self::MeriphataudToZitah => &["z3b6"],
            Self::ZitahToMeriphataud => &["z3d0"],
            Self::YhoatorToRancor => &["z3gm"],
            Self::RancorToYhoator => &["z4ga"],
            Self::RuAunToLaLoff => &["z3my", "zlm0", "zlm2", "zlm4", "zlm6"],
            Self::LaLoffToRuAun => &["z500", "z502", "z504", "z506", "z508"],
            Self::SafeholdToMisareaux => &["z0q4", "z0q6"],
            Self::MisareauxToSafehold => &["z0p2", "z0p4"],
            Self::SafeholdToPhomiuna => &["z0qa"],
            Self::PhomiunaToSafehold => &["z0r0"],
            Self::PsoxjaToMaw => &["zi9g", "zi9i"],
            Self::MawToPsoxja => &["z0a0", "z0a2"],
            Self::NewtonToShaft => &["z0cc", "z0ce"],
            Self::ShaftToNewton => &["z0d0", "z0d2"],
            Self::CaedarvaToTalacca => &["z27i"],
            Self::TalaccaToCaedarva => &["z1l0"],
            Self::NorgToGrotto => &["z700"],
            Self::GrottoToNorg => &["z4w2"],
            Self::ZitahToAery => &["z3d6"],
            Self::AeryToZitah => &["z4a2"],
            Self::OldtonToGusgen => &["z0b4"],
            Self::GusgenToOldton => &["z5g2"],
            Self::AttohwaToShakhrami => &["z070"],
            Self::ShakhramiToAttohwa => &["z5i4"],
            Self::RancorToTides => &["z4gc", "z4ge"],
            Self::TidesToRancor => &["z5v0", "z5v2"],
            Self::WajaomToHalvung => &["z1fo"],
            Self::HalvungToWajaom => &["z1q0"],
            Self::BhaflauToHalvung => &["z1gc", "z1ge"],
            Self::HalvungToBhaflau => &["z1q4", "z1q6"],
            Self::AydeewaToHalvung => &["z1wo"],
            Self::HalvungToAydeewa => &["z1q2"],
            Self::ZhayolmToHalvung => &[
                "z1p0", "z1p2", "z1p4", "z1p6", "z1p8", "z1pa", "z1pc", "z1pe", "z1pg",
            ],
            Self::HalvungToZhayolm => &[
                "z1q8", "z1qa", "z1qc", "z1qe", "z1qg", "z1qi", "z1qk", "z1qm", "z1qo",
            ],
            Self::WajaomToMamook => &["z1fq", "z1fs", "z1fu"],
            Self::MamookToWajaom => &["z1t0", "z1t2", "z1t4"],
            Self::BhaflauToMamook => &["z1g8", "z1ga"],
            Self::MamookToBhaflau => &["z1t6", "z1t8"],
            Self::RuAunToPalace => &[
                "z3m6", "z3m8", "z3ma", "z3me", "z3mg", "z3mk", "z3mm", "z3mq", "z3ms", "z3mw",
            ],
            Self::PalaceToRuAun => &[
                "z4x0", "z4x2", "z4x4", "z4x6", "z4x8", "z4xa", "z4xc", "z4xe", "z4xg", "z4xi",
            ],
            Self::RuAunToShrine => &["z3m0", "z3m2", "z3m4", "z3mc", "z3mi", "z3mo", "z3mu"],
            Self::ShrineToRuAun => &["z4y0", "z4y2", "z4y4", "z4y6", "z4y8", "z4ya", "z4yc"],
            Self::AltaieuToTemenos => &["z0x2"],
            Self::TemenosToAltaieu => &["z110"],
        }
    }
    /// The existing typed passage whose gate this one keeps: the same
    /// direction (in or out) of its arena's existing passage, or an open walk.
    pub fn keeps(self) -> Keeps {
        let inward = self.inward();
        match self {
            Self::RuAunToLaLoff | Self::LaLoffToRuAun => Keeps::Arena(if inward {
                ArenaPassage::HallToLaLoff
            } else {
                ArenaPassage::LaLoffToHall
            }),
            Self::PsoxjaToMaw | Self::MawToPsoxja => Keeps::Maw(if inward {
                MawPassage::TahrongiToMaw
            } else {
                MawPassage::MawToTahrongi
            }),
            // (In from Newton Movalpolos lie the shaft's corridors, not its
            // arenas.)
            Self::ShaftToNewton => Keeps::Shaft(ShaftPassage::ShaftToOldton),
            _ => Keeps::Walk,
        }
    }
}

/// The verified landscape scene of `area` (every end here is one).
fn scene(area: u16) -> u64 {
    crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == area)
        .map_or(0, |l| l.scene)
}

/// A walk across one of these passages, refused exactly as the existing
/// passage it keeps refuses it ([`Passage::keeps`]); `None` for any other
/// pair and for the open walks.
pub fn blocker(
    source: u64,
    destination: u64,
    zilart: &Record,
    cop: &Ledger<Promathia>,
) -> Option<&'static str> {
    match Passage::between(source, destination)?.keeps() {
        Keeps::Walk => None,
        Keeps::Arena(p) => {
            zz::arena_passage_blocker(p.source_scene(), p.destination_scene(), zilart)
        }
        Keeps::Maw(p) => pz::maw_passage_blocker(p.source_scene(), p.destination_scene(), cop),
        Keeps::Shaft(p) => pz::shaft_passage_blocker(p.source_scene(), p.destination_scene(), cop),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::battlefield::Outcome;

    #[test]
    fn the_passages_are_two_way_links_between_verified_areas() {
        let mut seen = Vec::new();
        for p in Passage::ALL {
            assert_ne!(p.source_scene(), 0, "{p:?}");
            assert_ne!(p.destination_scene(), 0, "{p:?}");
            assert_ne!(p.source_scene(), p.destination_scene());
            assert_eq!(p.reverse().reverse(), p);
            assert_eq!(p.reverse().areas(), (p.destination_area(), p.source_area()));
            assert_ne!(p.inward(), p.reverse().inward());
            assert_eq!(
                Passage::between(p.source_scene(), p.destination_scene()),
                Some(p)
            );
            assert!(!p.client_lines().is_empty());
            assert!(!seen.contains(&p.areas()));
            seen.push(p.areas());
        }
        // 120 client lines in all.
        let lines: usize = Passage::ALL.iter().map(|p| p.client_lines().len()).sum();
        assert_eq!(lines, 120);
        // The typed ends are the zone modules' own zones.
        use crate::{toau_chapter_five as t5, toau_chapter_two as t2};
        for (p, zone) in [
            (Passage::NorthernToCarpenters, pz::CARPENTERS_LANDING.scene),
            (Passage::GustabergToOldton, pz::OLDTON_MOVALPOLOS.scene),
            (Passage::MeriphataudToZitah, zz::ZITAH.scene),
            (Passage::YhoatorToRancor, zz::RANCOR.scene),
            (Passage::RuAunToLaLoff, zz::LALOFF_AMPHITHEATER.scene),
            (Passage::SafeholdToMisareaux, pz::MISAREAUX_COAST.scene),
            (Passage::SafeholdToPhomiuna, pz::PHOMIUNA_AQUEDUCTS.scene),
            (Passage::PsoxjaToMaw, pz::SHROUDED_MAW.scene),
            (Passage::NewtonToShaft, pz::MINE_SHAFT.scene),
            (Passage::CaedarvaToTalacca, t5::TALACCA_COVE.scene),
        ] {
            assert_eq!(p.destination_scene(), zone, "{p:?}");
        }
        assert_eq!(
            Passage::RuAunToLaLoff.source_scene(),
            zz::RU_AUN_GARDENS.scene
        );
        assert_eq!(
            Passage::SafeholdToMisareaux.source_scene(),
            pz::TAVNAZIAN_SAFEHOLD.scene
        );
        assert_eq!(Passage::PsoxjaToMaw.source_scene(), pz::PSOXJA.scene);
        assert_eq!(
            Passage::NewtonToShaft.source_scene(),
            pz::NEWTON_MOVALPOLOS.scene
        );
        assert_eq!(
            Passage::CaedarvaToTalacca.source_scene(),
            t2::CAEDARVA_MIRE.scene
        );
        assert_eq!(
            Passage::NorthernToCarpenters.source_scene(),
            crate::nation_mission::NORTHERN_SCENE
        );
        // No pair is already an existing typed passage's.
        for p in Passage::ALL {
            let (s, d) = (p.source_scene(), p.destination_scene());
            assert!(!ArenaPassage::ALL
                .iter()
                .any(|a| a.source_scene() == s && a.destination_scene() == d));
            assert!(!MawPassage::ALL
                .iter()
                .any(|a| a.source_scene() == s && a.destination_scene() == d));
            assert!(!ShaftPassage::ALL
                .iter()
                .any(|a| a.source_scene() == s && a.destination_scene() == d));
        }
    }

    #[test]
    fn the_arena_ways_in_are_always_refused_and_the_ways_out_while_their_fight_is_open() {
        let fresh = (Record::default(), Ledger::<Promathia>::default());
        // A fresh character: every way into an arena is refused on foot, with
        // the existing passage's own words; every way out and every open
        // walk is not.
        for p in Passage::ALL {
            let got = blocker(p.source_scene(), p.destination_scene(), &fresh.0, &fresh.1);
            let expected = match p.keeps() {
                Keeps::Walk => None,
                Keeps::Arena(a) => {
                    zz::arena_passage_blocker(a.source_scene(), a.destination_scene(), &fresh.0)
                }
                Keeps::Maw(a) => {
                    pz::maw_passage_blocker(a.source_scene(), a.destination_scene(), &fresh.1)
                }
                Keeps::Shaft(a) => {
                    pz::shaft_passage_blocker(a.source_scene(), a.destination_scene(), &fresh.1)
                }
            };
            assert_eq!(got, expected, "{p:?}");
            let gated = matches!(p, Passage::RuAunToLaLoff | Passage::PsoxjaToMaw);
            assert_eq!(got.is_some(), gated, "{p:?}");
        }
        assert_eq!(
            blocker(
                Passage::PsoxjaToMaw.source_scene(),
                Passage::PsoxjaToMaw.destination_scene(),
                &fresh.0,
                &fresh.1
            ),
            Some("The Shrouded Maw opens only through its entrance; examine it to enter.")
        );
        // Open fights hold the player in their arena on the client's ways out
        // too, and the ways in stay refused.
        let mut cop = Ledger::<Promathia>::default();
        assert!(cop.enter(crate::cop_missions::DARKNESS_NAMED_BATTLEFIELD));
        assert_eq!(
            cop.active().and_then(|(b, _)| b.arena),
            Some(pz::SHROUDED_MAW.area)
        );
        let out = Passage::MawToPsoxja;
        assert_eq!(
            blocker(out.source_scene(), out.destination_scene(), &fresh.0, &cop),
            Some("The battlefield holds you until it is won or lost.")
        );
        let inward = Passage::PsoxjaToMaw;
        assert!(blocker(
            inward.source_scene(),
            inward.destination_scene(),
            &fresh.0,
            &cop
        )
        .is_some());
        // The Shaft's way out is open while only the Maw's fight is.
        let shaft = Passage::ShaftToNewton;
        assert_eq!(
            blocker(
                shaft.source_scene(),
                shaft.destination_scene(),
                &fresh.0,
                &cop
            ),
            None
        );
        cop.resolve(Outcome::Won);
        assert_eq!(
            blocker(out.source_scene(), out.destination_scene(), &fresh.0, &cop),
            None
        );
        // Pairs that are not these passages are left to their own blockers.
        let m = MawPassage::TahrongiToMaw;
        assert_eq!(
            blocker(m.source_scene(), m.destination_scene(), &fresh.0, &fresh.1),
            None
        );
    }
}
