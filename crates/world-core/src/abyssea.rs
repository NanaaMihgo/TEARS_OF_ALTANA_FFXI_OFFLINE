//! re803: Abyssea, first slice. Entry through the retail Cavernous Maws of
//! La Theine Plateau, Konschtat Highlands and Tahrongi Canyon, visitant
//! status, the searing ward, Traverser Stones, cruor and the Veridical
//! Confluxes of Abyssea - La Theine, Abyssea - Konschtat and Abyssea -
//! Tahrongi.
//!
//! The data is LandSandBoat's (`content/lsb/abyssea.tsv`, GPL-3.0-or-later data,
//! checked against the owned event banks and entity-name tables); its
//! scripts (`globals/abyssea.lua`, `abyssea/conflux.lua`,
//! `abyssea/conflux_surveyor.lua`, `effects/visitant.lua`, the quests
//! `A_Journey_Begins.lua` and `The_Truth_Beckons.lua`) were read as a
//! behaviour reference; no code is copied. The rules:
//!
//! - **Entry.** A today's maw carries a character of main level 30 or more
//!   ([`LEVEL`], LandSandBoat's `entranceMawOnTrigger`; retail's other gate,
//!   owning the expansion, always holds offline) into its Abyssea area after
//!   its owned event (218 / 107 / 100 with parameters 0, 1). The Abyssea
//!   area's own maw (event 200) carries the character back. No fee.
//! - **Visitant status.** Arriving in Abyssea starts 5 minutes of hidden
//!   time ([`HIDDEN_SECONDS`], LandSandBoat's `afterZoneIn`). The Conflux
//!   Surveyor (event 2001) grants visitant status for Traverser Stones: 30
//!   minutes a stone ([`STONE_SECONDS`]), at most 120 minutes
//!   ([`VISITANT_CAP`]); time saved from the previous visit can be taken back
//!   first. Leaving through a maw with visitant status stores the time left
//!   (LandSandBoat's `abysseaTimeStored`). When the time runs out the
//!   character is sent out to the area's exit point (`exitPositions`; the
//!   eject event 2180 of LandSandBoat's client is not in this install).
//! - **The searing ward.** Without visitant status a character who walks
//!   out of the ward's cuboid is returned to its tether point after 10 s
//!   ([`TETHER_SECONDS`]).
//! - **Traverser Stones.** "A Journey Begins" (Port Jeuno, main level 30 or
//!   more): arriving in Port Jeuno plays its owned event 324; talking to
//!   Joachim then plays 325 and hands over the first stone, and "The Truth
//!   Beckons" is flagged. Entering any Abyssea area advances it; Joachim's
//!   327 then completes it (Dawn of Death flagged). From then on Joachim's
//!   stone menu (event 328, answer 6) hands over the stones that have
//!   gathered since the last ones, as many as can be held. ENGINE: one
//!   gathers every Vana'diel day (LandSandBoat's 20 real hours would be 20
//!   hours of play here, as the clock runs only while the game does). Stones
//!   are held as a count in the record (up to [`STONE_CAP`]); KEY2 has no
//!   room for LandSandBoat's six Traverser Stone key items, and the abyssites
//!   that raise the count or shorten the wait are not served.
//! - **Cruor.** ENGINE-AUTHORED: LandSandBoat leaves cruor from kills
//!   unimplemented (`charutils` TODO: the retail formula is unknown). A
//!   monster defeated in Abyssea pays its level in cruor ([`kill_cruor`]),
//!   doubled under visitant status, until a sourced formula replaces it.
//!   Cruor is spent at the Veridical Confluxes.
//! - **Veridical Confluxes.** Eight per area. Touching one offers its
//!   activation for its cruor cost (#n costs `c_n`); an activated conflux
//!   warps to any other activated conflux of the area for the destination's
//!   cost (LandSandBoat's `confluxData` costs; the abyssites of confluence
//!   that discount them are not served). Activations are saved per area
//!   (LandSandBoat's `ABYSSEA_CONFLUX` teleport mask).
//! - **re810: six more areas.** Abyssea - Attohwa, Misareaux and Vunkerl
//!   (Scars of Abyssea) and Altepa, Uleguerand and Grauberg (Heroes of
//!   Abyssea), entered by the same rule through today's maws of Buburimu
//!   Peninsula, Valkurm Dunes, Jugner Forest, South Gustaberg, Xarcabard and
//!   North Gustaberg; the Scars areas' Veridical Conflux #00 is active from
//!   the start and free to warp to. Atma, the Infusionist, the first Lunar
//!   Abyssite and lights: `crate::abyssea_atma`; AYA1 (save164) beside AYS1.
//! - **Not served (documented gaps):** the Atma Fabricant (it only
//!   answers), the Sturdy Pyxis, the ??? of Abyssea - Misareaux, Vunkerl
//!   and Uleguerand (LandSandBoat holds no pop data for them; the other six
//!   areas' ??? call their notorious monsters, `crate::abyssea_nms`),
//!   the Cruor Prospector's other wares (items, temporary items, key items
//!   but the first Lunar Abyssite, enhancements), staggers and the golden, silvery and ebon
//!   lights, what lights do (the Sturdy Pyxis), Dominion operations, the
//!   abyssites and the Empyreal Paradox's Abyssea twin.
//! - **The quest log's Abyssea line.** Dawn of Death and the quests after it
//!   are step lists of `content/lsb/quest-chains.tsv` (log 8). This record
//!   marks its own quests, and Dawn of Death accepted, in the quest ledger
//!   ([`Record::ledger_marks`]). The nine area quests ([`ZONE_QUESTS`])
//!   begin at their area's entrance maw while a stone is held and end with
//!   their notorious monster's defeat; each pays the key item of its count
//!   ([`ZONE_REWARDS`]): the second and third Lunar Abyssites are kept as
//!   this record's bits, the Ivory Abyssites in the ledger. The notorious
//!   monsters are called at their ??? (`crate::abyssea_nms`); Sedna,
//!   Cirein-croin and Resheph are not (their areas' ??? are not served).
use crate::warp_network::{server_point, Point};
use glam::Vec3;
use std::sync::OnceLock;

/// The data table's source.
pub const SOURCE: &str = include_str!("../content/lsb/abyssea.tsv");

/// The main level a today's maw asks (LandSandBoat `entranceMawOnTrigger`).
pub const LEVEL: u8 = 30;
/// Hidden time on arrival, seconds (LandSandBoat: 300 plus 4 s of tick slack).
pub const HIDDEN_SECONDS: u32 = 300;
/// Visitant time one Traverser Stone buys, seconds.
pub const STONE_SECONDS: u32 = 1800;
/// The visitant time bound, seconds (120 minutes).
pub const VISITANT_CAP: u32 = 7200;
/// The Traverser Stones a character can hold (LandSandBoat's
/// `getTraverserCap` without the abyssites of avarice).
pub const STONE_CAP: u8 = 3;
/// Seconds outside the searing ward before a character without visitant
/// status is returned (LandSandBoat's tether timer).
pub const TETHER_SECONDS: u32 = 10;
/// The Conflux Surveyor's and confluxes' menu actions
/// (`warp_network::Choice::Abyssea`): take the stored time, spend 1-3
/// stones, activate the conflux.
pub const TAKE_STORED: u8 = 0;
pub const ACTIVATE: u8 = 0x10;
pub const ACTIONS: [u8; 5] = [TAKE_STORED, 1, 2, 3, ACTIVATE];
/// The authority clock's rate.
pub const TICKS_PER_SECOND: u32 = 60;
/// The cruor bound (retail's currency display).
pub const CRUOR_CAP: u32 = 999_999_999;

/// Port Jeuno and Joachim (owned entity), the quest giver.
pub const PORT_JEUNO: u16 = 246;
pub const JOACHIM: u32 = 0x010f_6093;
/// "A Journey Begins": Port Jeuno's arrival event, then Joachim's.
pub const JOURNEY_ARRIVAL_EVENT: u16 = 324;
pub const JOURNEY_EVENT: u16 = 325;
/// "The Truth Beckons": Joachim before and after entering Abyssea.
pub const TRUTH_WAIT_EVENT: u16 = 326;
pub const TRUTH_EVENT: u16 = 327;
/// Joachim's stone menu, and its answer that takes the stones.
pub const STONES_EVENT: u16 = 328;
pub const STONES_TAKEN: i32 = 6;

