//! The body's presentation of a two-hand (hand-to-hand) round on an
//! original-clip body: one swing per fist, each played at its own pace.
//!
//! ENGINE-AUTHORED. The world lands a round's two hands at elapsed ticks 15
//! and 21 (`world_core::practice`, authored gameplay timing that the
//! hand-to-hand rules' identity carries). A swing reaches its contact (its
//! routine's result hand-off, `dada`) 30 to 44 ticks after its clip starts
//! (owned data), so two whole swings cannot land six ticks apart: 0.142.0
//! started each swing that late into its clip that its contact met the
//! world's impact, which cut most of each wind-up and showed the second
//! fist a tenth of a second after the first (tester: "way too fast"). This
//! presentation therefore:
//!
//! - plays the bank's first main-hand swing (`ati0`) for the first hand and
//!   its first off-hand swing (`bti0`) for the second, every round, so the
//!   right fist lands and then the left ([`swings`]). Of the ordinary banks
//!   only the hand-to-hand ones hold off-hand swings (owned data); the
//!   bare-handed bank borrows the body's hand-to-hand ones at bake time, and
//!   a dual wielder's bank has the left hand's (`asset_cache::original_dual`),
//!   so its two weapons swing in the same way. A bank without them (a cache
//!   baked before them) plays its first and second main-hand swings;
//! - plays every swing at its own rate (its clip over its command's D, one
//!   routine tick per 60 Hz tick, as a one-hand swing plays) and lands the
//!   fists at their own presented contacts, [`FIRST_CONTACT`] and
//!   [`SECOND_CONTACT`] ticks into the round, half a second apart. A swing
//!   starts so that its contact (its routine's result hand-off when known;
//!   an off-hand swing, whose routine's hand-off is not loaded, takes the
//!   first swing's contact at the same share of its own span,
//!   [`Fist::borrow`]) meets its presented contact; only a wind-up longer
//!   than the time before that contact is trimmed at its start. The second
//!   swing never starts before the first fist has landed. With no known
//!   contact a swing starts at the round's start (the first) or at the
//!   first fist's contact (the second);
//! - weighs the first swing in from the stance over its blend-in, and the
//!   second in over the first over its blend-in (shortened so it is fully
//!   in by its contact), while the first keeps playing underneath. Every
//!   weight is continuous, so the body never jumps from one pose to another
//!   in a single frame.
//!
//! The hit sparks and sounds of the two hands, and their results (log line,
//! damage number, HP), are shown at the presented contacts
//! (`crate::result_hold`, `effects::battle`), so each lands with its fist.
//! None of this is retail timing; nothing reaches the world.
use asset_cache::{character::StrikeTiming, original_armory::Armament};

/// The world's impact ticks of a two-hand round (`world_core::practice`).
pub(crate) const FIRST_HIT: f32 = 15.;
pub(crate) const SECOND_HIT: f32 = 21.;
/// ENGINE-AUTHORED: the round ticks at which the presentation lands the
/// first and the second fist. The measured contacts of the bare-handed and
/// hand-to-hand swings (32 to 42 ticks for `ati0`, about 18 to 43 for the
/// off-hand swing) mostly fit before them, so a swing keeps (nearly) all
/// of its wind-up; half a second between the fists.
pub(crate) const FIRST_CONTACT: f32 = 30.;
pub(crate) const SECOND_CONTACT: f32 = 60.;
/// The battle swing routines (`ati0`, `ati1`) whose hit sound and spark the
/// two hands take. The off-hand routines (`bti0`, `bti1`) are not among the
/// loaded battle routines, so the second hand keeps the second swing's.
pub(crate) const ROUTINES: [u8; 2] = [0, 1];

/// Ticks between the world's impact of `hand` (0 or 1) of a two-hand round
/// and the presentation's contact of that fist: its spark, sound and result
/// wait that long.
#[cfg(test)]
pub(crate) fn presented_delay(hand: usize) -> u64 {
    let [world, shown] = if hand == 0 {
        [FIRST_HIT, FIRST_CONTACT]
    } else {
        [SECOND_HIT, SECOND_CONTACT]
    };
    (shown - world).max(0.) as u64
}

