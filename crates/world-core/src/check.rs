//! How a monster checks against a player's level: "Too weak" to "Incredibly
//! tough", from the base experience it would give (`content/lsb/exp-table.tsv`,
//! LandSandBoat's data). At low levels a monster is worth something six levels
//! below the player and more; at high levels much further down. From level 75
//! BG-Wiki's bounds (facts only) stand over the table: level 55 stays the
//! highest that is "Too weak", and from 90 the words above and below an even
//! match have fixed ranges. The check
//! word, which monsters engage on sight, crystals, seals and weapon points all
//! read this one rule.
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/exp-table.tsv");
const COLUMNS: usize = 20;
/// The table's first (highest) and last level difference.
const HIGHEST: i16 = 15;
const LOWEST: i16 = -44;
/// The least base experience of each check, highest first (LandSandBoat's).
const CHECKS: [(u16, &str); 6] = [
    (400, "Incredibly tough"),
    (350, "Very tough"),
    (220, "Tough"),
    (200, "Even match"),
    (160, "Decent challenge"),
    (60, "Easy prey"),
];
pub const TOO_WEAK: &str = "Too weak";
/// From this player level on, monsters above [`WEAK_TOP`] are never too weak
/// and the others always are.
const SETTLED: u8 = 75;
const WEAK_TOP: u8 = 55;

type Row = [u16; COLUMNS];
fn parse(source: &str) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    for line in source
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let bad = || format!("Invalid experience row: {line}");
        let (difference, rest) = line.split_once('\t').ok_or_else(bad)?;
        if difference.parse::<i16>().ok() != Some(HIGHEST - rows.len() as i16) {
            return Err(bad());
        }
        let values: Vec<u16> = rest
            .split('\t')
            .map(|v| v.parse().map_err(|_| bad()))
            .collect::<Result<_, _>>()?;
        rows.push(Row::try_from(values).map_err(|_| bad())?);
    }
    if rows.len() != (HIGHEST - LOWEST) as usize + 1 {
        return Err("The experience table has missing rows".into());
    }
    Ok(rows)
}

/// The table's base experience for a monster of `level` to a player of
/// `player`. Only the check word reads it; a defeat pays [`experience`].
pub fn base(level: u8, player: u8) -> u16 {
    static ROWS: OnceLock<Vec<Row>> = OnceLock::new();
    let rows = ROWS.get_or_init(|| parse(SOURCE).expect("content/lsb/exp-table.tsv"));
    let difference = (i16::from(level) - i16::from(player)).clamp(LOWEST, HIGHEST);
    let column = usize::from(player.max(1) - 1) / 5;
    rows[(HIGHEST - difference) as usize][column.min(COLUMNS - 1)]
}

/// ENGINE: the experience of an even match, and what each level the monster
/// stands above or below the player adds or takes.
pub const EVEN: u32 = 100;
pub const PER_LEVEL_ABOVE: u32 = 30;
pub const PER_LEVEL_BELOW: u32 = 5;
/// The experience a defeat pays (ENGINE, the project's own rule, not the
/// original's table): [`EVEN`] for an even match, [`PER_LEVEL_ABOVE`] more a
/// level above, [`PER_LEVEL_BELOW`] less a level below, and nothing from a
/// monster that is too weak. The Settings rate, chains and worn or held
/// bonuses multiply it afterwards.
pub fn experience(level: u8, player: u8) -> u32 {
    if too_weak(level, player) {
        return 0;
    }
    if level >= player {
        EVEN + PER_LEVEL_ABOVE * u32::from(level - player)
    } else {
        EVEN.saturating_sub(PER_LEVEL_BELOW * u32::from(player - level))
    }
}