/// LandSandBoat's Abyssea quest log (`xi.questLog.ABYSSEA`).
pub const QUEST_LOG: u8 = 8;
/// The quests this record keeps the progress of, mirrored into the quest
/// ledger (`Record::ledger_marks`) so the quest log's later Abyssea quests
/// (`content/lsb/quest-chains.tsv`) can follow them: "A Journey Begins",
/// "The Truth Beckons" and "Dawn of Death" (flagged as the second ends).
pub const LEDGER_QUESTS: [(u8, u16); 3] = [(QUEST_LOG, 160), (QUEST_LOG, 161), (QUEST_LOG, 162)];
/// The nine Abyssea areas' quests (LandSandBoat's `abysseaMawQuests`): A
/// Goldstruck Gigas, To Paste a Peiste, Megadrile Menace, The Beast of
/// Bastore, A Delectable Demon, A Fluttery Fiend, A Beaked Blusterer, A
/// Man-eating Mite and An Ulcerous Uragnite.
pub const ZONE_QUESTS: [u16; 9] = [163, 164, 165, 172, 173, 174, 176, 177, 178];
/// The key item the n-th completed area quest pays (LandSandBoat's
/// `zoneQuestReward`): the second Lunar Abyssite, six Ivory Abyssites, the
/// third Lunar Abyssite.
pub const ZONE_REWARDS: [u16; 9] = [
    LUNAR_ABYSSITE2,
    1397,
    1409,
    1425,
    1422,
    1428,
    LUNAR_ABYSSITE3,
    1405,
    1408,
];
/// The second and third Lunar Abyssites (key items; kept as the record's
/// Lunar Abyssite bits 1 and 2).
pub const LUNAR_ABYSSITE2: u16 = 1440;
pub const LUNAR_ABYSSITE3: u16 = 1441;

/// Whether `id` is the Abyssea entrance maw of `zone` (Jugner Forest and
/// North Gustaberg hold a second, WotG, Cavernous Maw).
pub fn entrance_maw(zone: u16, id: u32) -> bool {
    maw_for(zone, id).is_some_and(|m| m.side == Side::Entrance)
}

/// The owned lines Abyssea shows, by number (`crate::owned_text`): the
/// install gives their text at run time. The Abyssea areas number these
/// messages alike, so the visit's lines are read from one of them
/// ([`lines::AREA`]); the maws' lines from the maw's own zone
/// ([`lines::maw_draw`]); Joachim's from Port Jeuno.
pub mod lines {
    use crate::owned_text::Line;
    /// The area whose message file gives the visit's lines (Abyssea -
    /// Konschtat; La Theine and Tahrongi number them alike).
    pub const AREA: u16 = 15;
    /// "will wear off in" one / several seconds or minutes (the number,
    /// then 0 seconds / 1 minutes).
    pub const WEAR_OFF_ONE: Line = Line::new(AREA, 7323, 2);
    pub const WEAR_OFF_MANY: Line = Line::new(AREA, 7324, 2);
    pub const WORN_OFF: Line = Line::new(AREA, 7325, 0);
    /// The eject warning in minutes (the number and its plural).
    pub const EJECT_WARNING: Line = Line::new(AREA, 7328, 2);
    /// "Exiting in" one / several seconds or minutes (as `WEAR_OFF_*`).
    pub const EXITING_ONE: Line = Line::new(AREA, 7329, 2);
    pub const EXITING_MANY: Line = Line::new(AREA, 7330, 2);
    pub const EXITING_NOW: Line = Line::new(AREA, 7331, 0);
    /// The searing ward's return in seconds (the number and its plural).
    pub const NO_VISITANT_WARD: Line = Line::new(AREA, 7333, 2);
    pub const RETURNING_IN: Line = Line::new(AREA, 7334, 2);
    pub const RETURNING_NOW: Line = Line::new(AREA, 7335, 0);
    pub const NO_VISITANT: Line = Line::new(AREA, 7308, 0);
    /// The Conflux Surveyor's greeting (names the stones).
    pub const SURVEYOR: Line = Line::new(AREA, 7336, 1);
    /// Where to get the stones (names them).
    pub const SEEK_JOACHIM: Line = Line::new(AREA, 7345, 1);
    /// The stored minutes (the number and its plural).
    pub const STORED: Line = Line::new(AREA, 7351, 2);
    /// Stones spent and the visit set: the stones, their name, set (0) or
    /// extended (1), the minutes and their plural.
    pub const SET_TO: Line = Line::new(AREA, 7357, 5);
    pub const VISITANT_NEEDED: Line = Line::new(AREA, 7392, 0);
    /// The visit is at its cap.
    pub const NOT_EXTENDED: Line = Line::new(AREA, 7360, 0);
    /// The Cruor Prospector's greeting.
    pub const PROSPECTOR: Line = Line::new(AREA, 7361, 0);
    /// The Atma Infusionist's greeting (names what is infused).
    pub const INFUSIONIST: Line = Line::new(AREA, 7411, 1);
    /// Cruor gained and the total.
    pub const OBTAINED_CRUOR: Line = Line::new(AREA, 6986, 2);
    /// A conflux's question (the cruor balance in slot 8; its choice list
    /// is left out).
    pub const CONFLUX_ASK: Line = Line::new(AREA, 7550, 1);
    pub const USED_CRUOR: Line = Line::new(AREA, 7555, 1);
    pub const NOT_ENOUGH_CRUOR: Line = Line::new(AREA, 7556, 0);
    /// Joachim in Port Jeuno (names the player).
    pub const JOACHIM_GREETING: Line = Line::new(super::PORT_JEUNO, 8385, 1);
    pub const JOACHIM_WAIT: Line = Line::new(super::PORT_JEUNO, 8406, 1);

    /// The maw's line of `zone` (the first message of its maw event): the
    /// entrance zones' and the Abyssea areas' own numbers.
    pub fn maw_draw(zone: u16) -> Option<Line> {
        let message = match zone {
            102 | 108 => 7364,
            117 => 7336,
            118 => 7351,
            103 => 11386,
            104 => 7806,
            107 => 7332,
            112 => 7229,
            106 => 7367,
            15 | 45 | 132 => 7763,
            215 => 7768,
            216 | 217 => 7868,
            218 | 254 => 7879,
            253 => 7817,
            _ => return None,
        };
        Some(Line::new(zone, message, 0))
    }
}

/// An owned line of Abyssea as shown ("" when hidden).
pub fn say(line: crate::owned_text::Line, fill: &crate::owned_text::Fill) -> String {
    crate::owned_text::text(line, fill)
}

/// The maw's line of `zone` as shown ("" when hidden).
pub fn maw_draw(zone: u16) -> String {
    lines::maw_draw(zone).map_or_else(String::new, |l| say(l, &Default::default()))
}

/// The engine's name of `n` Traverser Stones (the key item; LandSandBoat's
/// `TRAVERSER_STONE1`.., the name its Abyssea scripts use), for the owned
/// lines' name segments.
pub fn stones_name(n: u8) -> String {
    if n == 1 {
        "Traverser Stone".into()
    } else {
        "Traverser Stones".into()
    }
}

/// The stone menu's parameters: `ready` stones wait and `held` are carried
/// (the fourth: 0 stones to take, 1 no room for more, 2 none yet).
pub fn stones_menu(ready: u16, held: u8) -> [i32; 8] {
    let state = if held >= STONE_CAP {
        1
    } else if ready == 0 {
        2
    } else {
        0
    };
    [0, ready.into(), held.into(), state, 1, 1, 1, 3]
}

/// Which side of Abyssea a maw stands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Today's zone (La Theine Plateau, Konschtat Highlands, Tahrongi Canyon).
    Entrance,
    /// The Abyssea area's own maw.
    Exit,
}

/// One Cavernous Maw of the Abyssea table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Maw {
    pub zone: u16,
    pub side: Side,
    /// Owned entity id.
    pub id: u32,
    pub position: Vec3,
    pub heading: f32,
    /// The owned event it plays.
    pub event: u16,
    pub destination: Point,
}

/// What an Abyssea service NPC is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Surveyor,
    Prospector,
    Infusionist,
    Fabricant,
}

/// A service NPC of an Abyssea area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Service {
    pub zone: u16,
    /// Owned entity id.
    pub id: u32,
    pub role: Role,
    pub name: &'static str,
    pub event: u16,
    pub position: Vec3,
    pub heading: f32,
    /// LandSandBoat's look: race, face and the eight equipment words.
    pub race: u8,
    pub face: u8,
    pub gear: [u16; 8],
}

