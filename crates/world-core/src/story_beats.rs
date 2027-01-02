//! The places, people and scenes between the fights of the expansion
//! missions: Rise of the Zilart, Chains of Promathia and Treasures of Aht
//! Urhgan.
//!
//! [`crate::mission_line`] holds one saved number for each line, the missions
//! completed. Most missions ask for more than one thing: a door to knock at,
//! an area to enter, a spot to walk to, a point to examine, a fight. Each of
//! those is a *beat*, one row of `content/lsb/story-beats.tsv` (who, where,
//! which owned event, which key item; LandSandBoat's data). The beats done in
//! the mission in progress are saved beside the line's number, as one bit
//! each, so a save from before this table simply has none done and begins the
//! mission's beats where it is.
//!
//! [`open`] says which beats can be done now. `authority::story_beat_actions`
//! carries them out and completes the mission with its last beat. A mission
//! without a row here is played as before, at the speakers of
//! `zilart_missions`, `cop_missions` and `toau_missions`.
//!
//! [`passages`] are the ways inside one area that the client's own events
//! take (Ru'Aun Gardens' teleporters, the Hall of the Gods' circles):
//! `content/lsb/story-passages.tsv`.
use crate::key_items::KeyItem;
use glam::Vec3;
use std::sync::OnceLock;

pub const SOURCE: &str = include_str!("../content/lsb/story-beats.tsv");
pub const PASSAGE_SOURCE: &str = include_str!("../content/lsb/story-passages.tsv");

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Line {
    Zilart,
    Promathia,
    AhtUrhgan,
}

impl Line {
    pub const ALL: [Self; 3] = [Self::Zilart, Self::Promathia, Self::AhtUrhgan];

    pub fn name(self) -> &'static str {
        match self {
            Self::Zilart => "Rise of the Zilart",
            Self::Promathia => "Chains of Promathia",
            Self::AhtUrhgan => "Treasures of Aht Urhgan",
        }
    }
    /// The line's missions, in order.
    pub fn steps(self) -> &'static [crate::mission_line::Step] {
        match self {
            Self::Zilart => &crate::mission_line::ZILART,
            Self::Promathia => &crate::mission_line::PROMATHIA,
            Self::AhtUrhgan => &crate::mission_line::AHT_URHGAN,
        }
    }
    /// The line's battlefields.
    pub fn fields(self) -> &'static [crate::battlefield::Battlefield] {
        match self {
            Self::Zilart => &crate::battlefield::ZILART,
            Self::Promathia => &crate::battlefield::PROMATHIA,
            Self::AhtUrhgan => &crate::battlefield::AHT_URHGAN,
        }
    }
    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "zilart" => Self::Zilart,
            "cop" => Self::Promathia,
            "toau" => Self::AhtUrhgan,
            _ => return None,
        })
    }
}

/// What a beat asks for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Talk to (or examine) the beat's actor.
    Talk,
    /// Come into the beat's area.
    Arrive,
    /// Walk within this many yalms of the beat's place.
    Walk(f32),
    /// Win battlefield `field` of the line, entered at the beat's actor.
    Fight(usize),
}

