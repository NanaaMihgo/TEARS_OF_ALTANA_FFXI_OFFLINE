//! re820: the Modern interface's presentation extras that need no live
//! game state: its fonts (system files, never embedded) and the day line
//! derived from the engine's world clock.
//!
//! **Engine-authored presentation.** The engine's calendar
//! (`world_core::clock`) carries no weekday or moon; the Modern clock names
//! the day by counting whole world days through the eight-day week from
//! Firesday, and shows an 84-day moon cycle from the same count (new moon
//! on day 0). Neither reaches the authority, a save or an outcome.
use world_core::clock::{WorldClock, TICKS_PER_MINUTE};

pub const WEEKDAYS: [&str; 8] = [
    "Firesday",
    "Earthsday",
    "Watersday",
    "Windsday",
    "Iceday",
    "Lightningday",
    "Lightsday",
    "Darksday",
];
/// Days in the Modern clock's moon cycle.
pub const MOON_DAYS: u64 = 84;

/// A weather id's words (index into `formats::weather::TAGS`).
pub fn weather_label(id: u8) -> &'static str {
    [
        "Clear",
        "Sunshine",
        "Clouds",
        "Fog",
        "Hot Spell",
        "Heat Wave",
        "Rain",
        "Squall",
        "Dust Storm",
        "Sandstorm",
        "Wind",
        "Gales",
        "Snow",
        "Blizzards",
        "Thunder",
        "Thunderstorms",
        "Auroras",
        "Stellar Glare",
        "Gloom",
        "Darkness",
    ]
    .get(usize::from(id))
    .copied()
    .unwrap_or("")
}

/// The Modern fonts: `FFXI_UI_MODERN_FONT` / `FFXI_UI_MODERN_ITALIC`, else
/// an installed serif face (Liberation Serif, then DejaVu Serif). `None`
/// lets the HUD font stand in.
pub fn fonts() -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let read = |var: &str, paths: &[&str]| {
        std::env::var_os(var)
            .and_then(|p| std::fs::read(p).ok())
            .or_else(|| paths.iter().find_map(|p| std::fs::read(p).ok()))
    };
    (
        read(
            "FFXI_UI_MODERN_FONT",
            &[
                "/usr/share/fonts/truetype/liberation2/LiberationSerif-Regular.ttf",
                "/usr/share/fonts/truetype/liberation/LiberationSerif-Regular.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf",
                "C:/Windows/Fonts/georgia.ttf",
                "C:/Windows/Fonts/times.ttf",
                "/System/Library/Fonts/Supplemental/Georgia.ttf",
            ],
        ),
        read(
            "FFXI_UI_MODERN_ITALIC",
            &[
                "/usr/share/fonts/truetype/liberation2/LiberationSerif-Italic.ttf",
                "/usr/share/fonts/truetype/liberation/LiberationSerif-Italic.ttf",
                "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Italic.ttf",
                "C:/Windows/Fonts/georgiai.ttf",
                "C:/Windows/Fonts/timesi.ttf",
                "/System/Library/Fonts/Supplemental/Georgia Italic.ttf",
            ],
        ),
    )
}

/// The Modern clock line for a world clock and the zone weather's name.
pub fn clock(clock: WorldClock, weather: Option<&str>) -> ui::modern::Clock {
    let minutes = clock.ticks() / TICKS_PER_MINUTE;
    let days = minutes / 1440;
    let minute = minutes % 1440;
    let day = (days % 8) as u8;
    let phase = days % MOON_DAYS;
    let half = MOON_DAYS / 2;
    // 0 % at the new moon, 100 % at the full moon half a cycle later.
    let lit = if phase <= half {
        phase
    } else {
        MOON_DAYS - phase
    };
    ui::modern::Clock {
        weekday: WEEKDAYS[usize::from(day)].into(),
        time: format!("{:02}:{:02}", minute / 60, minute % 60),
        day,
        moon: (lit * 100 / half) as u8,
        waxing: phase < half,
        weather: weather.map(str::to_owned),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn days_walk_the_week_and_the_moon_waxes_then_wanes() {
        let at = |day: u64, minute: u64| {
            clock(
                WorldClock::decode((day * 1440 + minute) * TICKS_PER_MINUTE).unwrap(),
                None,
            )
        };
        let c = at(0, 20 * 60 + 19);
        assert_eq!(
            (c.weekday.as_str(), c.time.as_str(), c.moon),
            ("Firesday", "20:19", 0)
        );
        assert!(c.waxing);
        assert_eq!(at(7, 0).weekday, "Darksday");
        assert_eq!(at(8, 0).weekday, "Firesday");
        assert_eq!(at(42, 0).moon, 100);
        assert!(!at(42, 0).waxing);
        assert_eq!(at(63, 0).moon, 50);
        assert_eq!(at(84, 0).moon, 0);
        assert_eq!(weather_label(6), "Rain");
        assert_eq!(weather_label(200), "");
        assert_eq!(
            clock(WorldClock::default(), Some("Rain"))
                .weather
                .as_deref(),
            Some("Rain")
        );
    }
}
