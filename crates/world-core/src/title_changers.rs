//! re847: the title-changer NPCs (LandSandBoat's `xi.titleChanger`).
//!
//! Retail changes the current title at these residents: talking plays their
//! owned menu event (Moozo-Koozo's 675 in Southern San d'Oria, Styi Palneh's
//! 200 in Port Bastok, Burute-Sorute's 10004 in Windurst Walls, ...), whose
//! parameters are six masks of the titles held per price group (a set bit
//! hides a row; `lsb_talk`'s `(title ID)` facts, the titles shown by
//! `crate::titles::shown`), then 1 and the gil. The menu's answer (zone work
//! 0x1001 at its end, read back as `event_answer`) is group * 256 + index:
//! checked on the owned 230/675 with `event_run picks=` (the 300-gil
//! group's third row answers 259; "Nothing." 0x40000000). The title is made
//! current and its price paid (LandSandBoat's `onEventFinish`: `delGil`,
//! `setTitle`); a title not held, not affordable, or already current
//! changes nothing.
//!
//! `content/lsb/title-changers.tsv` holds each NPC's groups (cost, titles in
//! row order) from LandSandBoat's NPC scripts.

pub const SOURCE: &str = include_str!("../content/lsb/title-changers.tsv");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub npc: u32,
    pub zone: u16,
    pub event: u16,
    pub group: u8,
    pub cost: u32,
    /// 1-based, as the answer names it.
    pub index: u8,
    pub title: u16,
}

pub fn rows() -> &'static [Row] {
    static ROWS: std::sync::OnceLock<Vec<Row>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| {
        SOURCE
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(|l| parse(l).unwrap_or_else(|e| panic!("title changer row {l:?}: {e}")))
            .collect()
    })
}

fn parse(line: &str) -> Result<Row, String> {
    let f: Vec<&str> = line.split('\t').collect();
    let [npc, zone, _script, event, group, cost, index, title, _name] = f[..] else {
        return Err("nine fields".into());
    };
    let n = |s: &str| s.parse::<u32>().map_err(|_| format!("number {s}"));
    let row = Row {
        npc: u32::from_str_radix(npc, 16).map_err(|_| "npc id")?,
        zone: n(zone)? as u16,
        event: n(event)? as u16,
        group: n(group)? as u8,
        cost: n(cost)?,
        index: n(index)? as u8,
        title: n(title)? as u16,
    };
    if row.group > 5
        || !(1..=28).contains(&row.index)
        || crate::titles::lsb_name(row.title).is_none()
    {
        return Err("row".into());
    }
    Ok(row)
}

/// `npc`'s title-changer menu `event`, if it is one: its zone.
pub fn changer(npc: u32, event: u16) -> Option<u16> {
    rows()
        .iter()
        .find(|r| r.npc == npc && r.event == event)
        .map(|r| r.zone)
}

/// The title and price `npc`'s menu `event` answer `option` names.
pub fn pick(npc: u32, event: u16, option: i32) -> Option<(u16, u32)> {
    let group = u8::try_from(option >> 8).ok()?;
    let index = u8::try_from(option & 0xff).ok()?;
    rows()
        .iter()
        .find(|r| r.npc == npc && r.event == event && r.group == group && r.index == index)
        .map(|r| (r.title, r.cost))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_changers_read_with_their_groups() {
        const MOOZO: u32 = 0x010e_60ca;
        let r = rows();
        let npcs: std::collections::BTreeSet<u32> = r.iter().map(|r| r.npc).collect();
        assert_eq!(npcs.len(), 12);
        assert_eq!(changer(MOOZO, 675), Some(230));
        assert_eq!(changer(MOOZO, 676), None);
        // NEW_ADVENTURER (206) is the 200-gil group's first row, BEAN_CUISINE_SALTER (45) its second.
        assert_eq!(pick(MOOZO, 675, 1), Some((206, 200)));
        assert_eq!(pick(MOOZO, 675, 2), Some((45, 200)));
        assert_eq!(pick(MOOZO, 675, 259).map(|p| p.1), Some(300));
        assert_eq!(pick(MOOZO, 675, 0x4000_0000), None);
        assert_eq!(pick(MOOZO, 675, 0), None);
        // Each row's title is the one the talk rules' mask bit tests.
        assert!(crate::lsb_talk::talk(MOOZO).is_some());
    }
}