/// One thing a mission asks for.
#[derive(Clone, Debug, PartialEq)]
pub struct Beat {
    pub line: Line,
    /// The mission (index into [`Line::steps`]).
    pub step: u8,
    /// The saved bit. Never reuse or renumber one: saves hold it.
    pub bit: u8,
    /// Beats of one track come in order. Tracks `a` to `y` may be walked side
    /// by side, `z` after all of them.
    pub track: char,
    /// The place in the track; beats of the same place come in any order.
    pub order: u8,
    pub kind: Kind,
    pub zone: u16,
    pub actor: u32,
    pub name: &'static str,
    /// Where the actor or the spot is (engine frame).
    pub at: Vec3,
    pub event: Option<u16>,
    pub params: [i32; 8],
    /// A scene the mission shows but does not wait for.
    pub extra: bool,
    pub gives: Vec<KeyItem>,
    pub takes: Vec<KeyItem>,
    pub needs: Vec<KeyItem>,
    /// An item the beat asks for and takes.
    pub item: Option<u16>,
    /// An item the beat hands over.
    pub gift: Option<u16>,
    pub gil: u32,
    /// The nation rank the beat waits for.
    pub rank: u8,
    /// The line's branch bits the beat sets (Chains of Promathia 5-3).
    pub branch: u16,
    /// The event is told the character's nation and whether its The Shadow
    /// Lord is complete.
    pub nation: bool,
    /// Gil the beat asks for.
    pub pay: u32,
    /// The event is in the second event table of its zone (Aht Urhgan
    /// Whitegate's, `aht_urhgan_events::SECOND_TABLE`).
    pub second: bool,
    /// The event that plays instead when this beat is the last of its place.
    pub last: Option<u16>,
    /// A fight entered from a teleporter pad: coming this near to the beat's
    /// place asks (the beat's event) as examining it does. 0 for the others.
    pub pad: f32,
    /// A fight whose monsters stand away from its entrance: the character is
    /// carried to them as it opens.
    pub carried: bool,
    /// And nobody can walk out again: carried back as it closes.
    pub sealed: bool,
    /// Where the character stands after the fight, if not at its entrance.
    pub after: Option<Vec3>,
    /// What to do, in the engine's words.
    pub text: &'static str,
}

fn key(name: &str) -> Option<KeyItem> {
    KeyItem::ALL.into_iter().find(|k| format!("{k:?}") == name)
}

fn place(s: &str) -> Option<Vec3> {
    let v: Vec<f32> = s
        .split(',')
        .map(|n| n.parse().ok())
        .collect::<Option<_>>()?;
    let [x, y, z] = v[..] else {
        return None;
    };
    Some(Vec3::new(x, y, z)).filter(|v| v.is_finite())
}

/// Numbers after `event=`: eight event parameters, the rest zero.
fn params(s: &str) -> Option<[i32; 8]> {
    let mut out = [0; 8];
    if s == "-" {
        return Some(out);
    }
    let v: Vec<i32> = s
        .split(',')
        .map(|n| n.parse().ok())
        .collect::<Option<_>>()?;
    if v.len() > out.len() {
        return None;
    }
    out[..v.len()].copy_from_slice(&v);
    Some(out)
}

fn rows(text: &'static str) -> impl Iterator<Item = (usize, &'static str)> {
    text.lines()
        .enumerate()
        .filter(|(_, l)| !l.is_empty() && !l.starts_with('#'))
}

