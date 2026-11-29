//! Automatic eye blinks and lip flap (SPEC-event-actor-flags §6, re688).
//!
//! The client gives every skeleton actor two face timers:
//! - **Blink** (op 0x81's byte, on by default): a countdown starts at 120
//!   ticks; each frame it loses the frame time, and when it falls below zero
//!   it is reloaded with a random 0..479 ticks and the model plays its `eye3`
//!   face motion once.
//! - **Lip flap** (op 0x7C's bit, on by default): speaking a line queues
//!   `(characters + 20) / 20` mouth movements. While movements remain, a
//!   countdown (starting at 0) loses the frame time; below zero it plays the
//!   talk shape (`mou4` unless the actor names another) and reloads 142
//!   ticks. With the bit clear the queue is dropped and the mouth eases back
//!   to rest over 8 ticks.
//!
//! The client draws its random reload from the C runtime's shared `rand()`.
//! The engine draws it from a hash of the actor id and the blink's ordinal,
//! so the same actor on the same clock always blinks at the same ticks
//! (strict checks and recertification reports stay byte-stable).
//!
//! Every time here is in 60 Hz ticks on the caller's clock (the event clock
//! in cutscenes, the field clock in play).

/// The blink countdown's first value (ticks after the model is created).
pub const BLINK_FIRST: f32 = 120.;
/// Reloads are uniform in `0..BLINK_SPAN` ticks.
pub const BLINK_SPAN: u32 = 480;
/// Ticks between mouth movements.
pub const MOUTH_INTERVAL: f32 = 142.;
/// Characters per queued mouth movement.
pub const CHARS_PER_MOUTH: usize = 20;
/// Blink face motion: slot 3, blend-in 1 tick.
pub const BLINK_MOTION: [u8; 4] = *b"eye3";
pub const BLINK_BLEND: f32 = 1.;
/// The default talk shape (the actor's mouth name field defaults to it):
/// slot 4, blend-in 8 ticks.
pub const MOUTH_MOTION: [u8; 4] = *b"mou4";
pub const MOUTH_BLEND: f32 = 8.;
/// The client's fallback when the talk shape is missing: overlay slot 6,
/// blend-in 16, blend-out 8. No owned PC skeleton file carries it.
pub const MOUTH_FALLBACK: [u8; 4] = *b"mou6";
/// Clearing lip flap fades the mouth slot out over this many ticks.
pub const MOUTH_REST: f32 = 8.;

/// How an event message window drives its speaker's lip flap.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SpeechRule {
    /// re688: every page shown queues that page's movements, and closing
    /// the window leaves the queue to run out. Kept for comparison
    /// (`FFXI_FACE_SPEECH=page`).
    Page,
    /// re699, as the client plays it (SPEC-event-actor-flags §6.6): the
    /// message queues once, counting the text of all its pages, and closing
    /// the window drops the speaker's remaining movements and eases the
    /// mouth to rest. The default since re702.
    #[default]
    Message,
}

impl SpeechRule {
    /// The `FFXI_FACE_SPEECH` value: unset, empty or `message` keeps the
    /// default, [`SpeechRule::Message`]; `page` selects re688's
    /// [`SpeechRule::Page`]. Anything else is refused.
    pub fn parse(value: Option<&str>) -> Result<Self, String> {
        match value.map(str::trim) {
            None | Some("") | Some("message") => Ok(Self::Message),
            Some("page") => Ok(Self::Page),
            Some(other) => Err(format!(
                "FFXI_FACE_SPEECH must be page or message, not {other:?}"
            )),
        }
    }
}

/// The text a message's speaker voices under `rule` when page `page` of
/// `pages` is first shown; `None` when that page queues nothing.
pub fn voiced_text<'a>(
    rule: SpeechRule,
    pages: impl IntoIterator<Item = &'a str>,
    page: usize,
) -> Option<String> {
    let mut pages = pages.into_iter();
    match rule {
        SpeechRule::Page => pages.nth(page).map(str::to_owned),
        SpeechRule::Message => (page == 0).then(|| pages.collect()),
    }
}

/// Mouth movements a spoken line queues: one per 20 characters, plus one
/// (a multibyte character counts once, as the client counts it).
pub fn mouth_movements(text: &str) -> u16 {
    let chars = text.chars().count();
    ((chars + CHARS_PER_MOUTH) / CHARS_PER_MOUTH).min(usize::from(u16::MAX)) as u16
}

/// The `k`th blink reload of actor `seed`, in `0..BLINK_SPAN` ticks.
pub fn blink_reload(seed: u32, k: u32) -> f32 {
    // splitmix-style finaliser over (seed, k): stable and well spread.
    let mut z = (u64::from(seed) << 32 | u64::from(k)).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z % u64::from(BLINK_SPAN)) as f32
}

