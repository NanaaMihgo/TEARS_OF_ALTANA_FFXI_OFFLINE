//! re775: the Mog House room's presentation.
//!
//! The host keeps the player at the entrance's street arrival while the
//! visit is open (`world_core::mog_house`); the room is drawn from its baked
//! bundle (`FFXI_MOG_HOUSES`) and walked here, on the room's own collision,
//! as presentation only: the drawn body and the camera follow the room pose
//! (`event_pose`), the host receives no movement. Talking to the room's
//! moogle opens its menu: the Mog Safe, the home storage, the job change and
//! leaving. Leaving also happens by walking back out through the doorway the
//! player came in by.
use super::mog_room::Page;
use super::*;
use ui::game::{Hit, Modal, ServiceChoice};
use world_core::authority::MogHouseCommand;

/// The room moogle's spot in the room (LandSandBoat's npc_list row at the
/// room's own origin).
pub const MOOGLE: Vec3 = Vec3::new(0., 0., 1.5);
/// Engine policy: the room's arrival, inside its doorway on the side away
/// from the moogle (the room file carries no arrival marker).
const ARRIVAL: Vec2 = Vec2::new(0., -3.5);
/// Engine policy: the moogle answers anywhere in the small room.
const TALK: f32 = 8.0;
/// Walking out this far past the arrival leaves the room.
const DOORWAY: f32 = 1.2;
const RUN: f32 = 5.0;

/// The drawn room the player stands in.
pub struct Room {
    pub collision: Arc<CollisionWorld>,
    pub position: Vec3,
    pub heading: f32,
    /// The room walk took input this step: the body's walk or run clip
    /// follows it (the host stands still at the street arrival meanwhile).
    pub moving: bool,
    arrival: Vec3,
}

/// The moogle's menu rows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    MogSafe,
    Storage,
    /// The account bank (`world_core::account_bank`).
    Bank,
    Furniture,
    Flowerpots,
    Delivery,
    ChangeJob,
    Leave,
}
pub const ENTRIES: [Entry; 8] = [
    Entry::MogSafe,
    Entry::Storage,
    Entry::Bank,
    Entry::Furniture,
    Entry::Flowerpots,
    Entry::Delivery,
    Entry::ChangeJob,
    Entry::Leave,
];
/// What a Nomad Moogle does (`State::nomad_moogle`).
pub const NOMAD_ENTRIES: [Entry; 5] = [
    Entry::MogSafe,
    Entry::Bank,
    Entry::Delivery,
    Entry::ChangeJob,
    Entry::Leave,
];
impl Entry {
    pub fn label(self) -> &'static str {
        match self {
            Self::MogSafe => "Mog Safe",
            Self::Storage => "Storage (home storage)",
            Self::Bank => "Account bank (every character)",
            Self::Furniture => "Furniture",
            Self::Flowerpots => "Flowerpots",
            Self::Delivery => "Delivery box",
            Self::ChangeJob => "Change job",
            Self::Leave => "Leave the Mog House",
        }
    }
}

impl Room {
    /// The room of `model` on its baked collision: the player arrives at
    /// the engine's arrival spot facing the moogle.
    pub fn new(model: u16, collision: Arc<CollisionWorld>) -> Result<Self, String> {
        let arrival = collision
            .ground(ARRIVAL, 3.)
            .filter(|g| g.normal.y > 0.7)
            .map(|g| Vec3::new(ARRIVAL.x, g.height, ARRIVAL.y))
            .filter(|p| collision.can_stand(*p, 0.3))
            .or_else(|| collision.spawn_near(ARRIVAL))
            .ok_or("The Mog House room has no floor")?;
        let to = MOOGLE - arrival;
        let _ = model;
        Ok(Self {
            collision,
            position: arrival,
            heading: to.x.atan2(to.z),
            moving: false,
            arrival,
        })
    }
    /// One presentation step of the room walk: the camera-relative intent
    /// at the run speed times `pace` (the Gameplay movement rate, as the
    /// host walks outside, so the body's walk/run split is the same in the
    /// room), on the room floor (steps up to 0.6 m), stopped by its walls.
    /// Returns whether the walk left through the doorway.
    pub fn walk(&mut self, input: Vec2, yaw: f32, dt: f32, pace: f32) -> bool {
        let pace = if pace.is_finite() && pace > 0. {
            pace
        } else {
            1.
        };
        if !input.is_finite() || input.length_squared() < 1e-6 || !(0. ..=0.25).contains(&dt) {
            return false;
        }
        let input = input.clamp_length_max(1.);
        // The camera looks along -(sin yaw, cos yaw): forward is away from it.
        let forward = Vec2::new(-yaw.sin(), -yaw.cos());
        let right = Vec2::new(-forward.y, forward.x);
        let dir = forward * input.y + right * input.x;
        let step = dir * RUN * pace * dt;
        let next = Vec2::new(self.position.x, self.position.z) + step;
        self.heading = dir.x.atan2(dir.y);
        let Some(ground) = self.collision.ground(next, self.position.y + 0.6) else {
            return false;
        };
        let to = Vec3::new(next.x, ground.height, next.y);
        if (ground.height - self.position.y).abs() > 0.6
            || ground.normal.y < 0.7
            || self
                .collision
                .segment_hit(self.position + Vec3::Y * 0.5, to + Vec3::Y * 0.5)
                .is_some()
        {
            return false;
        }
        self.position = to;
        // Back out past the arrival, away from the moogle: out of the door.
        let away =
            Vec2::new(self.arrival.x - MOOGLE.x, self.arrival.z - MOOGLE.z).normalize_or_zero();
        let past = Vec2::new(to.x - self.arrival.x, to.z - self.arrival.z).dot(away);
        past > DOORWAY
    }
    pub fn near_moogle(&self) -> bool {
        self.position.distance(MOOGLE) <= TALK
    }
}

