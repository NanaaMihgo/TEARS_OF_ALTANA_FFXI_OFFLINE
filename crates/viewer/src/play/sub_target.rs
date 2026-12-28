//! Sub-target selection (the original's `<st>`), stages S3j and S3m.
//!
//! A sub-target starts an action with a target choice instead of its fixed
//! or menu-chosen target: a second cursor marks the default candidate, Tab /
//! Right and Shift+Tab / Left step through the candidates valid for the
//! action in the same order and 50-unit targeting range as ordinary Tab
//! targeting (re719: the Auto-target setting, see `play::targeting`),
//! Enter uses the action on the
//! marked candidate through the existing authority commands and Escape
//! cancels. Every plain hotkey and menu key keeps its old target.
//!
//! Entry points:
//! - Shift+2 (Cure) and Shift+4 (Stone) in the world view (S3j);
//! - Shift+C on a real spell row of the K magic list (S3m; C alone still
//!   casts at the menu's chosen party member or the current target);
//! - Shift+Enter on a targeted row of the `;` party-ability panel (Provoke,
//!   Accomplice, Collaborator) and on the Accomplice / Collaborator rows and
//!   single-target song rows of the A ability list (S3m).
//!
//! Only targets the authority already accepts are offered:
//! - friendly spells: yourself and, with party magic adopted, placed party
//!   members (`Command::CastFriendly`); a spell the host centres on its
//!   caster offers only yourself and a Raise-family spell only fallen
//!   members;
//! - enemy spells: every visible actor the host accepts as a spell target
//!   (`SelectTarget` then `Command::CastReal`);
//! - Provoke: the same enemies (`SelectTarget` then
//!   `Command::UsePartyAbility`); Accomplice / Collaborator: placed living
//!   party members (`Command::UsePartyAbility { member }`);
//! - single-target songs: yourself and placed living members for a
//!   friendly song, enemies for a hostile song (`Command::CastBardSong`
//!   with that recipient).
//!
//! The cursor tint follows the action's range; the engine's actors carry no
//! radii, so the distance is centre to centre (the same distance the host's
//! own range checks use).
use super::*;
use world_core::{
    authority::BardTarget,
    bard_catalog::{self, SongId, TargetKind},
    party::Member,
    party_abilities::Ability,
    pets::{Recipient, Target},
    spellbook::Spell,
};

/// The actions that take a sub-target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubAction {
    Spell(Spell),
    PartyAbility(Ability),
    Song(SongId),
}

/// One sub-target candidate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Candidate {
    Own,
    Member(Member),
    Npc(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubTarget {
    pub action: SubAction,
    pub candidate: Candidate,
}

/// What the presentation draws for an active sub-target.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SubMark {
    pub candidate: Candidate,
    pub position: Vec3,
    pub distance: f32,
    pub range: f32,
}

/// Which candidates an action can take.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    /// Yourself and/or party members; `fallen` offers only defeated members.
    Friendly {
        own: bool,
        members: bool,
        fallen: bool,
    },
    Hostile,
}

/// The target kind of a friendly spell, mirroring the host's own target
/// checks (`State::friendly_spell_blocker`): spells it centres on the
/// caster take no member, Raise-family spells only a fallen companion.
fn friendly_spell_side(spell: Spell) -> Side {
    let (own, members, fallen) = if world_core::complete_magic::contains(spell) {
        if world_core::complete_magic::self_only(spell) {
            (true, false, false)
        } else if world_core::complete_magic::fallen_target(spell) {
            (false, true, true)
        } else {
            (true, true, false)
        }
    } else {
        match spell {
            Spell::Stoneskin | Spell::Cura | Spell::Esuna => (true, false, false),
            Spell::Raise | Spell::RaiseII | Spell::Arise => (false, true, true),
            _ if world_core::expansion_magic::centred(spell) => (true, false, false),
            Spell::Sacrifice => (false, true, false),
            _ => (true, true, false),
        }
    };
    Side::Friendly {
        own,
        members,
        fallen,
    }
}

