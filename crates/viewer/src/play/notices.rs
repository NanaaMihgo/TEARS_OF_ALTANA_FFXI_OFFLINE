//! re885: the field's message line passes.
//!
//! Every message the game shows on the field's notice line (a trade's
//! result, "Attack engaged", a refusal, a save result, the interface
//! toggle's line) is a passing system message, as retail's are: retail
//! prints them in the log and has no lasting pop-up. Here the line shows
//! (the Classic log's highlighted last row, the Modern toast, an open
//! window's status line) and then goes:
//! - [`NOTICE_LIFE`] after it was last set;
//! - when the window it was set in closes (a window's status ends with
//!   the window);
//! - when a dialogue or event opens after it was set (re879), so it never
//!   shows again once the dialogue closes.
//!
//! Whatever way it goes (or when the game replaces or clears it), its text
//! stays in the log: [`PlayState::battle_rows`] places it after the battle
//! entry that was newest when it first showed. Nothing brings a gone line
//! back. The target window (the current target's name and HP) and a
//! window's own help are drawn from live state each frame, not from here.

use super::PlayState;
use std::time::{Duration, Instant};

/// re885: how long a notice shows after it was last set. Retail has no
/// timed pop-up (the line goes to the log); 5 s is re879's interface-toggle
/// time, long enough to read three wrapped toast lines, and every notice
/// now shares it.
pub const NOTICE_LIFE: Duration = Duration::from_secs(5);
/// re885: the passed notices the log keeps.
pub const SYSTEM_LOG_LINES: usize = 64;

/// The shown notice: its text and serial when first seen, when it goes,
/// and what was open when it was set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Life {
    serial: u64,
    text: String,
    until: Instant,
    window: Option<std::mem::Discriminant<ui::game::Modal>>,
    dialogue: bool,
    after: Option<u64>,
    /// The battle log has its words already (`PlayState::notice_logged`).
    logged: bool,
}

/// A passed notice in the log, after battle entry `after` (`None`: before
/// every entry).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub after: Option<u64>,
    pub text: String,
    /// Words a character spoke in an event, not a notice.
    pub speech: bool,
}
impl Line {
    pub fn tone(&self) -> viewer::log_colours::Tone {
        if self.speech {
            viewer::log_colours::Tone::Chat
        } else {
            viewer::log_colours::Tone::Notice
        }
    }
}