fn parse(text: &'static str) -> Result<Vec<Beat>, String> {
    let mut out: Vec<Beat> = Vec::new();
    for (n, row) in rows(text) {
        let bad = |what: &str| format!("story-beats.tsv line {}: {what}", n + 1);
        let f: Vec<&'static str> = row.split('\t').collect();
        let [line, step, bit, track, order, kind, zone, actor, name, x, y, z, event, sent, args, text] =
            f[..]
        else {
            return Err(bad("sixteen columns"));
        };
        let line = Line::parse(line).ok_or_else(|| bad("line"))?;
        let step: u8 = step.parse().map_err(|_| bad("step"))?;
        let bit: u8 = bit
            .parse()
            .ok()
            .filter(|b| *b < 32)
            .ok_or_else(|| bad("bit"))?;
        let (kind, extra) = match kind.strip_suffix('?') {
            Some(k) => (k, true),
            None => (kind, false),
        };
        let mut b = Beat {
            line,
            step,
            bit,
            track: track.parse().map_err(|_| bad("track"))?,
            order: order.parse().map_err(|_| bad("order"))?,
            kind: Kind::Talk,
            zone: zone.parse().map_err(|_| bad("zone"))?,
            actor: match actor {
                "-" => 0,
                id => u32::from_str_radix(id, 16).map_err(|_| bad("actor"))?,
            },
            name,
            at: place(&format!("{x},{y},{z}")).ok_or_else(|| bad("place"))?,
            event: match event {
                "-" => None,
                e => Some(e.parse().map_err(|_| bad("event"))?),
            },
            params: params(sent).ok_or_else(|| bad("parameters"))?,
            extra,
            gives: Vec::new(),
            takes: Vec::new(),
            needs: Vec::new(),
            item: None,
            gift: None,
            gil: 0,
            rank: 0,
            branch: 0,
            nation: false,
            pay: 0,
            second: false,
            last: None,
            pad: 0.,
            carried: false,
            sealed: false,
            after: None,
            text,
        };
        let (mut field, mut radius) = (None, None);
        for arg in args.split_whitespace().filter(|a| *a != "-") {
            let (k, v) = arg.split_once('=').unwrap_or((arg, ""));
            let bad = || bad(arg);
            match k {
                "give" => b.gives.push(key(v).ok_or_else(bad)?),
                "take" => b.takes.push(key(v).ok_or_else(bad)?),
                "need" => b.needs.push(key(v).ok_or_else(bad)?),
                "item" => b.item = Some(v.parse().map_err(|_| bad())?),
                "gift" => b.gift = Some(v.parse().map_err(|_| bad())?),
                "gil" => b.gil = v.parse().map_err(|_| bad())?,
                "rank" => b.rank = v.parse().map_err(|_| bad())?,
                "branch" => b.branch = v.parse().map_err(|_| bad())?,
                "last" => b.last = Some(v.parse().map_err(|_| bad())?),
                "field" => field = Some(v.parse::<usize>().map_err(|_| bad())?),
                "radius" => radius = Some(v.parse::<f32>().map_err(|_| bad())?),
                "nation" => b.nation = true,
                "pay" => b.pay = v.parse().map_err(|_| bad())?,
                "second" => b.second = true,
                "carried" => b.carried = true,
                "sealed" => (b.carried, b.sealed) = (true, true),
                "after" => b.after = Some(place(v).ok_or_else(bad)?),
                _ => return Err(bad()),
            }
        }
        b.kind = match kind {
            "talk" => Kind::Talk,
            "arrive" => Kind::Arrive,
            "walk" => Kind::Walk(radius.filter(|r| *r > 0.).ok_or_else(|| bad("radius"))?),
            "fight" => {
                b.pad = radius.unwrap_or(0.);
                Kind::Fight(field.ok_or_else(|| bad("field"))?)
            }
            _ => return Err(bad("kind")),
        };
        check(&b).map_err(|e| bad(&e))?;
        if out
            .iter()
            .any(|o| (o.line, o.step, o.bit) == (b.line, b.step, b.bit))
        {
            return Err(bad("bit used twice"));
        }
        out.push(b);
    }
    if out.is_empty() {
        return Err("story-beats.tsv is empty".into());
    }
    Ok(out)
}

fn check(b: &Beat) -> Result<(), String> {
    if usize::from(b.step) >= b.line.steps().len() {
        return Err("no such mission".into());
    }
    if !b.track.is_ascii_lowercase() || b.text.is_empty() || b.name.is_empty() {
        return Err("track, name and text".into());
    }
    let person = matches!(b.kind, Kind::Talk | Kind::Fight(_));
    if person != (b.actor != 0) {
        return Err("only a talk and a fight have an actor".into());
    }
    if let Kind::Fight(i) = b.kind {
        let f = b.line.fields().get(i).ok_or("no such battlefield")?;
        if f.step != b.step || b.extra {
            return Err("a fight of another mission".into());
        }
        if b.carried && (f.remote() || f.opponents.is_empty()) {
            return Err("nobody to carry the character to".into());
        }
        if b.event.is_some() != (b.pad > 0.) {
            return Err("a teleporter pad asks, no other entrance does".into());
        }
    } else if b.carried || b.after.is_some() {
        return Err("only a fight carries".into());
    }
    if b.second && (b.kind == Kind::Arrive || b.event.is_none()) {
        return Err("no event of the second table".into());
    }
    if b.branch != 0 && b.line != Line::Promathia {
        return Err("a branch of another line".into());
    }
    Ok(())
}

pub fn beats() -> &'static [Beat] {
    static TABLE: OnceLock<Vec<Beat>> = OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).expect("content/lsb/story-beats.tsv"))
}