/// The range the authority applies to Provoke and the enmity transfers.
const PARTY_ABILITY_RANGE: f32 = 15.;
/// The range the authority applies to single-target songs.
const SONG_RANGE: f32 = 20.;

impl PlayState {
    /// The active sub-target, if any.
    #[cfg(test)]
    pub fn sub_target(&self) -> Option<SubTarget> {
        self.sub_target
    }

    /// The marked candidate's world position, distance and the action's
    /// range, while a sub-target is chosen in the world view.
    pub fn sub_target_mark(&self) -> Option<SubMark> {
        let sub = self.sub_target?;
        if self.hud_context() != HudContext::World || !self.online() {
            return None;
        }
        let position = self.candidate_position(sub.candidate)?;
        Some(SubMark {
            candidate: sub.candidate,
            position,
            distance: position.distance(self.player.position),
            range: self.sub_range(sub.action),
        })
    }

    /// Which candidates `action` takes; `None` for an action without a
    /// single target (Warcry, party-area songs).
    fn sub_side(&self, action: SubAction) -> Option<Side> {
        match action {
            SubAction::Spell(spell) if spell.friendly() => {
                Some(if self.real_magic.party_enabled() {
                    friendly_spell_side(spell)
                } else {
                    // Without party magic the host casts friendly spells
                    // on yourself only (`Command::CastReal`).
                    Side::Friendly {
                        own: true,
                        members: false,
                        fallen: false,
                    }
                })
            }
            SubAction::Spell(_) => Some(Side::Hostile),
            SubAction::PartyAbility(Ability::Provoke) => Some(Side::Hostile),
            SubAction::PartyAbility(a) if a.is_transfer() => Some(Side::Friendly {
                own: false,
                members: true,
                fallen: false,
            }),
            SubAction::PartyAbility(_) => None,
            SubAction::Song(song) => match bard_catalog::definition(song).target {
                TargetKind::FriendlySingle => Some(Side::Friendly {
                    own: true,
                    members: true,
                    fallen: false,
                }),
                TargetKind::EnemySingle | TargetKind::EnemyArea => Some(Side::Hostile),
                TargetKind::PartyArea => None,
            },
        }
    }

    fn sub_range(&self, action: SubAction) -> f32 {
        match action {
            SubAction::Spell(spell) if spell.friendly() => world_core::party_magic::CAST_RANGE,
            SubAction::Spell(_) if self.real_magic.control_enabled() => 20.,
            SubAction::Spell(_) => world_core::spellbook::STARTER_RANGE_METRES,
            SubAction::PartyAbility(_) => PARTY_ABILITY_RANGE,
            SubAction::Song(_) => SONG_RANGE,
        }
    }

    fn sub_action_label(&self, action: SubAction) -> String {
        match action {
            SubAction::Spell(spell) => self.real_magic.definition(spell).label.into(),
            SubAction::PartyAbility(a) => a.name().into(),
            SubAction::Song(song) => bard_catalog::definition(song).name.into(),
        }
    }

    fn candidate_position(&self, candidate: Candidate) -> Option<Vec3> {
        match candidate {
            Candidate::Own => Some(self.player.position),
            Candidate::Member(m) => {
                let a = self.party_battle.actor(m);
                (self.party_battle.used() && self.career.party().is_active(m) && a.placed)
                    .then_some(a.position)
            }
            Candidate::Npc(id) => self
                .npcs
                .iter()
                .find(|n| n.id == id && self.npc_visible(id) && self.within(n, self.target_range))
                .map(|n| n.position),
        }
    }

    fn sub_label(&self, candidate: Candidate) -> String {
        match candidate {
            Candidate::Own => "yourself".into(),
            Candidate::Member(m) => world_core::party_battle::label(m).into(),
            Candidate::Npc(id) => self
                .npcs
                .iter()
                .find(|n| n.id == id)
                .map_or_else(|| "target".into(), |n| n.name.clone()),
        }
    }