/// When the face motions last started, on the caller's clock.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FacePose {
    /// The latest `eye3` start.
    pub blink: Option<f32>,
    /// The latest talk-shape start.
    pub mouth: Option<f32>,
    /// When lip flap was last cleared while a mouth had played.
    pub mouth_rest: Option<f32>,
}

impl FacePose {
    /// Ticks since each start at `now` (a start in the future is ignored).
    pub fn at(&self, now: f32) -> FaceFrame {
        let since = |t: Option<f32>| t.map(|t| now - t).filter(|d| d.is_finite() && *d >= 0.);
        let mouth = since(self.mouth);
        FaceFrame {
            blink: since(self.blink),
            mouth,
            // Only a rest after the latest movement fades it.
            mouth_rest: since(self.mouth_rest).filter(|r| mouth.is_some_and(|m| *r <= m)),
        }
    }
}

/// Ticks since each face motion started.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FaceFrame {
    pub blink: Option<f32>,
    pub mouth: Option<f32>,
    pub mouth_rest: Option<f32>,
}

/// One actor's face timers.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    seed: u32,
    countdown: f32,
    draws: u32,
    queue: u16,
    mouth_countdown: f32,
    pose: FacePose,
    /// Counts for reports: blinks and mouth movements started, lines spoken.
    pub blinks: u32,
    pub mouths: u32,
    pub lines: u32,
}