/// A Veridical Conflux.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Conflux {
    pub zone: u16,
    /// Its number (1-8); bit `n - 1` of the area's activation mask. re810:
    /// 0 is Veridical Conflux #00 (bit 8), active by default.
    pub n: u8,
    /// Owned entity id.
    pub id: u32,
    pub event: u16,
    pub at: Point,
    /// Cruor cost of conflux #1..#8 of the area.
    pub costs: [u32; 8],
}

/// The searing ward of an area.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ward {
    pub zone: u16,
    /// The cuboid, engine frame (height up).
    pub min: Vec3,
    pub max: Vec3,
    pub tether: Point,
}

struct Tables {
    maws: Vec<Maw>,
    ejects: Vec<(u16, Point)>,
    wards: Vec<Ward>,
    masks: Vec<(u16, u8)>,
    services: Vec<Service>,
    confluxes: Vec<Conflux>,
}

/// The engine's Abyssea area ordinals (LandSandBoat's nine and the
/// Empyreal Paradox's Abyssea twin).
pub fn is_abyssea(zone: u16) -> bool {
    matches!(zone, 15 | 45 | 132 | 215..=218 | 253..=255)
}

/// The number of conflux mask slots (LandSandBoat's nine areas).
pub const MASK_SLOTS: usize = 9;

fn parse(text: &'static str) -> Result<Tables, String> {
    let mut t = Tables {
        maws: Vec::new(),
        ejects: Vec::new(),
        wards: Vec::new(),
        masks: Vec::new(),
        services: Vec::new(),
        confluxes: Vec::new(),
    };
    for line in text
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&'static str> = line.split('\t').collect();
        let float = |s: &str| {
            s.parse::<f32>()
                .ok()
                .filter(|v| v.is_finite())
                .ok_or_else(|| format!("abyssea number: {line}"))
        };
        let n = |s: &str| {
            s.parse::<u32>()
                .map_err(|_| format!("abyssea integer: {line}"))
        };
        let zone = |s: &str| u16::try_from(n(s)?).map_err(|_| format!("abyssea zone: {line}"));
        let rot = |s: &str| u8::try_from(n(s)?).map_err(|_| format!("abyssea rot: {line}"));
        let hex = |s: &str| u32::from_str_radix(s, 16).map_err(|_| format!("abyssea id: {line}"));
        let point = |z: &str, x: &str, y: &str, w: &str, r: &str| -> Result<Point, String> {
            Ok(server_point(
                zone(z)?,
                float(x)?,
                float(y)?,
                float(w)?,
                rot(r)?,
            ))
        };
        match f[..] {
            ["maw", z, side, event, dest, x, y, w, r, ref pin @ ..] if pin.len() <= 1 => {
                let z = zone(z)?;
                let side = match side {
                    "entrance" => Side::Entrance,
                    "exit" => Side::Exit,
                    _ => return Err(format!("abyssea maw side: {line}")),
                };
                if is_abyssea(z) != (side == Side::Exit) {
                    return Err(format!("abyssea maw row: {line}"));
                }
                let destination = point(dest, x, y, w, r)?;
                if is_abyssea(destination.zone) == is_abyssea(z) {
                    return Err(format!("abyssea maw destination: {line}"));
                }
                // re810: an optional LandSandBoat id names the maw entity
                // whose row LandSandBoat tags otherwise (Valkurm Dunes').
                let pinned = pin.first().map(|id| hex(id)).transpose()?;
                let row = crate::lsb_npcs::rows()
                    .iter()
                    .find(|r| {
                        r.zone == z
                            && r.name == "Cavernous Maw"
                            && match pinned {
                                Some(id) => r.lsb_id == id,
                                None => r.content == Some("abyssea"),
                            }
                    })
                    .ok_or_else(|| format!("abyssea maw entity: {line}"))?;
                t.maws.push(Maw {
                    zone: z,
                    side,
                    id: row.id,
                    position: row.position,
                    heading: row.heading,
                    event: u16::try_from(n(event)?).map_err(|_| "abyssea event")?,
                    destination,
                });
            }
            ["eject", z, dest, x, y, w, r] => {
                let z = zone(z)?;
                let p = point(dest, x, y, w, r)?;
                if !is_abyssea(z) || is_abyssea(p.zone) || t.ejects.iter().any(|(a, _)| *a == z) {
                    return Err(format!("abyssea eject: {line}"));
                }
                t.ejects.push((z, p));
            }
            ["ward", z, x1, y1, z1, x2, y2, z2, tx, ty, tz, tr] => {
                let z = zone(z)?;
                let a = Vec3::new(float(x1)?, -float(y1)?, float(z1)?);
                let b = Vec3::new(float(x2)?, -float(y2)?, float(z2)?);
                t.wards.push(Ward {
                    zone: z,
                    min: a.min(b),
                    max: a.max(b),
                    tether: point(&z.to_string(), tx, ty, tz, tr)?,
                });
            }
            ["mask", z, slot] => {
                let slot = u8::try_from(n(slot)?).map_err(|_| "abyssea mask")?;
                if usize::from(slot) >= MASK_SLOTS {
                    return Err(format!("abyssea mask slot: {line}"));
                }
                t.masks.push((zone(z)?, slot));
            }
            ["npc", z, _lsb, owned, role, event, x, y, w, r, race, face, head, body, hands, legs, feet, main, sub] =>
            {
                let p = point(z, x, y, w, r)?;
                let role = match role {
                    "surveyor" => Role::Surveyor,
                    "prospector" => Role::Prospector,
                    "infusionist" => Role::Infusionist,
                    "fabricant" => Role::Fabricant,
                    _ => return Err(format!("abyssea role: {line}")),
                };
                let word =
                    |s: &str| u16::try_from(n(s)?).map_err(|_| format!("abyssea look: {line}"));
                t.services.push(Service {
                    zone: p.zone,
                    id: hex(owned)?,
                    role,
                    name: match role {
                        Role::Surveyor => "Conflux Surveyor",
                        Role::Prospector => "Cruor Prospector",
                        Role::Infusionist => "Atma Infusionist",
                        Role::Fabricant => "Atma Fabricant",
                    },
                    event: u16::try_from(n(event)?).map_err(|_| "abyssea event")?,
                    position: p.position,
                    heading: p.heading,
                    race: u8::try_from(n(race)?).map_err(|_| "abyssea race")?,
                    face: u8::try_from(n(face)?).map_err(|_| "abyssea face")?,
                    gear: [
                        word(head)?,
                        word(body)?,
                        word(hands)?,
                        word(legs)?,
                        word(feet)?,
                        word(main)?,
                        word(sub)?,
                        0,
                    ],
                });
            }
            ["conflux", z, number, _lsb, owned, event, x, y, w, r, c1, c2, c3, c4, c5, c6, c7, c8] =>
            {
                let number = u8::try_from(n(number)?).map_err(|_| "abyssea conflux")?;
                if number > 8 {
                    return Err(format!("abyssea conflux number: {line}"));
                }
                let mut costs = [0; 8];
                for (c, s) in costs.iter_mut().zip([c1, c2, c3, c4, c5, c6, c7, c8]) {
                    *c = n(s)?;
                }
                let at = point(z, x, y, w, r)?;
                t.confluxes.push(Conflux {
                    zone: at.zone,
                    n: number,
                    id: hex(owned)?,
                    event: u16::try_from(n(event)?).map_err(|_| "abyssea event")?,
                    at,
                    costs,
                });
            }
            _ => return Err(format!("abyssea row: {line}")),
        }
    }
    for c in &t.confluxes {
        if !t.masks.iter().any(|(z, _)| *z == c.zone) {
            return Err(format!("conflux of area {} without a mask slot", c.zone));
        }
    }
    Ok(t)
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| parse(SOURCE).expect("re803 abyssea table"))
}