/// How a monster of `level` checks to a player of `player`.
pub fn word(level: u8, player: u8) -> &'static str {
    let difference = i16::from(level) - i16::from(player);
    if player >= SETTLED && level <= WEAK_TOP {
        return TOO_WEAK;
    }
    match (player, difference) {
        (90.., 8..) => return "Incredibly tough",
        (90.., 4..=7) => return "Very tough",
        (90.., 1..=3) => return "Tough",
        (99.., ..=-11) => return "Incredibly easy prey",
        (99.., -10..=-6) => return "Easy prey",
        _ => {}
    }
    let base = base(level, player);
    CHECKS.iter().find(|(least, _)| base >= *least).map_or(
        if player >= SETTLED {
            "Easy prey"
        } else {
            TOO_WEAK
        },
        |(_, word)| word,
    )
}

/// Whether a monster of `level` checks "Too weak" to a player of `player`.
pub fn too_weak(level: u8, player: u8) -> bool {
    word(level, player) == TOO_WEAK
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_level_players_find_worth_well_below_them() {
        // A tester's case: level 4 to a level 8.
        assert_eq!(word(4, 8), "Easy prey");
        assert_eq!(word(1, 8), "Easy prey");
        assert_eq!(word(1, 7), "Easy prey");
        assert_eq!(word(1, 10), TOO_WEAK);
        assert_eq!(word(6, 8), "Decent challenge");
        assert_eq!(word(8, 8), "Even match");
        assert_eq!(word(9, 8), "Tough");
        assert_eq!(word(13, 8), "Very tough");
        assert_eq!(word(14, 8), "Incredibly tough");
    }

    #[test]
    fn the_wikis_bounds_hold() {
        let all = |player: u8, range: std::ops::RangeInclusive<i16>, want: &str| {
            for d in range {
                let level = (i16::from(player) + d) as u8;
                assert_eq!(word(level, player), want, "{level} to {player}");
            }
        };
        for player in 8..=27 {
            all(player, 1..=4, "Tough");
            all(player, 5..=5, "Very tough");
            all(player, 6..=9, "Incredibly tough");
        }
        for player in 75..=99 {
            assert_eq!(word(55, player), TOO_WEAK);
            assert!(!too_weak(56, player));
        }
        all(90, 1..=3, "Tough");
        all(90, 4..=7, "Very tough");
        all(90, 8..=20, "Incredibly tough");
        all(90, -7..=-1, "Decent challenge");
        all(90, -34..=-8, "Easy prey");
        all(99, -5..=-1, "Decent challenge");
        all(99, -10..=-6, "Easy prey");
        all(99, -43..=-11, "Incredibly easy prey");
    }

    #[test]
    fn experience_is_the_users_own_rule() {
        for level in 1..=99 {
            assert_eq!(experience(level, level), 100, "even match at {level}");
        }
        assert_eq!((experience(32, 31), experience(34, 31)), (130, 190));
        assert_eq!((experience(30, 31), experience(28, 31)), (95, 85));
        assert_eq!(experience(99, 1), 100 + 98 * 30);
        // What checks "Too weak" gives none.
        assert_eq!((experience(1, 10), experience(55, 75)), (0, 0));
        assert_eq!(experience(56, 80), 0, "24 below: 100 - 120");
        assert_eq!(experience(61, 80), 5);
    }

    #[test]
    fn a_stronger_monster_never_checks_weaker() {
        let rank = |w: &str| match w {
            TOO_WEAK => 9,
            "Incredibly easy prey" => 8,
            _ => CHECKS.iter().position(|(_, c)| *c == w).unwrap(),
        };
        for player in 1..=99 {
            assert_eq!(word(player, player), "Even match");
            for level in 1..99 {
                assert!(
                    rank(word(level + 1, player)) <= rank(word(level, player)),
                    "{level} to {player}"
                );
            }
        }
    }

    #[test]
    fn damaged_tables_are_refused() {
        assert!(parse("").is_err());
        assert!(parse("15\t1\t2").is_err());
        assert!(parse(&SOURCE.replacen("\n14\t", "\n13\t", 1)).is_err());
    }
}