/// The swing indexes ([`Armament::swing`]) the two hands of a round play:
/// the first main-hand swing, then the first off-hand swing when the bank
/// has off-hand swings, else the second main-hand swing.
pub(crate) fn swings(off_hand: bool) -> [u8; 2] {
    if off_hand {
        [0, Armament::OFF_HAND]
    } else {
        [0, 1]
    }
}

/// One hand's swing: its bank swing index, its timing and the routine tick
/// of its contact (the swing routine's result hand-off), when known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Fist {
    pub swing: u8,
    pub timing: StrikeTiming,
    pub contact: Option<f32>,
}
impl Fist {
    /// This swing with `main`'s contact at the same share of this swing's
    /// span, when this swing's own contact is not known.
    pub fn borrow(self, main: &Fist) -> Self {
        let contact = self.contact.or_else(|| {
            let c = main.contact?;
            (main.timing.span > 0.).then_some(c / main.timing.span * self.timing.span)
        });
        Self { contact, ..self }
    }
    /// (round tick the swing starts at, routine ticks trimmed from its
    /// start) for a swing that may start no earlier than `earliest` and
    /// lands at round tick `at`. Without a known contact it starts at
    /// `earliest`, untrimmed.
    fn start(&self, earliest: f32, at: f32) -> (f32, f32) {
        match self.contact {
            Some(c) => {
                let c = c.clamp(0., self.timing.span);
                let start = at - c;
                if start >= earliest {
                    (start, 0.)
                } else {
                    (earliest, earliest - start)
                }
            }
            None => (earliest, 0.),
        }
    }
    /// The swing's own weight `ticks` routine ticks in: held until its D
    /// ends, then out over its blend-out.
    fn out(&self, ticks: f32) -> f32 {
        1. - ((ticks - self.timing.span) / self.timing.blend_out.max(1.)).clamp(0., 1.)
    }
    fn end(&self) -> f32 {
        self.timing.span + self.timing.blend_out.max(1.)
    }
}