/// The beats of mission `step` of `line`.
pub fn of(line: Line, step: u8) -> impl Iterator<Item = &'static Beat> {
    beats()
        .iter()
        .filter(move |b| b.line == line && b.step == step)
}

/// Whether mission `step` of `line` is played by this table.
pub fn covers(line: Line, step: u8) -> bool {
    of(line, step).next().is_some()
}

/// Where a line stands in its mission in progress.
#[derive(Clone, Copy)]
pub struct Progress<'a> {
    pub line: Line,
    pub step: u8,
    /// The saved bits of the beats done.
    pub done: u32,
    /// Chains of Promathia's branch bits.
    pub branches: u16,
    /// Whether the line's battlefield is won.
    pub won: &'a dyn Fn(usize) -> bool,
}

impl Progress<'_> {
    /// Done by itself: its bit, its fight or its branch.
    fn own(&self, b: &Beat) -> bool {
        self.done & (1 << b.bit) != 0
            || matches!(b.kind, Kind::Fight(i) if (self.won)(i))
            || b.branch != 0 && self.branches & b.branch == b.branch
    }
    /// Done: by itself, or behind a later beat of its track (a save that won
    /// the mission's fight before this table does not go back for the talks
    /// that led to it).
    pub fn finished(&self, b: &Beat) -> bool {
        self.own(b)
            || of(self.line, self.step).any(|o| {
                !o.extra
                    && (o.track == b.track && o.order > b.order || o.track == 'z' && b.track != 'z')
                    && self.own(o)
            })
    }
    /// The beats the mission still waits for.
    pub fn remaining(&self) -> impl Iterator<Item = &'static Beat> + '_ {
        of(self.line, self.step).filter(|b| !b.extra && !self.finished(b))
    }
    /// The beats that can be done now: of each track the first place not
    /// done, and the scenes beside it.
    pub fn open(&self) -> Vec<&'static Beat> {
        let left: Vec<_> = self.remaining().collect();
        let last = left.iter().all(|b| b.track == 'z');
        of(self.line, self.step)
            .filter(|b| (b.track != 'z' || last) && !self.finished(b))
            .filter(|b| {
                left.iter()
                    .filter(|o| o.track == b.track)
                    .map(|o| o.order)
                    .min()
                    == Some(b.order)
            })
            .collect()
    }
}

/// A way inside one area that an owned event takes.
#[derive(Clone, Debug, PartialEq)]
pub struct Passage {
    pub zone: u16,
    /// Examined, or walked onto (0).
    pub actor: u32,
    pub name: &'static str,
    /// Engine frame.
    pub at: Vec3,
    /// Yalms around [`Self::at`] that take the character (walked onto).
    pub radius: f32,
    pub event: Option<u16>,
    /// The row of the event's menu that takes this way (0 is "Yes."). Rows of
    /// one place and event are the ways of one menu.
    pub answer: i32,
    pub to: Vec3,
    pub heading: f32,
    /// Open from the first of these missions to before the second.
    pub open: (Line, u8, u8),
}

fn parse_passages(text: &'static str) -> Result<Vec<Passage>, String> {
    let mut out: Vec<Passage> = Vec::new();
    for (n, row) in rows(text) {
        let bad = |what: &str| format!("story-passages.tsv line {}: {what}", n + 1);
        let f: Vec<&'static str> = row.split('\t').collect();
        let [zone, actor, name, at, radius, event, to, heading, line, from, until] = f[..] else {
            return Err(bad("eleven columns"));
        };
        let p = Passage {
            zone: zone.parse().map_err(|_| bad("zone"))?,
            actor: match actor {
                "-" => 0,
                id => u32::from_str_radix(id, 16).map_err(|_| bad("actor"))?,
            },
            name,
            at: place(at).ok_or_else(|| bad("place"))?,
            radius: radius.parse().map_err(|_| bad("radius"))?,
            event: match event.split(':').next().unwrap_or(event) {
                "-" => None,
                e => Some(e.parse().map_err(|_| bad("event"))?),
            },
            answer: match event.split_once(':') {
                None => 0,
                Some((_, a)) => a.parse().map_err(|_| bad("answer"))?,
            },
            to: place(to).ok_or_else(|| bad("arrival"))?,
            heading: heading.parse().map_err(|_| bad("heading"))?,
            open: (
                Line::parse(line).ok_or_else(|| bad("line"))?,
                from.parse().map_err(|_| bad("from"))?,
                until.parse().map_err(|_| bad("until"))?,
            ),
        };
        if p.open.1 >= p.open.2
            || p.heading.abs() > std::f32::consts::PI
            || (p.actor == 0) != (p.radius > 0.)
        {
            return Err(bad("values"));
        }
        out.push(p);
    }
    Ok(out)
}

