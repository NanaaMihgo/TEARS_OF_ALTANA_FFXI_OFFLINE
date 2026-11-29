//! re699: lip flap for field conversations (SPEC-event-actor-flags §6.6).
//!
//! The client queues a speaker's mouth movements when an NPC's line reaches
//! its message path, whatever window prints it. A field conversation page
//! is such a line: when a page is shown, its NPC speaks the page's text on
//! its field face timers (one movement per 20 characters, 142 ticks apart).
//! Engine policy, matching the event window's close (op 0x23): when the
//! conversation closes or turns to another NPC, the last speaker's queue is
//! dropped and its mouth eases to rest over 8 ticks. A new page of the same
//! NPC replaces its queue, as a new line does in the client.

/// What a speaker's face must do this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cue {
    Speak { npc: u32, text: String },
    Hush { npc: u32 },
}

/// The conversation page last voiced.
#[derive(Debug, Default)]
pub struct FieldSpeech {
    shown: Option<(u32, usize)>,
}

impl FieldSpeech {
    /// `line`: the open conversation page (NPC id, page index, text), from
    /// `Conversation::line`. Returns the cues for a change since the last
    /// call, hushes first.
    pub fn observe(&mut self, line: Option<(u32, usize, &str)>) -> Vec<Cue> {
        let key = line.map(|(npc, page, _)| (npc, page));
        if key == self.shown {
            return Vec::new();
        }
        let mut cues = Vec::new();
        if let Some((old, _)) = self.shown {
            if key.is_none_or(|(npc, _)| npc != old) {
                cues.push(Cue::Hush { npc: old });
            }
        }
        if let Some((npc, _, text)) = line {
            cues.push(Cue::Speak {
                npc,
                text: text.to_owned(),
            });
        }
        self.shown = key;
        cues
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_speak_once_and_closing_or_turning_away_hushes_the_speaker() {
        let mut speech = FieldSpeech::default();
        assert!(speech.observe(None).is_empty());
        let speak = |npc, text: &str| Cue::Speak {
            npc,
            text: text.into(),
        };
        assert_eq!(speech.observe(Some((7, 0, "Hello."))), [speak(7, "Hello.")]);
        // The same page held over many frames speaks once.
        assert!(speech.observe(Some((7, 0, "Hello."))).is_empty());
        // The next page of the same NPC replaces its line, no hush.
        assert_eq!(speech.observe(Some((7, 1, "Hello."))), [speak(7, "Hello.")]);
        // Another NPC: the first is hushed before the second speaks.
        assert_eq!(
            speech.observe(Some((9, 0, "Well met."))),
            [Cue::Hush { npc: 7 }, speak(9, "Well met.")]
        );
        // Closing hushes the speaker once.
        assert_eq!(speech.observe(None), [Cue::Hush { npc: 9 }]);
        assert!(speech.observe(None).is_empty());
        // Reopening the same page speaks again.
        assert_eq!(
            speech.observe(Some((9, 0, "Well met."))),
            [speak(9, "Well met.")]
        );
    }
}