    /// The candidates valid for `action`, in the Auto-target order.
    pub(super) fn sub_candidates(&self, action: SubAction) -> Vec<Candidate> {
        use super::follow::SubKind;
        let mut list = self.all_sub_candidates(action);
        if let Some(kind) = self.targets.sub_kind {
            list.retain(|c| matches!(c, Candidate::Npc(_)) == (kind == SubKind::Npcs));
        }
        list
    }
    fn all_sub_candidates(&self, action: SubAction) -> Vec<Candidate> {
        let mut list: Vec<(Candidate, Vec3)> = Vec::new();
        match self.sub_side(action) {
            None => {}
            Some(Side::Friendly {
                own,
                members,
                fallen,
            }) => {
                if own {
                    list.push((Candidate::Own, self.player.position));
                }
                // Party candidates need party magic for spells; the party
                // abilities and songs take members on their own rules.
                let party = members
                    && (!matches!(action, SubAction::Spell(_)) || self.real_magic.party_enabled());
                if party {
                    for m in self.career.party().members() {
                        let a = self.party_battle.actor(m);
                        let within = a.position.distance_squared(self.player.position)
                            <= self.target_range.powi(2);
                        let sight = self
                            .collision
                            .segment_hit(self.player.position + Vec3::Y, a.position + Vec3::Y)
                            .is_none();
                        let state = if fallen { a.hp == 0 } else { a.hp > 0 };
                        if self.party_battle.used() && a.placed && state && within && sight {
                            list.push((Candidate::Member(m), a.position));
                        }
                    }
                }
            }
            Some(Side::Hostile) => {
                for npc in &self.npcs {
                    if self.npc_visible(npc.id)
                        // The current target stays a choice off the screen.
                        && (self.on_screen(npc.position)
                            || self.selected_target == Some(npc.id))
                        && self.within(npc, self.target_range)
                        && self.encounter_target_blocker(npc.id).is_none()
                    {
                        list.push((Candidate::Npc(npc.id), npc.position));
                    }
                }
            }
        }
        // The same order as Tab targeting (re719: the Target system
        // setting, and the Auto-target setting its Classic choice): weighed
        // by distance and view angle, by distance all round the player, or
        // left to right of the view. Equal keys keep yourself, then members,
        // then enemies.
        let rank = |c: Candidate| match c {
            Candidate::Own => 0u64,
            Candidate::Member(m) => 1 + m as u64,
            Candidate::Npc(id) => 0x100 + u64::from(id),
        };
        list.sort_by_key(|(c, _)| rank(*c));
        let keyed = self.sub_keyed(&list);
        super::targeting::order(self.target_mode(), self.targeting_frame(), &keyed)
            .into_iter()
            .map(|k| list[k.id as usize].0)
            .collect()
    }

    /// The targeting keys of `list`: each entry's index and ground offset.
    fn sub_keyed(&self, list: &[(Candidate, Vec3)]) -> Vec<super::targeting::Candidate> {
        let player = self.player.position;
        list.iter()
            .enumerate()
            .map(|(i, (_, p))| super::targeting::Candidate {
                id: i as u32,
                offset: glam::Vec2::new(p.x - player.x, p.z - player.z),
            })
            .collect()
    }

    fn sub_default(&self, action: SubAction, list: &[Candidate]) -> Option<Candidate> {
        let placed: Vec<(Candidate, Vec3)> = list
            .iter()
            .filter_map(|c| Some((*c, self.candidate_position(*c)?)))
            .collect();
        let keyed = self.sub_keyed(&placed);
        let pick = |preferred: Option<Candidate>| {
            let preferred = preferred
                .and_then(|p| placed.iter().position(|(c, _)| *c == p))
                .map(|i| i as u32);
            super::targeting::first(
                self.target_mode(),
                self.targeting_frame(),
                &keyed,
                preferred,
            )
            .map(|i| placed[i as usize].0)
        };
        match self.sub_side(action)? {
            // The friendly target, yourself when offered, otherwise the nearest member.
            Side::Friendly { .. } => self
                .friendly_target()
                .or(Some(Candidate::Own))
                .filter(|c| list.contains(c))
                .or_else(|| pick(None)),
            // The current target, else the nearest (in front, for the
            // original rule).
            Side::Hostile => pick(self.attack_target().map(Candidate::Npc)),
        }
    }

