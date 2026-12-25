//! Battle motion of a body with a one-handed weapon in each hand.
//!
//! The original selects neither hand's motion from the ordinary battle banks
//! then: two other bank sets take their place, one by the Main model's motion
//! class and one by the Sub model's (`info` byte 3 of each). Owned data:
//!
//! - a Main bank holds everything an ordinary bank does (the stance, the
//!   engaged movement, the swings `ati#`, the reaction poses), posed with
//!   both weapons in hand, but for a few poses
//!   ([`crate::character::AnimatedCharacter::held`]);
//! - a Sub bank holds the left hand's swings (`bti#`);
//! - `in N`/`outN` of the Main bank play no clip themselves. They run one
//!   routine per hand, the second when the first is done: `in1n`/`ot1n` of
//!   the Main bank and `in2n`/`ot2n` of the Sub bank, `n` being that hand's
//!   model's draw variant (`info` byte 4). Their op 0x84 commands name the
//!   hand and so the order, which differs between bodies: every body draws
//!   with the right hand first, and most stow with the left hand first.
//!
//! A Sub model that names no motion class (a shield, the second of a
//! hand-to-hand pair) leaves the ordinary banks in use.
//!
//! The banks are read through the install's own tables when a wardrobe is
//! baked, never from pinned files. [`Dual::compose`] joins one pair's two
//! banks into the [`Bank`] the armed body plays ([`Armament::DUAL`]): the
//! left hand's swings are its off-hand swings.
use crate::{
    original_action,
    original_armory::{insert, Armament, Bank, MOVE_TAGS},
    original_blend::Command,
    original_body, original_states, rig_probe,
};
use formats::{
    ftable::FileTables,
    motion::Motion,
    pc_tables::{self, LookRace, MotionBank, MotionCategory},
    skeleton::point,
};
use std::{collections::BTreeMap, path::Path};

type Result<T> = std::result::Result<T, String>;
type Programs<'a> = Vec<(usize, [u8; 4], formats::effect::Type7Program<'a>)>;

/// The most distinct banks one hand may have, and classes one bank may serve.
pub(crate) const MAX_BANKS: usize = 16;
/// A semantic point that names no plain joint.
pub(crate) const NO_JOINT: u16 = u16::MAX;
/// Swings kept of a bank (every owned bank holds two or three).
const MAX_SWINGS: usize = 3;

/// The upper body of a job ability's two clips (`cm0?`, `cm1?`), kept where
/// a Main bank has them (as the ordinary banks').
pub(crate) const ABILITY_TAGS: [[u8; 4]; 2] = [*b"cm01", *b"cm11"];

/// One hand's bank and the motion classes that select it (sorted). Many
/// classes share a bank: the install repeats its files.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hand {
    pub classes: Vec<u8>,
    pub bank: Bank,
}

/// The two hands' banks of a body.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Dual {
    /// The joint of each semantic point of the skeleton: a weapon's `info`
    /// byte 6 names its grip joint through it, points 127 and 126 are the
    /// right and left hand's weapon joints.
    pub joints: Vec<u16>,
    /// The hand (0 right, 1 left) that draws first and that stows first.
    pub first: [u8; 2],
    pub mains: Vec<Hand>,
    pub subs: Vec<Hand>,
}

fn bank_of(hands: &[Hand], class: u8) -> Option<&Bank> {
    hands
        .iter()
        .find(|h| h.classes.contains(&class))
        .map(|h| &h.bank)
}

