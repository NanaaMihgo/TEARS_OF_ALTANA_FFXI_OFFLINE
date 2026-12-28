//! re750, re797: the Shadowreign ([S]) areas are locked until the character
//! has done Wings of the Goddess mission 1 at a Cavernous Maw, as in retail.
//!
//! re797 replaces re750's stand-in unlock with retail's (LandSandBoat's
//! `maws` global and its WotG mission 1 script, read as a reference; the
//! table is its data, `content/lsb/maws.tsv`, checked against the owned
//! event banks):
//!
//! - The maws of Batallia Downs, Rolanberry Fields and Sauromugue Champaign
//!   open the line. Examining one without the Pure White Feather plays its
//!   owned "new" event 500 (parameter: the maw's bit slot), completes
//!   mission 1 ([`crate::wotg`]), grants the feather and carries the
//!   character to one of the three maws' [S] twins at random, registering
//!   that maw.
//! - A registered maw plays its owned warp event and offers the passage to
//!   its twin (re833: the event's answer, [`PASSAGE_GOES`]; the warp menu
//!   row, `warp_network::Network::Maw`, stays for a declined one); the past
//!   maws play their owned "add" event the first time and register
//!   themselves when the passage is taken. Today's maws of Jugner Forest,
//!   Pashhow Marshlands and Meriphataud Mountains (re750's unlock) no longer
//!   grant the feather: as in retail, they do nothing until their [S] twin
//!   has been registered.
//! - Every walking crossing from a present-day area into a Shadowreign area
//!   ([`passage_blocker`]) and every teleport into one stays refused until
//!   the feather is held (`zone_access`). Crossings back are always open.
//! - A character saved inside a Shadowreign area without the feather is
//!   moved out on load (`world-host`, [`present_of`]).
use crate::key_items::{KeyItem, KeyItems};
use crate::wotg::Progress;
use glam::Vec3;
use std::sync::OnceLock;

/// What a refused crossing says (the shared gate's reason).
pub const LOCKED: &str = crate::zone_access::LOCKED;

/// Whether `zone` is a Shadowreign area (`zone_access::is_past`, the one
/// list for walking and teleports).
pub fn is_past(zone: u16) -> bool {
    crate::zone_access::is_past(zone)
}

/// The area ordinal of a verified landscape scene.
pub fn zone_of_scene(scene: u64) -> Option<u16> {
    crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.scene == scene)
        .map(|l| l.area)
}

/// Whether the character has done the Cavernous Maw unlock.
pub fn unlocked(keys: &KeyItems) -> bool {
    crate::zone_access::past_unlocked_by(keys)
}

/// Why a walking crossing from scene `source` to scene `destination` is
/// refused: a present-day area into a Shadowreign one without the unlock.
pub fn passage_blocker(source: u64, destination: u64, keys: &KeyItems) -> Option<&'static str> {
    let to = zone_of_scene(destination)?;
    crate::zone_access::past_blocker(zone_of_scene(source), to, keys)
}

/// The present-day zone of past zone `zone`, for the [S] areas of the
/// engine's catalog (Southern San d'Oria [S], Jugner Forest [S], Batallia
/// Downs [S], Pashhow Marshlands [S], Rolanberry Fields [S], Meriphataud
/// Mountains [S], Sauromugue Champaign [S]).
pub fn present_of(zone: u16) -> Option<u16> {
    Some(match zone {
        80 => 230,
        // re800: East Ronfaure [S], Bastok Markets [S], North Gustaberg [S],
        // Windurst Waters [S], West Sarutabaruta [S].
        81 => 101,
        87 => 235,
        88 => 106,
        94 => 238,
        95 => 115,
        82 => 104,
        84 => 105,
        90 => 109,
        91 => 110,
        97 => 119,
        98 => 120,
        // re802: Fort Karugo-Narugo [S] has no present-day twin; a character
        // is moved to West Sarutabaruta, the present side of its West
        // Sarutabaruta [S] link. Crawlers' Nest [S]: Crawlers' Nest.
        96 => 115,
        171 => 197,
        // re806: Vunkerl Inlet [S] and Grauberg [S] have no present-day
        // twin (Jugner Forest and North Gustaberg, the present sides of
        // their Jugner Forest [S] and North Gustaberg [S] links); Garlaige
        // Citadel [S] and The Eldieme Necropolis [S] have theirs.
        83 => 104,
        89 => 106,
        164 => 200,
        175 => 195,
        // re814: La Vaule [S] has no present-day twin (Jugner Forest, the
        // present side of its Jugner Forest [S] link).
        85 => 104,
        // re839: the WotG instances Everbloom Hollow and Ruhotz Silvermines
        // (past zones) have no present-day twin: Batallia Downs and
        // Pashhow Marshlands, the present sides of the [S] areas their
        // doors stand in.
        86 => 105,
        93 => 109,
        // re855: Beaucedine Glacier [S]: Beaucedine Glacier.
        136 => 111,
        // re860: Xarcabard [S]: Xarcabard.
        137 => 112,
        // re905: Castle Zvahl Baileys [S]: Castle Zvahl Baileys.
        138 => 161,
        // re911: Castle Zvahl Keep [S]: Castle Zvahl Keep.
        155 => 162,
        // Throne Room [S]: Throne Room. Beadeaux [S]: Beadeaux.
        156 => 165,
        92 => 147,
        // Castle Oztroja [S]: Castle Oztroja.
        99 => 151,
        _ => return None,
    })
}