    fn sub_notice(&mut self) {
        if let Some(sub) = self.sub_target {
            self.set_notice(Some(format!(
                "{} <st>: {} | Tab/arrows change | Enter {} | Esc cancel",
                self.sub_action_label(sub.action),
                self.sub_label(sub.candidate),
                match sub.action {
                    SubAction::Spell(_) => "cast",
                    SubAction::PartyAbility(_) => "use",
                    SubAction::Song(_) => "sing",
                }
            )));
        }
    }

    /// Closes the menu a sub-target was started from, so the choice runs in
    /// the world view.
    fn close_sub_target_menus(&mut self) {
        self.career_choice = None;
        self.party_ability_choice = None;
        self.ability_choice = None;
    }

    /// Starts choosing a sub-target for `action`.
    pub fn begin_sub_target(&mut self, action: SubAction) -> KeyAction {
        if self.chat.open()
            || self.storage_pending()
            || self.conversation.is_open()
            || !self.online()
        {
            return KeyAction::Handled;
        }
        if let SubAction::Spell(_) = action {
            if self.career.main().is_none() || !self.career.real_spells_enabled() {
                self.set_notice(Some("Choosing a spell target needs real magic".into()));
                return KeyAction::Handled;
            }
        }
        if self.sub_side(action).is_none() {
            self.set_notice(Some(format!(
                "{} has no single target to choose",
                self.sub_action_label(action)
            )));
            return KeyAction::Handled;
        }
        self.targets.sub_kind = None;
        self.close_sub_target_menus();
        if self.hud_context() != HudContext::World || self.editing() {
            return KeyAction::Handled;
        }
        let list = self.sub_candidates(action);
        match self.sub_default(action, &list) {
            Some(candidate) => {
                self.sub_target = Some(SubTarget { action, candidate });
                self.sub_notice();
            }
            None => {
                self.sub_target = None;
                self.set_notice(Some("No valid target within range".into()));
            }
        }
        KeyAction::Handled
    }

    /// A hotbar slot's action takes the current target (`<t>`) without
    /// asking; one that only you can receive is used on you. The cursor
    /// stays for the rest: no target, or a helpful action with a party.
    pub(super) fn use_on_target(&mut self) {
        let Some(sub) = self.sub_target else {
            return;
        };
        let list = self.sub_candidates(sub.action);
        let friend = self.friendly_target().filter(|c| list.contains(c));
        let candidate = if list == [Candidate::Own] {
            Some(Candidate::Own)
        } else if friend.is_some() {
            friend
        } else {
            self.attack_target()
                .map(Candidate::Npc)
                .filter(|c| list.contains(c))
        };
        if let Some(candidate) = candidate {
            self.sub_target = Some(SubTarget {
                action: sub.action,
                candidate,
            });
            self.confirm_sub_target();
        }
    }

    /// Steps the sub-target to the next candidate to the right (or left).
    pub fn cycle_sub_target(&mut self, reverse: bool) {
        let Some(sub) = self.sub_target else {
            return;
        };
        let list = self.sub_candidates(sub.action);
        let candidate = match list.iter().position(|c| *c == sub.candidate) {
            Some(i) if !list.is_empty() => {
                list[if reverse {
                    (i + list.len() - 1) % list.len()
                } else {
                    (i + 1) % list.len()
                }]
            }
            _ => match self.sub_default(sub.action, &list) {
                Some(c) => c,
                None => {
                    self.cancel_sub_target();
                    self.set_notice(Some("No valid target within range".into()));
                    return;
                }
            },
        };
        self.sub_target = Some(SubTarget {
            action: sub.action,
            candidate,
        });
        self.sub_notice();
    }

    pub fn cancel_sub_target(&mut self) {
        if self.sub_target.take().is_some() {
            self.resume_hud_sub_target();
            self.notice = None;
        }
    }

