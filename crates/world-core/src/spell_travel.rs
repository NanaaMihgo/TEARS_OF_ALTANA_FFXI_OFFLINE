//! Authored offline transport: visit-to-register anchors, whole-party journeys,
//! fixed campaign home and explicit dungeon exits. No free MP or resource reset.
use crate::spellbook::Spell;
pub const ANCHORS: [u16; 10] = [102, 108, 117, 114, 124, 112, 82, 90, 97, 80];
pub fn anchor(s: Spell) -> Option<usize> {
    use Spell::*;
    Some(match s {
        TeleportHolla => 0,
        TeleportDem => 1,
        TeleportMea => 2,
        TeleportAltep => 3,
        TeleportYhoat => 4,
        TeleportVahzl => 5,
        RecallJugner => 6,
        RecallPashh => 7,
        RecallMeriph => 8,
        Retrace => 9,
        _ => return None,
    })
}
pub fn escape_area(area: u16) -> Option<u16> {
    Some(match area {
        190 => 101,
        193 => 102,
        196 => 108,
        198 => 118,
        174 => 125,
        153 => 121,
        208 => 125,
        149 => 104,
        147 => 109,
        151 => 119,
        161 | 162 => 112,
        204 => 111,
        200 => 120,
        197 => 110,
        195 => 105,
        182..=184 => 126,
        169 => 116,
        145 => 115,
        143 => 106,
        140..=142 => 100,
        159 => 124,
        167 => 118,
        _ => return None,
    })
}
pub fn destination_area(s: Spell, current: u16) -> Option<u16> {
    if let Some(i) = anchor(s) {
        Some(ANCHORS[i])
    } else {
        match s {
            Spell::Warp | Spell::WarpII => Some(230),
            Spell::Escape => escape_area(current),
            _ => None,
        }
    }
}
pub fn destination(s: Spell, current: u16) -> Option<u64> {
    let area = destination_area(s, current)?;
    crate::landscapes::VERIFIED
        .iter()
        .find(|r| r.area == area)
        .map(|r| r.scene)
}
pub fn blocker(state: &crate::authority::State, s: Spell) -> Option<&'static str> {
    if state.puppetmaster_instance.active() {
        return Some("Use the checked Puppetmaster trial exit before travel magic");
    }
    if state.career.campaign().is_none() {
        return Some("Travel magic requires a campaign character");
    }
    let Some(area) = state.area.as_ref() else {
        return Some("Travel magic requires a world area");
    };
    if destination(s, area.binding().area_ordinal).is_none() {
        return Some("This area has no Escape destination");
    }
    if anchor(s).is_some_and(|i| !state.real_magic.travel_anchor_registered(i)) {
        return Some("Visit this destination first to register its travel anchor");
    }
    if state.player.motion.airborne() {
        return Some("Land before travel magic");
    }
    None
}

pub fn validate_destinations(areas: &[crate::area::Definition]) -> Result<(), String> {
    let mut required = ANCHORS.to_vec();
    required.push(230);
    // An Escape destination is required only for a verified landscape this
    // catalog actually carries: older catalogs without a later dungeon (for
    // example the Boyahda Tree, whose Escape lands in Zi'Tah) stay valid.
    for row in crate::landscapes::VERIFIED {
        let present = areas
            .iter()
            .any(|a| a.binding().area_ordinal == row.area && a.binding().scene == row.scene);
        if let Some(a) = escape_area(row.area).filter(|_| present) {
            required.push(a);
        }
    }
    for ordinal in required {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|r| r.area == ordinal)
            .ok_or("Missing travel landscape")?
            .scene;
        if areas
            .iter()
            .filter(|a| a.binding().area_ordinal == ordinal && a.binding().scene == scene)
            .count()
            != 1
        {
            return Err(format!(
                "Travel destination {ordinal} missing or duplicated"
            ));
        }
    }
    Ok(())
}