/// Which era a maw stands in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Present,
    Past,
}

/// A Cavernous Maw of the table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Maw {
    pub zone: u16,
    /// Bit slot of the maw pair (LandSandBoat's PAST_MAW bit).
    pub bit: u8,
    pub side: Side,
    /// Owned entity id.
    pub id: u32,
    /// Feet (engine frame).
    pub position: Vec3,
    pub heading: f32,
    /// The first-visit event (WotG mission 1), today's maws of Batallia,
    /// Rolanberry and Sauromugue only.
    pub new: Option<u16>,
    /// The registering event (past maws).
    pub add: Option<u16>,
    /// The event of a registered maw.
    pub warp: u16,
    /// Where the maw carries a character: its twin's zone and point.
    pub destination: crate::warp_network::Point,
}

/// The name every maw carries.
pub const NAME: &str = "Cavernous Maw";

/// The maw table's source (GPL-3.0-or-later data, LandSandBoat's `pastMaws`).
pub const SOURCE: &str = include_str!("../content/lsb/maws.tsv");

/// What every LandSandBoat maw entity of `zone` with WotG content (or none,
/// for the [S] areas' own maws) resolves to: its owned row.
fn entity(zone: u16) -> Option<&'static crate::lsb_npcs::Row> {
    crate::lsb_npcs::rows()
        .iter()
        .find(|r| r.zone == zone && r.name == NAME && matches!(r.content, None | Some("wotg")))
}

fn parse(text: &str) -> Result<Vec<Maw>, String> {
    let mut out = Vec::new();
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        let [zone, bit, side, new, add, warp, dest, x, y, z, rot] = f[..] else {
            return Err(format!("maws row needs 11 columns: {line}"));
        };
        let n = |s: &str| s.parse::<u16>().map_err(|_| format!("maws number: {line}"));
        let event = |s: &str| (s != "-").then(|| n(s)).transpose();
        let float = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("maws point: {line}"))
        };
        let zone = n(zone)?;
        let side = match side {
            "present" => Side::Present,
            "past" => Side::Past,
            _ => return Err(format!("maws side: {line}")),
        };
        let bit = u8::try_from(n(bit)?).map_err(|_| format!("maws bit: {line}"))?;
        let dest = n(dest)?;
        if bit >= crate::wotg::MAW_SLOTS
            || is_past(zone) != (side == Side::Past)
            || is_past(dest) == is_past(zone)
        {
            return Err(format!("maws row: {line}"));
        }
        let Some(r) = entity(zone) else {
            continue;
        };
        out.push(Maw {
            zone,
            bit,
            side,
            id: r.id,
            position: r.position,
            heading: r.heading,
            new: event(new)?,
            add: event(add)?,
            warp: n(warp)?,
            destination: crate::warp_network::server_point(
                dest,
                float(x)?,
                float(y)?,
                float(z)?,
                rot.parse().map_err(|_| format!("maws rot: {line}"))?,
            ),
        });
    }
    Ok(out)
}

/// Every maw of the table with an owned entity, in table order.
pub fn maws() -> &'static [Maw] {
    static MAWS: OnceLock<Vec<Maw>> = OnceLock::new();
    MAWS.get_or_init(|| parse(SOURCE).expect("re797 maws table"))
}