    /// Makes `id` the selected target through the ordinary host command
    /// (when it is not already), as an enemy action needs.
    fn select_sub_enemy(&mut self, id: u32) -> bool {
        if self.selected_target == Some(id) {
            return true;
        }
        if !self.command(Command::SelectTarget(Some(id))) {
            self.set_notice(Some(
                self.target_selection_blocker(Some(id))
                    .unwrap_or("Target could not be selected")
                    .into(),
            ));
            return false;
        }
        self.camera_lock = Some(id);
        self.refresh_camera_lock();
        true
    }

    /// Uses the action on the marked candidate through the ordinary host
    /// commands. Returns whether the authority accepted it.
    pub fn confirm_sub_target(&mut self) -> bool {
        self.finish_hud_sub_target();
        let Some(sub) = self.sub_target.take() else {
            return false;
        };
        let label = self.sub_action_label(sub.action);
        if !self.sub_candidates(sub.action).contains(&sub.candidate) {
            self.set_notice(Some("Target no longer available".into()));
            return false;
        }
        // `<lastst>`: the candidate the cursor chose.
        self.remember_sub_target(sub.candidate);
        let member = match sub.candidate {
            Candidate::Member(m) => Some(m),
            _ => None,
        };
        let (accepted, blocker) = match (sub.action, sub.candidate) {
            (SubAction::Spell(spell), Candidate::Own | Candidate::Member(_)) => {
                let accepted = self.command(if self.real_magic.party_enabled() {
                    Command::CastFriendly { spell, member }
                } else {
                    Command::CastReal(spell)
                });
                (accepted, self.real_spell_blocker_for(spell, member))
            }
            (SubAction::Spell(spell), Candidate::Npc(id)) => {
                if !self.select_sub_enemy(id) {
                    return false;
                }
                let accepted = self.command(Command::CastReal(spell));
                (accepted, self.real_spell_blocker(spell))
            }
            (SubAction::PartyAbility(ability), Candidate::Npc(id)) => {
                if !self.select_sub_enemy(id) {
                    return false;
                }
                let accepted = self.command(Command::UsePartyAbility {
                    ability,
                    member: None,
                });
                (accepted, self.party_ability_blocker(ability, None))
            }
            (SubAction::PartyAbility(ability), _) => {
                let accepted = self.command(Command::UsePartyAbility { ability, member });
                (accepted, self.party_ability_blocker(ability, member))
            }
            (SubAction::Song(song), candidate) => {
                let target = match candidate {
                    Candidate::Own => BardTarget::Friendly(Recipient::Player),
                    Candidate::Member(m) => BardTarget::Friendly(Recipient::Companion(m)),
                    Candidate::Npc(id) => BardTarget::Hostile(Target::Enemy(id)),
                };
                let accepted = self.command(Command::CastBardSong { song, target });
                (accepted, self.bard_song_blocker(song, target))
            }
        };
        self.set_notice(Some(if accepted {
            format!(
                "{} {label} on {}",
                match sub.action {
                    SubAction::Spell(_) => "Casting",
                    SubAction::PartyAbility(_) => "Using",
                    SubAction::Song(_) => "Singing",
                },
                self.sub_label(sub.candidate)
            )
        } else {
            blocker
                .unwrap_or("Action rejected; stop moving and try again")
                .into()
        }));
        accepted
    }

    /// The real spell on the K magic list's selected row, if a sub-target
    /// can start from it (Shift+C).
    fn menu_sub_spell(&self) -> Option<SubAction> {
        let index = self.career_choice?;
        if self.development_controls()
            || !self.career.real_spells_enabled()
            || (Self::JOB_BASE..Self::MAGIC_BASE).contains(&index)
            || self.selected_dark_magic(index).is_some()
            || self.real_magic.spells().is_empty()
        {
            return None;
        }
        Some(SubAction::Spell(self.selected_magic(index)))
    }