/// Every maw of the table, in table order.
pub fn maws() -> &'static [Maw] {
    &tables().maws
}
/// The Abyssea maw with owned entity `id` in `zone`.
pub fn maw_for(zone: u16, id: u32) -> Option<&'static Maw> {
    maws().iter().find(|m| m.zone == zone && m.id == id)
}
/// The service NPCs, in table order.
pub fn services() -> &'static [Service] {
    &tables().services
}
pub fn service_for(zone: u16, id: u32) -> Option<&'static Service> {
    services().iter().find(|s| s.zone == zone && s.id == id)
}
/// The service NPC of entity `id`, in any area.
pub fn service(id: u32) -> Option<&'static Service> {
    services().iter().find(|s| s.id == id)
}
/// The Veridical Confluxes, in table order.
pub fn confluxes() -> &'static [Conflux] {
    &tables().confluxes
}
pub fn conflux_for(zone: u16, id: u32) -> Option<&'static Conflux> {
    confluxes().iter().find(|c| c.zone == zone && c.id == id)
}
/// Conflux #n of `zone`.
pub fn conflux(zone: u16, n: u8) -> Option<&'static Conflux> {
    confluxes().iter().find(|c| c.zone == zone && c.n == n)
}
/// Where a character whose visitant time ran out in `zone` is sent.
pub fn eject(zone: u16) -> Option<Point> {
    tables()
        .ejects
        .iter()
        .find(|(z, _)| *z == zone)
        .map(|(_, p)| *p)
}
/// The Abyssea areas of the table (its eject rows' order): the row index
/// of the eject and ward passages (`warp_network::ABYSSEA_EJECTS`).
pub fn areas() -> Vec<u16> {
    tables().ejects.iter().map(|(z, _)| *z).collect()
}
/// The eject passage of `zone`.
pub fn eject_key(zone: u16) -> Option<crate::warp_network::Key> {
    let i = areas().iter().position(|z| *z == zone)?;
    crate::warp_network::abyssea_key(crate::warp_network::ABYSSEA_EJECTS, i)
}
/// The searing-ward return of `zone`.
pub fn ward_key(zone: u16) -> Option<crate::warp_network::Key> {
    let i = areas().iter().position(|z| *z == zone)?;
    crate::warp_network::abyssea_key(crate::warp_network::ABYSSEA_WARDS, i)
}
/// The passage of maw row `i`.
pub fn maw_key(i: usize) -> Option<crate::warp_network::Key> {
    crate::warp_network::abyssea_key(crate::warp_network::ABYSSEA_MAWS, i)
}
/// The warp to conflux row `i`.
pub fn conflux_key(i: usize) -> Option<crate::warp_network::Key> {
    crate::warp_network::abyssea_key(crate::warp_network::ABYSSEA_CONFLUXES, i)
}
/// The searing ward of `zone`.
pub fn ward(zone: u16) -> Option<&'static Ward> {
    tables().wards.iter().find(|w| w.zone == zone)
}
/// The conflux mask slot of `zone`.
pub fn mask_slot(zone: u16) -> Option<u8> {
    tables()
        .masks
        .iter()
        .find(|(z, _)| *z == zone)
        .map(|(_, s)| *s)
}
/// Whether the engine carries both areas of a maw.
pub fn maw_carried(m: &Maw) -> bool {
    crate::warp_network::carried(m.zone) && crate::warp_network::carried(m.destination.zone)
}
/// Whether the engine carries an Abyssea area (any of the table's).
pub fn carried(zone: u16) -> bool {
    is_abyssea(zone) && crate::warp_network::carried(zone)
}

impl Conflux {
    /// Its bit in the area's mask (LandSandBoat's: #00 is bit 8).
    pub fn bit(&self) -> u8 {
        if self.n == 0 {
            8
        } else {
            self.n - 1
        }
    }
    /// The cruor activating it or warping to it costs (#00: free).
    pub fn cost(&self) -> u32 {
        if self.n == 0 {
            0
        } else {
            self.costs[usize::from(self.n - 1)]
        }
    }
    /// Its owned name.
    pub fn name(&self) -> &'static str {
        crate::warp_network::CONFLUX_NAMES[usize::from(self.n)]
    }
}

impl Ward {
    /// Whether feet `p` stand inside the ward (its cuboid, heights with
    /// 2 m of slack for slopes).
    pub fn holds(&self, p: Vec3) -> bool {
        p.x >= self.min.x
            && p.x <= self.max.x
            && p.z >= self.min.z
            && p.z <= self.max.z
            && p.y >= self.min.y - 2.
            && p.y <= self.max.y + 2.
    }
}

/// ENGINE-AUTHORED (see the module notes): the cruor a defeated monster of
/// `level` pays in Abyssea, doubled under visitant status.
pub fn kill_cruor(level: u8, visitant: bool) -> u32 {
    u32::from(level) * if visitant { 2 } else { 1 }
}

/// What the visit's clock says this tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// Visitant (or hidden) time left, in seconds, at a warning threshold.
    Warning {
        seconds: u32,
        visitant: bool,
    },
    /// The time ran out: the character is sent out.
    WornOff,
    /// Outside the ward without visitant status: returned in `seconds`.
    Tether {
        seconds: u32,
        first: bool,
    },
    /// Returned to the ward now.
    Returned,
    /// Visitant status set to `minutes`, `stones` spent.
    Granted {
        stones: u8,
        minutes: u32,
    },
    /// Cruor gained.
    Cruor {
        gained: u32,
        total: u32,
    },
    /// Cruor spent at a conflux.
    Spent {
        cruor: u32,
    },
    /// A quest step: "A Journey Begins" complete (the first stone), or
    /// "The Truth Beckons" complete.
    JourneyBegins,
    TruthBeckons,
    /// Traverser Stones handed over by Joachim.
    Stones(u8),
    /// re810: the character's body emits a light (its message tier).
    Light {
        light: crate::abyssea_atma::Light,
        tier: u8,
    },
    /// re810: an atma (its 1-based table index) obtained as a key item.
    Atma(u8),
    /// re810: an atma infused (its index).
    Infused(u8),
    /// re810: every infused atma purged.
    Purged,
    /// re810: the Lunar Abyssite obtained.
    Lunar,
    /// An Abyssea area quest's key item (`ZONE_REWARDS`) obtained.
    KeyItem(u16),
}

impl Event {
    /// The battle log line (owned text with its numbers, `lines`; "" when
    /// the install does not give it).
    pub fn line(self) -> String {
        use crate::owned_text::Fill;
        // A time in the owned lines' units: the number and 0 for seconds,
        // 1 for minutes (whole minutes from one minute up).
        let unit = |s: u32| if s >= 60 { (s / 60, 1) } else { (s, 0) };
        let count = |n: u32| n.min(i32::MAX as u32) as i32;
        let timed = |one: crate::owned_text::Line, many, seconds: u32| {
            let (n, minutes) = unit(seconds);
            say(
                if n == 1 { one } else { many },
                &Fill::numbers(&[count(n), minutes]),
            )
        };
        match self {
            Self::Warning {
                seconds,
                visitant: true,
            } => timed(lines::WEAR_OFF_ONE, lines::WEAR_OFF_MANY, seconds),
            Self::Warning {
                seconds,
                visitant: false,
            } if seconds >= 60 => say(
                lines::EJECT_WARNING,
                &Fill::numbers(&[count(seconds / 60)]),
            ),
            Self::Warning {
                seconds,
                visitant: false,
            } => timed(lines::EXITING_ONE, lines::EXITING_MANY, seconds),
            Self::WornOff => [
                say(lines::WORN_OFF, &Fill::default()),
                say(lines::EXITING_NOW, &Fill::default()),
            ]
            .into_iter()
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" "),
            Self::Tether {
                seconds,
                first: true,
            } => say(lines::NO_VISITANT_WARD, &Fill::numbers(&[count(seconds)])),
            Self::Tether {
                seconds,
                first: false,
            } => say(lines::RETURNING_IN, &Fill::numbers(&[count(seconds)])),
            Self::Returned => say(lines::RETURNING_NOW, &Fill::default()),
            // ENGINE: time taken back from the stored minutes has no owned
            // line of its own (the owned one names the stones spent).
            Self::Granted { stones: 0, minutes } => {
                format!("Visitant time is now {minutes} minutes.")
            }
            Self::Granted { stones, minutes } => say(
                lines::SET_TO,
                &Fill::numbers(&[count(u32::from(stones)), 0, count(minutes), 0])
                    .with_name(&stones_name(stones)),
            ),
            Self::Cruor { gained, total } => say(
                lines::OBTAINED_CRUOR,
                &Fill::numbers(&[count(gained), count(total)]),
            ),
            Self::Spent { cruor } => say(lines::USED_CRUOR, &Fill::numbers(&[count(cruor)])),
            Self::JourneyBegins => {
                "Quest complete: A Journey Begins. Obtained key item: Traverser Stone. Quest accepted: The Truth Beckons.".into()
            }
            Self::TruthBeckons => {
                "Quest complete: The Truth Beckons. Quest accepted: Dawn of Death.".into()
            }
            // ENGINE: how many, in one line.
            Self::Stones(1) => crate::abyssea_atma::text::OBTAINED_KEY_ITEM
                .replace("{name}", &stones_name(1)),
            Self::Stones(n) => crate::abyssea_atma::text::OBTAINED_KEY_ITEM
                .replace("{name}", &format!("{n} {}", stones_name(n))),
            Self::Light { light, tier } => format!(
                "Your body emits {} {} light!",
                light.tier_word(tier),
                light.word()
            ),
            Self::Atma(i) => crate::abyssea_atma::text::OBTAINED_KEY_ITEM.replace(
                "{name}",
                crate::abyssea_atma::atma(i).map_or("atma", |a| a.name),
            ),
            Self::Infused(i) => crate::abyssea_atma::text::INFUSED
                .replace("{n}", &crate::abyssea_atma::ATMA_PRICE.to_string())
                .replace(
                    "{name}",
                    crate::abyssea_atma::atma(i).map_or("atma", |a| a.name),
                ),
            Self::Purged => crate::abyssea_atma::text::PURGED_ALL.into(),
            Self::Lunar => {
                crate::abyssea_atma::text::OBTAINED_KEY_ITEM.replace("{name}", "Lunar Abyssite")
            }
            Self::KeyItem(key) => crate::abyssea_atma::text::OBTAINED_KEY_ITEM
                .replace("{name}", &crate::quest_log::key_item_name(key)),
        }
    }
}