/// A two-hand round's swings, `elapsed` ticks after the round began.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Pair {
    pub elapsed: f32,
    pub fists: [Fist; 2],
}
impl Pair {
    pub fn new(fists: [Fist; 2]) -> Self {
        Self { elapsed: 0., fists }
    }
    pub fn advance(&mut self, ticks: f32) {
        if ticks.is_finite() && ticks > 0. {
            self.elapsed += ticks;
        }
    }
    /// Each swing's (start round tick, trimmed routine ticks).
    fn starts(&self) -> [(f32, f32); 2] {
        [
            self.fists[0].start(0., FIRST_CONTACT),
            self.fists[1].start(FIRST_CONTACT, SECOND_CONTACT),
        ]
    }
    /// The first hand's ramp in from the stance: its blend-in.
    fn first_ramp(&self) -> f32 {
        self.fists[0].timing.blend_in.max(1.)
    }
    /// The second hand's ramp in over the first: its blend-in, shortened so
    /// it is fully in when its fist lands.
    fn second_ramp(&self, start: f32) -> f32 {
        self.fists[1]
            .timing
            .blend_in
            .clamp(1., (SECOND_CONTACT - start).max(1.))
    }
    /// The swings to lay over the body, oldest first: (bank swing, routine
    /// ticks into it, weight).
    pub fn layers(&self) -> [(u8, f32, f32); 2] {
        let [first, second] = self.fists;
        let [(start1, trim1), (start2, trim2)] = self.starts();
        let e = self.elapsed.max(0.);
        let since1 = (e - start1).max(0.);
        let since2 = (e - start2).max(0.);
        let first_ticks = trim1 + since1;
        let second_ticks = trim2 + since2;
        let handoff = (since2 / self.second_ramp(start2)).clamp(0., 1.);
        // The first swing retires under the second as the second comes in.
        let first_weight =
            (since1 / self.first_ramp()).clamp(0., 1.) * first.out(first_ticks) * (1. - handoff);
        let second_weight = handoff * second.out(second_ticks);
        [
            (first.swing, first_ticks, first_weight),
            (second.swing, second_ticks, second_weight),
        ]
    }
    /// The second swing has played out (the body is back on its stance).
    pub fn finished(&self) -> bool {
        let (start, trim) = self.starts()[1];
        let since = self.elapsed - start;
        since > 0. && trim + since >= self.fists[1].end()
    }
    /// Routine ticks of each swing at its presented contact (for checks):
    /// the contact meets it when the contact is known and inside the clip.
    #[cfg(test)]
    fn at_contacts(&self) -> [f32; 2] {
        let [(s1, t1), (s2, t2)] = self.starts();
        [t1 + FIRST_CONTACT - s1, t2 + SECOND_CONTACT - s2]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fist(swing: u8, contact: Option<f32>) -> Fist {
        Fist {
            swing,
            timing: StrikeTiming {
                span: 80.,
                blend_in: 10.,
                blend_out: 16.,
            },
            contact,
        }
    }
    /// Weights over a round sampled every `step` ticks until it finishes.
    fn run(mut pair: Pair, step: f32) -> Vec<[(u8, f32, f32); 2]> {
        let mut out = vec![pair.layers()];
        while !pair.finished() {
            pair.advance(step);
            out.push(pair.layers());
            assert!(out.len() < 10_000);
        }
        out
    }

    #[test]
    fn each_contact_meets_its_presented_contact() {
        let pair = Pair::new([fist(0, Some(33.)), fist(1, Some(27.))]);
        assert_eq!(pair.at_contacts(), [33., 27.]);
        // Both hands are fully in at their contacts.
        let mut p = pair;
        p.advance(FIRST_CONTACT);
        assert_eq!(p.layers()[0].2, 1.);
        assert_eq!(p.layers()[0].1, 33.);
        p.advance(SECOND_CONTACT - FIRST_CONTACT);
        assert_eq!(p.layers()[1], (1, 27., 1.));
        assert_eq!(p.layers()[0].2, 0.);
    }

    /// Tester (0.142.0-rc4, Monk): the punches looked far too fast. A
    /// swing plays one routine tick per tick, keeps its wind-up when it
    /// fits before its contact, and the fists land half a second apart.
    #[test]
    fn each_swing_plays_at_its_own_rate_with_its_wind_up() {
        // A long wind-up pair (authored values of the measured size): a
        // main swing with its contact, an off-hand swing borrowing it.
        let main = Fist {
            swing: 0,
            timing: StrikeTiming {
                span: 94.,
                blend_in: 10.,
                blend_out: 20.,
            },
            contact: Some(42.),
        };
        let off = Fist {
            swing: Armament::OFF_HAND,
            timing: StrikeTiming {
                span: 86.,
                blend_in: 10.,
                blend_out: 20.,
            },
            contact: None,
        }
        .borrow(&main);
        let frames = run(Pair::new([main, off]), 1.);
        for w in frames.windows(2) {
            for layer in 0..2 {
                let rate = w[1][layer].1 - w[0][layer].1;
                assert!(rate == 0. || (rate - 1.).abs() < 1e-4, "{w:?}");
            }
        }
        let pair = Pair::new([main, off]);
        // Most of each wind-up plays: 12 of 42 ticks trimmed from the first,
        // under 9 of about 38 from the second (0.142.0-rc4 trimmed 27 and
        // over 32).
        let [(_, trim1), (start2, trim2)] = pair.starts();
        assert_eq!(trim1, 12.);
        assert!(trim2 < 9., "{trim2}");
        // The second swing starts no earlier than the first fist lands.
        assert!(start2 >= FIRST_CONTACT);
        assert_eq!(SECOND_CONTACT - FIRST_CONTACT, 30.);
        // A swing whose wind-up fits plays all of it.
        let short = Pair::new([fist(0, Some(20.)), fist(1, Some(20.))]);
        assert_eq!(short.starts(), [(10., 0.), (40., 0.)]);
        assert_eq!(short.at_contacts(), [20., 20.]);
        // The whole round, follow-through and blend-out included, lasts
        // about two seconds: the second swing's D after it starts.
        let ticks = frames.len() as f32;
        assert!((start2 - trim2 + 86. + 20. - ticks).abs() <= 2., "{ticks}");
    }

    #[test]
    fn an_unknown_contact_starts_the_swing_at_its_earliest() {
        let pair = Pair::new([fist(0, None), fist(1, None)]);
        assert_eq!(pair.starts(), [(0., 0.), (FIRST_CONTACT, 0.)]);
        assert_eq!(pair.layers()[0].1, 0.);
        // A contact past the clip is taken as its end.
        let late = Pair::new([fist(0, Some(500.)), fist(1, None)]);
        assert_eq!(late.layers()[0].1, 80. - FIRST_CONTACT);
    }

    /// The world's impacts are where they were; the sparks wait for the
    /// fists.
    #[test]
    fn the_sparks_wait_for_the_presented_contacts() {
        assert_eq!((FIRST_HIT, SECOND_HIT), (15., 21.));
        assert_eq!(presented_delay(0), 15);
        assert_eq!(presented_delay(1), 39);
        assert_eq!(FIRST_HIT + presented_delay(0) as f32, FIRST_CONTACT);
        assert_eq!(SECOND_HIT + presented_delay(1) as f32, SECOND_CONTACT);
    }

    #[test]
    fn the_round_starts_and_ends_on_the_stance() {
        for contacts in [[Some(33.), Some(27.)], [None, None], [Some(50.), Some(20.)]] {
            let pair = Pair::new([fist(0, contacts[0]), fist(1, contacts[1])]);
            let frames = run(pair, 1.);
            assert_eq!(frames[0][0].2, 0., "{contacts:?}");
            assert_eq!(frames[0][1].2, 0., "{contacts:?}");
            let last = frames.last().unwrap();
            assert_eq!(last[0].2, 0., "{contacts:?}");
            assert_eq!(last[1].2, 0., "{contacts:?}");
        }
    }

    /// The handoff between the fists: no weight jumps between frames (the
    /// 0.141.0 presentation dropped the first swing's weight from its
    /// mid-swing value to nothing at the first impact).
    #[test]
    fn weights_change_smoothly_through_the_handoff() {
        for step in [0.25f32, 1., 60. / 144.] {
            for contacts in [[Some(33.), Some(27.)], [None, None], [Some(25.), Some(60.)]] {
                let pair = Pair::new([fist(0, contacts[0]), fist(1, contacts[1])]);
                let frames = run(pair, step);
                for w in frames.windows(2) {
                    for layer in 0..2 {
                        let jump = (w[1][layer].2 - w[0][layer].2).abs();
                        // The fastest ramp is a blend-in of ten ticks.
                        assert!(
                            jump <= step / 10. + 1e-4,
                            "{contacts:?} step {step} layer {layer}: {w:?}"
                        );
                    }
                    // A swing's clock never runs backwards.
                    assert!(w[1][0].1 >= w[0][0].1 && w[1][1].1 >= w[0][1].1);
                }
            }
        }
    }

    /// A two-fist round lands the main hand and then the off hand: the
    /// second hand plays the bank's off-hand swing (`bti0`), not a second
    /// main-hand swing (0.142.0 played `ati0` then `ati1`, both swung by
    /// the same arm).
    #[test]
    fn the_second_hand_plays_the_off_hand_swing() {
        let [first, second] = swings(true);
        assert_eq!(first, 0);
        assert_ne!(second & Armament::OFF_HAND, 0);
        assert_eq!(second & !Armament::OFF_HAND, 0);
        // A bank without off-hand swings keeps two different main swings.
        assert_eq!(swings(false), [0, 1]);
        // The sounds stay the loaded swing routines'.
        assert_eq!(ROUTINES, [0, 1]);
    }

    #[test]
    fn an_off_hand_swing_borrows_the_main_contact_share() {
        let main = fist(0, Some(40.));
        let mut off = fist(Armament::OFF_HAND, None);
        off.timing.span = 60.;
        assert_eq!(off.borrow(&main).contact, Some(30.));
        // Its own contact wins; nothing to borrow leaves it unknown.
        assert_eq!(fist(1, Some(5.)).borrow(&main).contact, Some(5.));
        assert_eq!(off.borrow(&fist(0, None)).contact, None);
    }

    #[test]
    fn the_pair_is_the_same_every_round() {
        assert_eq!(swings(true), swings(true));
        let a = run(Pair::new([fist(0, Some(33.)), fist(1, Some(27.))]), 1.);
        let b = run(Pair::new([fist(0, Some(33.)), fist(1, Some(27.))]), 1.);
        assert_eq!(a, b);
    }
}
