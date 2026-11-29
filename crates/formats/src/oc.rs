//! `OC:01.00` sound-event timelines of the character-creation preview.
//!
//! Layout: the ASCII tag `OC:01.00`, two words of unknown meaning (1 and
//! −1 in owned data), `i32 trackCount`, `i32 trackCapacity`, then
//! `trackCapacity` track blocks: `i32 cursor` (−1 in the file),
//! `i32 eventCount`, `i32 eventCapacity`, then `eventCount` 12-byte events
//! `(i32 opcode, i32 frame, i32 argument)` sorted by frame. The file ends
//! exactly after the last track.
//!
//! Opcode 0 plays the sound chunk named by the argument printed as four
//! digits (`%04d`) from the race's sound bank; opcodes 1 and 2 set player
//! registers. Frames are body-track frames (30 fps). Only track 0 sounds
//! during the normal creation flow.

use crate::error::{FormatError, FormatResult};
use crate::sqle::Reader;

pub const MAGIC: &[u8; 8] = b"OC:01.00";
/// Event record size.
pub const EVENT_SIZE: usize = 12;
const MAX_TRACKS: usize = 256;
const MAX_EVENTS: usize = 1 << 20;

fn bad(msg: &'static str) -> FormatError {
    FormatError::InvalidDancer(msg)
}

/// What an event does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opcode {
    PlaySound,
    SetRegister1,
    SetRegister2,
    Other(i32),
}

impl Opcode {
    pub fn from_word(w: i32) -> Self {
        match w {
            0 => Self::PlaySound,
            1 => Self::SetRegister1,
            2 => Self::SetRegister2,
            o => Self::Other(o),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub opcode: Opcode,
    pub frame: i32,
    pub argument: i32,
}

impl Event {
    /// The sound-bank chunk name for a play event (`%04d` of the argument).
    pub fn sound_name(&self) -> Option<String> {
        (self.opcode == Opcode::PlaySound && (0..=9999).contains(&self.argument))
            .then(|| format!("{:04}", self.argument))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// Stored cursor word (−1 in files).
    pub cursor: i32,
    pub capacity: usize,
    pub events: Vec<Event>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timeline {
    pub unknown: [i32; 2],
    /// Stored live track count (≤ the number of blocks).
    pub track_count: usize,
    /// One entry per stored block (`trackCapacity`).
    pub tracks: Vec<Track>,
}

/// Parse an `OC:01.00` timeline.
pub fn parse(bytes: &[u8]) -> FormatResult<Timeline> {
    if bytes.len() < 8 || &bytes[..8] != MAGIC {
        return Err(FormatError::BadMagic {
            expected: "OC:01.00".into(),
            found: format!("{:02x?}", bytes.get(..8).unwrap_or(bytes)),
        });
    }
    let mut r = Reader::new(bytes, 8);
    let unknown = [r.i32()?, r.i32()?];
    let track_count = r.count(MAX_TRACKS, 0)?;
    let cap = r.count(MAX_TRACKS, 12)?;
    if track_count > cap {
        return Err(bad("track count exceeds capacity"));
    }
    let mut tracks = Vec::with_capacity(cap);
    for _ in 0..cap {
        let cursor = r.i32()?;
        let n = r.count(MAX_EVENTS, EVENT_SIZE)?;
        let capacity = r.count(MAX_EVENTS, 0)?;
        if n > capacity {
            return Err(bad("event count exceeds capacity"));
        }
        let mut events = Vec::with_capacity(n);
        for _ in 0..n {
            events.push(Event {
                opcode: Opcode::from_word(r.i32()?),
                frame: r.i32()?,
                argument: r.i32()?,
            });
        }
        if events.windows(2).any(|w| w[1].frame < w[0].frame) {
            return Err(bad("events are not sorted by frame"));
        }
        tracks.push(Track {
            cursor,
            capacity,
            events,
        });
    }
    if r.remaining() != 0 {
        return Err(bad("trailing bytes after the last track"));
    }
    Ok(Timeline {
        unknown,
        track_count,
        tracks,
    })
}

/// Playback cursor over one track: each tick fires every event whose
/// frame is at or before the current frame and not yet fired; a frame
/// that goes backwards (a loop wrap) rewinds to the start.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cursor {
    next: usize,
    last_frame: Option<i32>,
}

impl Cursor {
    pub fn new() -> Self {
        Self::default()
    }

    /// Events due at `frame`.
    pub fn advance<'a>(&mut self, track: &'a Track, frame: i32) -> &'a [Event] {
        if self.last_frame.is_some_and(|f| frame < f) {
            self.next = 0;
        }
        self.last_frame = Some(frame);
        let start = self.next.min(track.events.len());
        let end = start
            + track.events[start..]
                .iter()
                .take_while(|e| e.frame <= frame)
                .count();
        self.next = end;
        &track.events[start..end]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<u8> {
        let mut b = MAGIC.to_vec();
        let mut push = |w: i32| b.extend_from_slice(&w.to_le_bytes());
        for w in [1, -1, 2, 2] {
            push(w);
        }
        for w in [-1, 3, 3, 0, 10, 4001, 1, 12, 7, 0, 20, 4056] {
            push(w);
        }
        for w in [-1, 0, 0] {
            push(w);
        }
        b
    }

    #[test]
    fn parses_tracks_and_events() {
        let t = parse(&fixture()).unwrap();
        assert_eq!(t.unknown, [1, -1]);
        assert_eq!(t.tracks.len(), 2);
        let e = &t.tracks[0].events;
        assert_eq!(e.len(), 3);
        assert_eq!(e[1].opcode, Opcode::SetRegister1);
        assert_eq!(e[0].sound_name().as_deref(), Some("4001"));
        assert_eq!(e[1].sound_name(), None);
        assert!(t.tracks[1].events.is_empty());
    }

    #[test]
    fn cursor_fires_once_and_rewinds_on_wrap() {
        let t = parse(&fixture()).unwrap();
        let tr = &t.tracks[0];
        let mut c = Cursor::new();
        assert!(c.advance(tr, 5).is_empty());
        assert_eq!(c.advance(tr, 12).len(), 2);
        assert!(c.advance(tr, 13).is_empty());
        assert_eq!(c.advance(tr, 25)[0].argument, 4056);
        assert_eq!(c.advance(tr, 10).len(), 1); // wrapped
    }

    #[test]
    fn rejects_corruption_and_truncation() {
        let b = fixture();
        for n in 0..b.len() {
            assert!(parse(&b[..n]).is_err(), "prefix {n}");
        }
        let mut c = b.clone();
        c.push(0);
        assert!(parse(&c).is_err());
        let set = |off: usize, v: i32| {
            let mut c = b.clone();
            c[off..off + 4].copy_from_slice(&v.to_le_bytes());
            c
        };
        assert!(parse(&set(16, 3)).is_err()); // count > capacity
        assert!(parse(&set(20, -1)).is_err());
        assert!(parse(&set(28, 4)).is_err()); // events > capacity / truncated
        assert!(parse(&set(40, 99)).is_err()); // unsorted frames
        assert!(parse(&set(0, 0)).is_err());
    }
}
