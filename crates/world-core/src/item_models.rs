//! The engine's authored item → model table (Gates S4a and S4c).
//!
//! The engine is its own server: which original model an item shows is the
//! engine's own database mapping, keyed by its item IDs (user decision
//! 2026-11-07). The reviewed content file `content/wardrobe/item-models.tsv`
//! was built from the owned-model candidate study (client-side assets and
//! public appearance lists used as visual references) by
//! `scripts/build-item-model-table.py`; see its header for the rules.
//!
//! Every wardrobe requirement row ([`crate::wardrobe::required_slots`]) has
//! exactly one `all` row here. Accessory and ammunition slots are recorded
//! as never drawn ([`Basis::Accessory`]); visible slots without a list or
//! viewer lead carry an engine-authored assignment chosen by rendering
//! candidate ordinals of the owned files ([`Basis::EngineAuthored`], with a
//! recorded confidence and evidence; Gate S4c). [`Visual::Fallback`] (the
//! current presentation is kept) remains legal for future items.
//! A body row overrides `all` for that body. Model ordinals are those of the
//! slot's original gear table for the body's family; this module never
//! resolves files.
use crate::{appearance::BodyKey, inventory::Item, loadout::Slot};
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/wardrobe/item-models.tsv");

/// What an item shows in one equipment slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visual {
    /// This original model ordinal of the slot.
    Model(u16),
    /// Nothing is drawn for the item in this slot.
    Invisible,
    /// No candidate: the current presentation is kept.
    Fallback,
}

/// Where a row's model comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Basis {
    List,
    ListViewer,
    Viewer,
    ListEmpty,
    Review,
    Artifact,
    Authored,
    Paired,
    /// An accessory or ammunition slot: the original PC gear tables draw
    /// no such slot (`invisible:accessory-slot`).
    Accessory,
    /// Engine-authored (Gate S4c): `engine-authored:<confidence>:<evidence>`.
    EngineAuthored(Confidence),
    NoCandidate,
}

/// Confidence of an engine-authored assignment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Confidence {
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub item: Item,
    pub slot: Slot,
    /// `None` for every body.
    pub body: Option<BodyKey>,
    pub visual: Visual,
    pub basis: Basis,
}

/// Slots whose models are drawn on the body.
pub const DRAWN: [Slot; 8] = [
    Slot::Head,
    Slot::Body,
    Slot::Hands,
    Slot::Legs,
    Slot::Feet,
    Slot::Main,
    Slot::Sub,
    Slot::Range,
];

/// The five armor slots, in the original gear tables' order (1–5).
pub const ARMOR: [Slot; 5] = [Slot::Head, Slot::Body, Slot::Hands, Slot::Legs, Slot::Feet];

fn slot(name: &str) -> Option<Slot> {
    Some(match name {
        "main" => Slot::Main,
        "sub" => Slot::Sub,
        "ranged" => Slot::Range,
        "ammo" => Slot::Ammo,
        "head" => Slot::Head,
        "body" => Slot::Body,
        "hands" => Slot::Hands,
        "legs" => Slot::Legs,
        "feet" => Slot::Feet,
        "neck" => Slot::Neck,
        "waist" => Slot::Waist,
        "ear-left" => Slot::EarLeft,
        "ear-right" => Slot::EarRight,
        "ring-left" => Slot::RingLeft,
        "ring-right" => Slot::RingRight,
        "back" => Slot::Back,
        _ => return None,
    })
}

/// Content key of a body.
pub fn body_key(body: BodyKey) -> &'static str {
    match body {
        BodyKey::HumeMale => "hume-male",
        BodyKey::HumeFemale => "hume-female",
        BodyKey::ElvaanMale => "elvaan-male",
        BodyKey::ElvaanFemale => "elvaan-female",
        BodyKey::TarutaruMale => "tarutaru-male",
        BodyKey::TarutaruFemale => "tarutaru-female",
        BodyKey::Mithra => "mithra",
        BodyKey::Galka => "galka",
    }
}