/// The seconds at which the visit warns (LandSandBoat's visitant effect).
pub const WARNINGS: [u32; 12] = [300, 240, 180, 120, 60, 30, 10, 5, 4, 3, 2, 1];

/// A visit to an Abyssea area: session state, never saved (a character
/// saved inside Abyssea starts a fresh visit with hidden time when loaded,
/// as LandSandBoat's offline-ticking effect has run out by then).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Visit {
    pub zone: u16,
    /// Ticks of time left.
    pub ticks: u32,
    /// Visitant status (else hidden time only).
    pub visitant: bool,
    /// Ticks until the tether returns the character to the ward.
    pub tether: Option<u32>,
    /// Whether the time has run out (the eject is under way).
    pub expired: bool,
    /// re810: the visit's lights (`abyssea_atma::Light::ALL` order).
    pub lights: [u8; 7],
    /// re810: the infused atma (1-based table indices, 0 empty).
    pub atma: [u8; crate::abyssea_atma::SLOTS],
}

impl Visit {
    /// A fresh arrival: hidden time.
    pub fn arrive(zone: u16) -> Self {
        Self {
            zone,
            ticks: HIDDEN_SECONDS * TICKS_PER_SECOND,
            visitant: false,
            tether: None,
            expired: false,
            lights: [0; 7],
            atma: [0; crate::abyssea_atma::SLOTS],
        }
    }
    pub fn seconds(self) -> u32 {
        self.ticks.div_ceil(TICKS_PER_SECOND)
    }
    /// One clock tick at feet `p`: what it says, if anything.
    pub fn tick(&mut self, p: Vec3) -> Option<Event> {
        if self.expired {
            return None;
        }
        let before = self.seconds();
        self.ticks = self.ticks.saturating_sub(1);
        if self.ticks == 0 {
            self.expired = true;
            self.tether = None;
            return Some(Event::WornOff);
        }
        let now = self.seconds();
        if now != before && WARNINGS.contains(&now) {
            return Some(Event::Warning {
                seconds: now,
                visitant: self.visitant,
            });
        }
        if self.visitant {
            self.tether = None;
            return None;
        }
        let outside = ward(self.zone).is_some_and(|w| !w.holds(p));
        match (outside, self.tether) {
            (false, _) => {
                self.tether = None;
                None
            }
            (true, None) => {
                self.tether = Some(TETHER_SECONDS * TICKS_PER_SECOND);
                Some(Event::Tether {
                    seconds: TETHER_SECONDS,
                    first: true,
                })
            }
            (true, Some(t)) => {
                let t = t.saturating_sub(1);
                if t == 0 {
                    self.tether = None;
                    return Some(Event::Returned);
                }
                let (b, a) = (
                    (t + 1).div_ceil(TICKS_PER_SECOND),
                    t.div_ceil(TICKS_PER_SECOND),
                );
                self.tether = Some(t);
                (a != b && a <= 5).then_some(Event::Tether {
                    seconds: a,
                    first: false,
                })
            }
        }
    }
}

/// The record's quest values: "A Journey Begins".
pub const JOURNEY_NONE: u8 = 0;
pub const JOURNEY_ARRIVED: u8 = 1;
pub const JOURNEY_DONE: u8 = 2;
/// "The Truth Beckons".
pub const TRUTH_NONE: u8 = 0;
pub const TRUTH_ACCEPTED: u8 = 1;
pub const TRUTH_ENTERED: u8 = 2;
pub const TRUTH_DONE: u8 = 3;

pub const RECORD_SIZE: usize = 40;
const MAGIC: &[u8; 4] = b"AYS1";
const REVISION: u32 = 1;
/// re810: AYA1, the atma extension (save164), after AYS1.
pub const ATMA_RECORD_SIZE: usize = 32;
const ATMA_MAGIC: &[u8; 4] = b"AYA1";
const ATMA_REVISION: u32 = 1;
/// re810: the atma bits the record holds (20 bytes).
pub const ATMA_BYTES: usize = crate::abyssea_atma::ATMA_BITS / 8;
/// re810: the Lunar Abyssites the engine can give (the first only; the
/// second and third are maw-quest rewards, not served).
/// The quest log's area quests give the second and third
/// (`ZONE_REWARDS`).
const LUNAR_KNOWN: u8 = 0b111;

/// AYS1: the character's Abyssea progress.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Record {
    journey: u8,
    truth: u8,
    stones: u8,
    cruor: u32,
    stored: u16,
    /// The Vana'diel day up to which Joachim's stones are handed over (0 in
    /// a save from before they gathered: every day so far counts).
    stone_day: u16,
    confluxes: [u16; MASK_SLOTS],
    /// re810: atma held (bit `index - 1`) and Lunar Abyssites (bits 0-2).
    atma: [u8; ATMA_BYTES],
    lunar: u8,
}

