//! re871: the event update replies the engine serves as its own server.
//!
//! An owned event's script can ask the server for new parameters in the
//! middle of the event (op 0x43 sub 0, its option the value in zone work
//! 0x1001); the reply's eight values replace the event parameters (zone
//! work 0x1002..0x1009) and the script reads them on. Before re871 every
//! request was answered by leaving the parameters as they were, so menus
//! the server fills this way (Rala Waterways' instance entry 5511) showed
//! nothing to pick. The replies are LandSandBoat's `onEventUpdate` values
//! (`content/lsb/event-updates.tsv`, GPL-3.0-or-later data; ENGINE rows marked):
//! fixed per option, so the event player serves them without a round trip
//! to the authority (`engine::event::Player::set_event_updates`).

pub const SOURCE: &str = include_str!("../content/lsb/event-updates.tsv");

/// One reply: (zone, event, option, the eight parameters).
pub type Row = (u16, u16, i32, [i32; 8]);

fn parse(source: &str) -> Result<Vec<Row>, String> {
    let mut out = Vec::new();
    for line in source
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
    {
        let f: Vec<&str> = line.split('\t').collect();
        if f.len() != 12 {
            return Err(format!("event update row needs 12 columns: {line}"));
        }
        let int = |i: usize| -> Result<i32, String> {
            f[i].parse::<i32>()
                .map_err(|_| format!("column {i}: {line}"))
        };
        let zone = u16::try_from(int(0)?).map_err(|_| format!("zone: {line}"))?;
        let event = u16::try_from(int(1)?).map_err(|_| format!("event: {line}"))?;
        let mut params = [0; 8];
        for (k, p) in params.iter_mut().enumerate() {
            *p = int(3 + k)?;
        }
        out.push((zone, event, int(2)?, params));
    }
    Ok(out)
}

/// Every reply row, in table order.
pub fn rows() -> &'static [Row] {
    static ROWS: std::sync::OnceLock<Vec<Row>> = std::sync::OnceLock::new();
    ROWS.get_or_init(|| parse(SOURCE).expect("valid event update table"))
}

/// The replies of `zone`'s event `event`: (option, parameters).
pub fn replies(zone: u16, event: u16) -> impl Iterator<Item = (i32, [i32; 8])> {
    rows()
        .iter()
        .filter(move |r| r.0 == zone && r.1 == event)
        .map(|r| (r.2, r.3))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_parses_and_each_option_is_served_once() {
        let rows = rows();
        // re906: and Prelude to a Storm's 22; Seekers of Adoulin 3-6-4's
        // 33, 4-2's and 4-2-2's summit zone-ins, 4-2-1's library zone-in.
        assert_eq!(rows.len(), 15);
        let mut keys: Vec<_> = rows.iter().map(|r| (r.0, r.1, r.2)).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), rows.len());
        assert_eq!(
            replies(258, 5511).collect::<Vec<_>>(),
            [
                (843, [258, 8, 0, 1, 0, 0, 0, 1]),
                (4939, [258, 8, 0, 1, 0, 0, 0, 8])
            ]
        );
        assert_eq!(replies(258, 1).count(), 0);
        assert!(parse("1\t2\t3").is_err());
    }
}