/// Original model slot number (1–8) of a drawn equipment slot.
pub fn model_slot(slot: Slot) -> Option<u8> {
    Some(match slot {
        Slot::Head => 1,
        Slot::Body => 2,
        Slot::Hands => 3,
        Slot::Legs => 4,
        Slot::Feet => 5,
        Slot::Main => 6,
        Slot::Sub => 7,
        Slot::Range => 8,
        _ => return None,
    })
}

fn parse(text: &str) -> Result<Vec<Row>, String> {
    let mut rows: Vec<Row> = Vec::new();
    for (n, line) in text.lines().enumerate() {
        if line.starts_with('#') {
            continue;
        }
        let bad = |what: &str| format!("item-models.tsv line {}: {what}", n + 1);
        let cells: Vec<_> = line.split('\t').collect();
        let [id, label, slot_name, bodies, model, basis] = cells[..] else {
            return Err(bad("expected six cells"));
        };
        let item = id
            .parse::<u32>()
            .map_err(|_| bad("item id"))
            .and_then(|id| Item::decode(id).map_err(|_| bad("unknown item")))?;
        if item.label() != label && crate::artifact_gear::former_label(item) != label {
            return Err(bad("label differs from the item catalog"));
        }
        let slot = slot(slot_name).ok_or_else(|| bad("slot"))?;
        let body = match bodies {
            "all" => None,
            key => Some(
                BodyKey::ALL
                    .into_iter()
                    .find(|b| body_key(*b) == key)
                    .ok_or_else(|| bad("body"))?,
            ),
        };
        let visual = match model {
            "none" => Visual::Invisible,
            "fallback" => Visual::Fallback,
            m => Visual::Model(m.parse().map_err(|_| bad("model"))?),
        };
        let mut parts = basis.split(':');
        let basis = match parts.next().unwrap_or("") {
            "invisible" if basis == "invisible:accessory-slot" => Basis::Accessory,
            "engine-authored" => {
                let confidence = match parts.next() {
                    Some("high") => Confidence::High,
                    Some("medium") => Confidence::Medium,
                    Some("low") => Confidence::Low,
                    _ => return Err(bad("confidence")),
                };
                if parts.next().is_none_or(str::is_empty) {
                    return Err(bad("evidence"));
                }
                Basis::EngineAuthored(confidence)
            }
            "list" => Basis::List,
            "list+viewer" => Basis::ListViewer,
            "viewer" => Basis::Viewer,
            "list-empty" => Basis::ListEmpty,
            "review" if basis.len() > "review:".len() => Basis::Review,
            "artifact" => Basis::Artifact,
            "authored" => Basis::Authored,
            "paired" => Basis::Paired,
            "no-candidate" => Basis::NoCandidate,
            _ => return Err(bad("basis")),
        };
        let consistent = match basis {
            Basis::NoCandidate => visual == Visual::Fallback,
            Basis::ListEmpty => visual == Visual::Invisible,
            Basis::Authored => visual != Visual::Fallback,
            Basis::Accessory => visual == Visual::Invisible && model_slot(slot).is_none(),
            _ => matches!(visual, Visual::Model(_)),
        };
        let body_row = matches!(basis, Basis::Review | Basis::EngineAuthored(_));
        if !consistent
            || (basis == Basis::Review && body.is_none())
            || (body.is_some() && !body_row)
            || (basis == Basis::Paired && slot != Slot::Sub)
            || (matches!(visual, Visual::Model(_)) && model_slot(slot).is_none())
        {
            return Err(bad("inconsistent row"));
        }
        if rows
            .iter()
            .any(|r| r.item == item && r.slot == slot && r.body == body)
        {
            return Err(bad("duplicate row"));
        }
        if body.is_some()
            && !rows
                .iter()
                .any(|r| r.item == item && r.slot == slot && r.body.is_none())
        {
            return Err(bad("body row before its all-bodies row"));
        }
        rows.push(Row {
            item,
            slot,
            body,
            visual,
            basis,
        });
    }
    if rows.is_empty() {
        return Err("Empty item-models table".into());
    }
    Ok(rows)
}