pub fn passages() -> &'static [Passage] {
    static TABLE: OnceLock<Vec<Passage>> = OnceLock::new();
    TABLE.get_or_init(|| parse_passages(PASSAGE_SOURCE).expect("content/lsb/story-passages.tsv"))
}

/// Whether owned event `event` of `zone` asks about a passage or a fight's
/// teleporter pad: its menu is answered by the row taken (zone work 0x1000, 0 "Yes."), not by the value
/// other offers leave.
pub fn asks(zone: u16, event: u16) -> bool {
    passages()
        .iter()
        .any(|p| p.zone == zone && p.event == Some(event))
        || beats()
            .iter()
            .any(|b| b.pad > 0. && b.zone == zone && b.event == Some(event))
}

/// What is examined in `zone` for the beats and the passages: the actor, its
/// name and its place.
pub fn actors(zone: u16) -> impl Iterator<Item = (u32, &'static str, Vec3)> {
    beats()
        .iter()
        .filter(move |b| b.zone == zone && b.actor != 0)
        .map(|b| (b.actor, b.name, b.at))
        .chain(
            passages()
                .iter()
                .filter(move |p| p.zone == zone && p.actor != 0)
                .map(|p| (p.actor, p.name, p.at)),
        )
}

/// Whether `id` is examined for a beat or a passage.
pub fn is_actor(id: u32) -> bool {
    actors(((id >> 12) & 0xfff) as u16).any(|(a, _, _)| a == id)
}

/// Guilloud of Carpenters' Landing, who wakes what the mission fights: the
/// one person the beats place that no table of residents holds.
pub const GUILLOUD: u32 = 0x0100_2154;

/// How `id` is drawn where the beats or the passages put it: a person, or an
/// object. `None` for an actor that is not theirs.
pub fn kind(zone: u16, id: u32) -> Option<crate::session_actors::SessionKind> {
    use crate::session_actors::SessionKind;
    actors(zone).any(|(a, _, _)| a == id).then(|| {
        if id == GUILLOUD || crate::lsb_npcs::field_look(id).is_some() {
            SessionKind::Figure
        } else {
            SessionKind::Object
        }
    })
}

/// Whether `id` is a door, circle, ladder or the like of the beats or the
/// passages, which the area itself draws: no body is drawn there. A "???" is
/// shown as a quest's is.
pub fn drawn_by_its_area(id: u32) -> bool {
    let zone = ((id >> 12) & 0xfff) as u16;
    crate::lsb_npcs::row(id).is_none()
        && kind(zone, id) == Some(crate::session_actors::SessionKind::Object)
        && actors(zone).any(|(a, name, _)| a == id && name != "???")
}

