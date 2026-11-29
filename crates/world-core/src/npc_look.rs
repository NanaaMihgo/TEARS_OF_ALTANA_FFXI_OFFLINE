//! The engine's NPC look table (Gate E2): body, creation face and hair, and
//! outfit of every humanoid zone entity the engine draws, the single source
//! for area population NPCs and event cutscene actors alike (keyed by the
//! entity id `0x01000000 | zone << 12 | index`).
//!
//! ENGINE-AUTHORED. The client data carries no NPC look (the server sends
//! it); the engine is its own server, so `content/npc/looks.tsv` is its own
//! NPC database. Each row records a confidence and its evidence: owned data
//! where it fixes the body (the race group of the op 0x66 motion ids the
//! scripts give the actor, or the skeleton its op 0x5B motion file fits),
//! else name, role and general knowledge of the character used as a visual
//! reference. Outfits are presets of the engine's own item ids, drawn
//! through the item → model table ([`crate::item_models`]).
use crate::appearance::{BodyKey, Hair, Look, Size};
use crate::inventory::Item;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/npc/looks.tsv");

/// Confidence of a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confidence {
    Low,
    Medium,
    High,
}

/// What an NPC looks like.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Appearance {
    /// A player-race body with a creation look and an outfit (drawn-slot
    /// order: head, body, hands, legs, feet, main, sub, ranged).
    Body {
        body: BodyKey,
        look: Look,
        outfit: [Option<Item>; 8],
    },
    /// A non-humanoid the engine has no rig for: it keeps its current body.
    Generic(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Zone number (0 for an engine-authored actor id).
    pub zone: u16,
    pub index: u16,
    id: u32,
    pub name: &'static str,
    pub appearance: Appearance,
    /// The outfit preset name ("own" for the body's own clothes).
    pub preset: &'static str,
    pub confidence: Confidence,
    pub evidence: &'static str,
}

impl Entry {
    /// The entity id (`0x01000000 | zone << 12 | index`, or the engine's
    /// own authored actor id in the `0x7f` block).
    pub fn entity(&self) -> u32 {
        self.id
    }
    /// The body drawn (`None`: a non-humanoid kept on its current body).
    pub fn appearance_body(&self) -> Option<BodyKey> {
        match self.appearance {
            Appearance::Body { body, .. } => Some(body),
            Appearance::Generic(_) => None,
        }
    }
}

