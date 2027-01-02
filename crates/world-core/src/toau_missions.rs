//! Treasures of Aht Urhgan (checkpoint 28B onward): the
//! `mission_line::AHT_URHGAN` steps as authored text stages driven by the
//! ordinary Interact command, on the Chains of Promathia pattern
//! (`cop_missions`, 27B). Speaking to the current step's speaker in its scene
//! completes the step once, with its key items; repeat talks repeat the text
//! and nothing can be skipped. Speakers, dialogue and placements are authored
//! offline policy, not retail script; retail plays these steps as cutscenes.
//! Mission structure comes from BG-Wiki (structure only, fetched 2026-11-04:
//! "Land of Sacred Serpents", "Immortal Sentries", "President Salaheem",
//! "Knight of Gold", "Confessions of Royalty", "Easterly Winds", "Westerly
//! Winds", "A Mercenary Life").
//!
//! The line stops at a documented step ([`stop`]): Immortal Sentries in a
//! catalog without the 28C zones (`toau-working-r2`), Undersea Scouting in one
//! with them (`toau-working-r3`, the trusted `toau_chapter_one` capability).
//!
//! Speakers:
//! - **1 Land of Sacred Serpents:** Naja Salaheem (Whitegate resident). The
//!   arrival is the ferry and the welcome is her talk, which hands over the
//!   Supplies package (BG-Wiki lists it under both missions 1 and 2).
//! - **2 Immortal Sentries (28C):** Daswil, the Assault Personnel of the Mamool
//!   Ja Staging Point (Bhaflau resident). The package is delivered on foot;
//!   the badge is handed over at the delivery, and the staging point's Runic
//!   Portal then carries the mercenary home (`aht_urhgan_zones::RunicPortal`).
//! - **3 President Salaheem:** Naja Salaheem again (Rytaal's Assault briefing
//!   is not staged).
//! - **4 Knight of Gold:** Raillefal, who hands over Raillefal's letter
//!   (Cacaroon's fee and the temple and teahouse cutscenes are folded in; no
//!   payment is taken).
//! - **5 Confessions of Royalty (28C):** Halver in Chateau d'Oraguille takes
//!   the letter. Halver is a session speaker ([`SESSION_SPEAKERS`]): the
//!   84-area Chateau populations already hold him (row 7), so the authority
//!   keeps that actor and the line speaks through him only while this step is
//!   due or just done; the populations are unchanged.
//! - **6 Easterly Winds (28C):** BG-Wiki starts it at Halver and plays it in
//!   the palace of Ru'Lude Gardens; here the Door:Audience Chamber (Ru'Lude
//!   row 144) is examined. It is the second session speaker: the 84-area
//!   Ru'Lude population already holds it (the Magicite mission's door), so it
//!   speaks for this line only while the step is due or just done. The
//!   Imperial Bronze Pieces are not granted.
//! - **7 Westerly Winds (28C):** Raillefal at the teahouse hands over
//!   Raillefal's note (key item); Naja's second cutscene and the Imperial
//!   Silver Pieces are folded into the next talk and not granted.
//! - **8 A Mercenary Life (28C):** Naja Salaheem. BG-Wiki's "zone out, then
//!   return" is not modelled: the talk completes it.
//! - **9 Undersea Scouting:** without the 28D zones, unavailable (its Nyzul
//!   Isle route is not in this world); the 28C line stops here and Naja says
//!   so.
//!
//! Checkpoint 28D (`toau_chapter_two`, the `toau-working-r4` shape) stages
//! missions 9 to 14 and stops at 15 The Black Coffin, whose ship (the Ashu
//! Talif) does not parse (28E). BG-Wiki (structure only, fetched
//! 2026-11-04: "Undersea Scouting", "Astral Waves", "Imperial Schemes",
//! "Royal Puppeteer", "Lost Kingdom", "Aht Urhgan Mission 14"):
//! - **9 Undersea Scouting:** the Runic Portal leg standing in for the Nyzul
//!   Isle Staging Point and the Bhaflau Remnants
//!   (`toau_chapter_two::Route::WhitegateToAlzadaal`) carries the mercenary
//!   into the Alzadaal Undersea Ruins; examining the speaker object there
//!   (standing in for the zone-in cutscene) grants the Astral compass.
//! - **10 Astral Waves** and **11 Imperial Schemes:** Naja Salaheem; the
//!   "zone and day" waits are not modelled.
//! - **12 Royal Puppeteer:** Pyopyoroon in Nashmau takes Jody's acid (a key
//!   item here, dropped by Aydeewa's Great Ameretats while this mission is
//!   due) for the vial of spectral scent. Naja's cutscene is folded into
//!   mission 11's talk.
//! - **13 Lost Kingdom:** no text stage. Jazaraat's Headstone in Caedarva
//!   Mire opens the fight (`battlefield::AHT_URHGAN[0]`); its win completes
//!   the mission with the Ephramadian gold coin.
//! - **14 The Dolphin Crest:** Naja Salaheem (BG-Wiki starts it at the Azouph
//!   Isle Staging Point, which is not staged).
//! - **15 The Black Coffin:** the 28D stop.
//!
//! Checkpoint 28E (`toau_chapter_three`, the `toau-working-r6` shape) adds
//! Arrapago Reef, stages missions 15 to 21 and stops at 22 Shield of
//! Diplomacy (Mount Zhayolm and the Navukgo Execution Chamber, 28F).
//! BG-Wiki (structure only, fetched 2026-11-05: "The Black Coffin" and "Aht
//! Urhgan Mission 16" to "Aht Urhgan Mission 21"):
//! - **15 The Black Coffin:** no text stage. The Cutter in Arrapago Reef,
//!   shown the Ephramadian gold coin, opens the fight
//!   (`battlefield::AHT_URHGAN[1]`), fought on the reef because the Ashu
//!   Talif does not parse (`toau_chapter_three`); its win completes the
//!   mission. BG-Wiki's trip to Nashmau after the win is not modelled.
//! - **16 Ghosts of the Past:** Naja Salaheem.
//! - **17 Guests of the Empire:** the Imperial Whitegate (a 28E session
//!   speaker); Naja's dress-up talk is folded into it, and the palace
//!   attire, the Imperial Mythril Piece and Salvage access are not modelled.
//! - **18 Passing Glory:** Naja Salaheem (the day wait and the Ashu Talif
//!   Assault are not modelled).
//! - **19 Sweets for the Soul:** BG-Wiki triggers it by entering the Shararat
//!   Teahouse, which has no owned row; Raillefal, who keeps his teahouse
//!   table here since Westerly Winds, stands in.
//! - **20 Teahouse Tumult:** the blank target (`???`, a 28E session speaker)
//!   in the Aydeewa Subterrane's lower cavern, reached from the Wajaom
//!   entrance; the Whitegate start is folded into mission 19's talk.
//! - **21 Finders Keepers:** Naja Salaheem at Salaheem's Sentinels.
//! - **22 Shield of Diplomacy:** the 28E stop.
//!
//! Checkpoint 28F (`toau_chapter_four`, the `toau-working-r7` shape) adds
//! Mount Zhayolm and the Navukgo Execution Chamber, stages missions 22 to 28
//! and stops at 29 Puppet in Peril (the Jade Sepulcher, 28G). BG-Wiki
//! (structure only, fetched 2026-11-05: "Shield of Diplomacy" and "Aht
//! Urhgan Mission 23" to "Aht Urhgan Mission 28"):
//! - **22 Shield of Diplomacy:** no text stage. The Decorative Bronze Gate in
//!   the Navukgo Execution Chamber opens the fight
//!   (`battlefield::AHT_URHGAN[2]`, Khimaira 13, `toau_chapter_four`); its
//!   win completes the mission. Naja's start is folded into Finders Keepers'
//!   talk, and the zone-in cutscenes and Lady Karababa are not modelled.
//! - **23 Social Graces:** Naja Salaheem at Salaheem's Sentinels (BG-Wiki:
//!   entering the Sentinels).
//! - **24 Foiled Ambition:** Naja Salaheem (the zone-out, the day wait and
//!   the Imperial Gold Pieces are not modelled).
//! - **25 Playing the Part:** Naja Salaheem (the day wait and the cutscene
//!   choice are not modelled).
//! - **26 Seal of the Serpent:** the Imperial Whitegate (the 28E session
//!   speaker; the unequipped weapon is not checked).
//! - **27 Misplaced Nobility:** the blank target in the Aydeewa
//!   Subterrane's lower cavern (the 28E session speaker; BG-Wiki: "the same
//!   location used in Aht Urhgan Mission 20").
//! - **28 Bastion of Knowledge:** the Door: Walahra Temple (a 28F session
//!   speaker; BG-Wiki: "Enter Walahra Temple").
//! - **29 Puppet in Peril:** the 28F stop.
//!
//! Checkpoint 28G (`toau_chapter_five`, the `toau-working-r8` shape) adds the
//! Jade Sepulcher, Periqia and Talacca Cove, stages missions 29 to 37 and
//! stops at 38 Stirrings of War. BG-Wiki (structure only, fetched
//! 2026-11-05: "Aht Urhgan Mission 29" to "Aht Urhgan Mission 37"):
//! - **29 Puppet in Peril:** no text stage. The Ornamental Door in the Jade
//!   Sepulcher opens the fight (`battlefield::AHT_URHGAN[3]`, Lancelord
//!   Gaheel Ja); its win completes the mission.
//! - **30 Prevalence of Pirates:** the Cutter in Arrapago Reef (BG-Wiki: the
//!   Cutter's cutscenes), which grants the Periqia Assault area entry permit.
//! - **31 Shades of Vengeance:** no text stage. The Runic Seal in Caedarva
//!   Mire carries the mercenary into Periqia (`toau_chapter_five::Route`, a
//!   stand-in for the Dvucca Isle Staging Point), where an Iron Gate opens
//!   the fight (`battlefield::AHT_URHGAN[4]`, K23H1-LAMIA) with the permit;
//!   its win completes the mission and spends the permit.
//! - **32 In the Blood** and **33 Sentinels' Honor:** Naja Salaheem (the
//!   waits, the Imperial Gold Piece and the staging-point cutscene are not
//!   modelled).
//! - **34 Testing the Waters:** the Cutter again, shown the coin, which
//!   grants the percipient eye; the second coin from the Headstone is not
//!   modelled (the line keeps its coin since Lost Kingdom), and the cutscene
//!   that ends in Talacca Cove is the walk there.
//! - **35 Legacy of the Lost:** no text stage. The Rock Slab in Talacca Cove
//!   opens the fight (`battlefield::AHT_URHGAN[5]`, Gessho and his clones).
//! - **36 Gaze of the Saboteur:** the blank target `???` in Talacca Cove,
//!   standing in for the Entry Gate of the Hazhalm Testing Grounds (not in
//!   this world), grants the Luminian dagger.
//! - **37 Path of Blood:** Naja Salaheem at Salaheem's Sentinels.
//! - **38 Stirrings of War:** the 28G stop.
//!
//! Checkpoint 28H (`toau_chapter_six`, the `toau-working-r9` shape) adds
//! Nyzul Isle, stages missions 38 to 44 and stops at 45 Ragnarok. BG-Wiki
//! (structure only, fetched 2026-11-05: "Aht Urhgan Mission 38" to "Aht
//! Urhgan Mission 45", "Path of Darkness", "Nashmeira's Plea"):
//! - **38 Stirrings of War:** Naja Salaheem (the day's wait and the Shararat
//!   Teahouse cutscene folded into her text) grants the Allied Council
//!   Summons.
//! - **39 Allied Rumblings:** the palace doors of Ru'Lude Gardens (the
//!   Door:Audience Chamber, Easterly Winds' shared speaker); Trion's
//!   cutscene is the text. The summons is spent there (authored).
//! - **40 Unraveling Reason:** Pherimociel in Ru'Lude Gardens points the way
//!   (`toau_chapter_six::pherimociel_pages`; he never completes a step, so
//!   one talk never advances both this line and Chains of Promathia); the
//!   step completes at the Leypoint in Wajaom Woodlands, where BG-Wiki's
//!   cutscene ends (a 28H session object, owned row 531).
//! - **41 Light of Judgment:** Rodin-Comidin in Whitegate (a 28H session
//!   speaker, owned row 110) grants the Nyzul Isle route.
//! - **42 Path of Darkness:** no text stage. The Runic Portal of the
//!   Alzadaal Undersea Ruins carries the mercenary to Nyzul Isle
//!   (`toau_chapter_six::Route`, a stand-in for the Nyzul Isle Staging
//!   Point), where the blank target opens the fight
//!   (`battlefield::AHT_URHGAN[6]`, the Imperial Gears and Amnaf) with the
//!   route; its win completes the mission and spends the route.
//! - **43 Fangs of the Lion:** Naja Salaheem grants the mythril mirror.
//! - **44 Nashmeira's Plea:** no text stage. The blank target opens the
//!   fight (`battlefield::AHT_URHGAN[7]`, Raubahn, Razfahd, Alexander).
//! - **45 Ragnarok:** the 28H stop (28I finishes the line).
//!
//! Checkpoint 28I (the exact `toau-finale.rules` policy beside a 28H catalog,
//! the `toau-working-r10` shape) adds no zone and stages the finale, so the
//! line is complete (`AhtUrhganProgress::finished`). BG-Wiki (structure only,
//! fetched 2026-11-05: "Aht Urhgan Mission 45" to "Aht Urhgan Mission 48"):
//! - **45 Ragnarok:** Naja Salaheem hears the report (the order to report
//!   back to her in Al Zahbi); no key item.
//! - **46 Imperial Coronation:** Naja's text points to the Imperial
//!   Whitegate (the 28E session speaker, owned row 54, BG-Wiki "Imperial
//!   Whitegate door (L-8)"), where the coronation cutscene is the text. The
//!   palace attire and unarmed checks are not modelled (as for mission 17).
//! - **47 The Empress Crowned:** at the Imperial Whitegate, one of three
//!   rings is chosen (`RINGS`: Balrahn's, Ulthalam's or Jalzahn's Ring) with
//!   `Command::ChooseAhtUrhganRing`; the choice grants that ring and the
//!   Imperial Standard as real owned items (`inventory::Item`, ids from the
//!   owned item tables) and completes the step. Exactly one ring is granted,
//!   once: the step cannot complete twice. Retail's deferred choice and the
//!   later exchange at Nadeey are not modelled.
//! - **48 Eternal Mercenary:** Naja Salaheem grants the Glory Crown (an
//!   owned item) and the line is complete. The epilogue quests and the
//!   Nashmeira trust are not in this world.
use crate::aht_urhgan_zones as az;
use crate::cop_missions::SessionActor;
use crate::key_items::KeyItems;
use crate::mission_line::{self as ml, AhtUrhganProgress, Line as _, AHT_URHGAN};
use glam::Vec3;

