//! Targeting commands, all presentation-side as in the original client:
//! `/follow`, `/assist`, `/lockon` and the `<lastst>` and `<p0>`..`<p5>`
//! targets (`crate::macros` parses them).
//!
//! **Follow.** As the original, following is autorun steered at an actor:
//! each frame the viewer sends a run intent toward the followed actor, and
//! the host validates every step as it does any other movement. The run
//! stops for a frame once the two bodies close to the follow gap and starts
//! again when the actor walks off. The follow ends, as the original's does,
//! on any movement input (a key, the pad or autorun), when the actor is lost
//! (gone, hidden, downed, or past the targeting reach), on a zone change,
//! when the player is downed or rests, and when an event or conversation
//! takes the player. While a spell is cast, an emote plays, the game is
//! paused or a window has the keys, it holds still without ending.
//!
//! The original's gap is the sum of the two bodies' radii, each read from
//! the actor's skeleton; the engine has no such radius for every actor, so
//! [`BODY`] stands in for a body whose area entry names none, and an area
//! actor's own collision radius is used where the host names one.
//!
//! **Assist.** The original asks its server what the actor is fighting.
//! Here the host's snapshot already says: the player's own fight is the
//! engaged or practised opponent, and the party's alter egos fight the
//! party's encounter (the same opponent). A monster here only ever fights
//! the player or the party, which `/assist` cannot select.
//!
//! **Lock on.** `/lockon` (or the lock-on key or button) turns the Tab camera lock on the current target on
//! or off without engaging it.
use super::sub_target::Candidate;
use super::*;
use crate::macros::{self, Aim, Token};
use world_core::party::Member;

/// ENGINE-AUTHORED: the body radius used for the player, the party members
/// and any actor whose area entry names none (the original reads each
/// body's radius from its skeleton).
pub const BODY: f32 = 0.5;
/// ENGINE-AUTHORED: once the follow has stopped at its gap, how much
/// farther the actor must get before the run starts again (the host's ticks
/// would otherwise start and stop the run every few frames).
pub const RESUME: f32 = 0.5;

/// The actor being followed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Followed {
    Npc(u32),
    Member(Member),
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Follow {
    who: Followed,
    /// The scene the follow began in; a zone change ends it.
    scene: Option<u64>,
    /// Stopped at the gap, waiting for the actor to walk off.
    holding: bool,
}

/// The follow, the last sub-target and the started flag the app reads.
#[derive(Clone, Debug, Default)]
pub struct Targets {
    follow: Option<Follow>,
    /// A follow began since the app last asked (it drops autorun).
    started: bool,
    /// `<lastst>`: the last candidate chosen with the sub-target cursor.
    last_sub: Option<Candidate>,
}

/// The camera-relative run toward `target` (x: the view's +X side, y:
/// forward), or `None` while the bodies are within `gap` (with `holding`,
/// within `gap + RESUME`).
pub fn steer(player: Vec3, target: Vec3, gap: f32, holding: bool, yaw: f32) -> Option<Vec2> {
    let world = Vec2::new(target.x - player.x, target.z - player.z);
    let reach = if holding { gap + RESUME } else { gap };
    if !world.is_finite() || world.length() <= reach {
        return None;
    }
    let forward = Vec2::new(-yaw.sin(), -yaw.cos());
    let right = Vec2::new(yaw.cos(), -yaw.sin());
    Some(Vec2::new(world.dot(right), world.dot(forward)).normalize_or_zero())
}

/// What `/assist` finds an actor fighting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assist {
    /// Its opponent, which the player may select.
    Opponent(u32),
    /// It fights nothing.
    Idle,
    /// It fights the player or the party: nothing to select.
    FightsYou,
}