impl Record {
    /// Whether the record must be saved.
    pub fn used(self) -> bool {
        self != Self::default()
    }
    pub fn journey(self) -> u8 {
        self.journey
    }
    pub fn truth(self) -> u8 {
        self.truth
    }
    pub fn stones(self) -> u8 {
        self.stones
    }
    pub fn cruor(self) -> u32 {
        self.cruor
    }
    /// Visitant seconds stored from the previous visit.
    pub fn stored(self) -> u32 {
        u32::from(self.stored)
    }
    /// Port Jeuno's arrival event of "A Journey Begins" has played.
    pub fn journey_arrived(&mut self) -> bool {
        if self.journey != JOURNEY_NONE {
            return false;
        }
        self.journey = JOURNEY_ARRIVED;
        true
    }
    /// "A Journey Begins" complete: the first Traverser Stone; "The Truth
    /// Beckons" accepted.
    pub fn journey_done(&mut self) -> bool {
        if self.journey != JOURNEY_ARRIVED {
            return false;
        }
        self.journey = JOURNEY_DONE;
        self.stones = (self.stones + 1).min(STONE_CAP);
        self.truth = TRUTH_ACCEPTED;
        true
    }
    /// Entering Abyssea with "The Truth Beckons" accepted.
    pub fn truth_entered(&mut self) -> bool {
        if self.truth != TRUTH_ACCEPTED {
            return false;
        }
        self.truth = TRUTH_ENTERED;
        true
    }
    /// "The Truth Beckons" complete (Dawn of Death flagged).
    pub fn truth_done(&mut self) -> bool {
        if self.truth != TRUTH_ENTERED {
            return false;
        }
        self.truth = TRUTH_DONE;
        true
    }
    /// The stones gather from Vana'diel day `today` on.
    pub fn stones_from(&mut self, today: u16) {
        self.stone_day = today;
    }
    /// The stones Joachim has ready on Vana'diel day `today`.
    pub fn stones_ready(self, today: u16) -> u16 {
        if self.truth == TRUTH_DONE {
            today.saturating_sub(self.stone_day)
        } else {
            0
        }
    }
    /// Take the stones ready, as many as can be held; how many.
    pub fn take_stones(&mut self, today: u16) -> u8 {
        let room = STONE_CAP.saturating_sub(self.stones);
        let taken = self.stones_ready(today).min(room.into()) as u8;
        self.stones += taken;
        self.stone_day += u16::from(taken);
        taken
    }
    /// Spend `n` Traverser Stones; `false` when fewer are held.
    pub fn spend_stones(&mut self, n: u8) -> bool {
        if n == 0 || n > self.stones {
            return false;
        }
        self.stones -= n;
        true
    }
    /// Store the visitant seconds left at a departure.
    pub fn store(&mut self, seconds: u32) {
        self.stored = seconds.min(VISITANT_CAP) as u16;
    }
    /// Take the stored seconds back (they are gone from the record).
    pub fn take_stored(&mut self) -> u32 {
        std::mem::take(&mut self.stored).into()
    }
    pub fn add_cruor(&mut self, n: u32) -> u32 {
        self.cruor = self.cruor.saturating_add(n).min(CRUOR_CAP);
        self.cruor
    }
    pub fn spend_cruor(&mut self, n: u32) -> bool {
        if n > self.cruor {
            return false;
        }
        self.cruor -= n;
        true
    }
    /// Whether conflux #n of `zone` is activated.
    pub fn activated(self, zone: u16, n: u8) -> bool {
        // re810: #00 is active by default where the area has one.
        if n == 0 {
            return conflux(zone, 0).is_some();
        }
        mask_slot(zone).is_some_and(|s| {
            (1..=8).contains(&n) && self.confluxes[usize::from(s)] & (1 << (n - 1)) != 0
        })
    }
    /// Activate conflux #n of `zone`; `true` when it was new.
    pub fn activate(&mut self, zone: u16, n: u8) -> bool {
        let Some(s) = mask_slot(zone) else {
            return false;
        };
        if !(1..=8).contains(&n) || self.activated(zone, n) {
            return false;
        }
        self.confluxes[usize::from(s)] |= 1 << (n - 1);
        true
    }
    /// re810: whether the atma extension (AYA1, save164) must be saved.
    pub fn atma_used(self) -> bool {
        self.lunar != 0 || self.atma.iter().any(|b| *b != 0)
    }
    /// re810: whether atma of 1-based `index` is held.
    pub fn has_atma(self, index: u8) -> bool {
        let Some(i) = usize::from(index).checked_sub(1) else {
            return false;
        };
        i < crate::abyssea_atma::atmas().len() && self.atma[i / 8] & (1 << (i % 8)) != 0
    }
    /// re810: take atma `index`; `true` when it was new.
    pub fn gain_atma(&mut self, index: u8) -> bool {
        if self.has_atma(index) || crate::abyssea_atma::atma(index).is_none() {
            return false;
        }
        let i = usize::from(index - 1);
        self.atma[i / 8] |= 1 << (i % 8);
        true
    }
    /// re810: every atma held, in table order.
    pub fn held_atma(self) -> impl Iterator<Item = &'static crate::abyssea_atma::Atma> {
        crate::abyssea_atma::atmas()
            .iter()
            .filter(move |a| self.has_atma(a.index))
    }
    /// re810: the Lunar Abyssites held (atma slots).
    pub fn lunar(self) -> u8 {
        self.lunar.count_ones() as u8
    }
    /// Which Lunar Abyssites are held: bit 0 the first, 1 and 2 the later
    /// two ([`LUNAR_ABYSSITE2`], [`LUNAR_ABYSSITE3`]).
    pub fn lunar_bits(self) -> u8 {
        self.lunar
    }
    /// Whether the first Lunar Abyssite (the Cruor Prospector's ware) is
    /// held.
    pub fn first_lunar(self) -> bool {
        self.lunar & 1 != 0
    }
    /// Obtain the Lunar Abyssite of key item `key` (the second or third);
    /// `false` when held or not one.
    pub fn gain_lunar_key(&mut self, key: u16) -> bool {
        let bit = match key {
            LUNAR_ABYSSITE2 => 0b010,
            LUNAR_ABYSSITE3 => 0b100,
            _ => return false,
        };
        if self.lunar & bit != 0 {
            return false;
        }
        self.lunar |= bit;
        true
    }
    /// The quest ledger statuses this record implies (`LEDGER_QUESTS`, in
    /// that order; `Available`: nothing to mark).
    pub fn ledger_marks(self) -> [(u8, u16, crate::quest_log::Status); 3] {
        use crate::quest_log::Status;
        let journey = if self.journey == JOURNEY_DONE {
            Status::Completed
        } else {
            Status::Available
        };
        let (truth, dawn) = match self.truth {
            TRUTH_ACCEPTED | TRUTH_ENTERED => (Status::Accepted, Status::Available),
            TRUTH_DONE => (Status::Completed, Status::Accepted),
            _ => (Status::Available, Status::Available),
        };
        let [j, t, d] = LEDGER_QUESTS;
        [(j.0, j.1, journey), (t.0, t.1, truth), (d.0, d.1, dawn)]
    }
    /// re810: obtain the first Lunar Abyssite; `false` when held.
    pub fn gain_lunar(&mut self) -> bool {
        if self.lunar & 1 != 0 {
            return false;
        }
        self.lunar |= 1;
        true
    }
    /// Quest progress and activations only grow (re810: and atma and
    /// Lunar Abyssites).
    pub fn retains_history(self, previous: Self) -> bool {
        self.lunar & previous.lunar == previous.lunar
            && self.atma.iter().zip(previous.atma).all(|(a, b)| a & b == b)
            && self.journey >= previous.journey
            && self.truth >= previous.truth
            && self
                .confluxes
                .iter()
                .zip(previous.confluxes)
                .all(|(a, b)| a & b == b)
    }
    pub fn validate(self) -> Result<(), String> {
        if self.journey > JOURNEY_DONE
            || self.truth > TRUTH_DONE
            || (self.truth != TRUTH_NONE) != (self.journey == JOURNEY_DONE)
        {
            return Err("Abyssea record holds unknown quest progress".into());
        }
        if self.stones > STONE_CAP {
            return Err("Abyssea record holds too many Traverser Stones".into());
        }
        if u32::from(self.stored) > VISITANT_CAP || self.cruor > CRUOR_CAP {
            return Err("Abyssea record exceeds its bounds".into());
        }
        if self.confluxes.iter().any(|m| m >> 8 != 0) {
            return Err("Abyssea record activates an unknown conflux".into());
        }
        // re810: only known atma and the first Lunar Abyssite.
        if self.lunar & !LUNAR_KNOWN != 0 {
            return Err("Abyssea record holds an unknown Lunar Abyssite".into());
        }
        let known = crate::abyssea_atma::atmas().len();
        if (known..crate::abyssea_atma::ATMA_BITS).any(|i| self.atma[i / 8] & (1 << (i % 8)) != 0) {
            return Err("Abyssea record holds an unknown atma".into());
        }
        Ok(())
    }
    /// re810: the AYA1 extension (all zero when no atma is used).
    pub fn encode_atma(self) -> [u8; ATMA_RECORD_SIZE] {
        let mut out = [0; ATMA_RECORD_SIZE];
        if self.atma_used() {
            out[..4].copy_from_slice(ATMA_MAGIC);
            out[4..8].copy_from_slice(&ATMA_REVISION.to_le_bytes());
            out[8] = self.lunar;
            out[12..].copy_from_slice(&self.atma);
        }
        out
    }
    /// re810: decode save164's AYS1 and AYA1 slots: AYA1 must be used, and
    /// AYS1 then carries its magic even when its own fields are empty.
    pub fn decode_with_atma(bytes: &[u8], atma: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE || atma.len() != ATMA_RECORD_SIZE {
            return Err("Wrong Abyssea record extent".into());
        }
        if &atma[..4] != ATMA_MAGIC
            || atma[4..8] != ATMA_REVISION.to_le_bytes()
            || atma[9..12] != [0, 0, 0]
        {
            return Err("Invalid Abyssea atma record".into());
        }
        let mut r = Self::decode_fields(bytes)?;
        r.lunar = atma[8];
        r.atma.copy_from_slice(&atma[12..]);
        if !r.atma_used() {
            return Err("Noncanonical empty Abyssea atma record".into());
        }
        r.validate()?;
        Ok(r)
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut out = [0; RECORD_SIZE];
        if self.used() {
            out[..4].copy_from_slice(MAGIC);
            out[4..8].copy_from_slice(&REVISION.to_le_bytes());
            out[8] = self.journey;
            out[9] = self.truth;
            out[10] = self.stones;
            out[12..16].copy_from_slice(&self.cruor.to_le_bytes());
            out[16..18].copy_from_slice(&self.stored.to_le_bytes());
            out[18..20].copy_from_slice(&self.stone_day.to_le_bytes());
            for (i, m) in self.confluxes.iter().enumerate() {
                out[20 + 2 * i..22 + 2 * i].copy_from_slice(&m.to_le_bytes());
            }
        }
        out
    }
    /// Decode a record slot (all zero: unused).
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Wrong Abyssea record extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        let r = Self::decode_fields(bytes)?;
        if !r.used() {
            return Err("Noncanonical empty Abyssea record".into());
        }
        r.validate()?;
        Ok(r)
    }
    /// AYS1's fields (its magic, revision and zero bytes checked).
    fn decode_fields(bytes: &[u8]) -> Result<Self, String> {
        if &bytes[..4] != MAGIC
            || bytes[4..8] != REVISION.to_le_bytes()
            || bytes[11] != 0
            || bytes[38..].iter().any(|b| *b != 0)
        {
            return Err("Invalid Abyssea record".into());
        }
        let mut confluxes = [0u16; MASK_SLOTS];
        for (i, m) in confluxes.iter_mut().enumerate() {
            *m = u16::from_le_bytes([bytes[20 + 2 * i], bytes[21 + 2 * i]]);
        }
        let r = Self {
            journey: bytes[8],
            truth: bytes[9],
            stones: bytes[10],
            cruor: u32::from_le_bytes(bytes[12..16].try_into().unwrap()),
            stored: u16::from_le_bytes([bytes[16], bytes[17]]),
            stone_day: u16::from_le_bytes([bytes[18], bytes[19]]),
            confluxes,
            ..Self::default()
        };
        Ok(r)
    }
}