pub const WHITEGATE_SCENE: u64 = az::AHT_URHGAN_WHITEGATE.scene;
pub const BHAFLAU_SCENE: u64 = az::BHAFLAU_THICKETS.scene;
pub const NAJA_SALAHEEM: u32 = az::WHITEGATE_RESIDENTS[0].id;
pub const RAILLEFAL: u32 = az::WHITEGATE_RESIDENTS[1].id;
pub const DASWIL: u32 = az::BHAFLAU_RESIDENTS[0].id;
pub const NASHMAU_SCENE: u64 = crate::toau_chapter_two::NASHMAU.scene;
pub const ALZADAAL_SCENE: u64 = crate::toau_chapter_two::ALZADAAL_UNDERSEA_RUINS.scene;
pub const CAEDARVA_SCENE: u64 = crate::toau_chapter_two::CAEDARVA_MIRE.scene;
pub const PYOPYOROON: u32 = crate::toau_chapter_two::PYOPYOROON.id;
pub const UNDERSEA_SPEAKER: u32 = crate::toau_chapter_two::UNDERSEA_SPEAKER.id;
pub const HEADSTONE: u32 = crate::toau_chapter_two::HEADSTONE.id;
pub const ARRAPAGO_SCENE: u64 = crate::toau_chapter_three::ARRAPAGO_REEF.scene;
pub const AYDEEWA_SCENE: u64 = crate::toau_chapter_two::AYDEEWA_SUBTERRANE.scene;
pub const CUTTER: u32 = crate::toau_chapter_three::CUTTER.id;
pub const IMPERIAL_WHITEGATE: u32 = crate::toau_chapter_three::IMPERIAL_WHITEGATE.id;
pub const BLANK_TARGET: u32 = crate::toau_chapter_three::BLANK_TARGET.id;
pub const ZHAYOLM_SCENE: u64 = crate::toau_chapter_four::MOUNT_ZHAYOLM.scene;
pub const NAVUKGO_SCENE: u64 = crate::toau_chapter_four::NAVUKGO_EXECUTION_CHAMBER.scene;
pub const BRONZE_GATE: u32 = crate::toau_chapter_four::BRONZE_GATE.id;
pub const WALAHRA_DOOR: u32 = crate::toau_chapter_four::WALAHRA_DOOR.id;
pub const JADE_SCENE: u64 = crate::toau_chapter_five::JADE_SEPULCHER.scene;
pub const PERIQIA_SCENE: u64 = crate::toau_chapter_five::PERIQIA.scene;
pub const TALACCA_SCENE: u64 = crate::toau_chapter_five::TALACCA_COVE.scene;
pub const ORNAMENTAL_DOOR: u32 = crate::toau_chapter_five::ORNAMENTAL_DOOR.id;
pub const IRON_GATE: u32 = crate::toau_chapter_five::IRON_GATE.id;
pub const ROCK_SLAB: u32 = crate::toau_chapter_five::ROCK_SLAB.id;
pub const COVE_MARK: u32 = crate::toau_chapter_five::COVE_MARK.id;
pub const NYZUL_SCENE: u64 = crate::toau_chapter_six::NYZUL_ISLE.scene;
pub const NYZUL_MARK: u32 = crate::toau_chapter_six::NYZUL_MARK.id;
pub const WAJAOM_SCENE: u64 = az::WAJAOM_WOODLANDS.scene;
pub const LEYPOINT: u32 = crate::toau_chapter_six::WAJAOM_LEYPOINT.id;
pub const RODIN_COMIDIN: u32 = crate::toau_chapter_six::RODIN_COMIDIN.id;
pub const CHATEAU_AREA: u16 = 233;
pub const CHATEAU_SCENE: u64 = crate::nation_mission::journey::CHATEAU;

/// Confessions of Royalty (28C): Halver, Chateau d'Oraguille row 7. The
/// 84-area Chateau populations hold him at this home, so he is never added
/// twice; registered so presentation draws him wherever a Chateau lacks him.
pub const HALVER: SessionActor = SessionActor {
    scene: CHATEAU_SCENE,
    area: CHATEAU_AREA,
    id: crate::nation_mission::journey::HALVER,
    row: 7,
    name: "Halver",
    home: Vec3::new(5., 0., 5.),
};
/// Easterly Winds (28C): the Door:Audience Chamber, Ru'Lude Gardens row 144
/// (`nation_mission::magicite::AUDIENCE`). The 84-area Ru'Lude population
/// already holds it at this home (the Magicite mission's door), so, like
/// Halver, it is never added twice and speaks for this line only while its
/// step is due or just done.
pub const AUDIENCE_CHAMBER_DOOR: SessionActor = SessionActor {
    scene: crate::cop_missions::RULUDE_SCENE,
    area: crate::cop_missions::RULUDE_AREA,
    id: crate::nation_mission::magicite::AUDIENCE,
    row: 144,
    name: "Door:Audience Chamber",
    home: Vec3::new(-34., -9., -56.),
};
/// The 28C session speakers, added with the `toau_chapter_one` capability.
pub const SESSION_SPEAKERS: [SessionActor; 2] = [HALVER, AUDIENCE_CHAMBER_DOOR];

/// What the catalog carries for the line: the 28B missions alone
/// (`toau-working-r2`), the 28C zones (`r3`), the 28D zones too (`r4`,
/// `r5`), Arrapago Reef too (`r6`), Mount Zhayolm and the Navukgo
/// Execution Chamber too (`r7`), the Jade Sepulcher, Periqia and Talacca
/// Cove too (`r8`) or Nyzul Isle too (`r9`). A `bool` converts as before
/// 28D:
/// whether the 28C zones are present.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Missions,
    ChapterOne,
    ChapterTwo,
    ChapterThree,
    ChapterFour,
    ChapterFive,
    ChapterSix,
    /// The 28H catalog with the exact `toau-finale.rules` policy (28I): no
    /// stop, the line runs to its end.
    Finale,
}
impl From<bool> for Shape {
    fn from(chapter_one: bool) -> Self {
        if chapter_one {
            Self::ChapterOne
        } else {
            Self::Missions
        }
    }
}
impl Shape {
    pub fn of(chapter_one: bool, chapter_two: bool, chapter_three: bool) -> Self {
        Self::of_four(chapter_one, chapter_two, chapter_three, false)
    }
    pub fn of_four(
        chapter_one: bool,
        chapter_two: bool,
        chapter_three: bool,
        chapter_four: bool,
    ) -> Self {
        Self::of_five(chapter_one, chapter_two, chapter_three, chapter_four, false)
    }
    pub fn of_five(
        chapter_one: bool,
        chapter_two: bool,
        chapter_three: bool,
        chapter_four: bool,
        chapter_five: bool,
    ) -> Self {
        Self::of_six(
            chapter_one,
            chapter_two,
            chapter_three,
            chapter_four,
            chapter_five,
            false,
        )
    }
    pub fn of_six(
        chapter_one: bool,
        chapter_two: bool,
        chapter_three: bool,
        chapter_four: bool,
        chapter_five: bool,
        chapter_six: bool,
    ) -> Self {
        Self::of_seven(
            chapter_one,
            chapter_two,
            chapter_three,
            chapter_four,
            chapter_five,
            chapter_six,
            false,
        )
    }
    pub fn of_seven(
        chapter_one: bool,
        chapter_two: bool,
        chapter_three: bool,
        chapter_four: bool,
        chapter_five: bool,
        chapter_six: bool,
        finale: bool,
    ) -> Self {
        if finale {
            Self::Finale
        } else if chapter_six {
            Self::ChapterSix
        } else if chapter_five {
            Self::ChapterFive
        } else if chapter_four {
            Self::ChapterFour
        } else if chapter_three {
            Self::ChapterThree
        } else if chapter_two {
            Self::ChapterTwo
        } else {
            chapter_one.into()
        }
    }
}

