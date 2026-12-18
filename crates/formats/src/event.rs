//! Zone event (cutscene) data: the per-zone event script file, the per-zone
//! event message (dialogue) file, the script instruction decoder and the
//! camera-path / screen-fade schedulers the scripts start from the event
//! effect files.
//!
//! Clean-room source: the zone-events behaviour spec (storage §1, operand
//! kinds and lengths §2.4/§2.6, camera paths and fades §1.4) and the user's
//! owned data. This module only parses; execution lives in the engine.
//!
//! Units used throughout the scripts: positions are integers in thousandths
//! of an engine unit, angles are 4096 per full turn, time is in ticks of
//! 1/60 s, and position triples are written X, Z, Y (height last).

pub mod camera;
pub mod ops;
pub mod script;
pub mod text;

/// The local player's block id in the event script file (also accepted as
/// an actor reference meaning "the player").
pub const PLAYER_ACTOR: u32 = 0x7FFF_FFF0;
/// Actor reference: the owner of the running script.
pub const OWNER_ACTOR: u32 = 0x7FFF_FFF8;

/// A zone's second event table: event file number `file` holds more events
/// of zone `zone` (its blocks drive that zone's entities, and its messages
/// are their dialogue). Aht Urhgan Whitegate (50) has one: file number 1000
/// (script slot 57881, English messages slot 57945, by [`script_file_id`]
/// and [`message_file_id_english`]). Derived from the owned data: that
/// script's blocks are Whitegate entities (`0x01032nnn`), and Whitegate's
/// own script lists the same mission event ids (3000 and up) only as empty
/// entries, while the second table holds their code. The server names the
/// table with the event's text-table argument (LandSandBoat sends 0 for
/// these Whitegate events; behaviour reference only).
pub const SECOND_TABLES: [(u32, u32); 1] = [(1000, 50)];

/// The zone whose entities and areas an event file number's events use:
/// the zone itself, or the zone a second event table belongs to
/// ([`SECOND_TABLES`]).
pub fn table_zone(file: u32) -> u32 {
    SECOND_TABLES
        .iter()
        .find(|(f, _)| *f == file)
        .map_or(file, |(_, zone)| *zone)
}

/// The FTABLE slot of a zone's event script file (the same for all
/// languages).
pub fn script_file_id(zone: u32) -> u32 {
    match zone {
        0..=255 => 5820 + zone,
        256..=999 => 84735 + zone,
        1000..=1999 => 56881 + zone,
        _ => 65611 + zone,
    }
}

/// The FTABLE slot of a zone's English event message file.
pub fn message_file_id_english(zone: u32) -> u32 {
    match zone {
        0..=255 => 6420 + zone,
        256..=999 => 85591 + (zone - 256),
        1000..=1999 => 57945 + (zone - 1000),
        _ => 68511 + (zone - 2000),
    }
}

/// The FTABLE slot of an event motion file named by op 0x5B (and the 0x5F
/// sub 3/5 forms): the id plus a base chosen by the id's range.
pub fn event_motion_file(id: u32) -> u32 {
    id + match id {
        0..0x200 => 0x7D68,
        0x200..0x400 => 0xBFEF,
        0x400..0x800 => 0xDC19,
        0x800..0xC00 => 0xE95B,
        _ => 0x10323,
    }
}

/// First FTABLE slot of the first race-dependent event motion bank.
/// The motion id already selects a body; an actor race is not added again.
pub const RACE_MOTION_BASE: u32 = 32712;
/// Number of supported ids across the four base motion banks. Optional
/// model-variant companion files are not resolved by this base-bank API.
pub const RACE_MOTION_IDS: u32 = 0x118;

/// The FTABLE slot of a race-dependent event motion file, when known.
pub fn race_motion_file(id: u32) -> Option<u32> {
    let base = match id {
        0..0x46 => RACE_MOTION_BASE,
        0x46..0x8C => 61171,
        0x8C..0xD2 => 87685,
        0xD2..RACE_MOTION_IDS => 102029,
        _ => return None,
    };
    Some(base + id)
}

/// The server-style entity id of a zone entity index
/// (`0x01000000 | zone << 12 | index`).
pub fn entity_id(zone: u32, index: u32) -> u32 {
    0x0100_0000 | (zone << 12) | (index & 0xFFF)
}