/// The maw of `zone`, if it has one.
pub fn maw(zone: u16) -> Option<Maw> {
    maws().iter().find(|m| m.zone == zone).copied()
}

/// The maw with this owned entity id in `zone`.
pub fn maw_for(zone: u16, id: u32) -> Option<Maw> {
    maw(zone).filter(|m| m.id == id)
}

/// The index of a maw in [`maws`] (its warp destination key).
pub fn index_of(m: &Maw) -> Option<u8> {
    maws()
        .iter()
        .position(|x| x == m)
        .and_then(|i| u8::try_from(i).ok())
}

/// The three maws mission 1 can carry a character to, by bit slot: the [S]
/// twins of Batallia Downs, Rolanberry Fields and Sauromugue Champaign.
pub const MISSION_BITS: [u8; 3] = [0, 1, 2];

/// The engine's "Nothing happens." page (LandSandBoat `NOTHING_HAPPENS`).
pub const NOTHING: &str = "Nothing happens.";

/// What examining a maw does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Examined {
    /// WotG mission 1: the "new" event (parameter: the maw's bit), then the
    /// feather and the passage to the [S] twin of maw `to` (a bit slot),
    /// already registered.
    MissionOne { event: u16, bit: u8, to: u8 },
    /// re800: WotG mission 2 at a mission maw (Batallia, Rolanberry,
    /// Sauromugue or their [S] twins): the owned event 501 (today) or 701
    /// ([S]) with the maw's bit and 1; the maw is registered and mission 3
    /// becomes current. No passage follows (the next examination offers it).
    MissionTwo { event: u16, bit: u8 },
    /// A registered maw (or a past maw's first use): its event, then the
    /// passage is offered.
    Passage { event: u16 },
    /// Nothing happens.
    Nothing,
}

/// The maw's page after examining it.
pub fn page(examined: Examined, m: &Maw) -> String {
    let twin = crate::warp_network::area_name(m.destination.zone).unwrap_or("the other side");
    match examined {
        Examined::MissionOne { to, .. } => {
            let to = maws()
                .iter()
                .find(|x| x.bit == to && x.side == Side::Past)
                .and_then(|x| crate::warp_network::area_name(x.zone))
                .unwrap_or("the past");
            format!(
                "The vines over the cavernous maw shake and part. You have obtained the Pure White Feather. Mission complete: Cavernous Maws. The maw draws you into {to}."
            )
        }
        Examined::MissionTwo { .. } => {
            "The maw's breath stirs and a voice calls from within. Mission complete: Back to the Beginning.".into()
        }
        // The owned maw line, then the engine's (ENGINE text).
        Examined::Passage { .. } => {
            let draw = crate::warp_network::say(crate::warp_network::lines::MAW_DRAW);
            let choose = format!("Choose the passage to enter {twin}.");
            if draw.is_empty() {
                choose
            } else {
                format!("{draw} {choose}")
            }
        }
        Examined::Nothing => NOTHING.into(),
    }
}

/// Examining maw `actor` in `zone`. `roll` picks mission 1's destination
/// (one of [`MISSION_BITS`]). Mission 1 grants the feather and registers
/// its destination maw here; a passage is only offered (the past maw
/// registers when it is taken, [`take_passage`]). `None` when `actor` is
/// not the zone's maw.
pub fn examine(
    zone: u16,
    actor: u32,
    keys: &mut KeyItems,
    progress: &mut Progress,
    roll: u64,
) -> Option<(Examined, Maw)> {
    let m = maw_for(zone, actor)?;
    let feather = keys.has(KeyItem::PureWhiteFeather);
    let examined = if !feather {
        match m.new {
            // Mission 1 at Batallia, Rolanberry or Sauromugue.
            Some(event) if m.side == Side::Present => {
                let to = MISSION_BITS[(roll % 3) as usize];
                keys.grant(KeyItem::PureWhiteFeather);
                progress.complete_mission_one();
                progress.register(to);
                Examined::MissionOne {
                    event,
                    bit: m.bit,
                    to,
                }
            }
            _ => Examined::Nothing,
        }
    } else if MISSION_BITS.contains(&m.bit) && progress.mission_two_ready(keys) {
        // re800: WotG mission 2 (LandSandBoat's `xi.maws.addMaw` on its
        // finish: this maw's pair is registered).
        let event = mission_two_event(m.side);
        progress.complete(crate::wotg::BACK_TO_THE_BEGINNING, keys);
        progress.register(m.bit);
        Examined::MissionTwo { event, bit: m.bit }
    } else if progress.registered(m.bit) {
        Examined::Passage { event: m.warp }
    } else if let Some(event) = m.add {
        Examined::Passage { event }
    } else {
        Examined::Nothing
    };
    Some((examined, m))
}

