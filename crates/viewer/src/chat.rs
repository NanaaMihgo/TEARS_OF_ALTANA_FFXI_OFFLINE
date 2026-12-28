//! Local chat editor; gameplay shortcuts never receive text-entry keystrokes.
use crate::play::KeyAction;
use winit::keyboard::KeyCode;
use world_host::{chat::Log, transport::Client};
#[derive(Default)]
pub struct Editor {
    draft: Option<String>,
    error: Option<String>,
    scroll: usize,
    /// re878: `/fish` was entered (the play state casts).
    fish: bool,
    /// The area `/debug warp` asked for, until the app takes it.
    warp: Option<String>,
    /// A macro action command entered on the chat line (`crate::macros`),
    /// until the play state runs it.
    action: Option<crate::macros::Act>,
    /// Letters of the draft that stand after the caret.
    after: usize,
    /// The lines entered, oldest first, and the one Up has gone back to.
    sent: Vec<String>,
    recalled: Option<usize>,
    /// What was being typed before Up was pressed.
    kept: String,
    /// The draft with its `<...>` words replaced, for local chat.
    filled: Option<String>,
}
/// Lines Up can go back to.
const SENT: usize = 50;
/// The text after `/temp` (empty for the list), or `None` for another
/// command.
fn temporary_command(text: &str) -> Option<&str> {
    let (head, rest) = text.split_once(' ').unwrap_or((text, ""));
    head.eq_ignore_ascii_case("/temp").then(|| rest.trim())
}
/// `warp <area>` after `/debug`: the area's name (may be empty).
fn warp_command(words: &str) -> Option<&str> {
    let (head, rest) = words.split_once(' ').unwrap_or((words, ""));
    head.eq_ignore_ascii_case("warp").then(|| rest.trim())
}
/// `npc <name>` after `/debug`: the name (may be empty).
fn npc_command(words: &str) -> Option<&str> {
    let (head, rest) = words.split_once(' ').unwrap_or((words, ""));
    head.eq_ignore_ascii_case("npc").then(|| rest.trim())
}
/// `/debug <word>`: the word after the command (empty for the list).
fn debug_command(text: &str) -> Option<&str> {
    let (head, rest) = text.split_once(' ').unwrap_or((text, ""));
    head.eq_ignore_ascii_case("/debug").then(|| rest.trim())
}
impl Editor {
    pub fn open(&self) -> bool {
        self.draft.is_some()
    }
    /// The line being typed and why it was refused, if it was.
    pub fn entry(&self) -> Option<(&str, Option<&str>)> {
        Some((self.draft.as_deref()?, self.error.as_deref()))
    }
    /// The bytes of the draft after the caret.
    pub fn after_caret(&self) -> usize {
        let draft = self.draft.as_deref().unwrap_or("");
        draft.len() - self.caret()
    }
    /// The caret's place in the draft, in bytes.
    fn caret(&self) -> usize {
        let draft = self.draft.as_deref().unwrap_or("");
        match self.after {
            0 => draft.len(),
            n => draft.char_indices().rev().nth(n - 1).map_or(0, |(i, _)| i),
        }
    }
    /// The line being typed, when the next Enter would say it: its words in
    /// `<...>` are the play state's to replace.
    pub fn say_as(&mut self, filled: impl FnOnce(&str) -> String) {
        self.filled = self
            .draft
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.starts_with('/') && t.contains('<'))
            .map(filled);
    }
    /// Opens the line with `text` typed.
    pub fn open_with(&mut self, text: &str) {
        self.draft = Some(text.into());
        self.error = None;
        self.after = 0;
        self.recalled = None;
    }
    /// Up and Down: the lines entered before; past the newest, what was
    /// being typed.
    fn recall(&mut self, back: bool) {
        let at = match (self.recalled, back) {
            (None, true) => self.sent.len().checked_sub(1),
            (Some(i), true) => Some(i.saturating_sub(1)),
            (Some(i), false) => Some(i + 1).filter(|i| *i < self.sent.len()),
            (None, false) => None,
        };
        if at == self.recalled {
            return;
        }
        if self.recalled.is_none() {
            self.kept = self.draft.clone().unwrap_or_default();
        }
        self.draft = Some(match at {
            Some(i) => self.sent[i].clone(),
            None => std::mem::take(&mut self.kept),
        });
        self.recalled = at;
        self.after = 0;
        self.error = None;
    }
    /// re878: whether `/fish` was entered since the last call.
    pub fn take_fish(&mut self) -> bool {
        std::mem::take(&mut self.fish)
    }
    /// The area `/debug warp` asked for since the last call.
    pub fn take_warp(&mut self) -> Option<String> {
        self.warp.take()
    }
    /// The macro action command entered since the last call.
    pub fn take_action(&mut self) -> Option<crate::macros::Act> {
        self.action.take()
    }
    /// A macro's line that is no macro command: submitted as if typed on the
    /// closed chat line and confirmed (emotes, `/fish`, chat). The chat line
    /// stays closed; the refusal, if any, is returned.
    pub fn run_line(&mut self, client: &mut Client, text: &str) -> Result<(), String> {
        let previous = (self.draft.take(), self.error.take());
        self.draft = Some(text.to_owned());
        self.edit(client, Some(KeyCode::Enter), false, None);
        let error = self.error.take();
        (self.draft, self.error) = previous;
        error.map_or(Ok(()), Err)
    }
    pub fn key(
        &mut self,
        client: &mut Client,
        key: Option<KeyCode>,
        repeat: bool,
        text: Option<&str>,
    ) -> Option<KeyAction> {
        let entered = self
            .draft
            .as_deref()
            .filter(|_| key == Some(KeyCode::Enter))
            .map(|d| d.trim().to_owned());
        let action = self.edit(client, key, repeat, text);
        self.filled = None;
        if self.draft.is_none() {
            self.after = 0;
            self.recalled = None;
            if let Some(line) = entered.filter(|l| !l.is_empty()) {
                self.sent.retain(|l| *l != line);
                self.sent.push(line);
                if self.sent.len() > SENT {
                    self.sent.remove(0);
                }
            }
        }
        action
    }
    fn edit(
        &mut self,
        client: &mut Client,
        key: Option<KeyCode>,
        repeat: bool,
        text: Option<&str>,
    ) -> Option<KeyAction> {
        if self.draft.is_none() {
            match key {
                Some(KeyCode::KeyT) if !repeat => {
                    self.draft = Some(String::new());
                    self.error = None;
                }
                Some(KeyCode::PageUp) => {
                    self.scroll = (self.scroll + 1)
                        .min(client.snapshot().chat.messages.len().saturating_sub(1));
                }
                Some(KeyCode::PageDown) => {
                    self.scroll = self.scroll.saturating_sub(1);
                }
                _ => return None,
            }
            return Some(KeyAction::Handled);
        }
        match key {
            Some(KeyCode::Escape) if !repeat => {
                self.draft = None;
                self.error = None;
            }
            Some(KeyCode::Enter) if !repeat => {
                let text = self.draft.as_ref().unwrap().trim().to_owned();
                if let Some(parsed) = crate::macros::parse_chat(&text) {
                    // `/ma`, `/ja`, `/ws`, `/item`, `/attack`, `/ta`,
                    // `/heal`, `/echo`, ... (`crate::macros`): the play
                    // state runs it (`take_action`).
                    match parsed {
                        Ok(act) => {
                            self.action = Some(act);
                            self.draft = None;
                            self.error = None;
                            self.scroll = 0;
                        }
                        Err(e) => self.error = Some(e),
                    }
                } else if text.eq_ignore_ascii_case("/fish") {
                    self.fish = true;
                    self.draft = None;
                    self.error = None;
                    self.scroll = 0;
                } else if text.eq_ignore_ascii_case("/dig") {
                    // Dig from a rented chocobo (`world_core::amk`); the
                    // host writes what came of it to the log.
                    match client.command(world_core::authority::Command::ChocoboDig) {
                        Ok(_) => {
                            self.draft = None;
                            self.error = None;
                            self.scroll = 0;
                        }
                        Err(e) => self.error = Some(e),
                    }
                } else if let Some(rest) = temporary_command(&text) {
                    // `/temp` lists the temporary items in the log; `/temp
                    // NAME` (or its number) uses one
                    // (`world_core::temporary_items`).
                    let id = if rest.is_empty() {
                        Some(0)
                    } else {
                        client
                            .state()
                            .and_then(|s| world_core::temporary_items::named(&s.temporary, rest))
                    };
                    match id.map(|id| {
                        let blocker = (id != 0)
                            .then(|| client.state().and_then(|s| s.temporary_use_blocker(id)))
                            .flatten();
                        (
                            blocker,
                            client.command(world_core::authority::Command::UseTemporaryItem(id)),
                        )
                    }) {
                        None => self.error = Some("You have no such temporary item.".into()),
                        Some((_, Ok(true))) => {
                            self.draft = None;
                            self.error = None;
                            self.scroll = 0;
                        }
                        Some((blocker, Ok(false))) => {
                            self.error = Some(blocker.unwrap_or("It cannot be used now.").into())
                        }
                        Some((_, Err(e))) => self.error = Some(e),
                    }
                } else if text.eq_ignore_ascii_case("/dismount") {
                    // Get off a rented chocobo (`world_core::chocobo`).
                    match client.command(world_core::authority::Command::Dismount) {
                        Ok(true) => {
                            self.draft = None;
                            self.error = None;
                            self.scroll = 0;
                        }
                        Ok(false) => self.error = Some("You are not riding a chocobo.".into()),
                        Err(e) => self.error = Some(e),
                    }
                } else if let Some(word) = debug_command(&text) {
                    // Developer-only grants (`world_core::debug_grants`),
                    // for testing: off unless the game was started with
                    // `FFXI_DEBUG_GRANTS=1`.
                    use world_core::debug_grants::{self, Grant};
                    if !debug_grants::enabled() {
                        self.error = Some(
                            "Debug grants are off (start the game with FFXI_DEBUG_GRANTS=1)."
                                .into(),
                        );
                    } else if let Some(area) = warp_command(word) {
                        // Travel is the app's (it loads the area).
                        if area.is_empty() {
                            self.error = Some("/debug warp AREA (a part of its name)".into());
                        } else {
                            self.warp = Some(area.to_string());
                            self.draft = None;
                            self.error = None;
                            self.scroll = 0;
                        }
                    } else if let Some(name) = npc_command(word) {
                        // The actor of this area whose name holds the
                        // words (an exact name first).
                        let key = |s: &str| -> String {
                            s.chars()
                                .filter(|c| c.is_alphanumeric())
                                .flat_map(char::to_lowercase)
                                .collect()
                        };
                        let wanted = key(name);
                        let actor = client.state().and_then(|s| {
                            s.npcs
                                .iter()
                                .find(|n| key(&n.name) == wanted)
                                .or_else(|| {
                                    s.npcs.iter().find(|n| {
                                        !wanted.is_empty() && key(&n.name).contains(&wanted)
                                    })
                                })
                                .map(|n| n.id)
                        });
                        match actor.map(|id| {
                            client.command(world_core::authority::Command::DebugGrant(Grant::Near(
                                id,
                            )))
                        }) {
                            Some(Ok(true)) => {
                                self.draft = None;
                                self.error = None;
                                self.scroll = 0;
                            }
                            Some(Ok(false)) => {
                                self.error = Some("You cannot be moved beside them now.".into())
                            }
                            Some(Err(e)) => self.error = Some(e),
                            None => {
                                self.error = Some("No one of that name is in this area.".into())
                            }
                        }
                    } else {
                        match Grant::parse(word) {
                            None => self.error = Some(debug_grants::LIST.into()),
                            Some(grant) => match client
                                .command(world_core::authority::Command::DebugGrant(grant))
                            {
                                Ok(true) => {
                                    self.draft = None;
                                    self.error = None;
                                    self.scroll = 0;
                                }
                                Ok(false) => {
                                    self.error =
                                        Some(format!("Nothing to grant: {}.", grant.about()))
                                }
                                Err(e) => self.error = Some(e),
                            },
                        }
                    }
                } else if let Some(request) = world_core::emote::Request::from_chat(&text) {
                    // Stage S3p: `/wave`, `/cheer`, … run the emote; the host
                    // keeps its own gates (moving, casting, dialogue,
                    // engaged, …). Stage S3r: `/salute`, `/jobemote`, `/aim`
                    // and `/sitchair` take the player's nation, main job,
                    // ranged weapon or seat; plain `/dance` has no motion.
                    let kind = client
                        .state()
                        .ok_or("No world")
                        .and_then(|state| state.emote_for(request));
                    match kind
                        .map(|kind| client.command(world_core::authority::Command::Emote(kind)))
                    {
                        Ok(Ok(true)) => {
                            self.draft = None;
                            self.error = None;
                            self.scroll = 0;
                        }
                        Ok(Ok(false)) => {
                            self.error = Some(format!("Cannot /{} now.", request.name()))
                        }
                        Ok(Err(e)) => self.error = Some(e),
                        Err(e) => self.error = Some(e.into()),
                    }
                } else if !text.is_empty() {
                    match client.chat(self.filled.take().unwrap_or(text)) {
                        Ok(()) => {
                            self.draft = None;
                            self.error = None;
                            self.scroll = 0;
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
            }
            Some(KeyCode::Enter | KeyCode::Escape) => {}
            Some(KeyCode::Backspace) => {
                let caret = self.caret();
                let draft = self.draft.as_mut().unwrap();
                if let Some((at, _)) = draft[..caret].char_indices().next_back() {
                    draft.remove(at);
                }
                self.error = None;
            }
            Some(KeyCode::Delete) => {
                if self.after > 0 {
                    let caret = self.caret();
                    self.draft.as_mut().unwrap().remove(caret);
                    self.after -= 1;
                }
                self.error = None;
            }
            Some(KeyCode::ArrowLeft) => {
                let letters = self.draft.as_ref().unwrap().chars().count();
                self.after = (self.after + 1).min(letters);
            }
            Some(KeyCode::ArrowRight) => self.after = self.after.saturating_sub(1),
            Some(KeyCode::Home) => self.after = self.draft.as_ref().unwrap().chars().count(),
            Some(KeyCode::End) => self.after = 0,
            Some(KeyCode::ArrowUp) => self.recall(true),
            Some(KeyCode::ArrowDown) => self.recall(false),
            _ => {
                if let Some(text) = text {
                    let mut caret = self.caret();
                    let draft = self.draft.as_mut().unwrap();
                    for c in text.chars().filter(|c| !c.is_control()) {
                        if draft.len() + c.len_utf8() <= world_host::chat::MAX_TEXT {
                            draft.insert(caret, c);
                            caret += c.len_utf8();
                        }
                    }
                    self.error = None;
                }
            }
        }
        Some(KeyAction::Handled)
    }
    pub fn lines(&self, log: &Log) -> Vec<String> {
        let mut lines = vec!["Local Chat | T Type   PgUp/PgDn History".into()];
        let end = log.messages.len().saturating_sub(self.scroll);
        let count = if self.open() { 1 } else { 2 };
        for message in log
            .messages
            .iter()
            .take(end)
            .skip(end.saturating_sub(count))
        {
            lines.push(format!("{}: {}", message.author, message.text));
        }
        if let Some(draft) = &self.draft {
            let (before, after) = draft.split_at(self.caret());
            lines.push(format!("> {before}_{after}"));
            lines.push("Enter Send   Esc Cancel   Up Earlier lines".into());
        }
        if let Some(error) = &self.error {
            lines.push(error.clone());
        }
        lines
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_caret_moves_and_earlier_lines_come_back() {
        let authority = Authority::new(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
        )
        .unwrap();
        let mut client = Client::diagnostic(authority).unwrap();
        let mut editor = Editor::default();
        let mut key = |editor: &mut Editor, k: Option<KeyCode>, text: Option<&str>| {
            editor.key(&mut client, k, false, text);
            editor.lines(&Log::default())[1].clone()
        };
        key(&mut editor, Some(KeyCode::KeyT), Some("t"));
        key(&mut editor, None, Some("/echo é"));
        key(&mut editor, Some(KeyCode::ArrowLeft), None);
        assert_eq!(key(&mut editor, None, Some("ab")), "> /echo ab_é");
        assert_eq!(editor.after_caret(), 2);
        assert_eq!(
            key(&mut editor, Some(KeyCode::Backspace), None),
            "> /echo a_é"
        );
        assert_eq!(key(&mut editor, Some(KeyCode::Delete), None), "> /echo a_");
        assert_eq!(key(&mut editor, Some(KeyCode::Home), None), "> _/echo a");
        editor.key(&mut client, Some(KeyCode::Enter), false, None);
        assert!(!editor.open());
        let mut key = |editor: &mut Editor, k: Option<KeyCode>, text: Option<&str>| {
            editor.key(&mut client, k, false, text);
            editor.lines(&Log::default())[1].clone()
        };
        key(&mut editor, Some(KeyCode::KeyT), Some("t"));
        key(&mut editor, None, Some("new"));
        assert_eq!(key(&mut editor, Some(KeyCode::ArrowUp), None), "> /echo a_");
        assert_eq!(key(&mut editor, Some(KeyCode::ArrowUp), None), "> /echo a_");
        assert_eq!(key(&mut editor, Some(KeyCode::ArrowDown), None), "> new_");
        assert_eq!(key(&mut editor, Some(KeyCode::ArrowDown), None), "> new_");
    }
    use glam::Vec2;
    use world_core::{authority::Authority, collision::CollisionWorld};
    #[test]
    fn editing_consumes_shortcuts_unicode_bounds_cancel_and_repeat() {
        let authority = Authority::new(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
        )
        .unwrap();
        let mut client = Client::diagnostic(authority).unwrap();
        let mut editor = Editor::default();
        assert!(editor
            .key(&mut client, Some(KeyCode::KeyW), false, Some("w"))
            .is_none());
        editor.key(&mut client, Some(KeyCode::KeyT), false, Some("t"));
        assert_eq!(editor.draft.as_deref(), Some(""));
        assert_eq!(
            editor.key(&mut client, Some(KeyCode::KeyP), false, Some("p")),
            Some(KeyAction::Handled)
        );
        editor.key(&mut client, None, false, Some(&"é".repeat(100)));
        assert!(editor.draft.as_ref().unwrap().len() <= 160);
        editor.key(&mut client, Some(KeyCode::Backspace), true, None);
        assert!(editor.draft.as_ref().unwrap().ends_with('é'));
        editor.key(&mut client, Some(KeyCode::Enter), true, None);
        assert!(editor.open());
        editor.key(&mut client, Some(KeyCode::Enter), false, None);
        assert!(editor.open(), "failed host submission must retain draft");
        assert!(editor.error.is_some());
        editor.key(&mut client, Some(KeyCode::Escape), true, None);
        assert!(editor.open());
        editor.key(&mut client, Some(KeyCode::Escape), false, None);
        assert!(!editor.open());
        assert_eq!(client.next_sequence(), 0);
        assert!(!client.state().unwrap().paused);
    }
    #[test]
    fn s3p_slash_emotes_run_the_emote_and_other_text_still_chats() {
        let authority = Authority::new(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
        )
        .unwrap();
        let mut client = Client::diagnostic(authority).unwrap();
        let mut editor = Editor::default();
        editor.key(&mut client, Some(KeyCode::KeyT), false, Some("t"));
        editor.key(&mut client, None, false, Some("/Cheer"));
        editor.key(&mut client, Some(KeyCode::Enter), false, None);
        assert!(!editor.open(), "{:?}", editor.error);
        let emote = client.state().unwrap().emote.unwrap();
        assert_eq!(emote.kind, world_core::emote::Kind::Cheer);
        assert!(client.snapshot().chat.messages.is_empty());
        // A second emote while one plays is refused by the host and kept.
        editor.key(&mut client, Some(KeyCode::KeyT), false, Some("t"));
        editor.key(&mut client, None, false, Some("/clap"));
        editor.key(&mut client, Some(KeyCode::Enter), false, None);
        assert!(editor.open() && editor.error.is_some());
    }
    #[test]
    fn s3r_slash_routine_emotes_resolve_from_the_player() {
        let authority = Authority::new(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
        )
        .unwrap();
        let mut client = Client::diagnostic(authority).unwrap();
        let mut editor = Editor::default();
        let mut say = |client: &mut Client, text: &str| {
            editor.key(client, Some(KeyCode::Escape), false, None);
            editor.key(client, Some(KeyCode::KeyT), false, Some("t"));
            editor.key(client, None, false, Some(text));
            editor.key(client, Some(KeyCode::Enter), false, None);
            editor.error.clone()
        };
        // Plain /dance has no motion; without a campaign nation, job or
        // ranged weapon the parameterised emotes are refused with a reason.
        for text in ["/dance", "/salute", "/jobemote", "/aim"] {
            assert!(say(&mut client, text).is_some(), "{text}");
            assert!(client.state().unwrap().emote.is_none());
        }
        assert_eq!(say(&mut client, "/dance2"), None);
        assert_eq!(
            client.state().unwrap().emote.map(|e| e.kind),
            Some(world_core::emote::Kind::Dance2)
        );
        for _ in 0..world_core::emote::Kind::Dance2.ticks() {
            client.step(Vec2::ZERO, 0., 1. / 60.).unwrap();
        }
        assert_eq!(say(&mut client, "/sitchair"), None);
        assert_eq!(
            client.state().unwrap().emote.map(|e| e.kind),
            Some(world_core::emote::Kind::ChairSit)
        );
        assert_eq!(say(&mut client, "/sitchair"), None);
        assert_eq!(
            client.state().unwrap().emote.map(|e| e.kind),
            Some(world_core::emote::Kind::ChairStand)
        );
        assert!(client.snapshot().chat.messages.is_empty());
    }
    #[test]
    fn s3s_slash_bell_and_engine_gathering_names_run_their_routines() {
        use world_core::emote::Kind;
        let authority = Authority::new(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
        )
        .unwrap();
        let mut client = Client::diagnostic(authority).unwrap();
        let mut editor = Editor::default();
        let mut say = |client: &mut Client, text: &str| {
            editor.key(client, Some(KeyCode::Escape), false, None);
            editor.key(client, Some(KeyCode::KeyT), false, Some("t"));
            editor.key(client, None, false, Some(text));
            editor.key(client, Some(KeyCode::Enter), false, None);
            editor.error.clone()
        };
        let finish = |client: &mut Client| {
            for _ in 0..1000 {
                client.step(Vec2::ZERO, 0., 1. / 60.).unwrap();
            }
            assert!(client.state().unwrap().emote.is_none());
        };
        // An unknown note is refused with a reason; `a3+` is value 30.
        assert!(say(&mut client, "/bell h4").is_some());
        assert!(client.state().unwrap().emote.is_none());
        assert_eq!(say(&mut client, "/bell a3+"), None);
        assert_eq!(
            client.state().unwrap().emote.map(|e| e.kind),
            Kind::bell(24)
        );
        finish(&mut client);
        assert_eq!(say(&mut client, "/bell"), None);
        assert_eq!(client.state().unwrap().emote.map(|e| e.kind), Kind::bell(0));
        finish(&mut client);
        assert_eq!(say(&mut client, "/engine-gather-sickle"), None);
        assert_eq!(
            client.state().unwrap().emote.map(|e| e.kind),
            Some(Kind::GatherSickle)
        );
        assert!(client.snapshot().chat.messages.is_empty());
    }
}