impl PlayState {
    /// Set (or clear) the field's message line. A set line is new even when
    /// its text repeats: it shows for [`NOTICE_LIFE`] from now.
    pub(crate) fn set_notice(&mut self, text: Option<String>) {
        // A refusal the client words with a message of its own takes that
        // wording when the log shows the original wording.
        let text = text.map(|t| self.original_notice(t));
        if text.is_some() {
            self.notice_serial = self.notice_serial.wrapping_add(1);
        }
        self.notice_logged = false;
        self.notice = text;
    }
    /// An open window's status whose words the battle log already has: the
    /// window shows it, the log does not repeat it.
    pub(super) fn set_logged_notice(&mut self, text: Option<String>) {
        self.set_notice(text);
        self.notice_logged = self.notice.is_some();
    }
    /// The notice the field and its log show.
    pub(super) fn field_notice(&self) -> Option<String> {
        self.notice.clone().filter(|_| !self.notice_logged)
    }
    /// A line in the field's message window (the interface toggle's, the
    /// HUD layout editor's); it passes like every notice.
    pub fn show_notice(&mut self, text: String) {
        self.set_notice(Some(text));
    }
    /// re879: whether a dialogue (a conversation or the talked-to
    /// resident's line) is open in the field. re885: a resident's line
    /// counts only while its conversation is open (the line is kept after).
    pub fn dialogue_open(&self) -> bool {
        self.conversation.is_open()
            || self
                .resident_line
                .as_ref()
                .is_some_and(|(actor, _)| self.conversation.npc_id() == Some(*actor))
    }
    /// The open window's kind (what a notice set now belongs to).
    fn notice_window(&self) -> Option<std::mem::Discriminant<ui::game::Modal>> {
        self.game_modal().map(|m| std::mem::discriminant(&m))
    }
    fn newest_battle_entry(&self) -> Option<u64> {
        self.authority
            .state()
            .and_then(|s| s.battle.entries().back().map(|e| e.sequence))
    }
    fn log_notice(&mut self, life: Life) {
        if life.logged {
            return;
        }
        let line = Line {
            after: life.after,
            text: life.text,
            speech: false,
        };
        self.log_line(line);
    }
    /// A page an event shows, kept in the log as the original keeps it.
    pub fn log_speech(&mut self, speaker: Option<&str>, text: &str) {
        let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if words.is_empty() {
            return;
        }
        let line = Line {
            after: self.newest_battle_entry(),
            text: match speaker.filter(|s| !s.is_empty()) {
                Some(who) => format!("{who} : {words}"),
                None => words,
            },
            speech: true,
        };
        self.log_line(line);
    }
    fn log_line(&mut self, line: Line) {
        if self.system_log.back() == Some(&line) {
            return;
        }
        if self.system_log.len() == SYSTEM_LOG_LINES {
            self.system_log.pop_front();
        }
        self.system_log.push_back(line);
    }
    /// re885 (each frame, after the frame's input and host step): start a
    /// newly set notice's life, end a notice whose time is up, whose window
    /// closed or that a dialogue or event (`dialogue`) now covers, and keep
    /// every ended or replaced line in the log.
    pub fn settle_notice(&mut self, now: Instant, dialogue: bool) {
        self.settle_settings_status(now);
        let serial = self.notice_serial;
        match (&self.notice, self.notice_life.take()) {
            (None, Some(life)) => self.log_notice(life),
            (None, None) => {}
            (Some(_), Some(life)) if life.serial == serial => self.notice_life = Some(life),
            (Some(text), old) => {
                let text = text.clone();
                // A repeat of the shown line keeps its place in the log; a
                // different line logs the one it replaces.
                let after = match old {
                    Some(old) if old.text == text => old.after,
                    Some(old) => {
                        self.log_notice(old);
                        self.newest_battle_entry()
                    }
                    None => self.newest_battle_entry(),
                };
                self.notice_life = Some(Life {
                    serial,
                    text,
                    until: now + NOTICE_LIFE,
                    window: self.notice_window(),
                    dialogue,
                    after,
                    logged: self.notice_logged,
                });
                return;
            }
        }
        let Some(life) = &self.notice_life else {
            return;
        };
        let closed = life.window.is_some() && self.notice_window() != life.window;
        if now >= life.until || (dialogue && !life.dialogue) || closed {
            self.notice = None;
            let life = self.notice_life.take().unwrap();
            self.log_notice(life);
        }
    }
    /// re885: the passed notices to place among battle entries.
    pub(super) fn system_lines(&self) -> &std::collections::VecDeque<Line> {
        &self.system_log
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::play::tests::menu_play;
    use winit::keyboard::KeyCode;
    use world_core::jobs::Job;

    fn shown(play: &PlayState) -> Option<String> {
        // The Classic field window and the Modern toast both draw this.
        play.game_ui_model("Tester").message
    }

    /// re885 (v128 report: "Trade complete", "Attack engaged" stayed on
    /// screen): each message path's line shows, passes after its time, is
    /// then in the log once and never shows again, through later frames,
    /// dialogues and menus.
    #[test]
    fn what_an_event_says_stays_in_the_log() {
        let mut play = menu_play(Job::Warrior);
        play.log_speech(Some("Cid"), "Ah, it's\nyou.");
        play.log_speech(None, " \n");
        play.log_speech(None, "The door is locked.");
        let rows = play.battle_rows(8);
        assert_eq!(
            rows[rows.len() - 2..],
            ["Cid : Ah, it's you.", "The door is locked."]
        );
    }

    #[test]
    fn every_notice_passes_after_its_time_and_stays_in_the_log() {
        let now = Instant::now();
        let ms = Duration::from_millis(1);
        let mut play = menu_play(Job::Warrior);
        for text in [
            "Trade complete",
            "Attack engaged. Move into melee reach; C disengages.",
            "No valid target within range",
            "Interface style: Modern. Saved.",
        ] {
            play.set_notice(Some(text.into()));
            play.settle_notice(now, false);
            assert_eq!(shown(&play).as_deref(), Some(text));
            // Shown once: not also a log row while it shows.
            assert!(!play.battle_rows(8).iter().any(|l| l == text), "{text}");
            play.settle_notice(now + NOTICE_LIFE - ms, false);
            assert_eq!(shown(&play).as_deref(), Some(text));
            play.settle_notice(now + NOTICE_LIFE, false);
            assert_eq!(shown(&play), None, "{text}");
            assert_eq!(play.battle_rows(8).last().map(String::as_str), Some(text));
            for (i, dialogue) in [false, true, false].into_iter().enumerate() {
                play.settle_notice(now + NOTICE_LIFE * (i as u32 + 2), dialogue);
                assert_eq!(shown(&play), None, "{text} comes back");
            }
            assert_eq!(play.battle_rows(8).iter().filter(|l| *l == text).count(), 1);
        }
        // A repeat (a second sale) shows from its own setting.
        play.set_notice(Some("Trade complete".into()));
        play.settle_notice(now, false);
        play.set_notice(Some("Trade complete".into()));
        play.settle_notice(now + NOTICE_LIFE / 2, false);
        play.settle_notice(now + NOTICE_LIFE, false);
        assert_eq!(shown(&play).as_deref(), Some("Trade complete"));
        play.settle_notice(now + NOTICE_LIFE * 3 / 2, false);
        assert_eq!(shown(&play), None);
        // A line the game replaces is in the log before its successor.
        play.set_notice(Some("First".into()));
        play.settle_notice(now, false);
        play.set_notice(Some("Second".into()));
        play.settle_notice(now, false);
        play.set_notice(None);
        play.settle_notice(now, false);
        let rows = play.battle_rows(8);
        assert_eq!(rows[rows.len() - 2..], ["First", "Second"]);
        // The chat panel no longer claims an empty log.
        assert!(!play
            .chat_lines()
            .iter()
            .any(|l| l == "No battle events in this session."));
    }

    /// re885: a line set while a window is open is that window's status: it
    /// goes when the window closes (well inside its time) and does not come
    /// back when the window opens again or another opens.
    #[test]
    fn a_window_status_clears_when_its_window_closes_and_never_returns() {
        let now = Instant::now();
        let mut play = menu_play(Job::Warrior);
        play.key(KeyCode::KeyI, false);
        assert!(play.game_modal().is_some(), "the equipment window");
        play.set_notice(Some("Cannot equip that now".into()));
        play.settle_notice(now, false);
        assert_eq!(play.notice.as_deref(), Some("Cannot equip that now"));
        play.key(KeyCode::Escape, false);
        assert!(play.game_modal().is_none(), "closed");
        play.settle_notice(now + Duration::from_millis(16), false);
        assert_eq!(play.notice, None);
        assert_eq!(shown(&play), None);
        assert_eq!(
            play.battle_rows(8).last().map(String::as_str),
            Some("Cannot equip that now")
        );
        // Reopening it, another window, a dialogue: nothing comes back.
        for key in [
            KeyCode::KeyI,
            KeyCode::Escape,
            KeyCode::KeyK,
            KeyCode::Escape,
        ] {
            play.key(key, false);
            play.settle_notice(now + Duration::from_millis(32), play.dialogue_open());
            assert_eq!(play.notice, None, "{key:?}");
            assert_eq!(shown(&play), None, "{key:?}");
        }
        // A field line is not a window's: a window opening and closing
        // leaves its time to end it.
        play.set_notice(Some("Attack engaged.".into()));
        play.settle_notice(now, false);
        play.career_choice = Some(0);
        assert!(play.game_modal().is_some());
        play.settle_notice(now + NOTICE_LIFE / 2, false);
        assert_eq!(play.notice.as_deref(), Some("Attack engaged."));
        play.career_choice = None;
        play.settle_notice(now + NOTICE_LIFE / 2, false);
        assert_eq!(play.notice.as_deref(), Some("Attack engaged."));
        play.settle_notice(now + NOTICE_LIFE, false);
        assert_eq!(play.notice, None);
    }

    /// re885: the Settings window's save result ("Saved.") passes after the
    /// same time; closing the window ends it.
    #[test]
    fn the_settings_save_result_passes() {
        let now = Instant::now();
        let mut play = menu_play(Job::Warrior);
        assert!(play.open_interface_quick());
        play.set_settings_status_at(Some("Saved.".into()), now);
        play.settle_notice(now + NOTICE_LIFE / 2, false);
        assert_eq!(play.settings_status(), Some("Saved."));
        play.settle_notice(now + NOTICE_LIFE, false);
        assert_eq!(play.settings_status(), None);
        play.settle_notice(now + NOTICE_LIFE * 3, false);
        assert_eq!(play.settings_status(), None);
    }
}
