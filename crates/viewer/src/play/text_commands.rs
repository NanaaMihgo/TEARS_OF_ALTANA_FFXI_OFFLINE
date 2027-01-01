//! The original client's text commands that answer in the log or move the
//! target (`crate::macros` parses them), and the words its chat lines
//! replace: `<t>`, `<me>`, `<hp>`, `<pos>` and the rest.
//!
//! **A friendly target.** The host's selected target is an actor of the
//! area. Yourself and the party members are chosen on this side
//! (`/ta <me>`, `/ta <p1>`): the target window shows them, `<t>` stands for
//! them, and a helpful spell or item goes to them without asking. Choosing
//! an actor, or clearing the target, lets go of them.
use super::sub_target::Candidate;
use super::*;
use crate::macros::{self, Act, Token};
use world_core::authority::TARGET_RANGE;

/// The numbers `/random` draws from without one named: 0 to 999.
const RANDOM: u32 = 1000;

/// A number below `below`, from the operating system's own hash seed.
fn roll(below: u32) -> u32 {
    use std::hash::{BuildHasher, Hasher};
    let drawn = std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish();
    (drawn % u64::from(below.max(1))) as u32
}

fn span(ticks: u64) -> String {
    let seconds = ticks / 60;
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

impl PlayState {
    /// What `text` says once its `<...>` words are replaced; one that stands
    /// for nothing now stays as it was typed.
    pub(super) fn fill_words(&self, text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(at) = rest.find('<') {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            let Some(end) = rest.find('>') else {
                break;
            };
            match self.word(&rest[1..end]) {
                Some(value) => out.push_str(&value),
                None => out.push_str(&rest[..=end]),
            }
            rest = &rest[end + 1..];
        }
        out.push_str(rest);
        out
    }
    fn word(&self, word: &str) -> Option<String> {
        let percent = |now: u16, max: u16| {
            let max = u32::from(max.max(1));
            format!("{}%", (u32::from(now) * 100).div_ceil(max).min(100))
        };
        let caps = self.resource_caps();
        let (hp, mp) = (self.shown_player_hp(), self.mana());
        let job = |job: world_core::jobs::Job, level: u8| {
            format!("{}{level}", ui::items::JOBS[usize::from(job as u8) - 1])
        };
        let main = || {
            self.career
                .main()
                .map(|j| job(j, world_core::melee_skills::career_level(self.career)))
        };
        let support = || {
            let rules = world_core::job_content::rules_for(self.career).ok()?;
            let (j, level) = self.career.support_level_for_selected(rules).ok()??;
            Some(job(j, level))
        };
        match word.to_ascii_lowercase().as_str() {
            "hp" => Some(format!("{hp}/{}", caps.hp)),
            "hpp" => Some(percent(hp, caps.hp)),
            "mp" => Some(format!("{mp}/{}", caps.mp)),
            "mpp" => Some(percent(mp, caps.mp)),
            "tp" => Some(self.tactical.amount().to_string()),
            "mjob" => main(),
            "sjob" => support(),
            "job" => Some(match support() {
                Some(s) => format!("{}/{s}", main()?),
                None => main()?,
            }),
            "pos" => {
                let zone = world_core::quest_guide::here(self)?;
                let name = world_core::warp_network::zone_label(zone);
                let at = self.player.position;
                Some(match world_core::map_grid::place(zone, at) {
                    Some(square) => format!("{name} ({square})"),
                    None => name,
                })
            }
            other => match macros::token(other)? {
                Token::Default | Token::Sub | Token::SubNpc | Token::SubParty => None,
                token => match self.stands_for(token).ok()? {
                    Candidate::Own => Some(self.own_name()),
                    who => Some(self.candidate_name(who)),
                },
            },
        }
    }
    fn own_name(&self) -> String {
        self.log_name.clone().unwrap_or_else(|| "You".into())
    }
    /// Who a target word stands for now.
    pub(super) fn stands_for(&self, token: Token) -> Result<Candidate, String> {
        match token {
            Token::Default | Token::Target => self
                .targets
                .friend
                .or(self.selected_target.map(Candidate::Npc))
                .ok_or_else(|| "You have no target (<t>).".into()),
            Token::Me => Ok(Candidate::Own),
            Token::Party(n) => self.party_token(n),
            Token::Battle => self
                .battle_target()
                .map(Candidate::Npc)
                .ok_or_else(|| "You are not fighting anything (<bt>).".into()),
            Token::Help => self
                .battle_target()
                .map(Candidate::Npc)
                .ok_or_else(|| "Your party is not fighting anything (<ht>).".into()),
            Token::Focus => self
                .targets
                .focus
                .filter(|c| self.still_there(*c))
                .ok_or_else(|| "You have no focus target (<ft>): /focustarget keeps one.".into()),
            Token::LastSub => self
                .last_sub_target()
                .ok_or_else(|| "No sub-target has been chosen yet (<lastst>).".into()),
            Token::Sub | Token::SubNpc | Token::SubParty => {
                Err("Use <t>, <bt>, <lastst>, <p1> or a name here.".into())
            }
        }
    }
    fn still_there(&self, who: Candidate) -> bool {
        match who {
            Candidate::Own => true,
            Candidate::Member(m) => self.party_list().contains(&m),
            Candidate::Npc(id) => self.npc_visible(id) && self.npcs.iter().any(|n| n.id == id),
        }
    }
    /// The friendly target, while it is there.
    pub(super) fn friendly_target(&self) -> Option<Candidate> {
        self.targets.friend.filter(|c| self.still_there(*c))
    }
    /// Its name, HP and distance, for the target window.
    pub(super) fn friendly_target_view(&self) -> Option<ui::game::Target> {
        let who = self.friendly_target()?;
        let (name, hp, at) = match who {
            Candidate::Own => (
                self.own_name(),
                (self.shown_player_hp(), self.resource_caps().hp),
                self.player.position,
            ),
            Candidate::Member(m) => {
                let actor = self.party_battle.actor(m);
                let cap = self.party_battle.member_caps(m).hp;
                (self.candidate_name(who), (actor.hp, cap), actor.position)
            }
            Candidate::Npc(_) => return None,
        };
        let far = at.distance(self.player.position);
        Some(ui::game::Target {
            name,
            distance: format!("{far:.1}'"),
            detail: format!("Party | {far:.1}m"),
            hp: Some(hp),
            hostile: false,
            notorious: false,
            note: String::new(),
        })
    }
    /// Takes yourself or a party member as the target.
    pub(super) fn select_friend(&mut self, who: Candidate) -> Result<(), String> {
        if let Candidate::Member(m) = who {
            let actor = self.party_battle.actor(m);
            if !actor.placed || actor.position.distance(self.player.position) > TARGET_RANGE {
                return Err(format!("{} is not here.", self.candidate_name(who)));
            }
        }
        if self.selected_target.is_some() && !self.command(Command::SelectTarget(None)) {
            return Err("The target cannot be changed now.".into());
        }
        self.camera_lock = None;
        self.targets.friend = Some(who);
        Ok(())
    }
    /// `/ta <stpc>`: the next of yourself and the party.
    pub(super) fn next_friend(&mut self) -> Result<(), String> {
        let all: Vec<Candidate> = std::iter::once(Candidate::Own)
            .chain(
                self.party_list()
                    .into_iter()
                    .filter(|m| self.party_battle.actor(*m).placed)
                    .map(Candidate::Member),
            )
            .collect();
        let at = all.iter().position(|c| Some(*c) == self.targets.friend);
        self.select_friend(all[at.map_or(0, |i| (i + 1) % all.len())])
    }
    /// `/targetnpc`, `/targetbnpc`: the nearest actor that fights nobody,
    /// or the nearest enemy; given again, the next one out.
    pub(super) fn target_near(&mut self, enemy: bool) -> Result<(), String> {
        let player = self.player.position;
        let mut near: Vec<(f32, u32)> = self
            .npcs
            .iter()
            .filter(|n| self.npc_visible(n.id) && self.hostile(n.id) == enemy)
            .filter(|n| self.selectable(n) && self.within(n, self.target_range))
            .map(|n| (n.position.distance_squared(player), n.id))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        let at = near
            .iter()
            .position(|(_, id)| Some(*id) == self.selected_target);
        match near.get(at.map_or(0, |i| (i + 1) % near.len())) {
            Some(&(_, id)) => self.macro_select(id),
            None if enemy => Err("There is no enemy near.".into()),
            None => Err("There is no one to talk to near.".into()),
        }
    }
    /// `/focustarget`: keeps the target under `<ft>`; the same again, or
    /// without a target, lets go of it.
    fn focus_target(&mut self) {
        let now = self.stands_for(Token::Target).ok();
        self.targets.focus = now.filter(|c| Some(*c) != self.targets.focus);
        self.set_notice(Some(match self.targets.focus {
            Some(who) => format!("Focus target: {}.", self.candidate_name(who)),
            None => "Focus target cleared.".into(),
        }));
    }
    fn recast(&mut self, name: &str) -> Result<(), String> {
        let wanted = macros::name_key(name);
        let (label, left) = self
            .action_recast(&wanted)
            .ok_or_else(|| format!("No ability or spell named \"{name}\" is available to you."))?;
        self.set_notice(Some(if left == 0 {
            format!("{label}: ready.")
        } else {
            format!("{label}: ready in {}.", span(u64::from(left) + 59))
        }));
        Ok(())
    }
    /// `/checkparam <me>`: your own fighting numbers.
    fn check_param(&mut self) {
        let mut lines = vec![format!("{}:", self.own_name())];
        if self.party_battle.physical.enabled() {
            let f = world_core::physical::player(self);
            lines.push(format!("Accuracy {}  Attack {}", f.accuracy, f.attack));
            if let Ok(shot) = world_core::ranged_gear::shot(
                self.inventory.equipped(world_core::loadout::Slot::Range),
                self.inventory.equipped(world_core::loadout::Slot::Ammo),
                self.career,
            ) {
                let r = world_core::ranged_combat::player(self, shot);
                lines.push(format!(
                    "Ranged accuracy {}  Ranged attack {}",
                    r.accuracy, r.attack
                ));
            }
            lines.push(format!("Evasion {}  Defense {}", f.evasion, f.defense));
        } else {
            lines.push("These numbers come with the full combat rules.".into());
        }
        self.set_notice(Some(lines.join("  ")));
    }
    /// The world's hours this character has played: its clock moves only
    /// while it is in the world, and starts with it.
    pub(super) fn play_time(&self) -> String {
        let began = world_core::clock::WorldClock::default().ticks();
        let minutes = self.clock.ticks().saturating_sub(began) / 3600;
        format!("{} h {:02} min", minutes / 60, minutes % 60)
    }
    /// The items whose name holds `name`, and which bags hold them.
    pub(super) fn find_items(&self, name: &str) -> Vec<String> {
        use world_core::mog_bags;
        let wanted = macros::name_key(name);
        let mut bags: Vec<(&str, &[world_core::inventory::Stack])> =
            vec![("Inventory", &self.inventory.stacks)];
        bags.extend((0..mog_bags::BAGS).map(|b| (mog_bags::label(b), self.mog_room.bags.slots(b))));
        bags.push(("Mog Safe", self.mog_house.safe.slots()));
        bags.push(("Home storage", std::ops::Deref::deref(self).storage.slots()));
        let mut out = Vec::new();
        for (bag, stacks) in bags {
            let mut held: Vec<(world_core::inventory::Item, u32)> = Vec::new();
            for stack in stacks.iter().filter(|s| s.count > 0) {
                let Some(item) = stack.item else { continue };
                if !macros::name_key(self.item_name(item)).contains(&wanted) {
                    continue;
                }
                match held.iter_mut().find(|(i, _)| *i == item) {
                    Some((_, n)) => *n += u32::from(stack.count),
                    None => held.push((item, stack.count.into())),
                }
            }
            for (item, n) in held {
                out.push(format!("{} x{n}  ({bag})", self.item_name(item)));
            }
        }
        out
    }
    /// A ranged attack from the menu, `/ra` or F11.
    pub(super) fn shoot(&mut self, target: Token) -> Result<(), String> {
        self.macro_pretarget(target)?;
        self.fire_ranged_request();
        Ok(())
    }
    /// Runs a command of this module; the others come back.
    pub(super) fn run_text_command(&mut self, act: Act) -> Result<Result<(), String>, Act> {
        Ok(match act {
            Act::Ranged(target) => self.shoot(target),
            Act::Equip { slot, item } => self.equip_named(slot, item.as_deref()),
            Act::EquipSet(n) => self.wear_gear_set(n).map(|said| {
                self.set_notice(Some(said));
            }),
            Act::LockStyle(on) => {
                self.lock_style(on);
                Ok(())
            }
            Act::LockStyleSet(n) => self.lock_style_set(n),
            Act::Recast(name) => self.recast(&name),
            Act::Check(token) => match token {
                Token::Default | Token::Target => match self.selected_target {
                    Some(_) => {
                        self.check_target();
                        Ok(())
                    }
                    None => Err("You have no target (<t>).".into()),
                },
                token => match self.stands_for(token) {
                    Ok(Candidate::Npc(id)) => self.macro_select(id).map(|()| self.check_target()),
                    Ok(_) => Err("Only others can be checked: /checkparam shows you.".into()),
                    Err(e) => Err(e),
                },
            },
            Act::CheckParam => {
                self.check_param();
                Ok(())
            }
            Act::Clock => {
                self.set_notice(Some(self.clock.label()));
                Ok(())
            }
            Act::PlayTime => {
                self.set_notice(Some(format!("Play time: {}.", self.play_time())));
                Ok(())
            }
            Act::Random(most) => {
                let n = match most {
                    Some(most) => 1 + roll(most),
                    None => roll(RANDOM),
                };
                self.set_notice(Some(format!("{} rolls {n}!", self.own_name())));
                Ok(())
            }
            Act::ItemSearch(name) => {
                self.open_item_search(&name);
                Ok(())
            }
            Act::TargetNear(enemy) => self.target_near(enemy),
            Act::FocusTarget => {
                self.focus_target();
                Ok(())
            }
            Act::Screenshot => {
                self.screenshot = true;
                Ok(())
            }
            Act::Mount => Err(if self.ride.is_some() {
                "You are riding already: /dismount gets you off."
            } else {
                "You have nothing to ride here. A stable in town rents a chocobo."
            }
            .into()),
            Act::Logout if self.career.campaign().is_some() && self.online() => {
                self.open_return_title();
                Ok(())
            }
            Act::Logout => Err("You cannot log out here.".into()),
            Act::Shutdown => {
                self.open_shutdown();
                Ok(())
            }
            Act::OpenBook(book) => {
                self.open_book(book);
                Ok(())
            }
            Act::OpenJournal(tab) => {
                use super::field_hud::JournalAt::{Missions, Quests, Titles};
                self.open_journal([Missions, Quests, Titles][usize::from(tab.min(2))]);
                Ok(())
            }
            act => return Err(act),
        })
    }
    /// The Search row: there is no one else to look for, so it looks through
    /// what you own.
    pub(super) fn open_search_line(&mut self) {
        self.battle_view = false;
        self.chat.open_with("/itemsearch ");
    }
    /// `/shutdown`: the game menu at its question about leaving.
    pub(super) fn open_shutdown(&mut self) {
        self.open_pause_menu();
        if let Some(menu) = &mut self.pause_menu {
            menu.selected = 3;
            menu.confirm_exit = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{campaign_play, menu_play};
    use super::*;
    use world_core::jobs::Job;

    fn act(text: &str) -> Act {
        macros::parse_chat(text).unwrap().unwrap()
    }

    #[test]
    fn said_words_are_replaced_and_unknown_ones_stay() {
        let mut play = menu_play(Job::WhiteMage);
        play.set_log_name(Some("Tester"));
        let hp = play.shown_player_hp();
        let cap = play.resource_caps().hp;
        assert_eq!(
            play.fill_words("I <me> have <hp> <3 <nothing> <r>"),
            format!("I Tester have {hp}/{cap} <3 <nothing> <r>")
        );
        assert_eq!(
            play.fill_words("<tp>TP"),
            format!("{}TP", play.tactical.amount())
        );
        assert!(play.fill_words("<hpp>").ends_with('%'));
        assert_eq!(play.fill_words("<t>"), "<t>", "no target");
        assert!(play.fill_words("<job>").starts_with("WHM"));
        play.run_macro_act(act("/echo hp <hp>"));
        assert_eq!(play.notice, Some(format!("hp {hp}/{cap}")));
    }

    #[test]
    fn yourself_can_be_the_target_until_another_is_chosen() {
        let mut play = menu_play(Job::WhiteMage);
        play.set_log_name(Some("Tester"));
        play.run_macro_act(act("/ta <me>"));
        assert_eq!(play.friendly_target(), Some(Candidate::Own));
        let shown = play.game_ui_model("Tester").target.expect("a target");
        assert_eq!((shown.name.as_str(), shown.hostile), ("Tester", false));
        assert_eq!(play.fill_words("<t>"), "Tester");
        play.run_macro_act(act("/focustarget"));
        assert_eq!(play.stands_for(Token::Focus), Ok(Candidate::Own));
        play.key(KeyCode::Backspace, false);
        assert_eq!(play.friendly_target(), None);
        assert!(play.stands_for(Token::Target).is_err());
    }

    #[test]
    fn the_log_answers_the_information_commands() {
        let mut play = campaign_play(Job::Warrior, |_| {});
        play.set_log_name(Some("Tester"));
        let mut said = |text: &str| {
            play.set_notice(None);
            play.run_macro_act(act(text));
            play.notice.clone().unwrap_or_default()
        };
        assert!(said("/random").starts_with("Tester rolls "));
        let rolled = said("/random 2");
        assert!(rolled.ends_with("1!") || rolled.ends_with("2!"), "{rolled}");
        assert!(said("/playtime").starts_with("Play time: "));
        assert!(!said("/clock").is_empty());
        assert!(said("/checkparam").starts_with("Tester:"));
        assert!(said("/mount").contains("chocobo"));
        assert!(said("/recast \"No such thing\"").contains("No such thing"));
        assert!(said("/check").contains("no target"));
        play.run_macro_act(act("/shutdown"));
        assert!(play.pause_menu.as_ref().unwrap().confirm_exit);
    }
}