impl PlayState {
    /// The host's open Mog House visit.
    pub fn in_mog_house(&self) -> bool {
        self.mog_house.inside()
    }
    /// The Mog Safe or the home storage is open in the room: the moogle is
    /// looking after the player's items.
    pub fn moogle_storing(&self) -> bool {
        self.in_mog_house() && self.storage_menu.is_some()
    }
    /// The drawn room while the visit is open.
    pub fn room(&self) -> Option<&Room> {
        self.room.as_ref().filter(|_| self.in_mog_house())
    }
    /// The room model the open visit shows.
    pub fn room_model(&self) -> Option<u16> {
        self.mog_house.visit.map(|v| v.model)
    }
    /// The viewer loaded the room's bundle (`None`: no room to draw; the
    /// moogle's menu is then offered at once).
    pub fn set_room(&mut self, room: Option<Room>) {
        self.room = room;
        self.event_pose = self.room.as_ref().map(|r| (r.position, r.heading));
        if self.room.is_none() && self.in_mog_house() {
            self.room_menu = Some(0);
        }
    }
    /// The visit ended (or never began): the room and its menu go.
    pub fn clear_room(&mut self) {
        if self.room.take().is_some() {
            self.event_pose = None;
        }
        self.room_menu = None;
        if self.storage_menu.is_some_and(|m| m.is_moogles()) {
            self.storage_menu = None;
            self.inventory_open = false;
        }
    }
    /// Movement inside: the room walk (presentation only). Walking out of
    /// the doorway leaves.
    pub(super) fn room_step(&mut self, input: Vec2, dt: f32) {
        if self.paused {
            return;
        }
        let yaw = self.yaw;
        let pace = f32::from(self.session_rules.movement_percent()) / 100.;
        let open =
            self.room_menu.is_some() || self.storage_menu.is_some() || self.career_choice.is_some();
        if self.room.is_none() || open {
            return;
        }
        // An emote holds the body where it is; moving stands a seated
        // body up first (the host does this itself outside the room).
        let wants = input.is_finite() && input.length_squared() >= 1e-6;
        if let Some(emote) = self.authority.state().and_then(|s| s.emote) {
            use world_core::emote::Kind;
            let stand = match emote.kind {
                Kind::SitDown | Kind::SitHold => Some(Kind::SitUp),
                Kind::ChairSit | Kind::ChairHold => Some(Kind::ChairStand),
                _ => None,
            };
            if let Some(room) = self.room.as_mut() {
                room.moving = false;
            }
            if let (true, Some(stand)) = (wants, stand) {
                self.command(Command::Emote(stand));
            }
            return;
        }
        let before = self.room.as_ref().map(|r| r.position);
        let Some(room) = self.room.as_mut() else {
            return;
        };
        let out = room.walk(input, yaw, dt, pace);
        // Furniture stands in the way, but never holds who is in it already.
        if let (Some(before), Some(now)) = (before, self.room.as_ref().map(|r| r.position)) {
            if self.mog_room.in_the_way(now) && !self.mog_room.in_the_way(before) {
                if let Some(room) = self.room.as_mut() {
                    room.position = before;
                }
            }
        }
        let Some(room) = self.room.as_mut() else {
            return;
        };
        room.moving = input.is_finite() && input.length_squared() >= 1e-6;
        self.event_pose = Some((room.position, room.heading));
        if out {
            self.leave_mog_house();
        }
    }
    /// After a host step: entering through an owned entrance the player's
    /// movement touched (`before` -> the current feet).
    pub(super) fn watch_mog_house_entrance(&mut self, before: Vec3) {
        let after = self.player.position;
        if self.in_mog_house() || after == before {
            return;
        }
        let Some(zone) = self.area.as_ref().map(|a| a.binding().area_ordinal) else {
            return;
        };
        let hit = self
            .mog_houses
            .zone(zone)
            .find(|e| e.crossed(before, after))
            .map(|e| e.entrance);
        if let Some(entrance) = hit {
            if self.command(Command::MogHouse(MogHouseCommand::Enter(entrance))) {
                log::info!("Mog House entered through entrance {entrance} of zone {zone}");
                self.notice = None;
            } else if let Some(reason) = self.mog_house_enter_blocker(entrance) {
                log::info!("Mog House entrance {entrance} of zone {zone}: {reason}");
                self.set_notice(Some(reason.into()));
            }
        }
    }
    pub fn leave_mog_house(&mut self) -> bool {
        let left = self.command(Command::MogHouse(MogHouseCommand::Leave));
        if left {
            self.clear_room();
            self.set_notice(Some("You leave the Mog House.".into()));
        }
        left
    }
    /// Talk inside the room: the moogle in reach opens its menu.
    pub(super) fn room_talk(&mut self) -> bool {
        if !self.in_mog_house() {
            return false;
        }
        if self.room().is_none_or(Room::near_moogle) {
            self.open_page(Page::Moogle);
            if self.mog_room.waiting(&self.post).next().is_some() {
                self.moogle_cue.set(Some(asset_cache::mog_moogle::DELIVERY));
            }
            self.notice = None;
            // A Moogle Kupo d'Etat: the moogle's own news first (the host
            // writes its lines to the log).
            if self.command(Command::MogHouse(MogHouseCommand::Moogle)) {
                self.set_notice(Some(
                    "Your moogle has something to tell you, kupo! (See the log.)".into(),
                ));
            }
        } else {
            self.set_notice(Some("Walk up to the moogle to talk.".into()));
        }
        true
    }
    /// The services of the Nomad Moogle just spoken to.
    pub(super) fn open_nomad_moogle(&mut self, spoken: Option<u32>) {
        if spoken.is_some_and(world_core::lsb_npcs::is_nomad_moogle)
            && self.nomad_moogle().is_some()
            && self.career.campaign().is_some()
        {
            self.open_page(Page::Moogle);
            self.notice = None;
        }
    }
    /// The moogle's rows: at home, or a Nomad Moogle's.
    fn moogle_entries(&self) -> &'static [Entry] {
        if self.in_mog_house() {
            &ENTRIES
        } else {
            &NOMAD_ENTRIES
        }
    }
    fn room_rows(&self) -> Vec<ServiceChoice> {
        if self.room_page != Page::Moogle {
            return self.page_choices(self.room_page);
        }
        self.moogle_entries()
            .iter()
            .enumerate()
            .map(|(i, e)| ServiceChoice {
                item: None,
                id: i as u8,
                label: if *e == Entry::Leave && !self.in_mog_house() {
                    "Say goodbye".into()
                } else {
                    e.label().into()
                },
                blocker: match e {
                    Entry::Storage => self.storage_access_blocker().map(str::to_owned),
                    Entry::Bank => self.bank_access_blocker().map(str::to_owned),
                    Entry::ChangeJob => self.job_selection_blocker().map(str::to_owned),
                    _ => None,
                },
            })
            .collect()
    }
    pub(super) fn room_modal(&self) -> Option<Modal> {
        let selected = self.room_menu?;
        let rows = self.room_rows();
        let mut lines = vec![
            if self.in_mog_house() {
                "Welcome home, kupo! What would you like to do?".to_owned()
            } else {
                "What would you like to do, kupo?".to_owned()
            },
            format!(
                "Mog Safe {}/{} stacks",
                self.mog_house
                    .safe
                    .slots()
                    .iter()
                    .filter(|s| s.item.is_some())
                    .count(),
                world_core::mog_house::SAFE_SLOTS
            ),
        ];
        let waiting = self.mog_room.waiting(&self.post).count();
        if waiting > 0 {
            lines.push(match waiting {
                1 => "A parcel waits in the delivery box.".into(),
                n => format!("{n} parcels wait in the delivery box."),
            });
        }
        let (title, text) = self.page_text(self.room_page);
        if self.room_page != Page::Moogle {
            lines = text;
        }
        if let Some(notice) = &self.notice {
            lines.insert(0, notice.clone());
        }
        Some(Modal::Warp {
            title: title.into(),
            lines,
            selected: selected.min(rows.len().saturating_sub(1) as u16),
            rows,
        })
    }
    fn room_action(&mut self, index: usize) -> bool {
        if self.room_page != Page::Moogle {
            return self.page_action(self.room_page, index);
        }
        let Some(entry) = self.moogle_entries().get(index).copied() else {
            return false;
        };
        if let Some(reason) = self.room_rows()[index].blocker.clone() {
            self.set_notice(Some(reason));
            return false;
        }
        self.room_menu = None;
        match entry {
            Entry::Furniture => self.open_page(Page::Furniture),
            Entry::Flowerpots => self.open_page(Page::Pots),
            Entry::Delivery => self.open_page(Page::Delivery),
            Entry::MogSafe => self.open_mog_safe(),
            Entry::Bank => self.open_bank(),
            Entry::Storage => {
                self.inventory_open = true;
                self.open_storage();
            }
            Entry::ChangeJob => self.career_choice = Some(0),
            Entry::Leave if !self.in_mog_house() => {}
            Entry::Leave => {
                return self.leave_mog_house();
            }
        }
        true
    }
    pub(super) fn room_key(&mut self, key: KeyCode) -> KeyAction {
        let last = (self.room_rows().len() as u16).saturating_sub(1);
        let selected = self.room_menu.unwrap_or(0);
        match key {
            KeyCode::Escape => {
                if self.page_back() {
                    self.notice = None;
                    return KeyAction::Handled;
                }
                self.room_menu = None;
                self.notice = None;
                // Without a drawn room the menu is the room.
                if self.in_mog_house() && self.room().is_none() {
                    self.room_menu = Some(selected);
                }
            }
            KeyCode::ArrowUp | KeyCode::KeyW => {
                self.room_menu = Some(selected.min(last).saturating_sub(1));
            }
            KeyCode::ArrowDown | KeyCode::KeyS => {
                self.room_menu = Some((selected + 1).min(last));
            }
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                self.room_action(usize::from(selected.min(last)));
            }
            _ => {}
        }
        KeyAction::Handled
    }
    pub(super) fn room_hit(&mut self, shown: &Modal, hit: Hit) -> bool {
        match hit {
            Hit::PassageAction(id)
                if matches!(shown, Modal::Warp { rows, .. }
                    if rows.iter().any(|r| r.id == id && r.blocker.is_none())) =>
            {
                self.room_menu = Some(u16::from(id));
                self.room_action(usize::from(id))
            }
            Hit::PassageClose => self.room_key(KeyCode::Escape) == KeyAction::Handled,
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor() -> Arc<CollisionWorld> {
        Arc::new(CollisionWorld::new([
            [[-8., 0., -12.], [8., 0., 8.], [8., 0., -12.]],
            [[-8., 0., -12.], [-8., 0., 8.], [8., 0., 8.]],
        ]))
    }

    #[test]
    fn the_room_walk_stays_on_the_floor_and_leaves_through_the_doorway() {
        let mut room = Room::new(0x121, floor()).unwrap();
        assert!((room.position - Vec3::new(0., 0., -3.5)).length() < 0.6);
        assert!(room.near_moogle());
        // Camera behind the player looking toward +z (yaw = pi): forward +z.
        for _ in 0..60 {
            assert!(!room.walk(Vec2::new(0., 1.), std::f32::consts::PI, 1. / 60., 1.));
        }
        assert!(room.near_moogle());
        // Off the floor's edge the walk stops.
        for _ in 0..240 {
            room.walk(Vec2::new(1., 0.), std::f32::consts::PI, 1. / 60., 1.);
        }
        assert!(room.position.x.abs() <= 8.);
        // Back out of the doorway (toward -z, past the arrival).
        let mut out = false;
        for _ in 0..240 {
            room.position.x = 0.;
            out |= room.walk(Vec2::new(0., -1.), std::f32::consts::PI, 1. / 60., 1.);
        }
        assert!(out);
    }

    /// Norg's Nomad Moogle: its line first, then its services; the Mog Safe
    /// returns to them, and they close when the player leaves it.
    #[test]
    fn a_nomad_moogle_opens_its_services_after_its_line() {
        use world_core::{
            area::{Binding, Definition},
            authority::Authority,
            campaign::Campaign,
            jobs::{Career, Job},
        };
        const MOOGLE: u32 = 0x010f_c02f;
        let at = world_core::lsb_npcs::row(MOOGLE).unwrap().position;
        let beside = at + Vec3::X * 1.5;
        let scene = world_core::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == 252)
            .unwrap()
            .scene;
        let area = Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: 252,
                entity_slot: 6972,
                entity_source: 91,
                area_source: 92,
            },
            vec![],
            beside,
        )
        .unwrap();
        let (x, y, z) = (at.x, at.y, at.z);
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [
                    [x - 30., y, z - 30.],
                    [x + 30., y, z + 30.],
                    [x + 30., y, z - 30.],
                ],
                [
                    [x - 30., y, z - 30.],
                    [x - 30., y, z + 30.],
                    [x + 30., y, z + 30.],
                ],
            ]),
            Vec2::new(beside.x, beside.z),
            scene,
            Arc::new(area),
        )
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.data_mut().career = Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap();
        authority.restore(cp).unwrap();
        let client = Client::diagnostic(authority).unwrap();
        let mut play = PlayState::from_client(client, None);
        assert_eq!(play.nomad_moogle(), Some(MOOGLE));
        assert!(play.command(Command::SelectTarget(Some(MOOGLE))));
        assert!(play.interact());
        assert_eq!(play.conversation.npc_id(), Some(MOOGLE));
        assert!(play.room_menu.is_none());
        for _ in 0..8 {
            if play.conversation.is_open() {
                play.interact();
            }
        }
        let rows = play.room_rows();
        assert_eq!(rows.len(), NOMAD_ENTRIES.len());
        // This client keeps no saves folder, so there is no bank.
        assert!(
            rows.iter()
                .all(|r| r.blocker.is_none() || r.label.starts_with("Account bank")),
            "{rows:?}"
        );
        assert_eq!(play.room_menu, Some(0));
        assert!(play.room_modal().is_some());
        play.room_key(KeyCode::Enter);
        assert!(play.storage_menu.is_some_and(|m| m.is_safe()));
        play.storage_key(KeyCode::Escape);
        assert_eq!(play.room_menu, Some(0));
        // The account bank with the bag's things and the satchel's.
        play.open_bank();
        assert!(play.storage_menu.is_some_and(|m| m.is_moogles()));
        let ui::game::Modal::Storage { title, blocker, .. } = play.storage_modal() else {
            panic!("no storage window");
        };
        assert!(title.starts_with("Account Bank"));
        assert_eq!(
            blocker.as_deref(),
            Some("The account bank needs a saves folder")
        );
        play.storage_key(KeyCode::Escape);
        assert_eq!(play.room_menu, Some(0));
        // Its last row says goodbye; Escape does too.
        play.room_action(NOMAD_ENTRIES.len() - 1);
        assert!(play.room_menu.is_none());
        play.open_nomad_moogle(Some(MOOGLE));
        play.room_key(KeyCode::Escape);
        assert!(play.room_menu.is_none());
        // Ru'Lude Gardens' keeps to the limit breaks.
        play.open_nomad_moogle(Some(0x010f_3075));
        assert!(play.room_menu.is_none());
    }
    #[test]
    fn the_room_walk_keeps_the_gameplay_movement_rate() {
        // At twice the movement rate the body covers twice the ground, so
        // its measured rate stays a run (above half the rate) as outside.
        let step = |pace: f32| {
            let mut room = Room::new(0x121, floor()).unwrap();
            let from = room.position;
            room.walk(Vec2::new(1., 0.), std::f32::consts::PI, 1. / 60., pace);
            (room.position - from).length()
        };
        let (one, two) = (step(1.), step(2.));
        assert!((one - RUN / 60.).abs() < 1e-4, "{one}");
        assert!((two - 2. * one).abs() < 1e-4, "{two}");
        // A broken rate walks at the ordinary speed.
        assert!((step(f32::NAN) - one).abs() < 1e-6);
        let rate = two * 60. / crate::avatar::REFERENCE_SPEED;
        assert_eq!(
            crate::avatar::gait_at(rate, 2.).map(|g| g.0),
            Some(asset_cache::character::Locomotion::Run)
        );
    }
}