/// The parsed table (content errors are reported once, not unwound).
pub fn rows() -> Result<&'static [Row], String> {
    static ROWS: OnceLock<Result<Vec<Row>, String>> = OnceLock::new();
    ROWS.get_or_init(|| parse(SOURCE))
        .as_ref()
        .map(Vec::as_slice)
        .map_err(Clone::clone)
}

/// Digest of the table content (cache rules identity).
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}

/// What `item` shows in `slot` on `body`: the body's own row, else the
/// all-bodies row; an item with no row in this slot keeps the fallback.
pub fn visual(item: Item, slot: Slot, body: BodyKey) -> Visual {
    // re801: the Geomancer/Rune Fencer gear's models are LandSandBoat's MId
    // (`expansion_gear`), outside this table so its identity (and every
    // baked wardrobe's) does not move.
    if let Some(row) = crate::expansion_gear::row(item) {
        return if row.slots & (1 << slot as u8) != 0 {
            Visual::Model(row.model)
        } else {
            Visual::Fallback
        };
    }
    // re847: so does the story reward gear kept beside the save
    // (`kept_gear`): its drawn slot shows LandSandBoat's MId, an accessory
    // nothing.
    if let Some(row) = crate::kept_gear::row(item) {
        return if row.slots & (1 << slot as u8) == 0 {
            Visual::Fallback
        } else if model_slot(slot).is_some() {
            Visual::Model(row.model)
        } else {
            Visual::Invisible
        };
    }
    // The artifact weapons show the original's model; this table, whose
    // identity stays, has the looks made up for the authored ones.
    if let Some(model) = crate::artifact_gear::model(item, slot) {
        return Visual::Model(model);
    }
    let Ok(rows) = rows() else {
        return Visual::Fallback;
    };
    let mut found = Visual::Fallback;
    for row in rows.iter().filter(|r| r.item == item && r.slot == slot) {
        match row.body {
            Some(b) if b == body => return row.visual,
            Some(_) => {}
            None => found = row.visual,
        }
    }
    found
}

/// The sub-hand model of a hand-to-hand main item on `body` (drawn on
/// both hands); `None` for every other item.
pub fn paired(item: Item, body: BodyKey) -> Option<u16> {
    // The kept gear (the pieces monsters drop among it) is outside this
    // table: its hand-to-hand weapons show their one model on both hands.
    if let Some(row) = crate::kept_gear::row(item) {
        return (row.model != 0 && crate::midgame::is_hand_to_hand(item)).then_some(row.model);
    }
    if let Some(model) = crate::artifact_gear::model(item, Slot::Main) {
        return crate::midgame::is_hand_to_hand(item).then_some(model);
    }
    rows()
        .ok()?
        .iter()
        .any(|r| r.item == item && r.slot == Slot::Sub && r.basis == Basis::Paired)
        .then_some(())?;
    match visual(item, Slot::Sub, body) {
        Visual::Model(m) => Some(m),
        _ => None,
    }
}

