//! Independently authored presentation tones; no game recordings or assets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Strike,
    Hurt,
    Heal,
    Victory,
    Downed,
}

// Only the Linux mixer consumes tones at runtime; tests exercise it anywhere.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn synth(cue: Cue, rate: u32) -> Vec<i16> {
    let (seconds, start, end) = match cue {
        Cue::Strike => (0.09, 700., 120.),
        Cue::Hurt => (0.13, 220., 70.),
        Cue::Heal => (0.24, 440., 880.),
        Cue::Victory => (0.36, 523., 1046.),
        Cue::Downed => (0.32, 240., 55.),
    };
    let count = (seconds * rate as f32).round() as usize;
    let mut phase = 0.;
    (0..count)
        .map(|n| {
            let t = n as f32 / count as f32;
            let frequency = start + (end - start) * t;
            phase += std::f32::consts::TAU * frequency / rate as f32;
            let envelope = (t / 0.05).min(1.) * (1. - t).powi(2);
            (phase.sin() * envelope * 6000.).round() as i16
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tones_are_bounded_distinct_and_have_quiet_endpoints() {
        let mut prior = Vec::new();
        for cue in [Cue::Strike, Cue::Hurt, Cue::Heal, Cue::Victory, Cue::Downed] {
            let tone = synth(cue, 48000);
            assert!((4000..=18000).contains(&tone.len()));
            assert_eq!(tone[0], 0);
            assert!(tone.last().unwrap().abs() <= 1);
            assert!(tone.iter().any(|s| s.abs() > 1000));
            assert!(tone.iter().all(|s| s.abs() <= 6000));
            assert!(!prior.contains(&tone));
            prior.push(tone);
        }
    }
}
