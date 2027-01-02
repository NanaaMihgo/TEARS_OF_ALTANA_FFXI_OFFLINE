//! Local NPC conversation state. Content and rules are authored for this engine.
use crate::collision::CollisionWorld;
use glam::Vec3;

#[derive(Clone)]
pub struct Npc {
    pub id: u32,
    pub name: String,
    pub position: Vec3,
    pub pages: Vec<String>,
}

/// Whether the player sees `npc` (nothing drawn in between, at the waist or
/// at the head).
/// re811: an Auction House counter always: its talk target stands behind
/// the drawn counter (`lsb_shops::counter_stand`), which the line would
/// cross; it is talked to across the counter, as in retail.
pub fn in_sight(world: &CollisionWorld, player: Vec3, npc: &Npc) -> bool {
    crate::lsb_shops::is_auction_counter(npc.id)
        || set_in_wall(npc.id)
        || [1., HEAD_HEIGHT].into_iter().any(|height| {
            let up = Vec3::Y * height;
            let (eye, spot) = (player + up, npc.position + up);
            world.segment_hit(eye, spot).is_none()
                || is_thing(npc.id)
                    && (eye.distance(spot) <= OWN_BODY
                        || world
                            .segment_hit(eye, spot + (eye - spot).normalize() * OWN_BODY)
                            .is_none())
        })
}

/// ENGINE: how near to a thing (a lamp post, a tree to log, a crystal, a rock)
/// something may cross the line to it: its spot is inside the thing itself.
/// In 24 areas measured, some 30 points had no clear line from any floor
/// beside them without this; LandSandBoat asks for no clear line at all. A
/// person is never inside a wall.
const OWN_BODY: f32 = 1.5;

/// Whether `id` is an entity of the game that has no body of a person.
fn is_thing(id: u32) -> bool {
    id >> 24 == 1 && !crate::lsb_npcs::is_person(id)
}

/// ENGINE: the second line of [`in_sight`], over a shop counter or a desk
/// that hides the first (Kupipi in Heavens Tower, most clerks). A wall
/// stands in both.
const HEAD_HEIGHT: f32 = 1.75;

/// re848: undrawn examine spots set in a wall (a gate passage's door, the
/// library's History shelf): the wall or shelf they are part of stands
/// between them and the player, so, like an Auction House counter, they
/// answer within reach without a clear line. re855: and Rala Waterways'
/// Sluice Gate #6 (its spot inside the gate).
pub fn set_in_wall(id: u32) -> bool {
    id == crate::soa::HISTORY
        || id == crate::soa::SLUICE_GATE
        // re861: the Antiquated Sluice Gate (its spot in the gate too).
        || id == crate::soa::ANTIQUATED_SLUICE_GATE
        // re907: Masad behind Teodor's gaming table (Western Adoulin): the
        // walks found no clear line to him from any side within his reach;
        // the retail server checks none.
        || id == crate::soa::MASAD
        // Perih Vashai (Windurst Woods, the Ranger quests): a post of the
        // area's collision stands on her very spot.
        || id == PERIH_VASHAI
        // The expansion missions' doors, gates and circles: most are the
        // object itself, and their spot is inside it.
        || crate::story_beats::is_actor(id)
        || crate::gate_passages::is_marker(id)
        // re906: the WotG and Crystal War examine spots set in their own
        // object (a monument, a gate, a rally banner, a portal, a block,
        // snow against a rock face, Hoarfang at the cliff): the walks found
        // no clear line to them from the approach floor.
        || IN_THEIR_OBJECT.contains(&id)
}

const PERIH_VASHAI: u32 = 0x010f_1076;

/// re906: the spots [`set_in_wall`] adds (owned rows).
const IN_THEIR_OBJECT: [u32; 15] = [
    crate::rov::OAKEN_DOOR,
    0x0105_8372, // North Gustaberg [S]: Monument
    0x0105_83aa, // North Gustaberg [S]: Stonehoused Adit
    0x010a_f2e2, // The Eldieme Necropolis [S]: Sarcophagus
    0x0108_82db, // Beaucedine Glacier [S]: Hoarfang
    crate::wotg::BULWARK_GATE,
    crate::wotg::RALLY_POINT_RED,
    crate::wotg::RALLY_POINT_GREEN,
    crate::wotg::RALLY_POINT_BLUE,
    crate::wotg::SPELL_WORKED_SNOW,
    crate::wotg::EXCAVATED_SNOW,
    crate::wotg::PECULIAR_GLINT,
    crate::wotg::ORNATE_BLOCK,
    crate::gate_passages::FORBIDDING_PORTAL,
    crate::wotg::THRONE_DOOR,
];