/// The clip family and command of a routine that plays exactly one clip;
/// `None` when the bank has no such routine.
fn clip_of(programs: &Programs<'_>, name: [u8; 4]) -> Result<Option<([u8; 3], Command)>> {
    let mut found = programs.iter().filter(|(_, tag, _)| *tag == name);
    let label = || String::from_utf8_lossy(&name).into_owned();
    let program = match (found.next(), found.next()) {
        (None, _) => return Ok(None),
        (Some((_, _, program)), None) => program,
        _ => return Err(format!("duplicate routine {}", label())),
    };
    let mut clips = program
        .sections
        .iter()
        .flat_map(|s| &s.commands)
        .filter(|c| c.opcode() == 5);
    let (Some(command), None) = (clips.next(), clips.next()) else {
        return Err(format!("routine {} does not play one clip", label()));
    };
    let family: [u8; 3] = command
        .data
        .get(4..7)
        .and_then(|b| b.try_into().ok())
        .ok_or("truncated clip reference")?;
    let data = original_action::play_clip(command, family)?;
    Ok(Some((family, Command::from_data(&data))))
}

/// The hand that acts first in a bank's draw (`in N`) and stow (`outN`)
/// routines: the second data word of an op 0x84 is 1 for a stow, the third
/// the hand (0 right, 1 left).
fn first_hands(programs: &Programs) -> Result<[u8; 2]> {
    let mut first = [None; 2];
    for (_, tag, program) in programs {
        let side = match tag {
            [b'i', b'n', b' ', _] => 0,
            [b'o', b'u', b't', _] => 1,
            _ => continue,
        };
        let hands: Vec<u8> = program
            .sections
            .iter()
            .flat_map(|s| &s.commands)
            .filter(|c| c.opcode() == 0x84)
            .map(|c| match c.data {
                [_, _, _, _, stow, 0, hand @ (0 | 1), 0] if usize::from(*stow) == side => Ok(*hand),
                _ => Err("unknown draw routine command".to_owned()),
            })
            .collect::<Result<_>>()?;
        let order = match hands[..] {
            [a, b] if a != b => a,
            _ => return Err("a draw routine does not run one step per hand".into()),
        };
        if first[side].replace(order).is_some_and(|o| o != order) {
            return Err("draw routines disagree on the order of the hands".into());
        }
    }
    match first {
        [Some(draw), Some(stow)] => Ok([draw, stow]),
        _ => Err("no draw routine".into()),
    }
}

/// A unique clip by exact tag.
fn unique(clips: &[Motion], tag: [u8; 4]) -> Result<Option<&Motion>> {
    let mut found = clips.iter().filter(|c| c.tag == tag);
    match (found.next(), found.next()) {
        (clip, None) => Ok(clip),
        _ => Err(format!("duplicate clip {}", String::from_utf8_lossy(&tag))),
    }
}

/// The joint of each semantic point of a race's skeleton ([`NO_JOINT`] for
/// one that is more than a joint).
fn joints(root: &Path, race: LookRace, bones: usize) -> Result<Vec<u16>> {
    let path = crate::pc_geometry::Tables::open(root)?.movement_path(race, 0)?;
    let bytes = rig_probe::read_installed(root, &path)?;
    let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
    let skeleton = records
        .iter()
        .find(|r| r.declared & 0x7f == 0x29)
        .ok_or("no skeleton")?;
    let table =
        formats::skeleton::parse_semantic_table(&bytes, skeleton).map_err(|e| e.to_string())?;
    let joints: Vec<u16> = table
        .points
        .iter()
        .map(|p| {
            let plain = p.rotation == [0.; 3] && p.offset == [0.; 3];
            if plain && p.bone != 0 && usize::from(p.bone) < bones {
                p.bone
            } else {
                NO_JOINT
            }
        })
        .collect();
    let hands = [point::RIGHT_WEAPON_HAND, point::LEFT_WEAPON_HAND];
    if hands
        .iter()
        .any(|h| joints.get(*h).is_none_or(|b| *b == NO_JOINT))
    {
        return Err("no weapon joint in a hand".into());
    }
    Ok(joints)
}