impl Face {
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            countdown: BLINK_FIRST,
            draws: 0,
            queue: 0,
            mouth_countdown: 0.,
            pose: FacePose::default(),
            blinks: 0,
            mouths: 0,
            lines: 0,
        }
    }
    pub fn seed(&self) -> u32 {
        self.seed
    }
    pub fn pose(&self) -> FacePose {
        self.pose
    }
    /// Mouth movements still queued.
    pub fn queued(&self) -> u16 {
        self.queue
    }
    /// The actor speaks `text`: replace the queue and restart its countdown.
    pub fn speak(&mut self, text: &str) {
        self.queue = mouth_movements(text);
        self.mouth_countdown = 0.;
        self.lines += 1;
    }
    /// The line is over at `now` (re699): drop the queued movements and
    /// ease a mouth that played since the last rest back over
    /// [`MOUTH_REST`] ticks. The client does this when op 0x7C's bit is
    /// clear, and when an event message window closes (op 0x23, for the
    /// message's speaker).
    pub fn hush(&mut self, now: f32) {
        if self.queue > 0
            || self
                .pose
                .mouth
                .is_some_and(|m| self.pose.mouth_rest.is_none_or(|r| r < m))
        {
            self.pose.mouth_rest = Some(now);
        }
        self.queue = 0;
        self.mouth_countdown = 0.;
    }
    /// One frame of `dt` ticks ending at `now`. `blink` is op 0x81's byte
    /// (and the actor may blink in its current state); `lip_flap` op 0x7C's
    /// bit.
    pub fn advance(&mut self, now: f32, dt: f32, blink: bool, lip_flap: bool) {
        if !dt.is_finite() || dt <= 0. || !now.is_finite() {
            return;
        }
        if blink {
            self.countdown -= dt;
            if self.countdown < 0. {
                self.countdown = blink_reload(self.seed, self.draws);
                self.draws = self.draws.wrapping_add(1);
                self.pose.blink = Some(now);
                self.blinks += 1;
            }
        }
        if !lip_flap {
            self.hush(now);
        } else if self.queue > 0 {
            self.mouth_countdown -= dt;
            if self.mouth_countdown < 0. {
                self.pose.mouth = Some(now);
                self.queue -= 1;
                self.mouth_countdown = MOUTH_INTERVAL;
                self.mouths += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(seed: u32, frames: usize, dt: f32) -> Vec<f32> {
        let mut face = Face::new(seed);
        let mut starts = vec![];
        let mut now = 0.;
        for _ in 0..frames {
            now += dt;
            face.advance(now, dt, true, true);
            if let Some(t) = face.pose().blink.filter(|t| *t == now) {
                starts.push(t);
            }
        }
        starts
    }

    #[test]
    fn blinks_start_after_120_ticks_then_reload_0_to_479_deterministically() {
        let a = run(0x0100_2001, 6000, 2.);
        assert_eq!(a, run(0x0100_2001, 6000, 2.), "same actor, same clock");
        assert_ne!(a, run(0x0100_2002, 6000, 2.), "actors differ");
        // The countdown first drops below zero after 120 ticks.
        assert_eq!(a[0], 122.);
        for pair in a.windows(2) {
            let gap = pair[1] - pair[0];
            assert!((2. ..=482.).contains(&gap), "gap {gap}");
        }
        let reloads: Vec<_> = (0..2000).map(|k| blink_reload(7, k)).collect();
        assert!(reloads.iter().all(|r| (0. ..480.).contains(r)));
        let mean = reloads.iter().sum::<f32>() / reloads.len() as f32;
        assert!((200. ..280.).contains(&mean), "mean {mean}");
    }

    #[test]
    fn blink_off_freezes_the_countdown() {
        let mut face = Face::new(3);
        face.advance(100., 100., true, true);
        face.advance(400., 300., false, true);
        assert_eq!(face.pose().blink, None);
        face.advance(421., 21., true, true);
        assert_eq!(face.pose().blink, Some(421.));
    }

    #[test]
    fn speaking_queues_one_mouth_per_20_characters_142_ticks_apart() {
        assert_eq!(mouth_movements(""), 1);
        assert_eq!(mouth_movements("0123456789012345678"), 1);
        assert_eq!(mouth_movements("01234567890123456789"), 2);
        assert_eq!(
            mouth_movements("ああああああああああああああああああああ"),
            2
        );
        let mut face = Face::new(1);
        face.speak(&"x".repeat(45));
        assert_eq!(face.queued(), 3);
        let mut starts = vec![];
        for tick in 1..=600 {
            face.advance(tick as f32, 1., false, true);
            if face.pose().mouth == Some(tick as f32) {
                starts.push(tick);
            }
        }
        assert_eq!(starts, vec![1, 144, 287]);
        assert_eq!((face.mouths, face.lines), (3, 1));
    }

    #[test]
    fn clearing_lip_flap_drops_the_queue_and_rests_the_mouth() {
        let mut face = Face::new(1);
        face.speak(&"x".repeat(80));
        face.advance(1., 1., true, true);
        face.advance(2., 1., true, false);
        assert_eq!(face.queued(), 0);
        let frame = face.pose().at(5.);
        assert_eq!(frame.mouth, Some(4.));
        assert_eq!(frame.mouth_rest, Some(3.));
        face.advance(400., 398., true, true);
        assert_eq!(face.pose().mouth, Some(1.), "nothing more plays");
        // Speaking with the bit clear shows no mouth at all.
        let mut quiet = Face::new(1);
        quiet.speak("hello");
        quiet.advance(1., 1., true, false);
        assert_eq!(quiet.pose().mouth, None);
        assert_eq!(quiet.mouths, 0);
    }

    #[test]
    fn hush_ends_the_line_like_a_cleared_bit_and_a_new_line_speaks_again() {
        let mut face = Face::new(9);
        face.speak(&"x".repeat(60));
        face.advance(1., 1., true, true);
        assert_eq!((face.queued(), face.mouths), (3, 1));
        face.hush(30.);
        assert_eq!(face.queued(), 0);
        let frame = face.pose().at(34.);
        assert_eq!((frame.mouth, frame.mouth_rest), (Some(33.), Some(4.)));
        // Nothing more plays, and a second hush does not restart the fade.
        face.advance(400., 370., true, true);
        face.hush(401.);
        assert_eq!(face.pose().mouth_rest, Some(30.));
        assert_eq!(face.mouths, 1);
        // A new line plays at once and is not faded by the old rest.
        face.speak("again");
        face.advance(402., 1., true, true);
        let frame = face.pose().at(402.);
        assert_eq!((frame.mouth, frame.mouth_rest), (Some(0.), None));
        // Hushing a silent face rests nothing.
        let mut quiet = Face::new(9);
        quiet.hush(5.);
        assert_eq!(quiet.pose(), FacePose::default());
    }

    #[test]
    fn speech_rules_voice_each_page_or_the_whole_message_once() {
        let pages = ["0123456789", "abcdefghijklmnopqrstuvwxyz", "!"];
        let page = |n| voiced_text(SpeechRule::Page, pages, n);
        assert_eq!(page(0).as_deref(), Some("0123456789"));
        assert_eq!(page(2).as_deref(), Some("!"));
        assert_eq!(page(3), None);
        let message = |n| voiced_text(SpeechRule::Message, pages, n);
        let whole = message(0).unwrap();
        assert_eq!(whole.chars().count(), 37);
        assert_eq!(mouth_movements(&whole), 2);
        assert_eq!((message(1), message(2)), (None, None));
        // The page rule queues 1 + 2 + 1 movements for the same message.
        let per_page: u16 = (0..3).map(|n| mouth_movements(&page(n).unwrap())).sum();
        assert_eq!(per_page, 4);
        // re702: the client's message rule is the default; `page` keeps
        // re688's rule selectable.
        assert_eq!(SpeechRule::default(), SpeechRule::Message);
        assert_eq!(SpeechRule::parse(None), Ok(SpeechRule::Message));
        assert_eq!(SpeechRule::parse(Some("")), Ok(SpeechRule::Message));
        assert_eq!(
            SpeechRule::parse(Some(" message ")),
            Ok(SpeechRule::Message)
        );
        assert_eq!(SpeechRule::parse(Some("page")), Ok(SpeechRule::Page));
        assert!(SpeechRule::parse(Some("Message")).is_err());
        assert!(SpeechRule::parse(Some("pages")).is_err());
    }
}