/// Every model ordinal of one drawn slot the table names for a body
/// (sorted, unique).
pub fn models(body: BodyKey, slot: Slot) -> Vec<u16> {
    let mut out: Vec<u16> = rows()
        .unwrap_or_default()
        .iter()
        .filter(|r| r.slot == slot && r.body.is_none_or(|b| b == body))
        .filter_map(|r| match r.visual {
            Visual::Model(m) => Some(m),
            _ => None,
        })
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_wardrobe_requirement_has_exactly_one_all_bodies_row() {
        let rows = rows().unwrap();
        let required = crate::wardrobe::required_slots().unwrap();
        for (item, slot) in &required {
            let all: Vec<_> = rows
                .iter()
                .filter(|r| r.item == *item && r.slot == *slot && r.body.is_none())
                .collect();
            assert_eq!(all.len(), 1, "{item:?} {slot:?}");
        }
        // Rows only for legal slots, except the paired sub-hand rows of
        // hand-to-hand main items.
        let paired = |item: Item| {
            rows.iter()
                .any(|r| r.item == item && r.slot == Slot::Sub && r.basis == Basis::Paired)
        };
        for row in rows {
            if row.basis == Basis::Paired || (row.slot == Slot::Sub && paired(row.item)) {
                assert!(required.contains(&(row.item, Slot::Main)), "{row:?}");
                // (An artifact weapon shows the original's model instead.)
                let model = crate::artifact_gear::model(row.item, Slot::Main);
                assert!(matches!(
                    visual(row.item, Slot::Main, BodyKey::Galka),
                    Visual::Model(m) if Visual::Model(m) == row.visual || Some(m) == model
                ));
            } else {
                assert!(required.contains(&(row.item, row.slot)), "{row:?}");
            }
        }
    }

    #[test]
    fn table_counts_conflicts_and_policies_are_the_reviewed_ones() {
        let rows = rows().unwrap();
        let count = |b: Basis| rows.iter().filter(|r| r.basis == b).count();
        assert_eq!(count(Basis::Artifact), 36);
        assert_eq!(count(Basis::ListEmpty), 4);
        assert_eq!(count(Basis::Authored), 5);
        // Gate S4c: no requirement row keeps the fallback; accessories and
        // ammunition are recorded as never drawn.
        assert_eq!(count(Basis::NoCandidate), 0);
        assert_eq!(count(Basis::Accessory), 77);
        let authored = |c| count(Basis::EngineAuthored(c));
        assert_eq!(
            authored(Confidence::High) + authored(Confidence::Medium) + authored(Confidence::Low),
            140
        );
        // Accessories and ammunition are never drawn.
        for row in rows {
            if model_slot(row.slot).is_none() {
                assert!(
                    matches!(row.visual, Visual::Fallback | Visual::Invisible),
                    "{row:?}"
                );
            }
        }
        // Explicit empty entries draw nothing (Platinum Bangles; three
        // ranged items without a viewer lead).
        assert_eq!(
            visual(Item::PlatinumBangles, Slot::Hands, BodyKey::Mithra),
            Visual::Invisible
        );
        // Viewer-only leads fill shields and ranged items.
        assert_eq!(
            visual(Item::MapleShield, Slot::Sub, BodyKey::HumeMale),
            Visual::Model(36)
        );
        assert_eq!(
            visual(Item::Shortbow, Slot::Range, BodyKey::Galka),
            Visual::Model(50)
        );
        // Explicit-list ordinals.
        assert_eq!(
            visual(Item::BronzeHarness, Slot::Body, BodyKey::ElvaanFemale),
            Visual::Model(15)
        );
        assert_eq!(
            visual(Item::OnionSword, Slot::Main, BodyKey::TarutaruMale),
            Visual::Model(265)
        );
        // The existing authored visuals are unchanged.
        assert_eq!(
            visual(Item::AuthoredRangedWeapon, Slot::Range, BodyKey::Galka),
            Visual::Model(33)
        );
        // Accessories and ammunition: never drawn.
        assert_eq!(
            visual(Item::Bullet, Slot::Ammo, BodyKey::Galka),
            Visual::Invisible
        );
        // Engine-authored (S4c): artifact sets on the 64 + 2n ordinals, the
        // ToAU sets, the gender-specific Dancer pair and later weapons.
        for (item, slot, model) in [
            (Item::GallantSurcoat, Slot::Body, 76),
            (Item::ChaosBurgeonet, Slot::Head, 78),
            (Item::NinjaHatsuburi, Slot::Head, 88),
            (Item::EvokersDoublet, Slot::Body, 92),
            (Item::MagusKeffiyeh, Slot::Head, 165),
            (Item::ScholarsMortarboard, Slot::Head, 214),
        ] {
            assert_eq!(visual(item, slot, BodyKey::Galka), Visual::Model(model));
        }
        assert_eq!(
            visual(Item::DancersTiara, Slot::Head, BodyKey::HumeMale),
            Visual::Model(210)
        );
        assert_eq!(
            visual(Item::DancersTiara, Slot::Head, BodyKey::Mithra),
            Visual::Model(211)
        );
        assert_eq!(
            visual(Item::PaperKnife, Slot::Main, BodyKey::Galka),
            Visual::Model(395)
        );
        assert_eq!(paired(Item::InfernoClaws, BodyKey::Galka), Some(121));
        assert!(rows.iter().all(|r| r.visual != Visual::Fallback));
        assert!(models(BodyKey::Mithra, Slot::Main).contains(&124));
        // Hand-to-hand weapons are drawn on both hands.
        assert_eq!(paired(Item::Cesti, BodyKey::Galka), Some(126));
        assert_eq!(paired(Item::OnionSword, BodyKey::Galka), None);
        assert_eq!(count(Basis::Paired), 8 + 1 + 2);
        // The two list/viewer conflicts keep the list ordinal on Mithra
        // after the rendered review (explicit body rows).
        assert_eq!(count(Basis::Review), 3);
        assert_eq!(
            visual(Item::MythrilClaws, Slot::Main, BodyKey::Mithra),
            Visual::Model(124)
        );
        assert_eq!(paired(Item::MythrilClaws, BodyKey::Mithra), Some(124));
        assert_eq!(
            visual(Item::KnightsSword, Slot::Main, BodyKey::Mithra),
            Visual::Model(252)
        );
        assert_eq!(identity(), crate::area::fingerprint(SOURCE.as_bytes()));
    }

    #[test]
    fn malformed_tables_are_rejected() {
        let head = "#\n12576\tBronze Harness\tbody\tall\t15\tlist\n";
        assert!(parse(head).is_ok());
        for bad in [
            "12576\tBronze Harness\tbody\tall\t15\n",
            "12576\tBronze Harnes\tbody\tall\t15\tlist\n",
            "12576\tBronze Harness\tbody\tall\tx\tlist\n",
            "12576\tBronze Harness\tbody\tall\tfallback\tlist\n",
            "12576\tBronze Harness\tbody\tmithra\t15\treview:x\n",
            "12576\tBronze Harness\tbody\tall\t15\tlist\n12576\tBronze Harness\tbody\tall\t15\tlist\n",
            "12576\tBronze Harness\tneck\tall\t15\tlist\n",
            "12576\tBronze Harness\tbody\tall\t15\tguess\n",
            "12576\tBronze Harness\tbody\tall\tnone\tinvisible:accessory-slot\n",
            "12576\tBronze Harness\tbody\tall\t15\tengine-authored:sure:x\n",
            "12576\tBronze Harness\tbody\tall\t15\tengine-authored:high\n",
            "12576\tBronze Harness\tbody\tall\t15\tengine-authored:high:\n",
            "12576\tBronze Harness\tbody\tmithra\t15\tlist\n",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        let over = format!("{head}12576\tBronze Harness\tbody\tmithra\t16\treview:seen\n");
        let rows = parse(&over).unwrap();
        assert_eq!(rows[1].body, Some(BodyKey::Mithra));
        let authored =
            format!("{head}12576\tBronze Harness\tbody\tgalka\t16\tengine-authored:low:look:x\n");
        let rows = parse(&authored).unwrap();
        assert_eq!(rows[1].basis, Basis::EngineAuthored(Confidence::Low));
        assert!(
            parse("13081\tLeather Gorget\tneck\tall\tnone\tinvisible:accessory-slot\n").is_ok()
        );
    }
}