/// Outfit presets (engine item ids in drawn-slot order; `None` keeps the
/// body's own piece). Each id is a row of the item → model table.
pub fn preset(name: &str) -> Option<[Option<u32>; 8]> {
    let s = |v: [u32; 8]| v.map(|i| (i != 0).then_some(i));
    Some(match name {
        "own" => [None; 8],
        // Mythril plate (Sallet, Breastplate, Gauntlets, Cuisses,
        // Leggings), Knight's Sword, Hoplon.
        "royal-knight" => s([12417, 12545, 12673, 12801, 12929, 16567, 12311, 0]),
        // The same without the helmet (the face shows).
        "royal-knight-bare" => s([0, 12545, 12673, 12801, 12929, 16567, 0, 0]),
        // A commander: the Chaos plate with a Knight's Sword, bare head.
        "royal-knight-captain" => s([0, 40112, 40113, 40114, 40115, 16567, 0, 0]),
        // Temple Knights: the Gallant set, Gallant Sword and Aspis.
        "temple-knight" => s([40043, 40044, 40045, 40046, 40047, 40042, 12299, 0]),
        "temple-knight-bare" => s([0, 40044, 40045, 40046, 40047, 40042, 0, 0]),
        // Fine clothes (Choral set) and a sword.
        "noble" => s([0, 12647, 13970, 14223, 14098, 16567, 0, 0]),
        "citizen-robe" => s([0, 12601, 12729, 12857, 12985, 0, 0, 0]),
        "citizen-leather" => s([0, 12568, 12696, 12824, 12952, 0, 0, 0]),
        "citizen-wool" => s([0, 12595, 12723, 12851, 12979, 0, 0, 0]),
        "merchant-silk" => s([0, 12604, 12732, 12860, 12988, 0, 0, 0]),
        // Bastok workers: the Beetle harness set.
        "miner" => s([0, 12583, 12711, 12835, 12967, 0, 0, 0]),
        // Iron Musketeers: Bascinet, Brass Harness, Iron Mittens, Iron
        // Subligar, Leggings, Spear.
        "bastok-guard" => s([12427, 12577, 12706, 12836, 12962, 16835, 0, 0]),
        // Windurst mages: the Wool robe set and an Ash Staff.
        "mage-windurst" => s([12474, 12602, 12730, 12858, 12986, 17088, 0, 0]),
        // A minister: the Wizard's set and an Elm Staff.
        "minister" => s([40019, 40020, 40021, 40022, 40023, 17090, 0, 0]),
        "healer" => s([40013, 40014, 40015, 40016, 40017, 0, 0, 0]),
        // Mithran guards: the Hunter's set and a Dagger.
        "mithra-guard" => s([0, 40118, 40119, 40120, 40121, 16450, 0, 0]),
        "thief" => s([0, 40032, 40033, 40034, 40035, 40030, 0, 0]),
        // Star Onion Brigade: Wool Cap, Battle Jupon, Battle Hose.
        "brigade" => s([12467, 12596, 0, 12852, 12984, 0, 0, 0]),
        // Gate F1 job outfits for humanoid opponents (artifact sets the
        // item → model table draws, with a weapon of the job).
        // Monk: Temple set, bare head, Temple Cesti.
        "monk" => s([0, 40008, 40009, 40010, 40011, 40006, 0, 0]),
        // Ninja: Ninja set and a katana.
        "ninja" => s([13869, 13782, 13973, 14226, 14101, 40100, 0, 0]),
        // Samurai: Myochin set and a great katana.
        "samurai" => s([40123, 40124, 40125, 40126, 40127, 40105, 0, 0]),
        // Dark armour: the Chaos set with its helmet and a scythe.
        "dark-knight" => s([40111, 40112, 40113, 40114, 40115, 40110, 0, 0]),
        // The same armour with the face showing and a sword.
        "dark-knight-bare" => s([0, 40112, 40113, 40114, 40115, 16567, 0, 0]),
        _ => return None,
    })
}

fn body(key: &str) -> Option<BodyKey> {
    Some(match key {
        "hume-male" => BodyKey::HumeMale,
        "hume-female" => BodyKey::HumeFemale,
        "elvaan-male" => BodyKey::ElvaanMale,
        "elvaan-female" => BodyKey::ElvaanFemale,
        "tarutaru-male" => BodyKey::TarutaruMale,
        "tarutaru-female" => BodyKey::TarutaruFemale,
        "mithra" => BodyKey::Mithra,
        "galka" => BodyKey::Galka,
        _ => return None,
    })
}

fn parse(text: &'static str) -> Result<Vec<Entry>, String> {
    let mut out: Vec<Entry> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let bad = |what: &str| format!("npc looks line {}: {what}", n + 1);
        let f: Vec<&'static str> = line.split('\t').collect();
        let [zone, index, name, body_key, face, hair, outfit, confidence, evidence] = f[..] else {
            return Err(bad("nine tab-separated columns"));
        };
        // "authored": the index column is an engine-authored actor id.
        let (zone, index, id) = if zone == "authored" {
            let id = u32::from_str_radix(index.trim_start_matches("0x"), 16)
                .ok()
                .filter(|i| i >> 24 == 0x7f)
                .ok_or_else(|| bad("authored actor id"))?;
            (0, (id & 0xFFF) as u16, id)
        } else {
            let zone: u16 = zone.parse().map_err(|_| bad("zone"))?;
            let index = u16::from_str_radix(index, 16)
                .ok()
                .filter(|i| *i < 0x1000)
                .ok_or_else(|| bad("index"))?;
            (
                zone,
                index,
                0x0100_0000 | u32::from(zone) << 12 | u32::from(index),
            )
        };
        let face = match face {
            "auto" => (index % 8) as u8,
            v => v.parse().map_err(|_| bad("face"))?,
        };
        let hair = match hair {
            "a" => Hair::A,
            "b" => Hair::B,
            "auto" if index & 8 == 0 => Hair::A,
            "auto" => Hair::B,
            _ => return Err(bad("hair")),
        };
        let items = preset(outfit).ok_or_else(|| bad("outfit preset"))?;
        let appearance = match body_key.strip_prefix("generic:") {
            Some(reason) => Appearance::Generic(reason),
            None => {
                let mut outfit = [None; 8];
                for (slot, id) in items.iter().enumerate() {
                    if let Some(id) = id {
                        outfit[slot] = Some(Item::decode(*id).map_err(|_| bad("item id"))?);
                    }
                }
                Appearance::Body {
                    body: body(body_key).ok_or_else(|| bad("body"))?,
                    look: Look::new(face, hair, Size::Medium).map_err(|e| bad(&e))?,
                    outfit,
                }
            }
        };
        let confidence = match confidence {
            "high" => Confidence::High,
            "medium" => Confidence::Medium,
            "low" => Confidence::Low,
            _ => return Err(bad("confidence")),
        };
        if evidence.trim().is_empty() {
            return Err(bad("evidence"));
        }
        let entry = Entry {
            zone,
            index,
            id,
            name,
            appearance,
            preset: outfit,
            confidence,
            evidence,
        };
        if out.iter().any(|e| e.entity() == entry.entity()) {
            return Err(bad("duplicate entity"));
        }
        out.push(entry);
    }
    Ok(out)
}

