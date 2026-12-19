//! Owned message lines the host shows by number.
//!
//! The tree holds no text of the player's install: where the host shows one
//! of a zone's English event messages, it names the message (zone, number)
//! and how many values the line fills, and the presenter installs a
//! [`Resolver`] that reads the line from the install (or a cache baked from
//! it) and fills it. A line the resolver cannot give (no install text, a
//! number that holds another line on this install) is not shown: the
//! resolver writes the compat line, and the host shows nothing in its place.
//!
//! Without an installed resolver (headless tools, tests) every owned line
//! is hidden.
use std::sync::{Arc, RwLock};

/// One owned message: its number in a zone's English event message file and
/// how many values it shows (its number, pick, plural and name segments):
/// a line of another shape on an install is not the one meant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    pub zone: u16,
    pub message: u32,
    pub values: u8,
    /// One of the message's choice options (counted from 0) in place of
    /// the message itself: a menu row's own text.
    pub option: Option<u8>,
    /// One line of the message's text (counted from 0; its pages and new
    /// lines split it) in place of the whole message.
    pub part: Option<u8>,
    /// A line LandSandBoat quotes near this one, by which a client that
    /// numbers the zone's messages differently still finds it.
    pub anchor: Option<Anchor>,
}

/// A line LandSandBoat's `IDs.lua` quotes (its comment) and the number it
/// has where [`Line::message`] holds: on an install whose quoted line
/// stands elsewhere, the owned line is moved by as many messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    pub message: u32,
    pub quote: &'static str,
}

impl Line {
    pub const fn new(zone: u16, message: u32, values: u8) -> Self {
        Self {
            zone,
            message,
            values,
            option: None,
            part: None,
            anchor: None,
        }
    }
    /// The line counted from LandSandBoat's quoted line `quote`, number
    /// `message` in this numbering ([`Anchor`]).
    pub const fn anchored(self, message: u32, quote: &'static str) -> Self {
        Self {
            anchor: Some(Anchor { message, quote }),
            ..self
        }
    }
    /// Line `i` of the line's message (its shape is the message's).
    pub const fn part(self, i: u8) -> Self {
        Self {
            part: Some(i),
            ..self
        }
    }
    /// Choice option `i` of the line's message (its shape is the
    /// message's).
    pub const fn option(self, i: u8) -> Self {
        Self {
            option: Some(i),
            ..self
        }
    }
    /// The same line of another zone (the Abyssea areas number their
    /// messages alike).
    pub const fn at(self, zone: u16) -> Self {
        Self { zone, ..self }
    }
}

/// What the host fills into a line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Fill {
    /// The line's numeric parameters by slot (slots 8.. are the long
    /// menus' slots, zone work 0x1700..).
    pub numbers: [i32; 12],
    /// The player's name, for a line that names the player.
    pub player: String,
    /// Names for the line's name segments, in order (the host's own names
    /// of the key items or items the line names).
    pub names: Vec<String>,
    /// Names for the line's other name segments, in order: a segment the
    /// event text formatter cannot name (an Assault mission's name in a
    /// "Commencing" line). A line given none leaves them empty.
    pub labels: Vec<String>,
}

impl Fill {
    /// A fill of the first numeric slots.
    pub fn numbers(values: &[i32]) -> Self {
        let mut fill = Self::default();
        for (slot, v) in fill.numbers.iter_mut().zip(values) {
            *slot = *v;
        }
        fill
    }
    pub fn with_slot(mut self, slot: usize, value: i32) -> Self {
        if let Some(s) = self.numbers.get_mut(slot) {
            *s = value;
        }
        self
    }
    pub fn with_player(mut self, player: &str) -> Self {
        self.player = player.to_owned();
        self
    }
    pub fn with_name(mut self, name: &str) -> Self {
        self.names.push(name.to_owned());
        self
    }
    pub fn with_label(mut self, label: &str) -> Self {
        self.labels.push(label.to_owned());
        self
    }
}

/// Reads and fills owned lines (installed by the presenter).
pub trait Resolver: Send + Sync {
    /// `line` filled with `fill`, its pages joined into one line and any
    /// choice list left out; `None` when this install does not give it.
    fn line(&self, line: Line, fill: &Fill) -> Option<String>;
}

static RESOLVER: RwLock<Option<Arc<dyn Resolver>>> = RwLock::new(None);

/// Install the resolver (session configuration; the last call wins).
pub fn install(resolver: Arc<dyn Resolver>) {
    *RESOLVER.write().unwrap_or_else(|e| e.into_inner()) = Some(resolver);
}

/// Whether a resolver is installed.
pub fn installed() -> bool {
    RESOLVER.read().unwrap_or_else(|e| e.into_inner()).is_some()
}

/// `line` as shown, or `None` (hidden).
pub fn line(line: Line, fill: &Fill) -> Option<String> {
    let resolver = RESOLVER.read().unwrap_or_else(|e| e.into_inner()).clone()?;
    resolver
        .line(line, fill)
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// [`line`], or an empty string when hidden.
pub fn text(l: Line, fill: &Fill) -> String {
    line(l, fill).unwrap_or_default()
}

/// [`line`]s joined with a space, the hidden ones left out.
pub fn joined(lines: &[Line], fill: &Fill) -> String {
    lines
        .iter()
        .filter_map(|l| line(*l, fill))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A resolver for tests (here and in the crates that test the host): shows
/// a line as its number and fill (`[zone:message n0,n1,.. player names]`,
/// the numbers up to the last one set; `[zone:message#option ..]` for a
/// choice option), never any text.
pub struct Numbered;

impl Resolver for Numbered {
    fn line(&self, line: Line, fill: &Fill) -> Option<String> {
        let used = fill
            .numbers
            .iter()
            .rposition(|n| *n != 0)
            .map_or(0, |i| i + 1);
        let numbers: Vec<String> = fill.numbers[..used].iter().map(i32::to_string).collect();
        Some(format!(
            "[{}:{}{}{}{}{}{}]",
            line.zone,
            line.message,
            line.option.map_or_else(String::new, |i| format!("#{i}")),
            line.part.map_or_else(String::new, |i| format!("/{i}")),
            if numbers.is_empty() {
                String::new()
            } else {
                format!(" {}", numbers.join(","))
            },
            if fill.player.is_empty() {
                String::new()
            } else {
                format!(" {}", fill.player)
            },
            fill.names
                .iter()
                .map(|n| format!(" {n}"))
                .collect::<String>()
        ))
    }
}

/// Install [`Numbered`] (tests that look at owned lines).
pub fn numbered() {
    install(Arc::new(Numbered));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_is_named_by_number_and_filled() {
        numbered();
        let l = Line::new(15, 7, 2);
        let fill = Fill::numbers(&[3, 1]).with_player("Pat").with_name("x");
        assert_eq!(line(l, &fill).as_deref(), Some("[15:7 3,1 Pat x]"));
        assert_eq!(l.at(45).zone, 45);
        assert_eq!(Fill::numbers(&[1]).with_slot(8, 5).numbers[8], 5);
        assert_eq!(
            line(l.option(1), &Fill::default()).as_deref(),
            Some("[15:7#1]")
        );
        assert_eq!(
            joined(&[l, Line::new(15, 8, 0)], &Fill::default()),
            "[15:7] [15:8]"
        );
    }
}