struct Reader<'a> {
    root: &'a Path,
    race: LookRace,
    files: FileTables,
}
impl Reader<'_> {
    fn file(&self, id: u16) -> Result<Vec<u8>> {
        let file = self
            .files
            .resolve(id.into())
            .ok_or("the install lacks its file")?;
        rig_probe::read_installed(self.root, &file.relative_path())
    }
    /// One hand's bank of a motion class, clips checked against `bones`.
    fn hand(
        &self,
        table: &MotionBank,
        class: u8,
        main: bool,
        bones: usize,
    ) -> Result<(Bank, [u8; 2])> {
        let [body, companion, _] = table
            .resources(self.race, class.into())
            .map_err(|e| e.to_string())?;
        let bytes = self.file(body)?;
        let clips = formats::motion::collect(&bytes).map_err(|e| e.to_string())?;
        let records = formats::rom::walk_chunks(&bytes).map_err(|e| e.to_string())?;
        let programs =
            formats::effect::collect_type7_programs(&bytes, &records).map_err(|e| e.to_string())?;
        let mut kept = BTreeMap::new();
        let mut keep = |family: [u8; 3]| -> Result<()> {
            for part in *b"01" {
                let tag = [family[0], family[1], family[2], part];
                let clip = unique(&clips, tag)?
                    .ok_or_else(|| format!("missing clip {}", String::from_utf8_lossy(&tag)))?;
                insert(&mut kept, clip)?;
            }
            Ok(())
        };
        let (mut swings, mut swing_commands) = (Vec::new(), Vec::new());
        for n in b'0'..=b'9' {
            let routine = [if main { b'a' } else { b'b' }, b't', b'i', n];
            if let Some((family, command)) = clip_of(&programs, routine)? {
                if swings.len() < MAX_SWINGS && !swings.contains(&family) {
                    keep(family)?;
                    swings.push(family);
                    swing_commands.push(command);
                }
            }
        }
        if swings.is_empty() {
            return Err("no swing routine".into());
        }
        let hand = if main { b'1' } else { b'2' };
        let (mut draws, mut draw_commands) = (Vec::new(), Vec::new());
        for n in 0..=9 {
            let draw = clip_of(&programs, [b'i', b'n', hand, b'0' + n])?;
            let stow = clip_of(&programs, [b'o', b't', hand, b'0' + n])?;
            if let (Some((d, dc)), Some((s, sc))) = (draw, stow) {
                keep(d)?;
                keep(s)?;
                draws.push((n, d, s));
                draw_commands.push([dc, sc]);
            }
        }
        if draws.is_empty() {
            return Err("no draw routine".into());
        }
        let mut overlays = BTreeMap::new();
        if main {
            keep(*b"btl")?;
            for tag in MOVE_TAGS.into_iter().chain(ABILITY_TAGS) {
                if let Some(clip) = unique(&clips, tag)? {
                    insert(&mut kept, clip)?;
                }
            }
            let companion = self.file(companion)?;
            let companion = formats::motion::collect(&companion).map_err(|e| e.to_string())?;
            for tag in original_states::BANK_OVERLAY_TAGS {
                match unique(&companion, tag)? {
                    Some(clip) => insert(&mut overlays, clip)?,
                    None if tag == *b"pyi6" => (),
                    None => return Err("missing reaction pose".into()),
                }
            }
        }
        for clip in kept.values().chain(overlays.values()) {
            crate::original_armory::valid_clip(clip, bones)?;
        }
        let first = if main {
            first_hands(&programs)?
        } else {
            [0; 2]
        };
        let bank = Bank {
            class,
            clips: kept.into_values().collect(),
            draws,
            swings,
            draw_commands,
            swing_commands,
            off_swings: Vec::new(),
            off_swing_commands: Vec::new(),
            overlays: overlays.into_values().collect(),
            seconds: Vec::new(),
        };
        Ok((bank, first))
    }
}