/// The documented stops: Immortal Sentries before 28C, Undersea Scouting
/// with the 28C zones, The Black Coffin with the 28D zones, Shield of
/// Diplomacy with Arrapago Reef, Puppet in Peril with Mount Zhayolm and the
/// Navukgo Execution Chamber, Stirrings of War with the Jade Sepulcher,
/// Periqia and Talacca Cove, Ragnarok with Nyzul Isle.
pub const STOPS: [u8; 7] = [
    ml::IMMORTAL_SENTRIES,
    ml::UNDERSEA_SCOUTING,
    ml::THE_BLACK_COFFIN,
    ml::SHIELD_OF_DIPLOMACY,
    ml::PUPPET_IN_PERIL,
    ml::STIRRINGS_OF_WAR,
    ml::RAGNAROK,
];
/// The step the line waits at in a catalog of `shape`.
pub fn stop(shape: impl Into<Shape>) -> u8 {
    match shape.into() {
        Shape::Missions => ml::IMMORTAL_SENTRIES,
        Shape::ChapterOne => ml::UNDERSEA_SCOUTING,
        Shape::ChapterTwo => ml::THE_BLACK_COFFIN,
        Shape::ChapterThree => ml::SHIELD_OF_DIPLOMACY,
        Shape::ChapterFour => ml::PUPPET_IN_PERIL,
        Shape::ChapterFive => ml::STIRRINGS_OF_WAR,
        Shape::ChapterSix => ml::RAGNAROK,
        // No stop: every step is played (28I).
        Shape::Finale => AHT_URHGAN.len() as u8,
    }
}
/// Said by every speaker while a catalog without the 28C zones waits.
pub const UNAVAILABLE_NOTE: &str = "Treasures of Aht Urhgan continues with Immortal Sentries: no Staging Point is in this world yet, so the Supplies package cannot be delivered.";
/// Said in its place once the 28C zones are present.
pub const STAGING_POINT_HINT: &str =
    "The Mamool Ja Staging Point lies in Bhaflau Thickets, beyond Al Zahbi's north rampart.";
/// Said while a 28C catalog waits at Undersea Scouting.
pub const UNDERSEA_NOTE: &str = "Treasures of Aht Urhgan continues with Undersea Scouting: the Nyzul Isle Staging Point and the Remnants are not in this world yet.";
/// Said in its place once the 28D zones are present.
pub const UNDERSEA_HINT: &str = "Whitegate's second Runic Portal will carry you by way of the Nyzul Isle Staging Point into the Alzadaal Undersea Ruins.";
/// Said while a 28D catalog waits at The Black Coffin.
pub const BLACK_COFFIN_NOTE: &str = "Treasures of Aht Urhgan continues with The Black Coffin: the Ashu Talif and Arrapago Reef are not in this world yet.";
/// Said in its place once Arrapago Reef is present (28E).
pub const BLACK_COFFIN_HINT: &str = "The pirates' Cutter is moored on Arrapago Reef, east of Caedarva Mire's plateau. Show its crew the coin.";
/// Said while a 28E catalog waits at Shield of Diplomacy.
pub const SHIELD_NOTE: &str = "Treasures of Aht Urhgan continues with Shield of Diplomacy: Mount Zhayolm and the Navukgo Execution Chamber are not in this world yet.";
/// Said in its place once Mount Zhayolm and Navukgo are present (28F).
pub const SHIELD_HINT: &str = "The Navukgo Execution Chamber lies on Mount Zhayolm's western slopes, beyond the Alzadaal Undersea Ruins. Examine its Decorative Bronze Gate.";
/// Said while a 28F catalog waits at Puppet in Peril.
pub const PUPPET_NOTE: &str = "Treasures of Aht Urhgan continues with Puppet in Peril: the Jade Sepulcher is not in this world yet.";
/// Said in its place once the Jade Sepulcher is present (28G).
pub const PUPPET_HINT: &str = "The Jade Sepulcher lies beyond the root tunnel south of the Mamool Ja Staging Point in Bhaflau Thickets. Examine its Ornamental Door.";
/// Said while a 28G catalog waits at Stirrings of War.
pub const STIRRINGS_NOTE: &str = "Treasures of Aht Urhgan continues with Stirrings of War: the Allied Council and the later chapters are not in this world yet.";
/// Said while a 28H catalog waits at Ragnarok.
pub const RAGNAROK_NOTE: &str = "Treasures of Aht Urhgan continues with Ragnarok: the Empress's coronation and the end of the war are not in this world yet.";
/// Said in its place once the finale is present (28I).
pub const RAGNAROK_HINT: &str = "Return to Aht Urhgan Whitegate and report to Naja Salaheem.";
/// The finished line's journal line (28I).
pub const COMPLETE_NOTE: &str = "Treasures of Aht Urhgan is complete.";
fn note(shape: Shape) -> &'static str {
    match shape {
        Shape::Missions => UNAVAILABLE_NOTE,
        Shape::ChapterOne => UNDERSEA_NOTE,
        Shape::ChapterTwo => BLACK_COFFIN_NOTE,
        Shape::ChapterThree => SHIELD_NOTE,
        Shape::ChapterFour => PUPPET_NOTE,
        Shape::ChapterFive => STIRRINGS_NOTE,
        Shape::ChapterSix => RAGNAROK_NOTE,
        Shape::Finale => COMPLETE_NOTE,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stage {
    /// `mission_line::AHT_URHGAN` index this stage completes.
    pub step: u8,
    pub scene: u64,
    pub actor: u32,
    /// Spoken while this is the current step.
    pub prompt: &'static str,
    /// Spoken while an earlier step is still open.
    pub early: &'static str,
    /// The authored "cutscene" text, repeated until the next step completes.
    pub dialogue: &'static [&'static str],
    /// Short battle-log line recorded once, when the step completes.
    pub log: &'static str,
    /// Spoken once a later step has completed.
    pub after: &'static str,
}