/// Every row.
pub fn entries() -> &'static [Entry] {
    static ROWS: OnceLock<Vec<Entry>> = OnceLock::new();
    ROWS.get_or_init(|| parse(SOURCE).expect("the authored NPC look table parses"))
}

/// The look of an entity, if the table has one.
pub fn look(entity: u32) -> Option<&'static Entry> {
    entries().iter().find(|e| e.entity() == entity)
}

/// Digest of the table (for caches and reports).
pub fn identity() -> u64 {
    // The text before its licence comments changed (crate::licence_text).
    crate::area::fingerprint(&crate::licence_text::as_identified(SOURCE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses_and_every_outfit_item_has_a_model_row() {
        let rows = entries();
        assert!(rows.len() > 100);
        for e in rows {
            if let Appearance::Body { body, outfit, .. } = e.appearance {
                for (slot, item) in outfit.iter().enumerate() {
                    if let Some(item) = item {
                        let s = crate::item_models::DRAWN[slot];
                        assert!(
                            matches!(
                                crate::item_models::visual(*item, s, body),
                                crate::item_models::Visual::Model(_)
                            ),
                            "{} {item:?} in slot {s:?}",
                            e.name
                        );
                    }
                }
            }
        }
        let curilla = look(0x010E_60D5).unwrap();
        assert_eq!(curilla.name, "Curilla");
        assert!(matches!(
            curilla.appearance,
            Appearance::Body {
                body: BodyKey::ElvaanFemale,
                ..
            }
        ));
        assert!(matches!(
            look(0x010F_10AB).unwrap().appearance,
            Appearance::Generic(_)
        ));
        assert!(look(0x010E_6FFF).is_none());
        assert!(look(0x7F00_0001).is_some(), "authored mission givers");
    }

    /// re677: 152/44's op 0x73 performer is the zone's DIRECTOR stage
    /// entity. The owned data holds no look for it, so it keeps a generic
    /// row (not drawn) rather than an invented body.
    #[test]
    fn the_altar_room_director_is_a_stage_entity_with_no_body() {
        let director = look(0x0109_8013).unwrap();
        assert_eq!(director.name, "DIRECTOR");
        assert!(matches!(director.appearance, Appearance::Generic(_)));
        assert_eq!(director.appearance_body(), None);
    }

    #[test]
    fn malformed_rows_are_refused() {
        assert!(parse("230\t001\tX\telvaan-male\tauto\tauto\town\thigh\tname").is_ok());
        assert!(parse("230\t001\tX\tdragon\tauto\tauto\town\thigh\tname").is_err());
        assert!(parse("230\t001\tX\telvaan-male\t9\tauto\town\thigh\tname").is_err());
        assert!(parse("230\t001\tX\telvaan-male\tauto\tauto\tnone\thigh\tname").is_err());
        assert!(parse("230\t001\tX\telvaan-male\tauto\tauto\town\thigh\t").is_err());
        assert!(parse(
            "230\t001\tX\telvaan-male\tauto\tauto\town\thigh\tname\n230\t001\tY\tgalka\tauto\tauto\town\tlow\tname"
        )
        .is_err());
    }
}