/// The scheduler families that play/stop/wait on a named type-7 scheduler
/// from an event effect file, keyed by any of their three opcodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffectFamily {
    pub play: u8,
    pub wait: u8,
    pub stop: u8,
    pub base: u32,
}

/// Every event effect family (play, wait, stop, FTABLE base).
pub const EFFECT_FAMILIES: [EffectFamily; 8] = [
    EffectFamily {
        play: 0x45,
        wait: 0x55,
        stop: 0x52,
        base: 30704,
    },
    EffectFamily {
        play: 0x62,
        wait: 0xA0,
        stop: 0xA1,
        base: 5012,
    },
    EffectFamily {
        play: 0x9F,
        wait: 0xA2,
        stop: 0xA3,
        base: 51183,
    },
    EffectFamily {
        play: 0xBB,
        wait: 0xBC,
        stop: 0xBD,
        base: 56685,
    },
    EffectFamily {
        play: 0xC5,
        wait: 0xC6,
        stop: 0xC7,
        base: 67355,
    },
    EffectFamily {
        play: 0xCD,
        wait: 0xCE,
        stop: 0xCF,
        base: 70435,
    },
    EffectFamily {
        play: 0xD0,
        wait: 0xD1,
        stop: 0xD2,
        base: 70691,
    },
    EffectFamily {
        play: 0xD5,
        wait: 0xD6,
        stop: 0xD7,
        base: 102449,
    },
];

/// FTABLE base of the player bank op 0x7D starts `main` from
/// (SPEC-event-player-bank-7d). No index remap; no wait or stop opcode.
pub const PLAYER_BANK_BASE: u32 = 5112;

/// The FTABLE slot op 0x7D's word operand names, if it is a valid slot.
pub fn player_bank_file(index: i32) -> Option<u32> {
    u32::try_from(i64::from(PLAYER_BANK_BASE) + i64::from(index)).ok()
}

/// The FTABLE slot of the sub-area model op 0x75 sub 0 loads for area
/// `area` (SPEC-event-host-state): the client's area-file rule, the area id
/// plus 100 below 600, otherwise plus 0x144F7. `area` is the client's area
/// id, not a zone id: a zone from 256 goes through [`zone_area`] (or
/// [`zone_area_file`]) first.
pub fn sub_area_file(area: u16) -> u32 {
    area_file(u32::from(area))
}

/// [`sub_area_file`] for any area id (the same rule names the file op 2D's
/// area tasks look their routines up in).
pub fn area_file(area: u32) -> u32 {
    if area < 600 {
        area + 100
    } else {
        area + 0x144F7
    }
}

/// re828: what the client adds to a zone id from 256 to get its area id
/// (clean-room reading of the owned client's zone-entry routine: a zone id
/// of 256 or more is kept as an area id 444 higher, and an area id from 700
/// is turned back into its zone by subtracting it). Below 256 a zone's area
/// id is the zone id; area ids 256-699 are sub-area rooms (Mog Houses and
/// interiors: area 256's file is `ROM/1/20.DAT`, Jeuno's Mog House), not
/// zones.
pub const ZONE_AREA_OFFSET: u32 = 444;
/// re828: the area id of zone 256 (Western Adoulin), the first zone area
/// above the rooms.
pub const ZONE_AREAS_FROM: u32 = 256 + ZONE_AREA_OFFSET;

/// re828: the client's area id of zone `zone`: the zone below 256, else the
/// zone plus [`ZONE_AREA_OFFSET`].
pub fn zone_area(zone: u32) -> u32 {
    if zone < 256 {
        zone
    } else {
        zone + ZONE_AREA_OFFSET
    }
}

/// re828: the zone an area id names: an area below 256 is that zone, an
/// area from [`ZONE_AREAS_FROM`] the zone 444 below it; areas 256-699 are
/// rooms (`None`).
pub fn area_zone(area: u32) -> Option<u32> {
    match area {
        0..=255 => Some(area),
        ZONE_AREAS_FROM.. => Some(area - ZONE_AREA_OFFSET),
        _ => None,
    }
}

/// re828: the area file of zone `zone`, which is the zone's own file (100 +
/// zone below 256, 83635 + zone from 256: `crate::ftable::zone_slot`). Before
/// re828 a zone from 256 reached [`sub_area_file`] as if it were an area id,
/// naming a room (zone 256 -> slot 356, Jeuno's Mog House).
pub fn zone_area_file(zone: u32) -> u32 {
    area_file(zone_area(zone))
}