pub const STAGES: [Stage; 39] = [
    Stage {
        step: ml::LAND_OF_SACRED_SERPENTS,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem looks you up and down. \"Fresh off the Mhaura boat, are we? Salaheem's Sentinels could use another mercenary.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"Welcome to Aht Urhgan Whitegate, seat of the Empire. Make your mark here, and you work for Salaheem's Sentinels.\"",
            "\"First job: take this package of supplies to the Immortals at a Staging Point. Don't dawdle.\"",
            "Key item obtained: Supplies Package.",
            UNAVAILABLE_NOTE,
        ],
        log: "Naja Salaheem signs you on with Salaheem's Sentinels and hands you a package of supplies.",
        after: "Naja Salaheem taps the ledger. \"Back to work, mercenary.\"",
    },
    Stage {
        step: ml::IMMORTAL_SENTRIES,
        scene: BHAFLAU_SCENE,
        actor: DASWIL,
        prompt: "Daswil, an Immortal in blue, eyes the package you carry. \"From Salaheem's Sentinels? Hand it over.\"",
        early: "Daswil keeps watch over the staging point.",
        dialogue: &[
            "Daswil checks the seals and stows the supplies.",
            "\"The Empire thanks its mercenaries. Wear this, and the Runic Portals will know you.\"",
            "Key item obtained: PSC Wildcat Badge.",
            "\"The portal behind me will carry you back to Whitegate. Report to your president.\"",
        ],
        log: "Daswil takes the supplies at the Mamool Ja Staging Point and hands you a PSC Wildcat Badge.",
        after: "Daswil salutes. \"The portal will see you home, mercenary.\"",
    },
    Stage {
        step: ml::PRESIDENT_SALAHEEM,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem grins. \"Delivered, and in one piece! Now, about your enlistment.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"As of today you're a proper mercenary of the Empire. Assault work comes through the Commissions Agency.\"",
            "\"Don't get comfortable. There's always another job.\"",
        ],
        log: "Naja Salaheem enlists you as a mercenary of the Empire.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::KNIGHT_OF_GOLD,
        scene: WHITEGATE_SCENE,
        actor: RAILLEFAL,
        prompt: "Raillefal, a knight in gilded armour, looks up. \"Naja sent you? Then you are the one who settled my debts.\"",
        early: "Raillefal stares out toward the harbour and says nothing.",
        dialogue: &[
            "\"I came east from San d'Oria a knight, and this city swallowed my purse and my pride.\"",
            "\"Take this letter home for me. It must reach the Chateau d'Oraguille.\"",
            "Key item obtained: Raillefal's Letter.",
        ],
        log: "Raillefal entrusts you with a letter for San d'Oria.",
        after: "Raillefal nods. \"Has my letter reached the Chateau?\"",
    },
    Stage {
        step: ml::CONFESSIONS_OF_ROYALTY,
        scene: CHATEAU_SCENE,
        actor: HALVER.id,
        prompt: "Halver notices the eastern seal on the letter you carry. \"From Aht Urhgan? Give it here.\"",
        early: "Halver is occupied with the affairs of the Chateau.",
        dialogue: &[
            "Halver reads Raillefal's letter twice, then folds it away.",
            "\"So he lives. The Chateau will see that his family hears of it.\"",
            "\"Jeuno has asked after you as well. Present yourself at the palace in Ru'Lude Gardens.\"",
        ],
        log: "Halver receives Raillefal's letter in Chateau d'Oraguille.",
        after: "Halver is occupied with the affairs of the Chateau.",
    },
    Stage {
        step: ml::EASTERLY_WINDS,
        scene: crate::cop_missions::RULUDE_SCENE,
        actor: AUDIENCE_CHAMBER_DOOR.id,
        prompt: "The doors of the Audience Chamber stand ajar, and you are expected.",
        early: "The doors of the Audience Chamber are shut.",
        dialogue: &[
            "Within, an envoy of the palace asks whether you will carry Jeuno's greetings back to the Empire.",
            "You agree to bear the message east.",
        ],
        log: "In Ru'Lude Gardens you agree to carry Jeuno's greetings to Aht Urhgan.",
        after: "The doors of the Audience Chamber are shut.",
    },
    Stage {
        step: ml::WESTERLY_WINDS,
        scene: WHITEGATE_SCENE,
        actor: RAILLEFAL,
        prompt: "Raillefal waves you over to a teahouse table. \"You went all the way to San d'Oria for me. Sit.\"",
        early: "Raillefal stares out toward the harbour and says nothing.",
        dialogue: &[
            "\"Halver read it? Then I owe you more than coin.\"",
            "\"Give this note to Naja. It vouches for you, whatever she says about knights.\"",
            "Key item obtained: Raillefal's Note.",
        ],
        log: "Raillefal writes you a note of thanks for Naja Salaheem.",
        after: "Raillefal raises his cup to you.",
    },
    Stage {
        step: ml::A_MERCENARY_LIFE,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem snatches the note. \"A knight vouching for my mercenary? Hmph.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"Fine. You're one of mine now, and mine work until they drop.\"",
            "\"Every mission you finish fills the company coffers. Don't let me catch you idle.\"",
            UNDERSEA_NOTE,
        ],
        log: "Naja Salaheem sets you to the mercenary's life.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::UNDERSEA_SCOUTING,
        scene: ALZADAAL_SCENE,
        actor: UNDERSEA_SPEAKER,
        prompt: "Glyphs glimmer along the drowned stones. Salaheem's patrol orders bid you survey them.",
        early: "Ancient stones lie silent under the sea.",
        dialogue: &[
            "Light from far above ripples across the ruins. Strange currents tug at you, all pulling one way.",
            "Among the stones lies a compass whose needle swings toward the deep.",
            "Key item obtained: Astral Compass.",
            "Your orders end: report back to Whitegate.",
        ],
        log: "You patrol the Alzadaal Undersea Ruins and find an Astral compass.",
        after: "The ruins lie silent. Your patrol here is done.",
    },
    Stage {
        step: ml::ASTRAL_WAVES,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem eyes the compass in your hand. \"Back from the deep, are we? Report.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"Currents pulling toward the ruins, eh? Not my problem, as long as the Empire pays.\"",
            "\"Keep that compass. Somebody upstairs will want to hear about it.\"",
        ],
        log: "You report the undersea currents to Naja Salaheem.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::IMPERIAL_SCHEMES,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem drums her fingers. \"New orders. Don't make that face.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"There's an old puppeteer in Nashmau, Pyopyoroon. The palace wants something from him.\"",
            "\"Take the Silver Sea ship from the pier and see what he asks for.\"",
        ],
        log: "Naja Salaheem sends you to Pyopyoroon in Nashmau.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::ROYAL_PUPPETEER,
        scene: NASHMAU_SCENE,
        actor: PYOPYOROON,
        prompt: "Pyopyoroon sniffs at the flask you carry. \"Jody's acid! Give it here, give it here.\"",
        early: "Pyopyoroon tinkers with a puppet's jointed arm.",
        dialogue: &[
            "Pyopyoroon mixes the acid into a tiny vial and stoppers it with a cork.",
            "\"Spectral scent. The dead can smell it. Take it to the Caedarva Mire, west of the town.\"",
            "Key item obtained: Vial of Spectral Scent.",
            "\"Find Jazaraat's Headstone there. He has something your palace wants.\"",
        ],
        log: "Pyopyoroon trades Jody's acid for a vial of spectral scent.",
        after: "Pyopyoroon waves you westward. \"The headstone, the headstone!\"",
    },
    Stage {
        step: ml::THE_DOLPHIN_CREST,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem snatches up the gold coin. \"An Ephramadian crest! Where did you dig this up?\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"A dolphin crest. That's pirate business, and pirates mean the Arrapago Reef.\"",
            "\"Keep the coin. You'll need it where you're going next.\"",
            BLACK_COFFIN_NOTE,
        ],
        log: "Naja Salaheem reads the dolphin crest on Jazaraat's coin.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::GHOSTS_OF_THE_PAST,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem looks up from the ledger. \"Back from the reef in one piece? Sit down and talk.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"Pirates who sail under a dead kingdom's crest. Ghosts, the sailors call them.\"",
            "\"Ghosts or not, the palace is paying attention now, and so am I.\"",
        ],
        log: "You tell Naja Salaheem of the Ashu Talif's crew.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::GUESTS_OF_THE_EMPIRE,
        scene: WHITEGATE_SCENE,
        actor: IMPERIAL_WHITEGATE,
        prompt: "The guards at the Imperial Whitegate look you over. Naja's word has gone ahead of you: the palace expects a mercenary.",
        early: "The Imperial Whitegate is shut. The guards turn away all who are not summoned.",
        dialogue: &[
            "You are led through the Imperial Whitegate and into the palace gardens.",
            "An envoy of the court thanks Salaheem's Sentinels for their service on the reef.",
            "You are sent back to the company with the palace's favour.",
        ],
        log: "You are received at the palace through the Imperial Whitegate.",
        after: "The Imperial Whitegate is shut. The guards nod to you.",
    },
    Stage {
        step: ml::PASSING_GLORY,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem is grinning. \"The palace, of all places! Tell me everything.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"Glory passes. Coin stays. Remember that, mercenary.\"",
            "\"Still, a little glory never hurt the company's name.\"",
        ],
        log: "Naja Salaheem hears of your audience at the palace.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::SWEETS_FOR_THE_SOUL,
        scene: WHITEGATE_SCENE,
        actor: RAILLEFAL,
        prompt: "Raillefal beckons you into the Shararat Teahouse. Something has the regulars talking.",
        early: "Raillefal stares out toward the harbour and says nothing.",
        dialogue: &[
            "Over sweets and tea, a small girl in fine clothes asks the room about the old ruins under the Aydeewa Subterrane.",
            "\"Someone ought to keep her out of trouble,\" Raillefal says, and looks at you.",
            "The trail leads from Wajaom Woodlands down into the Aydeewa Subterrane's lower caverns.",
        ],
        log: "At the Shararat Teahouse you hear of a visitor bound for the Aydeewa Subterrane.",
        after: "Raillefal raises his cup to you.",
    },
    Stage {
        step: ml::TEAHOUSE_TUMULT,
        scene: AYDEEWA_SCENE,
        actor: BLANK_TARGET,
        prompt: "Fresh footprints end at a carved stone in the cavern floor.",
        early: "A worn carving lies in the cavern floor.",
        dialogue: &[
            "Beneath the carving, old Olduum stonework shows through the rock.",
            "Whoever left the footprints is gone, but the find will interest Salaheem's Sentinels.",
            "Report back to Naja Salaheem in Whitegate.",
        ],
        log: "You find old ruins beneath the Aydeewa Subterrane.",
        after: "The carving lies quiet in the cavern floor.",
    },
    Stage {
        step: ml::FINDERS_KEEPERS,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem leans over the counter of Salaheem's Sentinels. \"Ruins? Under Aydeewa? Finders keepers, I say.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"Whatever's down there, the company gets its share.\"",
            "\"Now. There's a delegation heading for Mount Zhayolm, and they want an escort.\"",
            SHIELD_NOTE,
        ],
        log: "Naja Salaheem claims the Aydeewa find for the company.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::SOCIAL_GRACES,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem waves you into Salaheem's Sentinels. \"The envoy came back without a scratch. Your doing, I hear.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"Lady Karababa of Windurst sends her thanks. Very polite. Very proper.\"",
            "\"Now the palace wants to show her how civilised Whitegate is. Guess who has to be civilised.\"",
        ],
        log: "You report the Navukgo Execution Chamber to Naja Salaheem.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::FOILED_AMBITION,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem drums her fingers on the counter. \"Someone has been asking after Karababa's itinerary. Too many questions.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"Whoever it was, they left in a hurry when the Sentinels started asking questions back.\"",
            "\"A plot foiled before it starts. That's the best kind.\"",
        ],
        log: "Naja Salaheem tells of a plot against the envoy, foiled.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::PLAYING_THE_PART,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem has a new assignment. \"A certain young lady needs an escort who can keep quiet.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"You'll play the part of a hired sword, and nothing more. Understood?\"",
            "\"Good. The palace gate will expect you.\"",
        ],
        log: "Naja Salaheem assigns you to escort Aphmau.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::SEAL_OF_THE_SERPENT,
        scene: WHITEGATE_SCENE,
        actor: IMPERIAL_WHITEGATE,
        prompt: "The guards at the Imperial Whitegate ask you to lay down your arms before you pass.",
        early: "The Imperial Whitegate is shut. The guards turn away all who are not summoned.",
        dialogue: &[
            "Unarmed, you are led through the gate under the serpent seal of the Empire.",
            "Within, you are told the young lady will travel to the Aydeewa Subterrane, and you will follow.",
        ],
        log: "You pass the Imperial Whitegate under the serpent seal.",
        after: "The Imperial Whitegate is shut. The guards nod to you.",
    },
    Stage {
        step: ml::MISPLACED_NOBILITY,
        scene: AYDEEWA_SCENE,
        actor: BLANK_TARGET,
        prompt: "Small footprints lead to the carved stone again. Someone of rank has wandered far from home.",
        early: "A worn carving lies in the cavern floor.",
        dialogue: &[
            "Beside the carving you find Aphmau, out of breath and very pleased with herself.",
            "You see her safely back toward Whitegate.",
        ],
        log: "You find Aphmau beneath the Aydeewa Subterrane.",
        after: "The carving lies quiet in the cavern floor.",
    },
    Stage {
        step: ml::BASTION_OF_KNOWLEDGE,
        scene: WHITEGATE_SCENE,
        actor: WALAHRA_DOOR,
        prompt: "The doors of Walahra Temple stand ajar. Aphmau's voice carries from inside.",
        early: "The doors of Walahra Temple are closed.",
        dialogue: &[
            "Within the temple, Aphmau asks you to stay on as her mercenary.",
            "\"Someone is after my automaton,\" she whispers. \"I need someone I can trust.\"",
            PUPPET_NOTE,
        ],
        log: "Aphmau takes you on as her mercenary in Walahra Temple.",
        after: "The doors of Walahra Temple are closed.",
    },
    Stage {
        step: ml::PREVALENCE_OF_PIRATES,
        scene: ARRAPAGO_SCENE,
        actor: CUTTER,
        prompt: "The Cutter's crew wave you aboard. \"Salaheem's mercenary! The Empire has work for you, and so do we.\"",
        early: "The Cutter rides at anchor. Her crew keep to themselves.",
        dialogue: &[
            "Over the rail, the pirates tell of Lamiae gathering in the drowned caves of Periqia.",
            "An Immortal waiting on the deck hands you papers stamped with the imperial seal.",
            "Key item obtained: Periqia Assault Area Entry Permit.",
            "\"The Runic Seal on Caedarva's plateau will take you there. Go.\"",
        ],
        log: "Aboard the Cutter you receive a Periqia Assault area entry permit.",
        after: "The Cutter's crew nod to you from the rail.",
    },
    Stage {
        step: ml::IN_THE_BLOOD,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem looks up sharply. \"Back from Periqia? The Grand Vizier himself wants your report.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"The court puppetmaster, unmasked at last. Blood will out, they say.\"",
            "Naja counts out the company's share and pushes an Imperial gold piece your way, then thinks better of it.",
        ],
        log: "You report the court puppetmaster's identity to Naja Salaheem.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::SENTINELS_HONOR,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem straightens her collar. \"The palace speaks well of Salaheem's Sentinels. Of you, even.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"The Sentinels' honour is worth more than gold. Almost.\"",
            "\"Now. The pirates on that Cutter want a word with you again. Take the coin.\"",
        ],
        log: "Naja Salaheem sends you back to the Cutter for the Sentinels' honour.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::TESTING_THE_WATERS,
        scene: ARRAPAGO_SCENE,
        actor: CUTTER,
        prompt: "The Cutter's mate eyes the gold coin in your hand. \"That crest again. Show it here.\"",
        early: "The Cutter rides at anchor. Her crew keep to themselves.",
        dialogue: &[
            "The pirates pass the Ephramadian coin from hand to hand and fall quiet.",
            "Their captain presses a cloudy glass orb into your palm.",
            "Key item obtained: Percipient Eye.",
            "\"Talacca Cove, north through the tunnel. Someone there has waited a long time for that coin.\"",
        ],
        log: "Aboard the Cutter the pirates trade you a percipient eye for a look at the coin.",
        after: "The Cutter's crew nod to you from the rail.",
    },
    Stage {
        step: ml::GAZE_OF_THE_SABOTEUR,
        scene: TALACCA_SCENE,
        actor: COVE_MARK,
        prompt: "Something glints in a crack in the cave wall, where Gessho stood before he vanished.",
        early: "A dark crack runs up the cave wall.",
        dialogue: &[
            "Wedged in the rock is a slender dagger of pale, luminous metal.",
            "Key item obtained: Luminian Dagger.",
            "Whoever left it meant it to be found. Take it to Naja Salaheem.",
        ],
        log: "In Talacca Cove you find a Luminian dagger.",
        after: "The crack in the cave wall is empty now.",
    },
    Stage {
        step: ml::PATH_OF_BLOOD,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem stares at the dagger you lay on the counter of Salaheem's Sentinels.",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"A Luminian blade. That is no pirate's weapon.\"",
            "\"Whatever her last orders were, you followed them. The rest is for people above my pay.\"",
            STIRRINGS_NOTE,
        ],
        log: "Naja Salaheem takes the Luminian dagger's message.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::STIRRINGS_OF_WAR,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem waves a sealed letter at you. \"The Shararat Teahouse is buzzing, and the palace wants a mercenary with a clean record. Yours will do.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "In the teahouse the talk is all of war: the Empire, the Mamool Ja, the Trolls and the Undead Swarm.",
            "Naja presses a summons sealed in blue wax into your hands.",
            "Key item obtained: Allied Council Summons.",
            "\"The Allied Council sits in Jeuno. Present it at the palace doors in Ru'Lude Gardens.\"",
        ],
        log: "Naja Salaheem hands you an Allied Council Summons.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    Stage {
        step: ml::ALLIED_RUMBLINGS,
        scene: crate::cop_missions::RULUDE_SCENE,
        actor: AUDIENCE_CHAMBER_DOOR.id,
        prompt: "The guards at the palace doors read your summons and stand aside.",
        early: "The doors of the Audience Chamber are closed.",
        dialogue: &[
            "Inside, the envoys of the three nations argue over the Empire's war.",
            "King Trion of San d'Oria asks what you have seen in Aht Urhgan, and listens.",
            "The council keeps your summons. Its word will reach Whitegate before you do.",
        ],
        log: "At Ru'Lude Gardens the Allied Council hears your report.",
        after: "The doors of the Audience Chamber are closed.",
    },
    Stage {
        step: ml::UNRAVELING_REASON,
        scene: WAJAOM_SCENE,
        actor: LEYPOINT,
        prompt: "The Leypoint pulses as you near it, as Pherimociel said it would.",
        early: "A pale glow hangs over the stones of the Leypoint.",
        dialogue: &[
            "Light floods the clearing, and for a moment you see Aht Urhgan from far above.",
            "A voice you almost know speaks of a machine god sleeping beneath the sea.",
            "The glow fades. Rodin-Comidin of the Automaton Workshop will know what it means.",
        ],
        log: "At the Wajaom Leypoint you see a vision of the god beneath the sea.",
        after: "The Leypoint glows faintly.",
    },
    Stage {
        step: ml::LIGHT_OF_JUDGMENT,
        scene: WHITEGATE_SCENE,
        actor: RODIN_COMIDIN,
        prompt: "Rodin-Comidin looks up from a half-built automaton. \"A vision at a leypoint? Then it has begun.\"",
        early: "Rodin-Comidin is absorbed in his work.",
        dialogue: &[
            "\"Amnaf has fled to Nyzul Isle, beneath the Alzadaal Undersea Ruins. She means to wake what sleeps there.\"",
            "He unrolls a chart of the ruins and marks a route in red.",
            "Key item obtained: Nyzul Isle Route.",
            "\"The Runic Portal in Alzadaal's western hall will carry you there. Take the route, and take care.\"",
        ],
        log: "Rodin-Comidin gives you the route to Nyzul Isle.",
        after: "Rodin-Comidin nods to you without looking up.",
    },
    Stage {
        step: ml::FANGS_OF_THE_LION,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem is waiting for you, for once without the ledgers. \"Amnaf is dead? Then listen well.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"Razfahd has taken Nashmeira's place at the palace, and Raubahn follows him.\"",
            "She hands you a small mirror of polished mythril. \"From the Empress. She asks for you.\"",
            "Key item obtained: Mythril Mirror.",
            "\"They have gone to Nyzul Isle. Follow them, mercenary. The blank target will lead you on.\"",
        ],
        log: "Naja Salaheem gives you the Empress's mythril mirror.",
        after: "Naja Salaheem is counting imperial coin.",
    },
    // 28I: the finale (stopped at Ragnarok before the policy).
    Stage {
        step: ml::RAGNAROK,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem leaps up from behind the ledgers. \"You're back! Sit, mercenary, and tell me everything.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "You tell Naja of Nyzul Isle: of Alexander's fall, of Razfahd and of Raubahn.",
            "\"So the war is over, and the Empress lives. The palace will want to thank you itself.\"",
            "\"Nashmeira is to be crowned. Go to the Imperial Whitegate, and dress for the palace, mercenary.\"",
        ],
        log: "You report the battle of Nyzul Isle to Naja Salaheem.",
        after: "Naja Salaheem is polishing a medal she does not mean to give you.",
    },
    Stage {
        step: ml::IMPERIAL_CORONATION,
        scene: WHITEGATE_SCENE,
        actor: IMPERIAL_WHITEGATE,
        prompt: "The guards at the Imperial Whitegate bow and open the gate for you.",
        early: "The Imperial Whitegate is shut. The guards turn away all who are not summoned.",
        dialogue: &[
            "In the palace hall Nashmeira is crowned Empress of Aht Urhgan before her court.",
            "The Empress names you Champion of Aht Urhgan, and the court applauds.",
            RING_CHOICE,
        ],
        log: "You witness the coronation of Empress Nashmeira.",
        after: "The Imperial Whitegate is shut. The guards salute you.",
    },
    Stage {
        step: ml::ETERNAL_MERCENARY,
        scene: WHITEGATE_SCENE,
        actor: NAJA_SALAHEEM,
        prompt: "Naja Salaheem straightens a crown on her desk. \"There you are. This belongs to you.\"",
        early: "Naja Salaheem is busy with the company ledgers.",
        dialogue: &[
            "\"The Glory Crown, for the Empire's champion. Salaheem's Sentinels never had a finer mercenary.\"",
            "Obtained: Glory Crown.",
            "\"Now, the war is over, but the contracts are not. Back to work!\"",
            COMPLETE_NOTE,
        ],
        log: "Naja Salaheem gives you the Glory Crown.",
        after: "Naja Salaheem is counting imperial coin.",
    },
];
/// Whether `pages` of `actor` are what it says while no step waits at it: a
/// stage's line before or after.
pub fn rests(actor: u32, pages: &[String]) -> bool {
    pages.first().is_some_and(|said| {
        STAGES
            .iter()
            .any(|s| s.actor == actor && [s.early, s.after].contains(&said.as_str()))
    })
}
/// The Empress Crowned (28I): what the Imperial Whitegate says while the
/// ring is to be chosen (the last line of Imperial Coronation's text).
pub const RING_CHOICE: &str = "The Empress offers you one of three rings with the Imperial Standard: Balrahn's Ring, Ulthalam's Ring or Jalzahn's Ring. Choose one.";
/// The three rings of The Empress Crowned, in BG-Wiki's order of the owned
/// rows (15807-15809). Exactly one is granted, once.
pub const RINGS: [crate::inventory::Item; 3] = [
    crate::inventory::Item::BalrahnsRing,
    crate::inventory::Item::UlthalamsRing,
    crate::inventory::Item::JalzahnsRing,
];
/// The Imperial Standard, granted with the ring (28I).
pub const STANDARD: crate::inventory::Item = crate::inventory::Item::ImperialStandard;
/// Eternal Mercenary's Glory Crown (28I).
pub const CROWN: crate::inventory::Item = crate::inventory::Item::GloryCrown;
/// Said by Naja while Eternal Mercenary is due and the bag is full.
pub const CROWN_ROOM: &str =
    "Naja Salaheem holds out the Glory Crown. \"Make room in your bag first, mercenary.\"";