/// LandSandBoat's packed conflux costs (two costs a parameter).
pub fn packed_costs(costs: [u32; 8]) -> [i32; 4] {
    std::array::from_fn(|k| (costs[2 * k] | costs[2 * k + 1] << 16) as i32)
}

/// Every owned event the engine plays for Abyssea, with the parameters a
/// first visit sends (the certification candidates): each carried maw's
/// (entrance 0, 1), each carried area's Conflux Surveyor (no visitant
/// status, no stones) and Veridical Confluxes (not yet activated, no
/// cruor), and Port Jeuno's quest events (when an Abyssea area is carried).
pub fn scenes() -> Vec<(u16, u16, [i32; 8])> {
    let mut out = Vec::new();
    for m in maws().iter().filter(|m| maw_carried(m)) {
        let params = match m.side {
            Side::Entrance => [0, 1, 0, 0, 0, 0, 0, 0],
            Side::Exit => [0; 8],
        };
        out.push((m.zone, m.event, params));
    }
    for s in services()
        .iter()
        .filter(|s| s.role == Role::Surveyor && carried(s.zone))
    {
        out.push((s.zone, s.event, [0; 8]));
    }
    for c in confluxes().iter().filter(|c| carried(c.zone)) {
        let [a, b, d, e] = packed_costs(c.costs);
        out.push((
            c.zone,
            c.event,
            if c.n == 0 {
                // re810: #00 is active from the first visit (no other).
                [a, b, d, e, 0, 9, 1, 0]
            } else {
                [a, b, d, e, 0, i32::from(c.bit()), 2, 0]
            },
        ));
    }
    if maws().iter().any(maw_carried) && crate::warp_network::carried(PORT_JEUNO) {
        out.push((PORT_JEUNO, JOURNEY_ARRIVAL_EVENT, [0; 8]));
        out.push((PORT_JEUNO, JOURNEY_EVENT, [0; 8]));
        out.push((PORT_JEUNO, TRUTH_WAIT_EVENT, [0; 8]));
        out.push((PORT_JEUNO, STONES_EVENT, stones_menu(1, 0)));
        out.push((
            PORT_JEUNO,
            TRUTH_EVENT,
            [0, 0, i32::from(STONE_CAP), 0, 0, 0, 0, 0],
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_holds_nine_maw_pairs_their_services_and_confluxes() {
        assert_eq!(maws().len(), 18);
        for (zone, side, id, event, to) in [
            (102, Side::Entrance, 0x0106_6292, 218, 132),
            (108, Side::Entrance, 0x0106_c239, 107, 15),
            (117, Side::Entrance, 0x0107_5274, 100, 45),
            (132, Side::Exit, 0x0108_42d0, 200, 102),
            (15, Side::Exit, 0x0100_f22b, 200, 108),
            (45, Side::Exit, 0x0102_d228, 200, 117),
            // re810: the six areas' maws (Valkurm Dunes' pinned by its
            // LandSandBoat id; Xarcabard's owned row five below).
            (118, Side::Entrance, 0x0107_629c, 61, 215),
            (103, Side::Entrance, 0x0106_729b, 55, 216),
            (104, Side::Entrance, 0x0106_82de, 47, 217),
            (107, Side::Entrance, 0x0106_b2c7, 914, 218),
            (112, Side::Entrance, 0x0107_0176, 204, 253),
            (106, Side::Entrance, 0x0106_a2cc, 908, 254),
            (215, Side::Exit, 0x010d_728a, 200, 118),
            (216, Side::Exit, 0x010d_8302, 200, 103),
            (217, Side::Exit, 0x010d_92af, 200, 104),
            (218, Side::Exit, 0x010d_a246, 200, 107),
            (253, Side::Exit, 0x010f_d246, 200, 112),
            (254, Side::Exit, 0x010f_e26a, 200, 106),
        ] {
            let m = maws().iter().find(|m| m.zone == zone).unwrap();
            assert_eq!(
                (m.side, m.id, m.event, m.destination.zone),
                (side, id, event, to)
            );
            assert_eq!(m.id >> 12 & 0xfff, u32::from(zone));
            assert_eq!(maw_for(zone, id), Some(m));
        }
        assert_eq!(services().len(), 36);
        // re810: eight confluxes an area, and #00 in the three Scars areas.
        assert_eq!(confluxes().len(), 75);
        for c in confluxes() {
            assert_eq!(c.id >> 12 & 0xfff, u32::from(c.zone));
            if c.n == 0 {
                assert!([215, 216, 217].contains(&c.zone));
                assert_eq!((c.event, c.bit(), c.cost()), (123, 8, 0));
                assert_eq!(c.name(), "Veridical Conflux #00");
            } else {
                assert_eq!(c.event, 2131 + u16::from(c.n));
                assert_eq!(c.cost(), c.costs[usize::from(c.n - 1)]);
            }
            let first = match c.zone {
                15 | 45 | 132 => 50,
                215..=217 => 200,
                _ => 600,
            };
            assert_eq!(c.costs[0], first);
        }
        // Uleguerand's #08 plays its owned 2139 (LandSandBoat names 2138).
        assert_eq!(conflux(253, 8).unwrap().event, 2139);
        assert!(Record::default().activated(215, 0) && !Record::default().activated(218, 0));
        for zone in [15, 45, 132, 215, 216, 217, 218, 253, 254] {
            assert!(is_abyssea(zone) && eject(zone).is_some() && ward(zone).is_some());
            let w = ward(zone).unwrap();
            assert!(w.holds(w.tether.position), "{zone}");
            // The arrival from today's maw is inside the ward.
            let entrance = maws()
                .iter()
                .find(|m| m.side == Side::Entrance && m.destination.zone == zone)
                .unwrap();
            assert!(w.holds(entrance.destination.position), "{zone}");
            let surveyor = services()
                .iter()
                .find(|s| s.zone == zone && s.role == Role::Surveyor)
                .unwrap();
            assert_eq!(surveyor.event, 2001);
        }
        assert!(!is_abyssea(102) && !is_abyssea(246));
        // The scenes: 18 maw events, nine surveyors, 75 confluxes and
        // Joachim's four quest events and his stone menu.
        let s = scenes();
        assert_eq!(s.len(), 107);
        assert!(s.contains(&(103, 55, [0, 1, 0, 0, 0, 0, 0, 0])));
        assert!(s.contains(&(
            217,
            123,
            [26_214_600, 52_429_400, 78_644_200, 104_859_000, 0, 9, 1, 0]
        )));
        assert!(s.contains(&(102, 218, [0, 1, 0, 0, 0, 0, 0, 0])));
        assert!(s.contains(&(132, 200, [0; 8])));
        assert!(s.contains(&(15, 2001, [0; 8])));
        assert!(s.contains(&(
            45,
            2134,
            [6_553_650, 13_107_350, 19_661_050, 26_214_750, 0, 2, 2, 0]
        )));
        assert!(s.contains(&(PORT_JEUNO, JOURNEY_EVENT, [0; 8])));
    }

    #[test]
    fn the_visit_lines_name_their_owned_messages_and_units() {
        crate::owned_text::numbered();
        let warn = |seconds, visitant| Event::Warning { seconds, visitant }.line();
        // One / several, seconds (0) or minutes (1).
        assert_eq!(warn(1, true), "[15:7323 1]");
        assert_eq!(warn(30, true), "[15:7324 30]");
        assert_eq!(warn(60, true), "[15:7323 1,1]");
        assert_eq!(warn(300, true), "[15:7324 5,1]");
        // Hidden time: the eject warning in minutes, then the exit's seconds.
        assert_eq!(warn(240, false), "[15:7328 4]");
        assert_eq!(warn(1, false), "[15:7329 1]");
        assert_eq!(warn(10, false), "[15:7330 10]");
        assert_eq!(
            Event::Tether {
                seconds: 10,
                first: true
            }
            .line(),
            "[15:7333 10]"
        );
        assert_eq!(Event::Returned.line(), "[15:7335]");
        assert_eq!(
            Event::Granted {
                stones: 1,
                minutes: 5
            }
            .line(),
            "[15:7357 1,0,5 Traverser Stone]"
        );
        assert_eq!(
            Event::Granted {
                stones: 3,
                minutes: 15
            }
            .line(),
            "[15:7357 3,0,15 Traverser Stones]"
        );
        assert_eq!(Event::Spent { cruor: 40 }.line(), "[15:7555 40]");
        assert_eq!(maw_draw(102), "[102:7364]");
        assert_eq!(maw_draw(117), "[117:7336]");
        assert_eq!(maw_draw(45), "[45:7763]");
        assert_eq!(maw_draw(230), "");
        // Every maw's zone has its line.
        assert!(maws().iter().all(|m| lines::maw_draw(m.zone).is_some()));
    }

    #[test]
    fn the_visit_warns_tethers_and_runs_out() {
        let ward = *ward(132).unwrap();
        let inside = ward.tether.position;
        let outside = inside + Vec3::new(200., 0., 0.);
        let mut v = Visit::arrive(132);
        assert_eq!(v.seconds(), 300);
        let mut events = Vec::new();
        for _ in 0..TICKS_PER_SECOND * 20 {
            if let Some(e) = v.tick(outside) {
                events.push(e);
            }
        }
        assert_eq!(
            events[0],
            Event::Tether {
                seconds: 10,
                first: true
            }
        );
        assert!(events.contains(&Event::Returned));
        assert!(events.contains(&Event::Tether {
            seconds: 5,
            first: false
        }));
        // Inside the ward nothing tethers; the hidden time runs out.
        let mut v = Visit::arrive(132);
        let mut last = None;
        let mut warned = Vec::new();
        for _ in 0..HIDDEN_SECONDS * TICKS_PER_SECOND {
            if let Some(e) = v.tick(inside) {
                if let Event::Warning { seconds, .. } = e {
                    warned.push(seconds);
                }
                last = Some(e);
            }
        }
        assert_eq!(last, Some(Event::WornOff));
        assert!(v.expired);
        assert_eq!(warned, vec![240, 180, 120, 60, 30, 10, 5, 4, 3, 2, 1]);
        // Visitant status is never tethered.
        let mut v = Visit::arrive(132);
        v.visitant = true;
        v.ticks = STONE_SECONDS * TICKS_PER_SECOND;
        for _ in 0..TICKS_PER_SECOND * 30 {
            assert!(!matches!(
                v.tick(outside),
                Some(Event::Tether { .. } | Event::Returned)
            ));
        }
        crate::owned_text::numbered();
        assert_eq!(Event::WornOff.line(), "[15:7325] [15:7331]");
    }

    #[test]
    fn the_record_round_trips_and_refuses_what_it_cannot_hold() {
        let mut r = Record::default();
        assert!(!r.used());
        assert_eq!(r.encode(), [0; RECORD_SIZE]);
        assert!(!r.journey_done() && r.journey_arrived() && !r.journey_arrived());
        assert!(r.journey_done() && r.stones() == 1 && r.truth() == TRUTH_ACCEPTED);
        assert!(r.truth_entered() && r.truth_done() && !r.truth_done());
        assert_eq!(r.add_cruor(120), 120);
        assert!(r.activate(132, 1) && !r.activate(132, 1) && !r.activate(102, 1));
        assert!(r.activated(132, 1) && !r.activated(15, 1));
        r.store(9_000);
        assert_eq!(r.stored(), VISITANT_CAP);
        r.validate().unwrap();
        let bytes = r.encode();
        assert_eq!(&bytes[..4], b"AYS1");
        assert_eq!(Record::decode(&bytes).unwrap(), r);
        assert!(r.spend_cruor(50) && !r.spend_cruor(500));
        assert!(r.spend_stones(1) && !r.spend_stones(1));
        assert!(r.retains_history(Record::default()));
        assert!(!Record::default().retains_history(r));
        for (at, v) in [
            (0, b'X'),
            (4, 2),
            (8, 3),
            (9, 4),
            (10, 4),
            (11, 1),
            (21, 1),
            (39, 1),
        ] {
            let mut bad = bytes;
            bad[at] = v;
            assert!(Record::decode(&bad).is_err(), "{at}");
        }
        // The day of the stones is kept beside them.
        let mut later = r;
        later.stones_from(300);
        assert_eq!(Record::decode(&later.encode()).unwrap(), later);
        // Quest progress without the first quest is refused.
        let mut bad = bytes;
        bad[8] = JOURNEY_ARRIVED;
        assert!(Record::decode(&bad).is_err());
        assert!(Record::decode(&bytes[..39]).is_err());
        // re810: atma and the Lunar Abyssite ride in AYA1 only.
        assert_eq!(r.encode_atma(), [0; ATMA_RECORD_SIZE]);
        let base = Record::decode(&bytes).unwrap();
        let mut a = base;
        assert!(a.gain_atma(1) && !a.gain_atma(1) && !a.gain_atma(146) && !a.gain_atma(0));
        assert!(a.gain_lunar() && !a.gain_lunar() && a.lunar() == 1);
        assert!(a.atma_used() && a.has_atma(1) && !a.has_atma(2));
        assert_eq!(a.held_atma().count(), 1);
        assert_eq!(a.encode(), bytes);
        let ext = a.encode_atma();
        assert_eq!(&ext[..4], b"AYA1");
        assert_eq!(Record::decode_with_atma(&bytes, &ext).unwrap(), a);
        assert!(a.retains_history(base) && !base.retains_history(a));
        for (at, v) in [(0, b'X'), (4, 2), (8, 8), (9, 1), (31, 0x80)] {
            let mut bad = ext;
            bad[at] = v;
            assert!(Record::decode_with_atma(&bytes, &bad).is_err(), "{at}");
        }
        assert!(Record::decode_with_atma(&bytes, &[0; ATMA_RECORD_SIZE]).is_err());
        // An atma-only record still writes its AYS1 magic.
        let mut only = Record::default();
        only.gain_atma(3);
        let empty = only.encode();
        assert_eq!(&empty[..4], b"AYS1");
        assert!(Record::decode(&empty).is_err());
        assert_eq!(
            Record::decode_with_atma(&empty, &only.encode_atma()).unwrap(),
            only
        );
        assert_eq!(kill_cruor(80, false), 80);
        assert_eq!(kill_cruor(80, true), 160);
    }
}