/// re833: the answer of a maw's warp or add event that takes the passage
/// (LandSandBoat's `xi.maws.onEventFinish`: `option == 1`).
pub const PASSAGE_GOES: i32 = 1;

/// Whether the passage of maw `m` is open to this character: a registered
/// maw, or a past maw (which registers itself when used), with the feather.
pub fn passage_open(m: &Maw, keys: &KeyItems, progress: Progress) -> bool {
    keys.has(KeyItem::PureWhiteFeather)
        && (progress.registered(m.bit) || (m.side == Side::Past && m.add.is_some()))
}

/// Taking maw `m`'s passage: a past maw registers its pair. `true` when the
/// pair was new.
pub fn take_passage(m: &Maw, progress: &mut Progress) -> bool {
    m.side == Side::Past && progress.register(m.bit)
}

/// Whether both maws of `m`'s pair stand in areas the engine carries (only
/// then can the pair be registered and used).
pub fn pair_carried(m: &Maw) -> bool {
    crate::warp_network::carried(m.zone) && crate::warp_network::carried(m.destination.zone)
}

/// Every owned maw event the engine plays, with the parameters it sends:
/// mission 1's event 500 (its maw's bit slot), each past maw's add event and
/// each maw's warp event, for the pairs [`pair_carried`] admits.
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let mut out = Vec::new();
    for m in maws().iter().filter(|m| pair_carried(m)) {
        if let Some(new) = m.new {
            out.push((m.zone, new, [i32::from(m.bit), 0, 0, 0, 0, 0, 0, 0]));
        }
        if let Some(add) = m.add {
            out.push((m.zone, add, [0; 8]));
        }
        out.push((m.zone, m.warp, [0; 8]));
        // re800: WotG mission 2 at the mission maws.
        if MISSION_BITS.contains(&m.bit) {
            out.push((m.zone, mission_two_event(m.side), mission_two_params(m.bit)));
        }
    }
    // re800: WotG mission 3's arrival event (Southern San d'Oria [S]).
    if crate::warp_network::carried(crate::wotg::MISSION_THREE_ZONE)
        && crate::warp_network::carried(crate::wotg::MISSION_THREE_FROM)
    {
        out.push((
            crate::wotg::MISSION_THREE_ZONE,
            crate::wotg::MISSION_THREE_EVENT,
            [0; 8],
        ));
    }
    // re813: missions 4 and 5 (Southern San d'Oria [S], Upper Jeuno, East
    // Ronfaure [S]).
    out.extend(crate::wotg::scenes());
    // re816: Seekers of Adoulin's (Lower Jeuno, Ceizak Battlegrounds,
    // Western and Eastern Adoulin).
    out.extend(crate::soa::scenes());
    // re905: the gate passages' door events (Xarcabard [S]'s Zvahl
    // Portcullis 29) where both sides are carried.
    out.extend(
        crate::gate_passages::scenes()
            .into_iter()
            .filter(|(z, e, _)| {
                crate::gate_passages::passages()
                    .iter()
                    .filter(|p| {
                        p.zone == *z
                            && crate::gate_passages::event_of(*z, p.id).map(|x| x.0) == Some(*e)
                    })
                    .all(|p| {
                        crate::warp_network::carried(p.zone)
                            && crate::warp_network::carried(p.arrival.zone)
                    })
            }),
    );
    out
}

/// re800: WotG mission 2's owned event at a maw of `side`.
pub fn mission_two_event(side: Side) -> u16 {
    match side {
        Side::Present => crate::wotg::MISSION_TWO_PRESENT_EVENT,
        Side::Past => crate::wotg::MISSION_TWO_PAST_EVENT,
    }
}

/// re800: the parameters mission 2's event takes (LandSandBoat: the maw's
/// bit, then 1).
pub fn mission_two_params(bit: u8) -> [i32; 8] {
    [i32::from(bit), 1, 0, 0, 0, 0, 0, 0]
}