/// The Empress Crowned's completion log (a choice, 28I).
pub const EMPRESS_LOG: &str =
    "The Empress's gifts are yours: the Imperial Standard and a ring of the Empire.";
/// Every finale item and the first step after which a save may hold it.
pub fn reward_allowed(item: crate::inventory::Item, completed: u8) -> Option<bool> {
    if RINGS.contains(&item) || item == STANDARD {
        Some(completed > ml::THE_EMPRESS_CROWNED)
    } else if item == CROWN {
        Some(completed > ml::ETERNAL_MERCENARY)
    } else {
        None
    }
}
/// Royal Puppeteer's wait: Pyopyoroon's request while the acid is missing.
pub const ACID_REQUEST: &str = "Pyopyoroon wrinkles his nose. \"No acid, no scent. The Great Ameretats in the Aydeewa Subterrane carry Jody's acid. Bring me some.\"";
/// Lost Kingdom's completion log (a fight, not a text stage).
pub const LOST_KINGDOM_LOG: &str =
    "Jazaraat falls, and his headstone yields an Ephramadian gold coin.";
/// The Black Coffin's completion log (a fight on the reef, 28E).
pub const BLACK_COFFIN_LOG: &str =
    "The Ashu Talif's sailor is beaten on the reef, and the Cutter's crew withdraws.";