    /// The targeted ability or song on the selected row of the `;` party
    /// panel or the A ability list, if a sub-target can start from it
    /// (Shift+Enter).
    /// Rows without a single target (Warcry, party-area songs) are left to
    /// their ordinary Enter.
    fn menu_sub_ability(&self) -> Option<SubAction> {
        let action = if let Some(ability) = self.party_ability_choice {
            SubAction::PartyAbility(ability)
        } else {
            let id = self.ability_choice?;
            if let Some(ability) = super::abilities::party_transfer_menu(id) {
                SubAction::PartyAbility(ability)
            } else {
                let song = super::bard::song_row(id)?;
                if !self.bard_knowledge.knows(song) {
                    return None;
                }
                SubAction::Song(song)
            }
        };
        self.sub_side(action).map(|_| action)
    }

    /// Keyboard input while choosing (or starting) a sub-target. `None`
    /// leaves the key to ordinary handling.
    pub fn sub_target_key(&mut self, key: KeyCode, shift: bool, repeat: bool) -> Option<KeyAction> {
        if self.sub_target.is_some()
            && (self.hud_context() != HudContext::World
                || self.editing()
                || self.conversation.is_open()
                || !self.online())
        {
            self.sub_target = None;
            self.finish_hud_sub_target();
        }
        if self.sub_target.is_none() {
            // The menus count as editing; typing into chat or a pending
            // storage reply does not start a choice.
            if !shift || self.chat.open() || self.storage_pending() {
                return None;
            }
            let context = self.hud_context();
            let action = match key {
                KeyCode::Digit2 | KeyCode::Digit4 => {
                    if context != HudContext::World || !self.career.real_spells_enabled() {
                        return None;
                    }
                    SubAction::Spell(if key == KeyCode::Digit2 {
                        Spell::Cure
                    } else {
                        Spell::Stone
                    })
                }
                KeyCode::KeyC if context == HudContext::Career => self.menu_sub_spell()?,
                KeyCode::Enter | KeyCode::NumpadEnter if context == HudContext::Career => {
                    self.menu_sub_ability()?
                }
                _ => return None,
            };
            return Some(if repeat {
                KeyAction::Ignored
            } else {
                self.begin_sub_target(action)
            });
        }
        let handled = match key {
            KeyCode::Tab => {
                if !repeat {
                    self.cycle_sub_target(shift);
                }
                true
            }
            KeyCode::ArrowRight | KeyCode::ArrowLeft => {
                if !repeat {
                    self.cycle_sub_target(key == KeyCode::ArrowLeft);
                }
                true
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                if !repeat {
                    self.confirm_sub_target();
                }
                true
            }
            KeyCode::Escape => {
                self.cancel_sub_target();
                true
            }
            // Movement and the camera keep working while choosing.
            KeyCode::KeyW
            | KeyCode::KeyA
            | KeyCode::KeyS
            | KeyCode::KeyD
            | KeyCode::ArrowUp
            | KeyCode::ArrowDown
            | KeyCode::ShiftLeft
            | KeyCode::ShiftRight => false,
            _ => {
                // Any other command ends the choice, as a new action would.
                self.finish_hud_sub_target();
                self.cancel_sub_target();
                false
            }
        };
        handled.then_some(KeyAction::Handled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn friendly_spell_sides_follow_the_host_target_checks() {
        let side = |own, members, fallen| Side::Friendly {
            own,
            members,
            fallen,
        };
        assert_eq!(friendly_spell_side(Spell::Cure), side(true, true, false));
        for centred in [Spell::Cura, Spell::Esuna, Spell::Stoneskin] {
            assert_eq!(friendly_spell_side(centred), side(true, false, false));
        }
        for raise in [Spell::Raise, Spell::RaiseII] {
            assert_eq!(friendly_spell_side(raise), side(false, true, true));
        }
        assert_eq!(
            friendly_spell_side(Spell::Sacrifice),
            side(false, true, false)
        );
        assert_eq!(
            friendly_spell_side(Spell::RaiseIII),
            side(false, true, true)
        );
    }
}