/// The FTABLE slot of an event action visual (op 0xAD kind `kind`; op 0x73
/// is kind 1, magic; SPEC-event-action-visual): the performer's
/// action-visual virtual of that kind adds its base to the id and starts
/// that file's `main`. Kind 0 (item) uses 56485 for ids ≥ 100. `None` for a
/// kind above 9 or a slot outside the namespace.
pub fn action_visual_file(kind: u8, id: i32) -> Option<u32> {
    let base: i64 = match kind {
        0 if (0..100).contains(&id) => 4912,
        0 => 56485,
        1 => 2800,
        2 => 4412,
        3 => 5012,
        4 => 51183,
        5 => 56685,
        6 => 67355,
        7 => 70435,
        8 => 70691,
        9 => 102449,
        _ => return None,
    };
    u32::try_from(base + i64::from(id)).ok()
}

/// The effect family an opcode belongs to, if any.
pub fn effect_family(op: u8) -> Option<EffectFamily> {
    EFFECT_FAMILIES
        .iter()
        .copied()
        .find(|f| f.play == op || f.wait == op || f.stop == op)
}

/// The FTABLE slot of effect file `index` in a family. The first family
/// remaps its index (≥ 600 and ≥ 300 add further offsets).
pub fn effect_file_id(family: EffectFamily, index: u32) -> u32 {
    let mut index = index;
    if family.base == 30704 {
        if index >= 600 {
            index += 39643;
        } else if index >= 300 {
            index += 25937;
        }
    }
    family.base + index
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_ids_follow_the_zone_ranges() {
        assert_eq!(script_file_id(230), 6050);
        assert_eq!(message_file_id_english(230), 6650);
        assert_eq!(script_file_id(300), 85035);
        assert_eq!(message_file_id_english(256), 85591);
        assert_eq!(message_file_id_english(1001), 57946);
        assert_eq!(script_file_id(2001), 67612);
        assert_eq!(entity_id(230, 1), 0x010E_6001);
        let bank = effect_family(0x55).unwrap();
        assert_eq!(bank.play, 0x45);
        assert_eq!(effect_file_id(bank, 130), 30834);
        assert_eq!(effect_file_id(bank, 200), 30904);
        assert_eq!(effect_file_id(bank, 208), 30912);
        assert_eq!(effect_file_id(bank, 300), 30704 + 300 + 25937);
        assert_eq!(effect_file_id(bank, 600), 30704 + 600 + 39643);
        assert_eq!(effect_file_id(effect_family(0xA1).unwrap(), 3), 5015);
        assert!(effect_family(0x46).is_none());
        assert!(effect_family(0x7D).is_none());
    }

    #[test]
    fn zones_from_256_take_their_area_ids_and_area_files() {
        // Below 256 the zone is its own area and its file 100 + zone.
        assert_eq!(zone_area(230), 230);
        assert_eq!(zone_area_file(230), 330);
        // Western Adoulin (256) is area 700, its file 83891 (ROM9/0/3.DAT).
        assert_eq!(zone_area(256), 700);
        assert_eq!(zone_area_file(256), 83891);
        assert_eq!(area_zone(700), Some(256));
        assert_eq!(area_zone(192), Some(192));
        // Areas 256-699 are rooms: area 256 is not Western Adoulin.
        assert_eq!(area_zone(256), None);
        assert_eq!(area_zone(699), None);
        assert_eq!(sub_area_file(256), 356);
        // Every zone's area file is its own zone file.
        for zone in 0..1000 {
            assert_eq!(
                zone_area_file(zone) as usize,
                crate::ftable::zone_slot(zone),
                "zone {zone}"
            );
            assert_eq!(area_zone(zone_area(zone)), Some(zone));
        }
    }

    /// re828: on the owned install each Seekers of Adoulin zone's area file
    /// is its own zone file (re816's bundles are baked from them), area id
    /// 256 (what Western Adoulin read before re828) is Jeuno's Mog House
    /// room, and every constant area switch (op 34/35) in the Adoulin
    /// block's scripts names a file that exists.
    #[test]
    fn owned_adoulin_area_files_are_the_zone_files() {
        let Some(root) = owned_tests::reference() else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset or not the reference install");
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = crate::ftable::FileTables::open(root).unwrap();
        let path = |slot: u32| tables.resolve(slot as usize).map(|r| r.relative_path());
        let head = |slot: u32| owned(slot).map(|b| b[..4].to_vec());
        for (zone, file, tag) in [
            (256, "ROM9/0/3.DAT", b"t_ad"),
            (257, "ROM9/0/4.DAT", b"t_ad"),
            (260, "ROM9/0/7.DAT", b"f_ya"),
        ] {
            let slot = zone_area_file(zone);
            assert_eq!(path(slot).as_deref(), Some(file), "zone {zone}");
            assert_eq!(head(slot).as_deref(), Some(&tag[..]), "zone {zone}");
        }
        assert_eq!(path(zone_area_file(261)).as_deref(), Some("ROM9/0/8.DAT"));
        assert_eq!(head(sub_area_file(256)).as_deref(), Some(&b"m_ju"[..]));
        let mut seen = std::collections::BTreeSet::new();
        for zone in 256..=299 {
            let Some(bytes) = owned(script_file_id(zone)) else {
                continue;
            };
            let Ok(file) = script::ScriptFile::parse(&bytes) else {
                continue;
            };
            for block in &file.blocks {
                let mut done = std::collections::BTreeSet::new();
                let mut todo: Vec<usize> =
                    block.entries.iter().map(|e| e.offset as usize).collect();
                while let Some(ip) = todo.pop() {
                    if !done.insert(ip) {
                        continue;
                    }
                    let Ok(ins) = ops::decode(&block.code, ip) else {
                        continue;
                    };
                    if matches!(ins.op, 0x34 | 0x35) {
                        let operand = u16::from_le_bytes([block.code[ip + 1], block.code[ip + 2]]);
                        if let Some(area) = (operand & 0x8000 != 0)
                            .then(|| block.constant(operand))
                            .flatten()
                            .and_then(|a| u32::try_from(a).ok())
                        {
                            seen.insert((zone, area, head(area_file(area))));
                            if let Some(z) = area_zone(area).filter(|z| *z >= 256) {
                                assert_eq!(area_file(area) as usize, crate::ftable::zone_slot(z));
                            }
                        }
                    }
                    match ins.flow {
                        ops::Flow::Next => todo.push(ip + ins.len),
                        ops::Flow::Jump(t) => todo.push(t as usize),
                        ops::Flow::Branch(t) | ops::Flow::Call(t) => {
                            todo.push(ip + ins.len);
                            todo.push(t as usize);
                        }
                        ops::Flow::SwitchCall { .. } => todo.push(ip + ins.len),
                        _ => {}
                    }
                }
            }
        }
        for (zone, area, head) in &seen {
            let shown = head.as_deref().map(String::from_utf8_lossy);
            eprintln!("zone {zone}: area {area} -> {} {shown:?}", area_file(*area));
            // A zone area's file is present (a room may be newer content).
            if *area >= ZONE_AREAS_FROM {
                assert!(head.is_some(), "zone {zone}: area {area}");
            }
        }
        // Western and Eastern Adoulin switch to their own areas, 700 and
        // 701 (the engine took them for another zone before re828).
        let own = |zone: u32| {
            seen.iter()
                .any(|(z, a, _)| *z == zone && *a == zone_area(zone))
        };
        assert!(own(256) && own(257), "{seen:?}");
    }

    #[test]
    fn player_bank_slots_add_the_base_without_remap() {
        assert_eq!(player_bank_file(0), Some(5112));
        assert_eq!(player_bank_file(2), Some(5114));
        // No op-45-style remap at 300 / 600.
        assert_eq!(player_bank_file(300), Some(5412));
        assert_eq!(player_bank_file(600), Some(5712));
        assert_eq!(player_bank_file(-5112), Some(0));
        assert_eq!(player_bank_file(-5113), None);
    }

    #[test]
    fn action_visual_kinds_add_their_base() {
        // Op 0x73 is kind 1: magic, 2800 + id.
        assert_eq!(action_visual_file(1, 0), Some(2800));
        assert_eq!(action_visual_file(1, 927), Some(3727));
        assert_eq!(action_visual_file(0, 99), Some(5011));
        assert_eq!(action_visual_file(0, 100), Some(56585));
        assert_eq!(action_visual_file(2, 1), Some(4413));
        assert_eq!(action_visual_file(9, 0), Some(102449));
        assert_eq!(action_visual_file(10, 0), None);
        assert_eq!(action_visual_file(1, -2801), None);
    }

    #[test]
    fn event_motion_banks_resolve_each_boundary_without_body_offsets() {
        for (id, slot) in [
            (0, 32712),
            (69, 32781),
            (70, 61241),
            (139, 61310),
            (140, 87825),
            (209, 87894),
            (210, 102239),
            (279, 102308),
        ] {
            assert_eq!(race_motion_file(id), Some(slot), "motion {id}");
        }
        assert_eq!(race_motion_file(280), None);
        assert_eq!(race_motion_file(u32::MAX), None);
    }

    /// The nine city zones of the spec's validation.
    const CITY_ZONES: [u32; 9] = [230, 231, 232, 234, 235, 236, 238, 240, 241];

    fn owned(slot: u32) -> Option<Vec<u8>> {
        let root = owned_tests::reference()?;
        let root = std::path::Path::new(&root);
        let tables = crate::ftable::FileTables::open(root).ok()?;
        let r = tables.resolve(slot as usize)?;
        std::fs::read(crate::ftable::FileTables::path_for(root, &r)).ok()
    }

    #[test]
    fn owned_city_events_decode_except_the_two_rare_forms() {
        if owned_tests::reference().is_none() {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset or not the reference install");
            return;
        }
        let mut total = 0;
        let mut rare = 0;
        let mut switches = 0;
        for zone in CITY_ZONES {
            let bytes = owned(script_file_id(zone)).expect("owned event script file");
            let file = script::ScriptFile::parse(&bytes).unwrap();
            assert!((16..=453).contains(&file.blocks.len()), "zone {zone}");
            assert_eq!(
                file.blocks
                    .iter()
                    .filter(|b| b.actor == PLAYER_ACTOR)
                    .count(),
                1,
                "zone {zone}: one player block"
            );
            for block in &file.blocks {
                let walk = ops::walk(block);
                total += walk.instructions;
                switches += walk.switch_calls;
                for (ip, e) in walk.errors {
                    match e {
                        ops::DecodeError::UnhandledForm { op: 0xB1, sub: 4 } => rare += 1,
                        other => {
                            panic!("zone {zone} block {:#010x} at {ip}: {other:?}", block.actor)
                        }
                    }
                }
            }
        }
        eprintln!("decoded {total} instructions, {rare} rare B1/4, {switches} switch-calls");
        assert!(total > 600_000, "{total}");
        assert!(rare <= 22);
    }

    #[test]
    fn owned_south_san_doria_matches_the_worked_decode() {
        let (Some(script), Some(messages)) = (
            owned(script_file_id(230)),
            owned(message_file_id_english(230)),
        ) else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset");
            return;
        };
        assert_eq!(script.len(), 848_776);
        let file = script::ScriptFile::parse(&script).unwrap();
        assert_eq!(file.blocks.len(), 453);
        let player = &file.blocks[0];
        assert_eq!(player.actor, PLAYER_ACTOR);
        assert_eq!(player.entries.len(), 186);
        assert_eq!(player.constants.len(), 1396);
        assert_eq!(player.code.len(), 54_410);
        let entry = player.entry_for(503).unwrap();
        let ip = player.entries[entry].offset as usize;
        assert_eq!(ip, 14321);
        assert_eq!(
            &player.code[ip..ip + 18],
            &[
                0x22, 0x01, 0x42, 0x38, 0xa6, 0x81, 0x46, 0x01, 0x69, 0x01, 0x58, 0x80, 0x5C, 0x00,
                0x5C, 0x80, 0x5C, 0x01
            ]
        );
        assert_eq!(player.constant(0x805C), Some(107));
        assert_eq!(file.joining(503).count(), 36);
        let text = text::MessageFile::parse(&messages).unwrap();
        assert_eq!(text.len(), 16_553);
        let page = text::format(
            &text::tokens(text.get(7630).unwrap()).unwrap(),
            &text::Context {
                player: "Ayame".into(),
                ..Default::default()
            },
        );
        assert_eq!(page.window, (Some(80), Some(0x154)));
        assert!(page.pages[0].0.contains("and Ayame has journeyed far"));
        assert!(page.pages[0].1.confirm);
    }

    #[test]
    fn owned_city_messages_tokenise() {
        for zone in CITY_ZONES {
            let Some(bytes) = owned(message_file_id_english(zone)) else {
                eprintln!("SKIPPING: FFXI_DATA_DIR unset");
                return;
            };
            let text = text::MessageFile::parse(&bytes).unwrap();
            assert!(text.len() > 6000, "zone {zone}");
            for n in 0..text.len() {
                text::tokens(text.get(n).unwrap())
                    .unwrap_or_else(|e| panic!("zone {zone} message {n}: {e}"));
            }
        }
    }

    /// Contract: the city zones' English dialogue expands with no raw
    /// control byte left (only line breaks), every singular/plural pair
    /// shows one of its forms, and a case code capitalises the name after it.
    #[test]
    fn owned_city_dialogue_expands_without_raw_codes() {
        let Some(root) = owned_tests::install() else {
            eprintln!("SKIPPING: FFXI_DATA_DIR unset");
            return;
        };
        let root = std::path::Path::new(&root);
        let tables = crate::ftable::FileTables::open(root).unwrap();
        let mut ctx = text::Context {
            player: "Ayame".into(),
            speaker: "Kupipi".into(),
            numbers: [2; 8],
            ..Default::default()
        };
        ctx.items.insert(2, ("zz item".into(), false));
        ctx.items
            .insert(text::ITEM_PLURAL + 2, ("zz items".into(), false));
        let (mut plurals, mut capitals) = (0, 0);
        for zone in CITY_ZONES {
            let r = tables
                .resolve(message_file_id_english(zone) as usize)
                .expect("zone message slot");
            let bytes = std::fs::read(crate::ftable::FileTables::path_for(root, &r)).unwrap();
            let file = text::MessageFile::parse(&bytes).unwrap();
            for n in 0..file.len() {
                let tokens = text::tokens(file.get(n).unwrap()).unwrap();
                let f = text::format(&tokens, &ctx);
                let all: String = f
                    .pages
                    .iter()
                    .map(|p| p.0.as_str())
                    .chain(f.options.iter().map(String::as_str))
                    .collect();
                assert!(
                    !all.chars().any(|c| c < ' ' && c != '\n' || c == '\u{7f}'),
                    "zone {zone} message {n}: raw control byte in {all:?}"
                );
                for t in &tokens {
                    if let text::Token::Pager {
                        code: 0x92,
                        options,
                        ..
                    } = t
                    {
                        if options.len() == 2 && !options[1].is_empty() {
                            plurals += 1;
                            assert!(all.contains(&options[1]), "zone {zone} message {n}");
                        }
                    }
                }
                capitals += usize::from(all.contains("Zz item"));
            }
        }
        assert!(plurals > 100, "{plurals} plural pairs");
        assert!(capitals > 0, "no capitalised name");
    }

    #[test]
    fn owned_opening_camera_and_fade_files_parse() {
        let bank = EFFECT_FAMILIES[0];
        for index in [
            130u32, 131, 132, 134, 135, 136, 138, 139, 140, 141, 200, 208,
        ] {
            let Some(bytes) = owned(effect_file_id(bank, index)) else {
                eprintln!("SKIPPING: FFXI_DATA_DIR unset");
                return;
            };
            let file = camera::EffectFile::parse(&bytes)
                .unwrap_or_else(|e| panic!("effect file #{index}: {e}"));
            for s in &file.schedules {
                for c in &s.commands {
                    if let camera::Action::Camera(name) = c.action {
                        assert!(file.path(name).is_some(), "#{index} {:?}", name);
                    }
                }
            }
        }
        let fades = camera::EffectFile::parse(&owned(effect_file_id(bank, 200)).unwrap()).unwrap();
        let fdo1 = fades.schedule(*b"fdo1").unwrap();
        assert!(fdo1
            .commands
            .iter()
            .any(|c| c.action == camera::Action::Fade(0x8000_0000) && c.duration == 60));
        let shots = camera::EffectFile::parse(&owned(effect_file_id(bank, 130)).unwrap()).unwrap();
        let s043 = shots.schedule(*b"s043").unwrap();
        assert_eq!(s043.length(), 600);
        let c043 = shots.path(*b"c043").unwrap();
        assert_eq!(c043.keys.len(), 2);
        assert!((c043.keys[0].eye[0] + 13.702).abs() < 1e-3);
    }
}