/// Shield of Diplomacy's completion log (a fight in Navukgo, 28F).
pub const SHIELD_LOG: &str =
    "Khimaira 13 falls in the Navukgo Execution Chamber, and the envoy is safe.";
/// Puppet in Peril's completion log (a fight in the Jade Sepulcher, 28G).
pub const PUPPET_LOG: &str =
    "Lancelord Gaheel Ja falls in the Jade Sepulcher, and the automaton is safe.";
/// Shades of Vengeance's completion log (a fight in Periqia, 28G).
pub const SHADES_LOG: &str = "The K23H1-LAMIA fall in Periqia, and the permit is spent.";
/// Legacy of the Lost's completion log (a fight in Talacca Cove, 28G).
pub const LEGACY_LOG: &str = "Gessho yields in Talacca Cove, and his doubles fade into the dark.";
/// Path of Darkness's completion log (a fight on Nyzul Isle, 28H).
pub const DARKNESS_LOG: &str = "Amnaf falls on Nyzul Isle, and the Imperial Gears grind to a halt.";
/// Nashmeira's Plea's completion log (a fight on Nyzul Isle, 28H).
pub const PLEA_LOG: &str = "Alexander falls silent on Nyzul Isle, and Nashmeira is safe.";
/// The completion log of a fought step, if `step` is one.
pub fn fight_log(step: u8) -> Option<&'static str> {
    match step {
        ml::LOST_KINGDOM => Some(LOST_KINGDOM_LOG),
        ml::THE_BLACK_COFFIN => Some(BLACK_COFFIN_LOG),
        ml::SHIELD_OF_DIPLOMACY => Some(SHIELD_LOG),
        ml::PUPPET_IN_PERIL => Some(PUPPET_LOG),
        ml::SHADES_OF_VENGEANCE => Some(SHADES_LOG),
        ml::LEGACY_OF_THE_LOST => Some(LEGACY_LOG),
        ml::PATH_OF_DARKNESS => Some(DARKNESS_LOG),
        ml::NASHMEIRAS_PLEA => Some(PLEA_LOG),
        _ => None,
    }
}
/// The completion log of a step completed by a choice (The Empress Crowned,
/// 28I), if `step` is one.
pub fn choice_log(step: u8) -> Option<&'static str> {
    (step == ml::THE_EMPRESS_CROWNED).then_some(EMPRESS_LOG)
}

/// The speakers every stage may use, by (scene, actor): the Whitegate and
/// Bhaflau residents and the 28C session speakers.
fn known_speaker(scene: u64, actor: u32) -> bool {
    az::WHITEGATE_RESIDENTS
        .iter()
        .any(|r| scene == WHITEGATE_SCENE && r.id == actor)
        || az::BHAFLAU_RESIDENTS
            .iter()
            .any(|r| scene == BHAFLAU_SCENE && r.id == actor)
        || SESSION_SPEAKERS
            .iter()
            .any(|a| a.scene == scene && a.id == actor)
        || [
            (
                NASHMAU_SCENE,
                &crate::toau_chapter_two::NASHMAU_RESIDENTS[..],
            ),
            (
                ALZADAAL_SCENE,
                &crate::toau_chapter_two::ALZADAAL_RESIDENTS[..],
            ),
            (
                ARRAPAGO_SCENE,
                &crate::toau_chapter_three::ARRAPAGO_RESIDENTS[..],
            ),
            (
                TALACCA_SCENE,
                &crate::toau_chapter_five::TALACCA_RESIDENTS[..],
            ),
        ]
        .iter()
        .any(|(s, rs)| *s == scene && rs.iter().any(|r| r.id == actor))
        || crate::toau_chapter_three::SESSION_SPEAKERS
            .iter()
            .any(|a| a.scene == scene && a.id == actor)
        || crate::toau_chapter_four::SESSION_SPEAKERS
            .iter()
            .any(|a| a.scene == scene && a.id == actor)
        || [
            crate::toau_chapter_six::RODIN_COMIDIN,
            crate::toau_chapter_six::WAJAOM_LEYPOINT,
        ]
        .iter()
        .any(|a| a.scene == scene && a.id == actor)
}
/// Speakers who also serve other lines (Halver, a San d'Oria mission giver,
/// and the Audience Chamber door of the Magicite mission): they speak for
/// this line only while their step is due or just done.
fn shared(scene: u64, actor: u32) -> bool {
    SESSION_SPEAKERS
        .iter()
        .any(|a| a.scene == scene && a.id == actor)
}

pub fn stage(step: u8) -> Option<&'static Stage> {
    STAGES.iter().find(|s| s.step == step)
}
/// The stage the next talk would complete, if `actor` is its speaker and the
/// line has not reached its stop.
pub fn due(
    progress: AhtUrhganProgress,
    scene: u64,
    actor: u32,
    shape: impl Into<Shape>,
) -> Option<&'static Stage> {
    let done = progress.completed();
    stage(done).filter(|s| done < stop(shape) && s.scene == scene && s.actor == actor)
}
/// Whether `actor` is one of the line's speakers.
pub fn speaks(scene: u64, actor: u32) -> bool {
    STAGES.iter().any(|s| s.scene == scene && s.actor == actor)
}
/// Whether the line waits at its stop (a finished line never waits).
pub fn waiting(progress: AhtUrhganProgress, shape: impl Into<Shape>) -> bool {
    !progress.finished() && progress.completed() == stop(shape)
}
/// The current step's journal line: its name, or why the line waits.
pub fn status(progress: AhtUrhganProgress, shape: impl Into<Shape>) -> String {
    let shape = shape.into();
    match progress.current() {
        None => format!("Treasures of Aht Urhgan: every mission is complete. {COMPLETE_NOTE}"),
        Some(step) if waiting(progress, shape) => format!(
            "Treasures of Aht Urhgan: {} (unavailable). {}",
            step.name,
            note(shape)
        ),
        Some(step) => format!("Treasures of Aht Urhgan: {}.", step.name),
    }
}

/// What a speaker's pages depend on.
#[derive(Clone, Copy, Debug)]
pub struct Context {
    pub progress: AhtUrhganProgress,
    pub keys: KeyItems,
    /// Whether the character may take the line at all.
    pub eligible: bool,
    /// Whether the catalog carries the 28C zones (`toau_chapter_one`).
    pub chapter_one: bool,
    /// Whether the catalog also carries the 28D zones (`toau_chapter_two`).
    pub chapter_two: bool,
    /// Whether the catalog also carries Arrapago Reef
    /// (`toau_chapter_three`).
    pub chapter_three: bool,
    /// Whether the catalog also carries Mount Zhayolm and the Navukgo
    /// Execution Chamber (`toau_chapter_four`).
    pub chapter_four: bool,
    /// Whether the catalog also carries the Jade Sepulcher, Periqia and
    /// Talacca Cove (`toau_chapter_five`).
    pub chapter_five: bool,
    /// Whether the catalog also carries Nyzul Isle (`toau_chapter_six`).
    pub chapter_six: bool,
    /// Whether the catalog also carries the exact `toau-finale.rules`
    /// policy (`toau_finale`, 28I).
    pub finale: bool,
}
impl Context {
    pub fn shape(&self) -> Shape {
        Shape::of_seven(
            self.chapter_one,
            self.chapter_two,
            self.chapter_three,
            self.chapter_four,
            self.chapter_five,
            self.chapter_six,
            self.finale,
        )
    }
}

/// Pages this speaker says for the line, if any. A speaker of several stages
/// (Naja Salaheem, Raillefal) speaks for the due one, else for the latest
/// one behind the line, else for the next one ahead. A shared speaker
/// (Halver) speaks only while his step is due or just done.
pub fn pages(cx: Context, scene: u64, actor: u32) -> Option<Vec<String>> {
    let mine = || {
        STAGES
            .iter()
            .filter(|s| s.scene == scene && s.actor == actor)
    };
    let first = mine().next()?;
    let done = cx.progress.completed();
    let shape = cx.shape();
    let wait = waiting(cx.progress, shape);
    if shared(scene, actor) && !mine().any(|s| s.step == done || s.step + 1 == done) {
        return None;
    }
    // The 28E session speakers exist only with Arrapago Reef.
    if !cx.chapter_three
        && crate::toau_chapter_three::SESSION_SPEAKERS
            .iter()
            .any(|a| a.scene == scene && a.id == actor)
    {
        return None;
    }
    // The 28F session speaker exists only with Mount Zhayolm and Navukgo.
    if !cx.chapter_four
        && crate::toau_chapter_four::SESSION_SPEAKERS
            .iter()
            .any(|a| a.scene == scene && a.id == actor)
    {
        return None;
    }
    // Speakers whose every stage is a 28G one (the Cutter, a 28E battlefield
    // device, and Talacca Cove's blank target) speak for the line only with
    // the 28G zones.
    if !cx.chapter_five && mine().all(|s| s.step > ml::PUPPET_IN_PERIL) {
        return None;
    }
    // The 28H session speakers (Rodin-Comidin, the Wajaom Leypoint) exist
    // only with Nyzul Isle.
    if !cx.chapter_six
        && [
            crate::toau_chapter_six::RODIN_COMIDIN,
            crate::toau_chapter_six::WAJAOM_LEYPOINT,
        ]
        .iter()
        .any(|a| a.scene == scene && a.id == actor)
    {
        return None;
    }
    let line = |l: &str| Some(vec![l.to_owned()]);
    // A stage at the stop (Stirrings of War before 28H) is not offered: the
    // speaker names the wait instead.
    if let Some(s) = mine().find(|s| s.step == done && done != stop(shape)) {
        if !cx.eligible {
            return line("Only a sworn adventurer with a nation's campaign may take this mission.");
        }
        if AHT_URHGAN[usize::from(s.step)]
            .requires
            .iter()
            .any(|k| !cx.keys.has(*k))
        {
            if s.step == ml::ROYAL_PUPPETEER {
                return line(ACID_REQUEST);
            }
            return line("You lack what this mission requires. A required key item is missing.");
        }
        return line(s.prompt);
    }
    if let Some(s) = mine().rfind(|s| s.step < done) {
        if done == s.step + 1 {
            return Some(
                s.dialogue
                    .iter()
                    .map(|l| match *l {
                        UNAVAILABLE_NOTE if cx.chapter_one => STAGING_POINT_HINT,
                        UNDERSEA_NOTE if cx.chapter_two => UNDERSEA_HINT,
                        BLACK_COFFIN_NOTE if cx.chapter_three => BLACK_COFFIN_HINT,
                        SHIELD_NOTE if cx.chapter_four => SHIELD_HINT,
                        PUPPET_NOTE if cx.chapter_five => PUPPET_HINT,
                        RAGNAROK_NOTE if cx.finale => RAGNAROK_HINT,
                        l => l,
                    })
                    .map(str::to_owned)
                    .collect(),
            );
        }
        if wait {
            return Some(vec![s.after.to_owned(), note(shape).to_owned()]);
        }
        return line(s.after);
    }
    let ahead = mine().find(|s| s.step > done).unwrap_or(first);
    if wait {
        return Some(vec![ahead.early.to_owned(), note(shape).to_owned()]);
    }
    line(ahead.early)
}