/// The people only the engine put in the story, at places the beats no longer
/// use: Esha'ntarl in the Hall of the Gods, Aldo and Zeid in Ru'Aun Gardens
/// and the Celestial Nexus. They stay away while the beats are played.
pub fn stand_in(id: u32) -> bool {
    use crate::zilart_missions as zm;
    [
        zm::ESHANTARL,
        zm::RU_AUN_ALDO,
        zm::RU_AUN_ZEID,
        zm::NEXUS_ZEID,
        zm::NEXUS_ALDO,
    ]
    .contains(&id)
        && !is_actor(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3Swizzles;

    fn at<'a>(
        line: Line,
        step: u8,
        done: u32,
        branches: u16,
        won: &'a dyn Fn(usize) -> bool,
    ) -> Progress<'a> {
        Progress {
            line,
            step,
            done,
            branches,
            won,
        }
    }

    #[test]
    fn the_tables_parse_and_every_row_belongs() {
        assert!(beats().len() > 200, "{} beats", beats().len());
        assert!(passages().len() >= 36, "{} passages", passages().len());
        for b in beats() {
            // Something is asked for in every mission of the table, and the
            // engine says what.
            assert!(of(b.line, b.step).any(|o| !o.extra), "{b:?}");
            assert!(b.text.ends_with(['.', '"']), "{b:?}");
            assert!(b.text.is_ascii(), "{b:?}");
        }
        for text in [
            "zilart\t0\t0\tz\t1\ttalk\t252\t-\tx\t0\t0\t0\t1\t-\t-\tGo.",
            "zilart\t99\t0\tz\t1\tarrive\t252\t-\tx\t0\t0\t0\t1\t-\t-\tGo.",
            "zilart\t0\t32\tz\t1\tarrive\t252\t-\tx\t0\t0\t0\t1\t-\t-\tGo.",
            "zilart\t0\t0\tz\t1\tarrive\t252\t-\tx\t0\t0\t0\t1\t-\tgive=Nothing\tGo.",
            "zilart\t0\t0\tz\t1\tfight\t252\t1\tx\t0\t0\t0\t1\t-\tfield=3\tGo.",
            "cop\t0\t0\tz\t1\tarrive\t252\t-\tx\t0\t0\t0\t1\t-\tsecond\tGo.",
        ] {
            assert!(parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_mission_s_beats_include_its_fights_and_end() {
        for line in Line::ALL {
            for step in 0..line.steps().len() as u8 {
                if !covers(line, step) {
                    continue;
                }
                // Every fight that decides the mission is one of its beats,
                // but the authored outcomes of catalogs without the arena.
                for (i, f) in line.fields().iter().enumerate() {
                    if f.step == step && f.fought() {
                        assert!(
                            of(line, step).any(|b| b.kind == Kind::Fight(i)),
                            "{line:?} {step}: {}",
                            f.name
                        );
                    }
                }
                // Done one at a time, in the order they open, they end.
                let (mut done, mut won) = (0u32, Vec::new());
                for _ in 0..40 {
                    let now = {
                        let is_won = |i: usize| won.contains(&i);
                        let p = at(line, step, done, 0, &is_won);
                        if p.remaining().next().is_none() {
                            break;
                        }
                        p.open()
                    };
                    let b = now.iter().find(|b| !b.extra).expect("one is open");
                    match b.kind {
                        Kind::Fight(i) => won.push(i),
                        _ => done |= 1 << b.bit,
                    }
                }
                let is_won = |i: usize| won.contains(&i);
                assert_eq!(at(line, step, done, 0, &is_won).remaining().count(), 0);
            }
        }
    }

    #[test]
    fn a_later_beat_counts_the_earlier_ones_as_done() {
        // Ark Angels won by a save from before the table: the scene in the
        // Shrine is behind it.
        let won = |i: usize| i == 3;
        assert_eq!(at(Line::Zilart, 13, 0, 0, &won).remaining().count(), 0);
        // Three Paths: the saved path bits stand for the talks that set them.
        let paths = crate::mission_line::LOUVERANCE_PATH
            | crate::mission_line::TENZEN_PATH
            | crate::mission_line::ULMIA_PATH;
        let none = |_: usize| false;
        let p = at(
            Line::Promathia,
            crate::mission_line::THREE_PATHS,
            0,
            paths,
            &none,
        );
        assert_eq!(p.remaining().count(), 0);
        let begun = at(
            Line::Promathia,
            crate::mission_line::THREE_PATHS,
            0,
            crate::mission_line::TENZEN_CARBUNCLE,
            &none,
        );
        // One beat of each of the three paths.
        assert_eq!(begun.open().len(), 3);
    }

    #[test]
    fn a_passage_goes_somewhere_else() {
        for p in passages() {
            assert!(
                p.actor != 0 || p.to.xz().distance(p.at.xz()) > p.radius,
                "{p:?} arrives on itself"
            );
        }
    }
}