/// The opponent of `who`: the player's own fight, the party's fight for a
/// member that is in it, and for an actor, whether it is that fight's
/// opponent.
pub fn assist_of(
    who: Candidate,
    own_fight: Option<u32>,
    party_fight: Option<u32>,
    member_in_party: bool,
) -> Assist {
    let found = match who {
        Candidate::Own => own_fight,
        Candidate::Member(_) => party_fight.filter(|_| member_in_party),
        Candidate::Npc(id) => {
            return if own_fight == Some(id) || party_fight == Some(id) {
                Assist::FightsYou
            } else {
                Assist::Idle
            }
        }
    };
    found.map_or(Assist::Idle, Assist::Opponent)
}

/// `<pN>`: 0 is the player, then the party list's members in order.
pub fn party_row(n: u8, members: &[Member]) -> Option<Candidate> {
    match n {
        0 => Some(Candidate::Own),
        n => members
            .get(usize::from(n) - 1)
            .copied()
            .map(Candidate::Member),
    }
}

impl PlayState {
    /// The party list's members in order (none without the party).
    fn party_list(&self) -> Vec<Member> {
        if !self.party_battle.used() {
            return Vec::new();
        }
        self.career.party().members().collect()
    }
    /// The `<lastst>` candidate.
    pub(super) fn last_sub_target(&self) -> Option<Candidate> {
        self.targets.last_sub
    }
    /// Records the candidate the sub-target cursor chose (`<lastst>`).
    pub(super) fn remember_sub_target(&mut self, candidate: Candidate) {
        self.targets.last_sub = Some(candidate);
    }
    /// `<pN>` now.
    pub(super) fn party_token(&self, n: u8) -> Result<Candidate, String> {
        party_row(n, &self.party_list()).ok_or_else(|| format!("There is no party member <p{n}>."))
    }
    /// The actor a `/follow` or `/assist` names.
    fn aim_candidate(&self, aim: &Aim) -> Result<Candidate, String> {
        match aim {
            Aim::Token(token) => match *token {
                Token::Default | Token::Target => self
                    .selected_target
                    .map(Candidate::Npc)
                    .ok_or_else(|| "You have no target (<t>).".into()),
                Token::Me => Ok(Candidate::Own),
                Token::Party(n) => self.party_token(n),
                Token::Battle => self
                    .battle_target()
                    .map(Candidate::Npc)
                    .ok_or_else(|| "You are not fighting anything (<bt>).".into()),
                Token::LastSub => self
                    .last_sub_target()
                    .ok_or_else(|| "No sub-target has been chosen yet (<lastst>).".into()),
                Token::Sub => Err("Use <t>, <bt>, <lastst>, <p1> or a name here.".into()),
            },
            Aim::Name(name) => {
                let wanted = macros::name_key(name);
                if let Some(m) = self
                    .party_list()
                    .into_iter()
                    .find(|&m| macros::label_matches(world_core::party_battle::label(m), &wanted))
                {
                    return Ok(Candidate::Member(m));
                }
                let player = self.player.position;
                self.npcs
                    .iter()
                    .filter(|n| {
                        self.npc_visible(n.id)
                            && macros::label_matches(&n.name, &wanted)
                            && n.position.distance(player) <= world_core::authority::TARGET_RANGE
                    })
                    .min_by(|a, b| {
                        a.position
                            .distance_squared(player)
                            .total_cmp(&b.position.distance_squared(player))
                    })
                    .map(|n| Candidate::Npc(n.id))
                    .ok_or_else(|| format!("No one named \"{name}\" is near."))
            }
        }
    }
    fn candidate_name(&self, who: Candidate) -> String {
        match who {
            Candidate::Own => "yourself".into(),
            Candidate::Member(m) => world_core::party_battle::label(m).into(),
            Candidate::Npc(id) => self
                .npcs
                .iter()
                .find(|n| n.id == id)
                .map_or_else(|| "that target".into(), |n| n.name.clone()),
        }
    }
    fn followed_name(&self, who: Followed) -> String {
        self.candidate_name(match who {
            Followed::Npc(id) => Candidate::Npc(id),
            Followed::Member(m) => Candidate::Member(m),
        })
    }
    fn scene(&self) -> Option<u64> {
        self.area.as_ref().map(|a| a.binding().scene)
    }
    /// Where the followed actor stands and its body radius, while it can be
    /// followed: present, shown, standing, and within the targeting reach.
    fn followed_body(&self, who: Followed) -> Option<(Vec3, f32)> {
        let (position, radius) = match who {
            Followed::Npc(id) => {
                let npc = self
                    .npcs
                    .iter()
                    .find(|n| n.id == id && self.npc_visible(id))?;
                let radius = self
                    .area
                    .as_ref()
                    .and_then(|a| a.actor(id))
                    .map_or(BODY, |a| a.radius);
                (npc.position, radius)
            }
            Followed::Member(m) => {
                let a = self.party_battle.actor(m);
                let present = self.party_battle.used()
                    && self.career.party().is_active(m)
                    && a.placed
                    && a.hp > 0;
                present.then_some((a.position, BODY))?
            }
        };
        (position.distance(self.player.position) <= world_core::authority::TARGET_RANGE)
            .then_some((position, radius))
    }
    /// `/follow`: starts following the named actor.
    pub(super) fn start_follow(&mut self, aim: &Aim) -> Result<(), String> {
        if !self.online() || self.editing() || self.conversation.is_open() {
            return Err("You cannot follow anything now.".into());
        }
        if self.health.hp == 0 {
            return Err("You cannot follow anything while downed.".into());
        }
        let who = match self.aim_candidate(aim)? {
            Candidate::Own => return Err("You cannot follow yourself.".into()),
            Candidate::Member(m) => Followed::Member(m),
            Candidate::Npc(id) => Followed::Npc(id),
        };
        if self.followed_body(who).is_none() {
            return Err(format!(
                "{} cannot be followed now.",
                self.followed_name(who)
            ));
        }
        self.targets.follow = Some(Follow {
            who,
            scene: self.scene(),
            holding: false,
        });
        self.targets.started = true;
        self.set_notice(Some(format!("You follow {}.", self.followed_name(who))));
        Ok(())
    }
    /// The actor being followed.
    #[cfg(test)]
    pub fn following(&self) -> Option<Followed> {
        self.targets.follow.map(|f| f.who)
    }
    /// Whether a follow began since the last call (the app drops autorun,
    /// whose run would otherwise end the follow at once).
    pub fn take_follow_started(&mut self) -> bool {
        std::mem::take(&mut self.targets.started)
    }
    /// Ends the follow, saying so.
    pub fn stop_follow(&mut self) {
        if let Some(f) = self.targets.follow.take() {
            let name = self.followed_name(f.who);
            self.set_notice(Some(format!("You stop following {name}.")));
        }
    }
    /// Whether the follow must end now (see the module notes).
    fn follow_ends(&self, f: Follow) -> bool {
        !self.online()
            || self.health.hp == 0
            || self.health.resting.is_some()
            || self.conversation.is_open()
            || self.scene() != f.scene
            || self.followed_body(f.who).is_none()
    }
    /// Whether the follow holds still this frame without ending.
    fn follow_holds(&self) -> bool {
        self.paused
            || self.holds_walk()
            || self.magic.casting.is_some()
            || self.real_magic.cast().is_some()
            || self.emote.is_some()
    }
    /// The frame's movement intent with the follow applied: `manual` (the
    /// keys, the pad, autorun) when there is no follow, or ends it when it
    /// moves; else the run toward the followed actor (walking: its walk
    /// band). `locked`: an event holds the player, which ends the follow.
    pub fn follow_input(&mut self, manual: Vec2, walking: bool, locked: bool) -> Vec2 {
        let Some(mut f) = self.targets.follow else {
            return manual;
        };
        if manual != Vec2::ZERO || locked || self.follow_ends(f) {
            self.stop_follow();
            return manual;
        }
        if self.follow_holds() {
            return Vec2::ZERO;
        }
        let Some((target, radius)) = self.followed_body(f.who) else {
            return Vec2::ZERO;
        };
        let run = steer(
            self.player.position,
            target,
            BODY + radius,
            f.holding,
            self.yaw,
        );
        f.holding = run.is_none();
        self.targets.follow = Some(f);
        let band = if walking {
            world_core::collision::WALK_INPUT
        } else {
            1.
        };
        run.map_or(Vec2::ZERO, |v| v * band)
    }
    /// `/assist`: selects what the named actor is fighting.
    pub(super) fn assist(&mut self, aim: &Aim) -> Result<(), String> {
        let who = self.aim_candidate(aim)?;
        let member_in_party = match who {
            Candidate::Member(m) => {
                let a = self.party_battle.actor(m);
                self.party_battle.used() && self.career.party().is_active(m) && a.placed && a.hp > 0
            }
            _ => false,
        };
        let name = self.candidate_name(who);
        match assist_of(
            who,
            self.battle_target(),
            self.combat_target(),
            member_in_party,
        ) {
            Assist::Opponent(id) => self.macro_select(id),
            Assist::Idle if who == Candidate::Own => Err("You are not fighting anything.".into()),
            Assist::Idle => Err(format!("{name} is not fighting anything.")),
            Assist::FightsYou => Err(format!(
                "{name} is fighting your party: there is nothing else to target."
            )),
        }
    }
    /// `/lockon`: the camera lock on the current target, on or off.
    pub(super) fn lock_on(&mut self) -> Result<(), String> {
        if !self.online() || self.editing() || self.conversation.is_open() {
            return Err("The camera cannot lock on now.".into());
        }
        if self.camera_lock.take().is_some() {
            self.set_notice(Some("Camera lock off.".into()));
            return Ok(());
        }
        let id = self
            .selected_target
            .ok_or("You have no target to lock onto.")?;
        self.camera_lock = Some(id);
        self.refresh_camera_lock();
        if self.camera_lock.is_none() {
            return Err("That target is out of the camera lock's reach.".into());
        }
        self.set_notice(Some(format!(
            "Camera lock on {}.",
            self.candidate_name(Candidate::Npc(id))
        )));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::macros::Act;
    use world_core::journey::{GUIDE, SCOUT};

    /// A play state on the flat test floor with the player `away` units
    /// south of the guide, the guide selected (no camera lock).
    fn near_guide(away: f32) -> (PlayState, Vec3) {
        let mut play = PlayState::new(&super::super::tests::lock_test_floor(false)).unwrap();
        let guide = play.npcs.iter().find(|n| n.id == GUIDE).unwrap().position;
        let mut saved = play.snapshot(42);
        saved.position = (guide + Vec3::Z * away).to_array();
        play.restore(saved, 42).unwrap();
        assert!(play.select_camera_npc(GUIDE));
        play.camera_lock = None;
        (play, guide)
    }
    fn follow(play: &mut PlayState, aim: Aim) {
        play.run_macro_act(Act::Follow(aim));
    }
    /// One frame with no movement input, as the app runs it.
    fn frame(play: &mut PlayState) -> Vec2 {
        let input = play.follow_input(Vec2::ZERO, false, false);
        play.update(input, 1. / 60.);
        input
    }

    #[test]
    fn follow_runs_to_the_gap_holds_and_starts_again() {
        let (mut play, guide) = near_guide(10.);
        follow(&mut play, Aim::Token(Token::Default));
        assert_eq!(play.following(), Some(Followed::Npc(GUIDE)));
        assert!(play.take_follow_started());
        assert!(!play.take_follow_started());
        let gap = BODY
            + play
                .area
                .as_ref()
                .and_then(|a| a.actor(GUIDE))
                .map_or(BODY, |a| a.radius);
        let mut ran = false;
        for _ in 0..600 {
            ran |= frame(&mut play) != Vec2::ZERO;
        }
        assert!(ran);
        let d = (guide - play.player.position).with_y(0.).length();
        assert!(
            d <= gap + 0.05 && d > gap - 0.5,
            "stopped at {d}, gap {gap}"
        );
        assert_eq!(play.following(), Some(Followed::Npc(GUIDE)), "it holds");
        assert_eq!(frame(&mut play), Vec2::ZERO);
        // Walked off (here: the player is put farther away), it runs again.
        let mut saved = play.snapshot(42);
        saved.position = (guide + Vec3::X * 6.).to_array();
        play.restore(saved, 42).unwrap();
        let run = frame(&mut play);
        assert!(run.length() > 0.99, "{run}");
        // Walking: the walk band.
        let walk = play.follow_input(Vec2::ZERO, true, false);
        assert!((walk.length() - world_core::collision::WALK_INPUT).abs() < 1e-5);
        // A movement key ends it and moves as pressed.
        assert_eq!(play.follow_input(Vec2::Y, false, false), Vec2::Y);
        assert_eq!(play.following(), None);
        assert!(play.notice.as_deref().unwrap().contains("stop following"));
        assert_eq!(play.follow_input(Vec2::ZERO, false, false), Vec2::ZERO);
    }

    #[test]
    fn every_stop_condition_ends_the_follow() {
        // The actor is gone.
        let (mut play, _) = near_guide(10.);
        follow(&mut play, Aim::Token(Token::Target));
        play.targets.follow.as_mut().unwrap().who = Followed::Npc(0xdead);
        assert_eq!(frame(&mut play), Vec2::ZERO);
        assert_eq!(play.following(), None);
        // A zone change.
        let (mut play, _) = near_guide(10.);
        follow(&mut play, Aim::Token(Token::Target));
        play.targets.follow.as_mut().unwrap().scene = Some(7);
        frame(&mut play);
        assert_eq!(play.following(), None);
        // An event takes the player.
        let (mut play, _) = near_guide(10.);
        follow(&mut play, Aim::Token(Token::Target));
        assert_eq!(play.follow_input(Vec2::ZERO, false, true), Vec2::ZERO);
        assert_eq!(play.following(), None);
        // The player is downed.
        let (mut play, _) = near_guide(10.);
        follow(&mut play, Aim::Token(Token::Target));
        let mut saved = play.snapshot(42);
        saved.health.hp = 0;
        play.restore(saved, 42).unwrap();
        frame(&mut play);
        assert_eq!(play.following(), None);
        // The actor is past the targeting reach.
        let (mut play, guide) = near_guide(10.);
        follow(&mut play, Aim::Token(Token::Target));
        let corner = |v: f32| if v > 0. { -45. } else { 45. };
        let far = Vec3::new(corner(guide.x), 0., corner(guide.z));
        assert!(far.distance(guide) > world_core::authority::TARGET_RANGE);
        let mut saved = play.snapshot(42);
        saved.position = far.to_array();
        play.restore(saved, 42).unwrap();
        frame(&mut play);
        assert_eq!(play.following(), None);
        // Autorun or the pad count as movement input.
        let (mut play, _) = near_guide(10.);
        follow(&mut play, Aim::Token(Token::Target));
        play.follow_input(Vec2::new(0.3, 0.), false, false);
        assert_eq!(play.following(), None);
        // Pausing holds still without ending it.
        let (mut play, _) = near_guide(10.);
        follow(&mut play, Aim::Token(Token::Target));
        if !play.paused {
            play.toggle_pause();
        }
        assert_eq!(play.follow_input(Vec2::ZERO, false, false), Vec2::ZERO);
        assert_eq!(play.following(), Some(Followed::Npc(GUIDE)));
    }

    #[test]
    fn follow_refuses_no_target_yourself_and_unknown_party_rows() {
        let (mut play, _) = near_guide(10.);
        play.key(KeyCode::Backspace, false);
        assert_eq!(play.selected_target, None);
        follow(&mut play, Aim::Token(Token::Default));
        assert_eq!(play.following(), None);
        assert!(play.notice.as_deref().unwrap().contains("no target"));
        follow(&mut play, Aim::Token(Token::Party(0)));
        assert!(play.notice.as_deref().unwrap().contains("yourself"));
        follow(&mut play, Aim::Token(Token::Party(1)));
        assert!(play
            .notice
            .as_deref()
            .unwrap()
            .contains("no party member <p1>"));
        // A name finds the actor in view.
        let name = play
            .npcs
            .iter()
            .find(|n| n.id == GUIDE)
            .unwrap()
            .name
            .clone();
        follow(&mut play, Aim::Name(name.to_uppercase()));
        assert_eq!(play.following(), Some(Followed::Npc(GUIDE)));
    }

    #[test]
    fn lockon_toggles_the_camera_lock_without_engaging() {
        let (mut play, _) = near_guide(3.);
        assert_eq!(play.locked_npc(), None);
        play.run_macro_act(Act::LockOn);
        assert_eq!(play.locked_npc(), Some(GUIDE));
        assert!(play.auto_attack.is_none());
        play.run_macro_act(Act::LockOn);
        assert_eq!(play.locked_npc(), None);
        assert_eq!(play.selected_target, Some(GUIDE), "the target stays");
        // The key does the same; holding it does not flicker the lock.
        play.key(KeyCode::NumpadMultiply, false);
        assert_eq!(play.locked_npc(), Some(GUIDE));
        play.key(KeyCode::NumpadMultiply, true);
        assert_eq!(play.locked_npc(), Some(GUIDE));
        play.key(KeyCode::NumpadMultiply, false);
        assert_eq!(play.locked_npc(), None);
        play.key(KeyCode::Backspace, false);
        play.run_macro_act(Act::LockOn);
        assert_eq!(play.locked_npc(), None);
        assert!(play.notice.as_deref().unwrap().contains("no target"));
    }

    #[test]
    fn last_sub_target_and_party_tokens_resolve() {
        let (mut play, _) = near_guide(3.);
        play.key(KeyCode::Backspace, false);
        play.run_macro_act(Act::Target(Token::LastSub));
        assert!(play.notice.as_deref().unwrap().contains("<lastst>"));
        play.remember_sub_target(Candidate::Npc(GUIDE));
        play.run_macro_act(Act::Target(Token::LastSub));
        assert_eq!(play.selected_target, Some(GUIDE));
        play.remember_sub_target(Candidate::Own);
        play.run_macro_act(Act::Target(Token::LastSub));
        assert_eq!(play.selected_target, Some(GUIDE));
        assert!(play
            .notice
            .as_deref()
            .unwrap()
            .contains("/ta cannot take it"));
        assert_eq!(play.party_token(0), Ok(Candidate::Own));
        assert!(play.party_token(1).is_err());
        play.run_macro_act(Act::Target(Token::Party(2)));
        assert!(play.notice.as_deref().unwrap().contains("<p2>"));
        // `/follow <lastst>` follows the last sub-target.
        play.remember_sub_target(Candidate::Npc(SCOUT));
        let scout = play.npcs.iter().find(|n| n.id == SCOUT).unwrap().position;
        if scout.distance(play.player.position) <= world_core::authority::TARGET_RANGE {
            follow(&mut play, Aim::Token(Token::LastSub));
            assert_eq!(play.following(), Some(Followed::Npc(SCOUT)));
        }
    }

    #[test]
    fn assist_without_a_fight_says_so() {
        let (mut play, _) = near_guide(3.);
        play.run_macro_act(Act::Assist(Aim::Token(Token::Me)));
        assert!(play
            .notice
            .as_deref()
            .unwrap()
            .contains("not fighting anything"));
        play.run_macro_act(Act::Assist(Aim::Token(Token::Target)));
        assert!(play
            .notice
            .as_deref()
            .unwrap()
            .contains("is not fighting anything"));
        assert_eq!(play.selected_target, Some(GUIDE));
    }

    #[test]
    fn steering_turns_the_world_direction_into_view_axes_and_keeps_the_gap() {
        // Camera yaw 0 looks along -Z: a target at -Z is straight ahead.
        let ahead = steer(Vec3::ZERO, Vec3::new(0., 0., -10.), 1., false, 0.).unwrap();
        assert!((ahead - Vec2::Y).length() < 1e-5, "{ahead}");
        // +X is the view's +X side at yaw 0.
        let side = steer(Vec3::ZERO, Vec3::new(10., 0., 0.), 1., false, 0.).unwrap();
        assert!((side - Vec2::X).length() < 1e-5, "{side}");
        // Behind the camera at yaw 0 is back.
        let back = steer(Vec3::ZERO, Vec3::new(0., 3., 10.), 1., false, 0.).unwrap();
        assert!((back + Vec2::Y).length() < 1e-5, "{back}");
        // A quarter turn of the camera: the same target is now to the side.
        let turned = steer(
            Vec3::ZERO,
            Vec3::new(0., 0., -10.),
            1.,
            false,
            std::f32::consts::FRAC_PI_2,
        )
        .unwrap();
        assert!((turned.length() - 1.).abs() < 1e-5);
        assert!(turned.y.abs() < 1e-5, "{turned}");
        // Height does not count; within the gap it stops.
        assert_eq!(
            steer(Vec3::ZERO, Vec3::new(0.9, 5., 0.), 1., false, 0.),
            None
        );
        assert!(steer(Vec3::ZERO, Vec3::new(1.2, 0., 0.), 1., false, 0.).is_some());
        // Once stopped, it waits until the actor is RESUME farther off.
        assert_eq!(
            steer(Vec3::ZERO, Vec3::new(1.2, 0., 0.), 1., true, 0.),
            None
        );
        assert!(steer(
            Vec3::ZERO,
            Vec3::new(1. + RESUME + 0.1, 0., 0.),
            1.,
            true,
            0.
        )
        .is_some());
        assert_eq!(
            steer(Vec3::ZERO, Vec3::new(f32::NAN, 0., 0.), 1., false, 0.),
            None
        );
    }

    #[test]
    fn party_rows_follow_the_party_list_order() {
        let members = [Member::SanDoriaHealer, Member::SanDoriaVanguard];
        assert_eq!(party_row(0, &members), Some(Candidate::Own));
        assert_eq!(
            party_row(1, &members),
            Some(Candidate::Member(Member::SanDoriaHealer))
        );
        assert_eq!(
            party_row(2, &members),
            Some(Candidate::Member(Member::SanDoriaVanguard))
        );
        assert_eq!(party_row(3, &members), None);
        assert_eq!(party_row(5, &[]), None);
        assert_eq!(party_row(0, &[]), Some(Candidate::Own));
    }

    #[test]
    fn assist_finds_the_fight_of_the_player_members_and_actors() {
        let healer = Candidate::Member(Member::SanDoriaHealer);
        assert_eq!(
            assist_of(Candidate::Own, Some(7), Some(7), false),
            Assist::Opponent(7)
        );
        assert_eq!(assist_of(Candidate::Own, None, None, false), Assist::Idle);
        assert_eq!(assist_of(healer, None, Some(9), true), Assist::Opponent(9));
        // A member that is not out in the party fights nothing.
        assert_eq!(assist_of(healer, None, Some(9), false), Assist::Idle);
        assert_eq!(assist_of(healer, Some(9), None, true), Assist::Idle);
        // An actor in the fight fights the party; any other fights nothing.
        assert_eq!(
            assist_of(Candidate::Npc(9), Some(9), None, false),
            Assist::FightsYou
        );
        assert_eq!(
            assist_of(Candidate::Npc(9), None, Some(9), false),
            Assist::FightsYou
        );
        assert_eq!(
            assist_of(Candidate::Npc(4), Some(9), Some(9), false),
            Assist::Idle
        );
    }
}