/// Authored policy rows checked whenever the capability is enabled.
pub fn validate_definition() -> Result<(), String> {
    let last = stop(Shape::ChapterSix);
    if STOPS.iter().any(|s| usize::from(*s) >= AHT_URHGAN.len())
        || STOPS.windows(2).any(|w| w[0] >= w[1])
        || last != *STOPS.last().unwrap()
        || usize::from(ml::ETERNAL_MERCENARY) + 1 != AHT_URHGAN.len()
        || usize::from(stop(Shape::Finale)) != AHT_URHGAN.len()
    {
        return Err("Aht Urhgan stops drifted from the mission line".into());
    }
    for (i, step) in AHT_URHGAN.iter().enumerate() {
        let staged = stage(i as u8).is_some();
        let fought = ml::AhtUrhgan::battlefield_for(i as u8).is_some();
        let chosen = choice_log(i as u8).is_some();
        // Every step is exactly one of: staged as text, won in a fight or
        // (The Empress Crowned, 28I) completed by a choice. The stops are
        // played in the later shapes; the finale has none.
        if [staged, fought, chosen].iter().filter(|b| **b).count() != 1 {
            return Err(format!(
                "Aht Urhgan step {} must be staged, fought or chosen",
                step.name
            ));
        }
    }
    let crown = stage(ml::ETERNAL_MERCENARY).ok_or("Eternal Mercenary is not staged")?;
    if !crown
        .dialogue
        .contains(&format!("Obtained: {}.", CROWN.label()).as_str())
        || !crown.dialogue.contains(&COMPLETE_NOTE)
        || stage(ml::IMPERIAL_CORONATION).is_none_or(|s| {
            s.actor != IMPERIAL_WHITEGATE || s.dialogue.last() != Some(&RING_CHOICE)
        })
        || RINGS.iter().any(|r| !RING_CHOICE.contains(r.label()))
        || !RING_CHOICE.contains(STANDARD.label())
        || [RINGS[0], RINGS[1], RINGS[2], STANDARD, CROWN].map(|i| i as u32)
            != [15807, 15808, 15809, 129, 16070]
        || [RINGS[0], RINGS[1], RINGS[2], STANDARD, CROWN]
            .iter()
            .any(|i| !i.stars_rare())
    {
        return Err("Aht Urhgan finale rewards drifted from their owned items".into());
    }
    for (i, s) in STAGES.iter().enumerate() {
        let step = AHT_URHGAN
            .get(usize::from(s.step))
            .ok_or("Aht Urhgan stage beyond the mission line")?;
        if s.dialogue.is_empty()
            || [s.prompt, s.early, s.log, s.after]
                .iter()
                .any(|t| t.is_empty())
            || !known_speaker(s.scene, s.actor)
            || ml::AhtUrhgan::battlefield_for(s.step).is_some()
            || STAGES[..i].iter().any(|o| o.step >= s.step)
        {
            return Err(format!("Invalid Aht Urhgan stage for {}", step.name));
        }
        for k in step.grants {
            let line = format!("Key item obtained: {}.", k.label());
            if !s.dialogue.contains(&line.as_str()) {
                return Err(format!("{} does not announce its key item", step.name));
            }
        }
    }
    // The speaker of the step before each stop names the wait.
    for (u, text) in [
        (stop(false), UNAVAILABLE_NOTE),
        (stop(true), UNDERSEA_NOTE),
        (stop(Shape::ChapterTwo), BLACK_COFFIN_NOTE),
        (stop(Shape::ChapterThree), SHIELD_NOTE),
        (stop(Shape::ChapterFour), PUPPET_NOTE),
        (stop(Shape::ChapterFive), STIRRINGS_NOTE),
        (last, RAGNAROK_NOTE),
    ] {
        // A step won in a fight (Nashmeira's Plea before Ragnarok) names
        // the wait at its battlefield device once the fight is won.
        let fought_names = |u: u8| {
            crate::toau_chapter_six::device_pages(NYZUL_MARK, u, false, false)
                .is_some_and(|lines| lines.iter().any(|l| l == text))
        };
        if u > 0
            && stage(u - 1).is_none_or(|s| !s.dialogue.contains(&text))
            && !(ml::AhtUrhgan::battlefield_for(u - 1).is_some() && fought_names(u))
        {
            return Err("Aht Urhgan wait is not announced".into());
        }
    }
    let r = az::WHITEGATE_RESIDENTS;
    if r[0].name != "Naja Salaheem"
        || r[1].name != "Raillefal"
        || az::BHAFLAU_RESIDENTS[0].name != "Daswil"
        || r.iter()
            .any(|x| (x.id >> 12) != (0x01000 | u32::from(az::AHT_URHGAN_WHITEGATE.area)))
        || (DASWIL >> 12) != (0x01000 | u32::from(az::BHAFLAU_THICKETS.area))
        || HALVER.name != "Halver"
        || (HALVER.id >> 12) != (0x01000 | u32::from(HALVER.area))
        || (AUDIENCE_CHAMBER_DOOR.id >> 12) != (0x01000 | u32::from(AUDIENCE_CHAMBER_DOOR.area))
        || AUDIENCE_CHAMBER_DOOR.name != "Door:Audience Chamber"
        || crate::toau_chapter_two::PYOPYOROON.name != "Pyopyoroon"
        || [PYOPYOROON, UNDERSEA_SPEAKER, HEADSTONE]
            .iter()
            .zip([NASHMAU_SCENE, ALZADAAL_SCENE, CAEDARVA_SCENE])
            .any(|(id, scene)| {
                crate::aht_urhgan_zones::zone_by_scene(scene)
                    .is_none_or(|z| (id >> 12) != (0x01000 | u32::from(z.area)))
            })
        || crate::toau_chapter_three::CUTTER.name != "Cutter"
        || (CUTTER >> 12) != (0x01000 | u32::from(crate::landscapes::ARRAPAGO_REEF))
        || crate::toau_chapter_three::SESSION_SPEAKERS
            .iter()
            .chain(&crate::toau_chapter_four::SESSION_SPEAKERS)
            .any(|a| (a.id >> 12) != (0x01000 | u32::from(a.area)))
        || crate::toau_chapter_four::BRONZE_GATE.name != "Decorative Bronze Gate"
        || (BRONZE_GATE >> 12)
            != (0x01000 | u32::from(crate::landscapes::NAVUKGO_EXECUTION_CHAMBER))
        || crate::toau_chapter_five::ORNAMENTAL_DOOR.name != "Ornamental Door"
        || crate::toau_chapter_five::IRON_GATE.name != "Iron Gate"
        || crate::toau_chapter_five::ROCK_SLAB.name != "Rock Slab"
        || [
            (ORNAMENTAL_DOOR, crate::landscapes::JADE_SEPULCHER),
            (IRON_GATE, crate::landscapes::PERIQIA),
            (ROCK_SLAB, crate::landscapes::TALACCA_COVE),
            (COVE_MARK, crate::landscapes::TALACCA_COVE),
        ]
        .iter()
        .any(|(id, area)| (id >> 12) != (0x01000 | u32::from(*area)))
        || crate::toau_chapter_six::NYZUL_MARK.name != "???"
        || (NYZUL_MARK >> 12) != (0x01000 | u32::from(crate::landscapes::NYZUL_ISLE))
        || crate::toau_chapter_six::RODIN_COMIDIN.name != "Rodin-Comidin"
        || crate::toau_chapter_six::WAJAOM_LEYPOINT.name != "Leypoint"
        || [RODIN_COMIDIN, LEYPOINT]
            .iter()
            .zip([az::AHT_URHGAN_WHITEGATE.area, az::WAJAOM_WOODLANDS.area])
            .any(|(id, area)| (id >> 12) != (0x01000 | u32::from(area)))
    {
        return Err("Aht Urhgan stage speakers drifted from their owned rows".into());
    }
    Ok(())
}