/// The maw mission 1 carries a character to (the [S] maw of bit `to`).
pub fn mission_destination(to: u8) -> Option<Maw> {
    maws()
        .iter()
        .find(|x| x.bit == to && x.side == Side::Past)
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOUTHERN: u64 = 0x6ed946f79fedf682;
    const SOUTHERN_S: u64 = 0x102861f8f31e73ca;
    const PASHHOW: u64 = 0x36857455dd9d9b7f;
    const PASHHOW_S: u64 = 0x133dc966cca2348f;

    #[test]
    fn present_to_past_is_locked_until_the_feather() {
        assert_eq!(zone_of_scene(SOUTHERN_S), Some(80));
        assert_eq!(zone_of_scene(PASHHOW_S), Some(90));
        let mut keys = KeyItems::default();
        assert_eq!(passage_blocker(SOUTHERN, SOUTHERN_S, &keys), Some(LOCKED));
        assert_eq!(passage_blocker(PASHHOW, PASHHOW_S, &keys), Some(LOCKED));
        // Back to the present is always open.
        assert_eq!(passage_blocker(SOUTHERN_S, SOUTHERN, &keys), None);
        assert_eq!(passage_blocker(PASHHOW_S, PASHHOW, &keys), None);
        keys.grant(KeyItem::PureWhiteFeather);
        assert_eq!(passage_blocker(SOUTHERN, SOUTHERN_S, &keys), None);
        assert_eq!(passage_blocker(PASHHOW, PASHHOW_S, &keys), None);
    }

    #[test]
    fn the_maws_are_their_owned_entities_with_their_owned_events() {
        // The owned event banks (re797 survey): each maw entity's own block
        // holds its warp (and, past, its add) event.
        let expect = [
            (105, Side::Present, 0x0106_9229, Some(500), None, 910),
            (110, Side::Present, 0x0106_e248, Some(500), None, 904),
            (120, Side::Present, 0x0107_81f8, Some(500), None, 904),
            (104, Side::Present, 0x0106_82ad, None, None, 905),
            (109, Side::Present, 0x0106_d2a1, None, None, 905),
            (119, Side::Present, 0x0107_728d, None, None, 905),
            (84, Side::Past, 0x0105_4354, None, Some(100), 101),
            (91, Side::Past, 0x0105_b318, None, Some(101), 102),
            (98, Side::Past, 0x0106_22cd, None, Some(101), 102),
            (82, Side::Past, 0x0105_2328, None, Some(101), 102),
            (90, Side::Past, 0x0105_a2cf, None, Some(100), 101),
            (97, Side::Past, 0x0106_1313, None, Some(102), 103),
            // re800: the East Ronfaure, North Gustaberg and West
            // Sarutabaruta pairs (re800 survey of the owned banks).
            (101, Side::Present, 0x0106_5267, None, None, 904),
            (106, Side::Present, 0x0106_a2c7, None, None, 903),
            (115, Side::Present, 0x0107_3252, None, None, 904),
            (81, Side::Past, 0x0105_1311, None, Some(100), 101),
            (88, Side::Past, 0x0105_8322, None, Some(100), 101),
            (95, Side::Past, 0x0105_f349, None, Some(100), 101),
        ];
        for (zone, side, id, new, add, warp) in expect {
            let m = maw(zone).unwrap();
            assert_eq!(
                (m.side, m.id, m.new, m.add, m.warp),
                (side, id, new, add, warp),
                "{zone}"
            );
            assert_eq!(m.id >> 12 & 0xfff, u32::from(zone));
            // Each pair's twin carries back to this maw's spot.
            let twin = maws()
                .iter()
                .find(|t| t.bit == m.bit && t.side != m.side)
                .unwrap();
            assert_eq!(twin.destination.zone, zone);
            assert_eq!(m.destination.zone, twin.zone);
        }
        assert_eq!(maws().len(), 18);
        let pashhow = maw(109).unwrap();
        assert!((pashhow.position - Vec3::new(422.092, -25.29, 30.299)).length() < 1e-3);
        assert_eq!(
            crate::lsb_npcs::talk_reach(pashhow.id, pashhow.position),
            crate::lsb_npcs::TALK_REACH
        );
        assert!(maw(230).is_none());
        assert_eq!(index_of(&maw(105).unwrap()), Some(0));
        // re800: the engine plays 37 maw and mission events: all nine pairs
        // are carried (18 warp, 9 add and 3 "new" events), WotG mission 2 at
        // the six mission maws and mission 3's arrival event; re813: and
        // missions 4 and 5's seven events; re814: missions 6 and 7's six;
        // re816: Seekers of Adoulin's twelve; re817: and Sylvie's 34-36;
        // re835: WotG missions 8-13's 21 and Seekers of Adoulin's 18 more;
        // re839: Seekers of Adoulin's 6 more; re842: WotG mission 14's 5
        // and Seekers of Adoulin 2-3 to 2-5-1's 6; re847: WotG missions
        // 15 and 16's 2 and Seekers of Adoulin's 4; re855: WotG mission
        // 17's 1 and Seekers of Adoulin 2-5-2 to 2-7's 8; re861: WotG
        // missions 18-20's 10 and Seekers of Adoulin 2-7-1 to 3-1-1's 8;
        // re870: WotG missions 21-30's (`wotg::later_scenes`, 46).
        let scenes = scenes();
        // re906: and missions 31-32's (`wotg::storm_scenes`, 8).
        let later = crate::wotg::later_scenes().len() + crate::wotg::storm_scenes().len();
        // re905: and Xarcabard [S]'s Zvahl Portcullis 29.
        assert_eq!(scenes.len(), 89 + later + crate::soa::scenes().len() + 1);
        assert!(scenes.contains(&(137, 29, [0; 8])));
        // re871: Seekers of Adoulin 5511, 1000 and 3-1-2 to 3-3-5's 24.
        // re907: 13 more; re911: 8 more (3-6-0 to 3-6-2); 3-6-3's 2;
        // 3-6-4 to 4-2-4's 20; 4-3 and 4-3-1's 3.
        assert_eq!(crate::soa::scenes().len(), 137);
        assert!(scenes.contains(&(80, 152, crate::wotg::MISSION_FOUR_DANCE_PARAMS)));
        assert!(scenes.contains(&(244, 10172, [0; 8])));
        assert!(scenes.contains(&(105, 500, [0, 0, 0, 0, 0, 0, 0, 0])));
        assert!(scenes.contains(&(120, 500, [2, 0, 0, 0, 0, 0, 0, 0])));
        assert!(scenes.contains(&(101, 904, [0; 8])));
        assert!(scenes.contains(&(81, 100, [0; 8])));
        assert!(scenes.contains(&(110, 501, [1, 1, 0, 0, 0, 0, 0, 0])));
        assert!(scenes.contains(&(98, 701, [2, 1, 0, 0, 0, 0, 0, 0])));
        assert!(scenes.contains(&(80, 67, [0; 8])));
        assert!(maws().iter().all(pair_carried));
    }

    #[test]
    fn mission_one_at_a_new_maw_grants_the_feather_and_registers_a_random_twin() {
        let mut keys = KeyItems::default();
        let mut p = Progress::default();
        let jugner = maw(104).unwrap();
        // re750's stand-in maws no longer unlock anything.
        let (e, _) = examine(104, jugner.id, &mut keys, &mut p, 0).unwrap();
        assert_eq!(e, Examined::Nothing);
        assert!(!unlocked(&keys) && !p.used());
        let batallia = maw(105).unwrap();
        assert!(examine(105, jugner.id, &mut keys, &mut p, 0).is_none());
        for roll in 0..3 {
            let (mut k, mut q) = (KeyItems::default(), Progress::default());
            let (e, m) = examine(105, batallia.id, &mut k, &mut q, roll).unwrap();
            assert_eq!(m, batallia);
            let Examined::MissionOne { event, bit, to } = e else {
                panic!("{e:?}")
            };
            assert_eq!((event, bit, to), (500, 0, roll as u8));
            assert!(unlocked(&k) && q.registered(to) && q.maws().count_ones() == 1);
            assert_eq!(q.mission(&k), crate::wotg::BACK_TO_THE_BEGINNING);
            assert!(page(e, &m).contains("Pure White Feather"));
            let d = mission_destination(to).unwrap();
            assert!(is_past(d.zone) && d.bit == to);
        }
        let (e, _) = examine(110, maw(110).unwrap().id, &mut keys, &mut p, 2).unwrap();
        assert!(matches!(e, Examined::MissionOne { bit: 1, to: 2, .. }));
        // re802: retail's gate: without a completed second nation quest the
        // mission maw does what any maw does (registered: its warp event)
        // and mission 2 stays current.
        let sauro = maw(120).unwrap();
        let (e, _) = examine(120, sauro.id, &mut keys, &mut p, 0).unwrap();
        assert_eq!(e, Examined::Passage { event: 904 });
        assert_eq!(p.mission(&keys), crate::wotg::BACK_TO_THE_BEGINNING);
        let mut fresh = Progress::default();
        let (e, _) = examine(98, maw(98).unwrap().id, &mut keys, &mut fresh, 0).unwrap();
        assert_eq!(
            e,
            Examined::Passage {
                event: maw(98).unwrap().add.unwrap()
            }
        );
        assert!(!fresh.registered(2) && !fresh.used());
        let (e, _) = examine(110, maw(110).unwrap().id, &mut keys, &mut fresh, 0).unwrap();
        assert_eq!(e, Examined::Nothing);
        // re800: with the feather, mission 2 current and (re802) The Fires
        // of Discontent complete, a mission maw plays mission 2 (no
        // passage), registering its pair; mission 3 follows.
        let gate = crate::crystal_war::Log::with_completed(crate::crystal_war::FIRES_OF_DISCONTENT);
        *p.quests_mut() = gate;
        let (e, m) = examine(120, sauro.id, &mut keys, &mut p, 0).unwrap();
        assert_eq!(e, Examined::MissionTwo { event: 501, bit: 2 });
        assert!(page(e, &m).contains("Back to the Beginning"));
        assert_eq!(p.mission(&keys), crate::wotg::CAIT_SITH);
        // A non-mission maw never plays mission 2.
        let mut q = Progress::default();
        let (e, _) = examine(104, jugner.id, &mut keys, &mut q, 0).unwrap();
        assert_eq!(e, Examined::Nothing);
        assert_eq!(q.mission(&keys), crate::wotg::BACK_TO_THE_BEGINNING);
        // Its [S] twin plays 701.
        let mut r = Progress::default();
        *r.quests_mut() = gate;
        let (e, _) = examine(98, maw(98).unwrap().id, &mut keys, &mut r, 0).unwrap();
        assert_eq!(e, Examined::MissionTwo { event: 701, bit: 2 });
        assert!(r.registered(2));
        // Then a registered maw offers its passage.
        let (e, _) = examine(120, sauro.id, &mut keys, &mut p, 0).unwrap();
        assert_eq!(e, Examined::Passage { event: 904 });
        assert!(passage_open(&sauro, &keys, p));
        // An unregistered present maw does nothing; its past twin adds it.
        let (e, _) = examine(110, maw(110).unwrap().id, &mut keys, &mut p, 0).unwrap();
        assert_eq!(e, Examined::Nothing);
        let rolan_s = maw(91).unwrap();
        let (e, _) = examine(91, rolan_s.id, &mut keys, &mut p, 0).unwrap();
        assert_eq!(e, Examined::Passage { event: 101 });
        assert!(passage_open(&rolan_s, &keys, p) && !passage_open(&maw(110).unwrap(), &keys, p));
        assert!(take_passage(&rolan_s, &mut p) && !take_passage(&rolan_s, &mut p));
        let (e, _) = examine(91, rolan_s.id, &mut keys, &mut p, 0).unwrap();
        assert_eq!(e, Examined::Passage { event: 102 });
        assert!(passage_open(&maw(110).unwrap(), &keys, p));
        // Without the feather a past maw offers nothing.
        let mut none = Progress::default();
        let (e, _) = examine(91, rolan_s.id, &mut KeyItems::default(), &mut none, 0).unwrap();
        assert_eq!(e, Examined::Nothing);
        // The feather keeps its KEY2 code 87 and round-trips.
        assert_eq!(KeyItem::PureWhiteFeather as u8, 87);
        let bytes = keys.encode().unwrap();
        assert_eq!(&bytes[..4], b"FKY2");
        assert_eq!(KeyItems::decode(&bytes).unwrap(), keys);
    }

    #[test]
    fn every_catalog_past_area_has_a_present_side() {
        for l in crate::landscapes::VERIFIED
            .iter()
            // The Walk of Echoes is a past area with no present side.
            .filter(|l| is_past(l.area) && l.area != crate::landscapes::WALK_OF_ECHOES)
        {
            let present = present_of(l.area).unwrap();
            assert!(!is_past(present));
            assert!(crate::landscapes::VERIFIED
                .iter()
                .any(|v| v.area == present));
        }
    }
}