#[derive(Default, Clone)]
pub struct Conversation {
    active: Option<(u32, usize)>,
}

impl Conversation {
    /// Whether `npc` answers a talk from `player` now (it has pages, stands
    /// within its reach and in sight).
    fn answers(world: &CollisionWorld, player: Vec3, npc: &Npc) -> bool {
        !npc.pages.is_empty() && Self::near(world, player, npc)
    }
    /// Whether `player` stands within `npc`'s reach and sees it.
    pub fn near(world: &CollisionWorld, player: Vec3, npc: &Npc) -> bool {
        // re750: a town NPC at its retail spot answers at the server's
        // reach (`lsb_npcs::talk_reach`), every other NPC at 2.5 m.
        npc.position.distance_squared(player)
            <= crate::lsb_npcs::talk_reach(npc.id, npc.position).powi(2)
            && in_sight(world, player, npc)
    }

    /// re879: the NPC a talk reaches: the selected `target` when it
    /// answers (as in retail, the player talks to the target: an Auction
    /// House counter beside its clerk, a resident beside another), else the
    /// nearest that answers.
    pub fn talked_to<'a>(
        world: &CollisionWorld,
        player: Vec3,
        npcs: &'a [Npc],
        target: Option<u32>,
    ) -> Option<&'a Npc> {
        let target = target.and_then(|id| npcs.iter().find(|npc| npc.id == id));
        // The target in reach has nothing to say: a neighbour does not
        // answer in its place.
        if target.is_some_and(|npc| npc.pages.is_empty() && Self::near(world, player, npc)) {
            return None;
        }
        target
            .filter(|npc| Self::answers(world, player, npc))
            .or_else(|| Self::nearest(world, player, npcs))
    }

    /// re879: open the conversation [`Self::talked_to`] names.
    pub fn open_talk(
        &mut self,
        world: &CollisionWorld,
        player: Vec3,
        npcs: &[Npc],
        target: Option<u32>,
    ) -> bool {
        let Some(npc) = Self::talked_to(world, player, npcs, target) else {
            return false;
        };
        self.active = Some((npc.id, 0));
        true
    }

    pub fn nearest<'a>(world: &CollisionWorld, player: Vec3, npcs: &'a [Npc]) -> Option<&'a Npc> {
        npcs.iter()
            .filter(|npc| Self::answers(world, player, npc))
            .min_by(|a, b| {
                a.position
                    .distance_squared(player)
                    .total_cmp(&b.position.distance_squared(player))
                    .then(a.id.cmp(&b.id))
            })
    }

    pub fn open(&mut self, world: &CollisionWorld, player: Vec3, npcs: &[Npc]) -> bool {
        let Some(npc) = Self::nearest(world, player, npcs) else {
            return false;
        };
        self.active = Some((npc.id, 0));
        true
    }

    pub fn is_open(&self) -> bool {
        self.active.is_some()
    }

    /// Stable conversation identity for read-only UI input validation.
    pub fn npc_id(&self) -> Option<u32> {
        self.active.map(|(id, _)| id)
    }

    /// The open page: the speaking NPC's id, the page index and its text
    /// (re699: the line the NPC's face voices).
    pub fn line<'a>(&self, npcs: &'a [Npc]) -> Option<(u32, usize, &'a str)> {
        let (id, page) = self.active?;
        let npc = npcs.iter().find(|npc| npc.id == id)?;
        Some((id, page, npc.pages.get(page)?))
    }

    pub fn page<'a>(&self, npcs: &'a [Npc]) -> Option<(&'a str, &'a str)> {
        let (id, page) = self.active?;
        let npc = npcs.iter().find(|npc| npc.id == id)?;
        Some((&npc.name, npc.pages.get(page)?))
    }

    pub fn advance(&mut self, npcs: &[Npc]) {
        if let Some((id, page)) = self.active {
            self.active = npcs
                .iter()
                .find(|npc| npc.id == id)
                .filter(|npc| page + 1 < npc.pages.len())
                .map(|_| (id, page + 1));
        }
    }

    pub fn close(&mut self) {
        self.active = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn npc(id: u32, position: Vec3) -> Npc {
        Npc {
            id,
            position,
            name: format!("Guide {id}"),
            pages: vec!["First".into(), "Second".into()],
        }
    }
    /// re848: the library's History shelf and its door back answer through
    /// the shelf or wall they are set in; an ordinary resident does not.
    #[test]
    fn spots_set_in_a_wall_answer_through_it() {
        let wall = CollisionWorld::new([
            [[0.5, 0.0, -2.0], [0.5, 3.0, -2.0], [0.5, 3.0, 2.0]],
            [[0.5, 0.0, -2.0], [0.5, 3.0, 2.0], [0.5, 0.0, 2.0]],
        ]);
        for (id, answers) in [
            (crate::soa::HISTORY, true),
            (crate::soa::SLUICE_GATE, true),
            (crate::gate_passages::LIBRARY_EXIT, true),
            (crate::gate_passages::LIBRARY_DOOR, true),
            (7, false),
        ] {
            let npcs = [npc(id, Vec3::X)];
            assert_eq!(
                Conversation::nearest(&wall, Vec3::ZERO, &npcs).is_some(),
                answers,
                "{id:#x}"
            );
        }
    }
    /// A street lamp of Lower Jeuno stands in its own post, a tree to log in
    /// its trunk: they answer through it, and not through a wall further off.
    #[test]
    fn a_thing_answers_from_inside_itself() {
        let wall = |x: f32| {
            CollisionWorld::new([
                [[x, 0.0, -2.0], [x, 3.0, -2.0], [x, 3.0, 2.0]],
                [[x, 0.0, -2.0], [x, 3.0, 2.0], [x, 0.0, 2.0]],
            ])
        };
        let person = crate::lsb_npcs::area_npcs(245)
            .find(|r| crate::lsb_npcs::is_person(r.id) && !set_in_wall(r.id))
            .unwrap()
            .id;
        for (id, x, answers) in [
            (0x010f_5091, 1.2, true),
            (0x010f_5091, 0.4, false),
            (person, 1.2, false),
            (7, 1.2, false),
        ] {
            let npcs = [npc(id, Vec3::X * 2.)];
            assert_eq!(
                Conversation::nearest(&wall(x), Vec3::ZERO, &npcs).is_some(),
                answers,
                "{id:#x} {x}"
            );
        }
    }
    #[test]
    fn people_answer_across_a_counter_but_not_through_a_wall() {
        let barrier = |top: f32| {
            CollisionWorld::new([
                [[0.5, 0.0, -2.0], [0.5, top, -2.0], [0.5, top, 2.0]],
                [[0.5, 0.0, -2.0], [0.5, top, 2.0], [0.5, 0.0, 2.0]],
            ])
        };
        let npcs = [npc(7, Vec3::X)];
        for (top, answers) in [(0.8, true), (1.4, true), (1.7, true), (2.0, false)] {
            assert_eq!(
                Conversation::nearest(&barrier(top), Vec3::ZERO, &npcs).is_some(),
                answers,
                "{top}"
            );
        }
    }
    #[test]
    fn range_visibility_and_stable_id_select_a_conversation() {
        let empty = CollisionWorld::new([]);
        let npcs = [npc(2, Vec3::X), npc(1, Vec3::NEG_X)];
        assert_eq!(
            Conversation::nearest(&empty, Vec3::ZERO, &npcs).unwrap().id,
            1
        );
        assert!(Conversation::nearest(&empty, Vec3::splat(20.0), &npcs).is_none());
        let wall = CollisionWorld::new([
            [[0.5, 0.0, -2.0], [0.5, 3.0, -2.0], [0.5, 3.0, 2.0]],
            [[0.5, 0.0, -2.0], [0.5, 3.0, 2.0], [0.5, 0.0, 2.0]],
        ]);
        assert!(Conversation::nearest(&wall, Vec3::ZERO, &npcs[..1]).is_none());
        let mut session = Conversation::default();
        assert!(session.open(&empty, Vec3::ZERO, &npcs));
        assert_eq!(session.npc_id(), Some(1));
        assert_eq!(session.page(&npcs), Some(("Guide 1", "First")));
        assert_eq!(session.line(&npcs), Some((1, 0, "First")));
        session.advance(&npcs);
        assert_eq!(session.page(&npcs), Some(("Guide 1", "Second")));
        assert_eq!(session.line(&npcs), Some((1, 1, "Second")));
        assert_eq!(session.line(&[]), None);
        session.advance(&npcs);
        assert!(!session.is_open());
        assert_eq!(session.npc_id(), None);
        assert!(session.open(&empty, Vec3::ZERO, &npcs));
        assert!(session.page(&[]).is_none());
        session.advance(&[]);
        assert!(!session.is_open());
    }
}