/// The Aht Urhgan key items a save at `completed` steps holds: exactly those
/// its steps granted and did not spend, replayed from the line itself.
///
/// Jody's acid is a field drop, never a step grant: the replay supplies it
/// to Royal Puppeteer, and it is never part of the result (a save may hold
/// it only while Royal Puppeteer is due, see [`acid_allowed`]). The replay
/// wins Lost Kingdom's battlefield for it.
pub fn expected_keys(completed: u8) -> Result<KeyItems, String> {
    let mut progress = AhtUrhganProgress::default();
    let mut keys = KeyItems::default();
    let mut fields = crate::battlefield::Ledger::<ml::AhtUrhgan>::default();
    while progress.completed() < completed {
        let step = progress.completed();
        if step == ml::ROYAL_PUPPETEER {
            keys.grant(crate::key_items::KeyItem::JodysAcid);
        }
        if let Some(i) = ml::AhtUrhgan::battlefield_for(step) {
            if !fields.enter(i) {
                return Err("Aht Urhgan battlefield cannot be replayed".into());
            }
            fields.resolve(crate::battlefield::Outcome::Won);
        }
        if !progress.complete(&mut keys, &fields)? {
            return Err("Aht Urhgan progress cannot be replayed".into());
        }
    }
    Ok(keys)
}
/// Whether a save at `completed` steps may hold Jody's acid (28D): only
/// while Royal Puppeteer is due.
pub fn acid_allowed(completed: u8) -> bool {
    completed == ml::ROYAL_PUPPETEER
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key_items::KeyItem;
    fn cx_in(completed: u8, chapter_one: bool) -> Context {
        let mut progress = AhtUrhganProgress::default();
        let mut keys = KeyItems::default();
        let fields = crate::battlefield::Ledger::default();
        while progress.completed() < completed {
            assert!(progress.complete(&mut keys, &fields).unwrap());
        }
        Context {
            progress,
            keys,
            eligible: true,
            chapter_one,
            chapter_two: false,
            chapter_three: false,
            chapter_four: false,
            chapter_five: false,
            chapter_six: false,
            finale: false,
        }
    }
    /// The 28B (`toau-working-r2`) shape.
    fn cx(completed: u8) -> Context {
        cx_in(completed, false)
    }
    #[test]
    fn stages_cover_every_available_step_and_stop_at_immortal_sentries() {
        validate_definition().unwrap();
        assert_eq!(
            STAGES.map(|s| s.step),
            [
                0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 16, 17, 18, 19, 20, 22, 23, 24, 25,
                26, 27, 29, 31, 32, 33, 35, 36, 37, 38, 39, 40, 42, 44, 45, 47
            ]
        );
        assert_eq!(
            AHT_URHGAN[usize::from(stop(false))].name,
            "Immortal Sentries"
        );
        let p = AhtUrhganProgress::default();
        assert!(due(p, WHITEGATE_SCENE, NAJA_SALAHEEM, false).is_some());
        assert!(due(p, WHITEGATE_SCENE, RAILLEFAL, false).is_none());
        assert!(due(p, az::AL_ZAHBI.scene, NAJA_SALAHEEM, false).is_none());
        let at = cx(1).progress;
        assert!(waiting(at, false));
        for s in STAGES {
            assert!(due(at, s.scene, s.actor, false).is_none());
        }
        assert!(status(at, false).contains("unavailable"));
        assert_eq!(
            status(p, false),
            "Treasures of Aht Urhgan: Land of Sacred Serpents."
        );
        assert_eq!(
            status(cx(3).progress, false),
            "Treasures of Aht Urhgan: Knight of Gold."
        );
        // Beyond the stop nothing is due in the r2 shape; with the 28C zones
        // mission 3 is.
        assert!(due(cx(2).progress, WHITEGATE_SCENE, NAJA_SALAHEEM, false).is_none());
        assert_eq!(
            due(cx(2).progress, WHITEGATE_SCENE, NAJA_SALAHEEM, true)
                .unwrap()
                .step,
            2
        );
        // The replayed key items: the package until mission 2 spends it.
        assert_eq!(expected_keys(0).unwrap(), KeyItems::default());
        assert!(expected_keys(1).unwrap().has(KeyItem::SuppliesPackage));
        let k = expected_keys(4).unwrap();
        assert!(!k.has(KeyItem::SuppliesPackage));
        assert!(k.has(KeyItem::PscWildcatBadge) && k.has(KeyItem::RaillefalsLetter));
        assert!(expected_keys(10).unwrap().has(KeyItem::AstralCompass));
        assert!(expected_keys(16).unwrap().has(KeyItem::EphramadianGoldCoin));
        assert!(expected_keys(23).unwrap().has(KeyItem::EphramadianGoldCoin));
        // 28G: the permit from Prevalence of Pirates until Shades of
        // Vengeance spends it; the eye and the dagger kept.
        assert!(expected_keys(30).unwrap().has(KeyItem::PeriqiaPermit));
        let k = expected_keys(37).unwrap();
        assert!(!k.has(KeyItem::PeriqiaPermit));
        assert!(k.has(KeyItem::PercipientEye) && k.has(KeyItem::LuminianDagger));
        // 28H: the summons from Stirrings of War until Allied Rumblings
        // spends it; the route until Path of Darkness spends it; the mirror
        // kept.
        assert!(expected_keys(38)
            .unwrap()
            .has(KeyItem::AlliedCouncilSummons));
        assert!(!expected_keys(39)
            .unwrap()
            .has(KeyItem::AlliedCouncilSummons));
        assert!(expected_keys(41).unwrap().has(KeyItem::NyzulIsleRoute));
        let k = expected_keys(44).unwrap();
        assert!(!k.has(KeyItem::NyzulIsleRoute) && k.has(KeyItem::MythrilMirror));
        assert!(expected_keys(45).unwrap().has(KeyItem::MythrilMirror));
        // 28I: the finale grants no key item; the mirror is kept to the end.
        assert_eq!(expected_keys(48).unwrap(), expected_keys(44).unwrap());
        assert!(expected_keys(49).is_err());
    }
    #[test]
    fn with_the_chapter_one_zones_the_line_runs_to_undersea_scouting() {
        assert_eq!(
            AHT_URHGAN[usize::from(stop(true))].name,
            "Undersea Scouting"
        );
        assert_eq!(
            STOPS,
            [
                ml::IMMORTAL_SENTRIES,
                ml::UNDERSEA_SCOUTING,
                ml::THE_BLACK_COFFIN,
                ml::SHIELD_OF_DIPLOMACY,
                ml::PUPPET_IN_PERIL,
                ml::STIRRINGS_OF_WAR,
                ml::RAGNAROK
            ]
        );
        // Each step's speaker, in order, is due exactly when it is current.
        let speakers = [
            (WHITEGATE_SCENE, NAJA_SALAHEEM),
            (BHAFLAU_SCENE, DASWIL),
            (WHITEGATE_SCENE, NAJA_SALAHEEM),
            (WHITEGATE_SCENE, RAILLEFAL),
            (CHATEAU_SCENE, HALVER.id),
            (crate::cop_missions::RULUDE_SCENE, AUDIENCE_CHAMBER_DOOR.id),
            (WHITEGATE_SCENE, RAILLEFAL),
            (WHITEGATE_SCENE, NAJA_SALAHEEM),
        ];
        for (n, (scene, actor)) in speakers.into_iter().enumerate() {
            let p = cx_in(n as u8, true).progress;
            assert_eq!(due(p, scene, actor, true).unwrap().step, n as u8);
            // Without the zones only mission 1 is due; the rest wait.
            assert_eq!(due(p, scene, actor, false).is_some(), n == 0);
            for (other, (s2, a2)) in speakers.into_iter().enumerate() {
                if (s2, a2) != (scene, actor) {
                    assert!(due(p, s2, a2, true).is_none(), "{n} {other}");
                }
            }
        }
        let at = cx_in(8, true).progress;
        assert!(waiting(at, true) && !waiting(at, false));
        for (scene, actor) in speakers {
            assert!(due(at, scene, actor, true).is_none());
        }
        assert!(status(at, true).contains("Undersea Scouting (unavailable)"));
        assert!(status(at, true).contains(UNDERSEA_NOTE));
        assert_eq!(
            status(cx_in(1, true).progress, true),
            "Treasures of Aht Urhgan: Immortal Sentries."
        );
        // Key items through the stop: the letter is spent at Halver, the
        // note granted by Raillefal.
        let k = expected_keys(5).unwrap();
        assert!(!k.has(KeyItem::RaillefalsLetter) && k.has(KeyItem::PscWildcatBadge));
        let k = expected_keys(8).unwrap();
        assert!(k.has(KeyItem::RaillefalsNote) && !k.has(KeyItem::SuppliesPackage));
    }
    #[test]
    fn speakers_always_speak_and_name_the_wait() {
        let naja = |c| pages(c, WHITEGATE_SCENE, NAJA_SALAHEEM).unwrap();
        let rail = |c| pages(c, WHITEGATE_SCENE, RAILLEFAL).unwrap();
        assert!(naja(cx(0))[0].contains("Mhaura boat"));
        // At the stop: Naja repeats her welcome, which names the wait;
        // Raillefal is early and names it too.
        let welcome = naja(cx(1));
        assert_eq!(welcome.last().unwrap(), UNAVAILABLE_NOTE);
        assert!(welcome.contains(&"Key item obtained: Supplies Package.".to_owned()));
        let early = rail(cx(1));
        assert!(early[0].contains("harbour"));
        assert_eq!(early[1], UNAVAILABLE_NOTE);
        assert_eq!(rail(cx(0)).len(), 1);
        // Mission 3 and 4 text.
        assert!(naja(cx(2))[0].contains("enlistment"));
        assert!(naja(cx(3))[0].contains("proper mercenary"));
        assert!(rail(cx(3))[0].contains("gilded"));
        assert_eq!(
            rail(cx(4)).last().unwrap(),
            "Key item obtained: Raillefal's Letter."
        );
        assert!(naja(cx(4))[0].contains("imperial coin"));
        // Ineligible characters are told so.
        let mut c = cx(0);
        c.eligible = false;
        assert!(naja(c)[0].contains("sworn adventurer"));
        // Foreign scene or actor: nothing.
        assert!(pages(cx(0), az::AL_ZAHBI.scene, NAJA_SALAHEEM).is_none());
        assert!(pages(cx(0), WHITEGATE_SCENE, 0x010320c8).is_none());
        assert!(pages(cx(0), WHITEGATE_SCENE, az::FERRY_DEVICES[1].id).is_none());
    }
    #[test]
    fn chapter_one_speakers_point_the_way_and_halver_speaks_only_for_his_step() {
        let at = |n| cx_in(n, true);
        let naja = |c| pages(c, WHITEGATE_SCENE, NAJA_SALAHEEM).unwrap();
        // The welcome points to the staging point instead of the old wait.
        let welcome = naja(at(1));
        assert_eq!(welcome.last().unwrap(), STAGING_POINT_HINT);
        assert!(!welcome.iter().any(|l| l == UNAVAILABLE_NOTE));
        let daswil = |c| pages(c, BHAFLAU_SCENE, DASWIL).unwrap();
        assert!(daswil(at(0))[0].contains("keeps watch"));
        assert!(daswil(at(1))[0].contains("package"));
        assert!(daswil(at(2)).contains(&"Key item obtained: PSC Wildcat Badge.".to_owned()));
        assert!(daswil(at(5))[0].contains("salutes"));
        // Halver: silent for this line except while his step is due or done.
        let halver = |c| pages(c, CHATEAU_SCENE, HALVER.id);
        for n in [0, 1, 3, 6, 8] {
            assert!(halver(at(n)).is_none(), "{n}");
        }
        assert!(halver(at(4)).unwrap()[0].contains("eastern seal"));
        assert!(halver(at(5)).unwrap()[2].contains("Ru'Lude Gardens"));
        let door = |c| {
            pages(
                c,
                crate::cop_missions::RULUDE_SCENE,
                AUDIENCE_CHAMBER_DOOR.id,
            )
        };
        for n in [0, 4, 7, 8] {
            assert!(door(at(n)).is_none(), "{n}");
        }
        assert!(door(at(5)).unwrap()[0].contains("ajar"));
        assert!(door(at(6)).unwrap()[0].contains("envoy"));
        let rail = |c| pages(c, WHITEGATE_SCENE, RAILLEFAL).unwrap();
        assert!(rail(at(6))[0].contains("teahouse"));
        assert_eq!(
            rail(at(7)).last().unwrap(),
            "Key item obtained: Raillefal's Note."
        );
        assert!(naja(at(7))[0].contains("snatches the note"));
        // At the stop Naja names Undersea Scouting, and so does everyone else.
        assert_eq!(naja(at(8)).last().unwrap(), UNDERSEA_NOTE);
        assert_eq!(rail(at(8)).last().unwrap(), UNDERSEA_NOTE);
        assert_eq!(daswil(at(8)).last().unwrap(), UNDERSEA_NOTE);
        // Without the letter Halver will not take the step.
        let mut c = at(4);
        c.keys.take(KeyItem::RaillefalsLetter);
        assert!(halver(c).unwrap()[0].contains("lack"));
    }
}