impl Dual {
    pub fn is_empty(&self) -> bool {
        self.mains.is_empty() || self.subs.is_empty()
    }
    /// Both hands' banks of the motion classes `classes` (those a Sub weapon
    /// names) from the install. A bank the install lacks, or that is of
    /// another shape, is left out with a printed line: such a pair's Sub
    /// weapon is then not drawn while it fights.
    pub fn load(root: &Path, race: LookRace, bones: usize, classes: &[u8]) -> Self {
        let mut result = Self::default();
        let skipped = |what: &str, reason: &str| {
            println!("skipped: {race:?} dual wield {what}: {reason}");
        };
        let (dll, files) = match (
            original_body::read_client(root),
            FileTables::open(root).map_err(|e| e.to_string()),
        ) {
            (Ok((dll, _)), Ok(files)) => (dll, files),
            (Err(e), _) | (_, Err(e)) => {
                skipped("motion", &e);
                return result;
            }
        };
        result.joints = match joints(root, race, bones) {
            Ok(joints) => joints,
            Err(e) => {
                skipped("motion", &e);
                return result;
            }
        };
        let reader = Reader { root, race, files };
        for (category, main) in [
            (MotionCategory::DualMain, true),
            (MotionCategory::DualSub, false),
        ] {
            let name = if main { "right hand" } else { "left hand" };
            let table = match pc_tables::motion_bank(&dll, category) {
                Ok(table) => table,
                Err(e) => {
                    skipped(name, &e.to_string());
                    continue;
                }
            };
            let mut hands: Vec<Hand> = Vec::new();
            for &class in classes {
                let read = reader.hand(&table, class, main, bones);
                let read = read.and_then(|(bank, first)| {
                    if main && !hands.is_empty() && first != result.first {
                        return Err("another order of the hands".into());
                    }
                    Ok((bank, first))
                });
                match read {
                    Ok((bank, first)) => {
                        if main {
                            result.first = first;
                        }
                        let same = hands.iter_mut().find(|h: &&mut Hand| {
                            h.bank
                                == Bank {
                                    class: h.bank.class,
                                    ..bank.clone()
                                }
                        });
                        match same {
                            Some(hand) => hand.classes.push(class),
                            None => hands.push(Hand {
                                classes: vec![class],
                                bank,
                            }),
                        }
                    }
                    Err(e) => skipped(&format!("{name}, class {class}"), &e),
                }
            }
            *(if main {
                &mut result.mains
            } else {
                &mut result.subs
            }) = hands;
        }
        if result.is_empty() {
            return Self::default();
        }
        result
    }
    /// The grips of a Main and a Sub weapon by their `info` bytes 6.
    pub fn grips(&self, main: u8, sub: u8) -> Option<[(u16, u16); 2]> {
        let joint = |index: usize| self.joints.get(index).copied().filter(|b| *b != NO_JOINT);
        Some([
            (joint(main.into())?, joint(point::RIGHT_WEAPON_HAND)?),
            (joint(sub.into())?, joint(point::LEFT_WEAPON_HAND)?),
        ])
    }
    /// The bank a body plays with a Main weapon of motion class and draw
    /// variant `main` and a Sub weapon of `sub`; `None` without both hands'
    /// banks. A variant a bank has no routine for takes its first.
    pub fn compose(&self, main: (u8, u8), sub: (u8, u8)) -> Option<Bank> {
        let right = bank_of(&self.mains, main.0)?;
        let left = bank_of(&self.subs, sub.0)?;
        let draw = |bank: &Bank, variant: u8| {
            let index = bank
                .draws
                .iter()
                .position(|(v, _, _)| *v == variant)
                .unwrap_or(0);
            let (_, d, s) = *bank.draws.get(index)?;
            Some((d, s, *bank.draw_commands.get(index)?))
        };
        let (d1, s1, c1) = draw(right, main.1)?;
        let (d2, s2, c2) = draw(left, sub.1)?;
        let mut clips = BTreeMap::new();
        for clip in right.clips.iter().chain(&left.clips) {
            insert(&mut clips, clip).ok()?;
        }
        // Per draw and stow: which hand's step comes first, then the other's.
        let families = [[d1, d2], [s1, s2]];
        let commands = [[c1[0], c2[0]], [c1[1], c2[1]]];
        let pick = |side: usize, step: u8| usize::from(self.first[side] ^ step);
        let step = |n: u8| {
            let [a, b] = [pick(0, n), pick(1, n)];
            (
                families[0][a],
                families[1][b],
                [commands[0][a], commands[1][b]],
            )
        };
        let (draw, stow, timing) = step(0);
        Some(Bank {
            class: Armament::DUAL,
            clips: clips.into_values().collect(),
            draws: vec![(main.1, draw, stow)],
            draw_commands: vec![timing],
            seconds: vec![step(1)],
            swings: right.swings.clone(),
            swing_commands: right.swing_commands.clone(),
            off_swings: left.swings.clone(),
            off_swing_commands: left.swing_commands.clone(),
            overlays: right.overlays.clone(),
        })
    }
    /// The canonical order of the decoded form.
    pub fn valid(&self) -> bool {
        !self.is_empty()
            && self.first.iter().all(|hand| *hand < 2)
            && self.joints.len() == point::COUNT
            && [&self.mains, &self.subs].into_iter().all(|hands| {
                let mut seen = std::collections::BTreeSet::new();
                hands.iter().all(|h| {
                    h.classes.first() == Some(&h.bank.class)
                        && h.classes.windows(2).all(|p| p[0] < p[1])
                        && h.classes
                            .iter()
                            .all(|c| *c < Armament::DUAL && seen.insert(*c))
                        && !h.bank.swings.is_empty()
                        && !h.bank.draws.is_empty()
                }) && hands.windows(2).all(|p| p[0].bank.class < p[1].bank.class)
            })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::original_armory::tests::clip;

    fn bank(class: u8, main: bool, variants: &[u8]) -> Bank {
        let (swing, draw, stow) = if main {
            (*b"ar0", *b"dr", *b"sr")
        } else {
            (*b"al0", *b"dl", *b"sl")
        };
        let family = |f: [u8; 2], v: u8| [f[0], f[1], b'0' + v];
        let mut families = vec![swing];
        if main {
            families.push(*b"btl");
        }
        for v in variants {
            families.extend([family(draw, *v), family(stow, *v)]);
        }
        let mut tags: Vec<[u8; 4]> = families
            .iter()
            .flat_map(|f| b"01".map(|p| [f[0], f[1], f[2], p]))
            .collect();
        tags.sort();
        // The right hand's steps last 10 ticks, the left hand's 20.
        let ticks = if main { 10 } else { 20 };
        Bank {
            class,
            clips: tags.iter().map(clip).collect(),
            draws: variants
                .iter()
                .map(|v| (*v, family(draw, *v), family(stow, *v)))
                .collect(),
            draw_commands: vec![
                [Command::new(ticks, 1, 2), Command::new(ticks + 1, 3, 4)];
                variants.len()
            ],
            swings: vec![swing],
            swing_commands: vec![Command::new(60, 8, 16)],
            off_swings: Vec::new(),
            off_swing_commands: Vec::new(),
            overlays: if main {
                original_states::BANK_OVERLAY_TAGS
                    .iter()
                    .map(|t| original_states::tests::clip(*t, 2, 1.))
                    .collect()
            } else {
                Vec::new()
            },
            seconds: Vec::new(),
        }
    }
    /// Main class 4 and Sub classes 1 and 4, drawing right hand first and
    /// stowing left hand first.
    pub(crate) fn sample() -> Dual {
        let mut joints = vec![NO_JOINT; point::COUNT];
        joints[113] = 1;
        joints[121] = 2;
        joints[point::RIGHT_WEAPON_HAND] = 3;
        joints[point::LEFT_WEAPON_HAND] = 4;
        Dual {
            joints,
            first: [0, 1],
            mains: vec![Hand {
                classes: vec![4],
                bank: bank(4, true, &[0, 1]),
            }],
            subs: vec![Hand {
                classes: vec![1, 4],
                bank: bank(1, false, &[0]),
            }],
        }
    }

    #[test]
    fn a_pair_draws_hand_by_hand_and_swings_each_hand() {
        let mut dual = sample();
        assert!(dual.valid());
        let bank = dual.compose((4, 1), (4, 0)).unwrap();
        assert_eq!(bank.class, Armament::DUAL);
        assert_eq!(bank.swing(0).unwrap().1, *b"ar0");
        assert_eq!(bank.swing(Armament::OFF_HAND).unwrap().1, *b"al0");
        let steps = |bank: &Bank, draw| bank.draw_steps(1, draw);
        assert_eq!(steps(&bank, true), [(*b"dr1", 10.), (*b"dl0", 20.)]);
        assert_eq!(steps(&bank, false), [(*b"sl0", 21.), (*b"sr1", 11.)]);
        // Both steps together, blending in as the first and out as the last.
        assert_eq!(bank.draw_command(1, false), Some(Command::new(32, 3, 4)));
        // Tarutaru stow with the right hand first.
        dual.first = [0, 0];
        let bank = dual.compose((4, 1), (4, 0)).unwrap();
        assert_eq!(steps(&bank, false), [(*b"sr1", 11.), (*b"sl0", 21.)]);
        // A variant without a routine takes the bank's first; a class
        // without a bank makes no pair.
        assert_eq!(
            dual.compose((4, 7), (1, 9)).unwrap().draw_steps(7, true),
            [(*b"dr0", 10.), (*b"dl0", 20.)]
        );
        assert!(dual.compose((5, 0), (4, 0)).is_none());
        assert!(dual.compose((4, 0), (2, 0)).is_none());
        assert_eq!(dual.grips(113, 121), Some([(1, 3), (2, 4)]));
        assert_eq!(dual.grips(113, 122), None);
    }

    #[test]
    fn dual_banks_round_trip_and_refuse_damage() {
        let dual = sample();
        let bytes = crate::bundle::encode_dual(&dual);
        let (read, used) = crate::bundle::decode_dual(&bytes, 5).unwrap();
        assert_eq!((read, used), (dual, bytes.len()));
        assert!(crate::bundle::decode_dual(&bytes, 4).is_err());
        assert!(crate::bundle::decode_dual(&bytes[..bytes.len() - 1], 5).is_err());
        for broken in [
            |d: &mut Dual| d.first[1] = 2,
            |d: &mut Dual| d.joints.truncate(1),
            |d: &mut Dual| d.subs.clear(),
            |d: &mut Dual| d.subs[0].classes.reverse(),
            |d: &mut Dual| d.mains[0].classes[0] = 5,
        ] {
            let mut dual = sample();
            broken(&mut dual);
            let bytes = crate::bundle::encode_dual(&dual);
            assert!(crate::bundle::decode_dual(&bytes, 5).is_err());
        }
    }

    /// Owned data: every body has both hands' banks for a sword in each hand,
    /// with a stance, a swing per hand, a draw and a stow.
    #[test]
    fn owned_bodies_have_both_hands_banks() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = Path::new(&root);
        let tables = crate::pc_geometry::Tables::open(root).unwrap();
        for race in LookRace::ALL {
            let info = |slot| {
                let (_, _, bytes) = tables.slot_file(root, race, slot, 181).unwrap();
                let info = formats::equipment_info::collect(&bytes).unwrap();
                info.unwrap().raw
            };
            let main = info(pc_tables::ModelSlot::Main);
            let sub = info(pc_tables::ModelSlot::Sub);
            let mut classes = vec![main[3], sub[3]];
            classes.sort();
            classes.dedup();
            let dual = Dual::load(root, race, 256, &classes);
            assert!(dual.valid(), "{race:?}");
            assert_eq!(dual.first[0], 0, "{race:?}");
            assert!(dual.grips(main[6], sub[6]).is_some(), "{race:?}");
            let bank = dual.compose((main[3], main[4]), (sub[3], sub[4])).unwrap();
            assert!(bank.parts(*b"btl").is_some(), "{race:?}");
            assert!(!bank.off_swings().is_empty(), "{race:?}");
            for draw in [true, false] {
                assert_eq!(bank.draw_steps(main[4], draw).len(), 2, "{race:?}");
            }
        }
    }
}
