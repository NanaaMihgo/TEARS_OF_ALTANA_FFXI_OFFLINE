//! Zeni in play (`crate::znm`): the pictures, Ryo and Sanraku.
use super::*;
use crate::znm::{self, Lure};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::authority) enum Act {
    Trapper,
    Plates,
    HandIn,
    /// Row of `znm::TROPHIES`.
    Trophy(u8),
    /// Row of `znm::LURES`.
    Lure(u8),
}

/// ENGINE-AUTHORED: their pages.
pub(super) const RYO: &str =
    "Ryo looks after Sanraku's pictures. A Soultrapper takes one of the monster you are fighting: use a blank soul plate while you fight. The weaker, the nearer and the rarer the monster, the better.";
pub(super) const SANRAKU: &str =
    "Sanraku pays zeni for pictures of monsters, and for zeni he tells how rare ones are called.";

fn act(a: Act) -> super::Act {
    super::Act::Hunt(a)
}

fn today(state: &State) -> u32 {
    crate::side_systems::day(state.clock.ticks())
}

pub(super) fn ryo(state: &State) -> Page {
    let gil = |n: u32| (state.wallet.gil() < n).then(|| format!("Requires {n} gil"));
    let mut out = Page::default();
    out.lines.push(format!(
        "Today's subject: {} | {} zeni",
        znm::subject(today(state)),
        state.side.znm.zeni
    ));
    if state.inventory.count(znm::TRAPPER) == 0 {
        out.rows.push(
            Row::new(
                format!("Soultrapper | {} gil", znm::TRAPPER_GIL),
                act(Act::Trapper),
            )
            .unless(gil(znm::TRAPPER_GIL)),
        );
    }
    out.rows.push(
        Row::new(
            format!(
                "{} blank soul plates | {} gil",
                znm::PLATES,
                znm::PLATES_GIL
            ),
            act(Act::Plates),
        )
        .unless(gil(znm::PLATES_GIL)),
    );
    out
}

pub(super) fn sanraku(state: &State) -> Page {
    let purse = &state.side.znm;
    let mut out = Page::default();
    out.lines.push(format!("{} zeni", purse.zeni));
    if !purse.pictures.is_empty() {
        let left = purse.left(today(state));
        out.rows.push(
            Row::new(
                format!("Hand in pictures ({} held)", purse.pictures.len()),
                act(Act::HandIn),
            )
            .unless((left == 0).then(|| "He takes no more pictures today".into())),
        );
    }
    for (i, (item, seal)) in znm::TROPHIES.iter().enumerate() {
        if state.fish_held(*item) > 0 {
            let name = znm::SEAL_NAMES[usize::from(*seal)];
            out.rows.push(
                Row::new(
                    format!("{}: {name}", amount(*item, 1)),
                    act(Act::Trophy(i as u8)),
                )
                .unless(
                    purse
                        .seal(*seal)
                        .then(|| "That seal is held already".into()),
                ),
            );
        }
    }
    for (i, lure) in znm::LURES.iter().enumerate() {
        // As his menu: the first tier always, another once its seals are held.
        if lure.seals.iter().all(|s| purse.seal(*s)) {
            out.rows.push(
                Row::new(
                    format!(
                        "{}: {} | {} zeni",
                        lure.mob,
                        amount(lure.item, 1),
                        lure.zeni()
                    ),
                    act(Act::Lure(i as u8)),
                )
                .unless(lure_blocker(state, *lure)),
            );
        }
    }
    out
}

fn lure_blocker(state: &State, lure: Lure) -> Option<String> {
    if state.fish_held(lure.item) > 0 {
        return Some("You hold one already".into());
    }
    (state.side.znm.zeni < lure.zeni()).then(|| format!("Requires {} zeni", lure.zeni()))
}

pub(super) fn take(state: &mut State, act: Act) -> bool {
    match act {
        Act::Trapper => buy(state, znm::TRAPPER, 1, znm::TRAPPER_GIL),
        Act::Plates => buy(state, znm::PLATE, znm::PLATES, znm::PLATES_GIL),
        Act::HandIn => {
            let day = today(state);
            let (n, zeni) = state.side.znm.hand_in(day);
            let total = state.side.znm.zeni;
            log(
                state,
                Event::new(
                    "Sanraku takes {0} pictures for {1} zeni. You have {2} zeni.",
                    [i32::from(n), zeni as i32, total as i32, 0],
                ),
            );
            n > 0
        }
        Act::Trophy(i) => {
            let (item, seal) = znm::TROPHIES[usize::from(i)];
            if state.side.znm.seal(seal) || !state.fish_take(item, 1) {
                return false;
            }
            state.side.znm.seals |= 1 << seal;
            log(
                state,
                Event::new(
                    "Sanraku takes the {item0} and gives you its seal.",
                    [i32::from(item), 0, 0, 0],
                ),
            );
            true
        }
        Act::Lure(i) => {
            let lure = znm::LURES[usize::from(i)];
            let mut paid = state.side.znm.clone();
            if lure_blocker(state, lure).is_some() || !paid.pay(lure) {
                return false;
            }
            // Room first: nothing is spent on a full bag.
            if give(state, lure.item, 1) {
                state.side.znm = paid;
            }
            true
        }
    }
}

fn buy(state: &mut State, item: crate::inventory::Item, count: u16, gil: u32) -> bool {
    let id = item as u16;
    if state.wallet.gil() < gil {
        return false;
    }
    if give(state, id, count) && !state.wallet.debit(gil) {
        state.fish_take(id, count);
        return false;
    }
    true
}

impl State {
    /// Why no picture can be taken now with a blank soul plate.
    pub fn picture_blocker(&self) -> Option<&'static str> {
        if self.inventory.count(znm::PLATE) == 0 {
            return Some("Item not owned");
        }
        if self.inventory.count(znm::TRAPPER) == 0 {
            return Some("You need a Soultrapper (Ryo, Aht Urhgan Whitegate)");
        }
        if self.health.hp == 0 {
            return Some("Downed");
        }
        if let Some(reason) = self.lifecycle_with_combat(false, true) {
            return Some(reason);
        }
        if self.player_action_blocked() {
            return Some("You cannot act");
        }
        if self.practice.is_none_or(|r| !r.active()) {
            return Some("Used on the monster you are fighting");
        }
        if self.side.znm.ready > self.clock.ticks() {
            return Some("The Soultrapper is not ready");
        }
        if self.side.znm.pictures.len() >= znm::KEPT {
            return Some("You carry all the pictures you can: see Sanraku");
        }
        None
    }
}

/// Take a picture of the monster fought: a plate is spent, and 7 in 10 come
/// out.
pub(in crate::authority) fn picture(state: &mut State) -> bool {
    if state.picture_blocker().is_some() {
        return false;
    }
    let Some(round) = state.practice else {
        return false;
    };
    let id = round.opponent.npc_id();
    if !state.inventory.remove(znm::PLATE, 1) {
        return false;
    }
    state.side.znm.ready = state.clock.ticks() + znm::REUSE * 60;
    let mut draw = draws(state, id);
    if draw() % 100 >= znm::SUCCESS {
        log(state, Event::new("The picture does not come out.", [0; 4]));
        return true;
    }
    let tables = crate::lsb_mobs::tables().ok();
    let actor = state.area.as_ref().and_then(|a| a.actor(id));
    let max = u32::from(round.max_hp()).max(1);
    let sight = znm::Sight {
        level: tables.and_then(|t| t.spawn(id)).map_or(1, |s| s.levels.1),
        hp: (u32::from(round.enemy_hp) * 100 / max).min(100) as u8,
        notorious: tables.is_some_and(|t| t.spawn(id).is_some_and(|s| t.notorious(s))),
        distance: state
            .area_actor_position(id)
            .xz()
            .distance(state.player.position.xz()),
        size: actor.map_or(0.5, |a| a.radius),
        subject: crate::roe::ecosystem(id) == Some(znm::subject(today(state))),
    };
    super::super::asa_actions::pictured(state, id);
    let worth = znm::worth(sight, draw());
    state.side.znm.pictures.push(worth);
    let kept = state.side.znm.pictures.len() as i32;
    log(
        state,
        Event::new(
            "You take a picture worth about {0} zeni ({1} kept).",
            [i32::from(worth), kept, 0, 0],
        ),
    );
    true
}

#[cfg(test)]
pub(super) mod testing {
    use super::*;
    use crate::collision::CollisionWorld;

    /// An Authority on a flat floor in Aht Urhgan Whitegate, beside `actor`.
    pub(in crate::authority) fn beside(actor: u32) -> Authority {
        let row = crate::lsb_npcs::rows()
            .iter()
            .find(|r| r.id == actor)
            .unwrap();
        let zone = row.zone;
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap()
            .scene;
        let spawn = row.position + Vec3::Z * 1.5;
        let area = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene,
                    area_ordinal: zone,
                    entity_slot: 6964,
                    entity_source: 91,
                    area_source: 92,
                },
                Vec::new(),
                spawn,
            )
            .unwrap(),
        );
        let (x0, x1, y) = (-900., 900., row.position.y);
        let mut h = Authority::new_area(
            CollisionWorld::new([
                [[x0, y, x0], [x1, y, x1], [x1, y, x0]],
                [[x0, y, x0], [x0, y, x1], [x1, y, x1]],
            ]),
            Vec2::new(spawn.x, spawn.z),
            scene,
            area,
        )
        .unwrap();
        h.state.career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        h.state.wallet = h.state.wallet.prepare();
        // Only the one looked for, whoever else stands near.
        h.state.npcs.retain(|n| n.id == actor);
        assert_eq!(h.state.npcs.len(), 1, "{actor:#x} is placed");
        assert!(h.state.wallet.credit(5_000));
        h
    }

    pub(in crate::authority) fn send(h: &mut Authority, command: Command) -> bool {
        let r = Request {
            sequence: h.next_sequence(),
            command,
        };
        h.receive(&r.encode().unwrap()).unwrap()
    }

    pub(in crate::authority) fn pick(h: &mut Authority, label: &str) -> bool {
        let menu = h.state.warp_menu().expect("a menu");
        let row = menu
            .entries
            .iter()
            .find(|e| e.label.contains(label))
            .unwrap_or_else(|| panic!("{label}: {:?}", menu.entries));
        let choice = row.choice;
        send(h, Command::Warp(choice))
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{beside, pick, send};
    use super::*;
    use crate::inventory::Item;

    #[test]
    fn ryo_sells_the_camera_and_its_plates() {
        let mut h = beside(znm::RYO.1);
        assert!(send(&mut h, Command::Interact));
        assert!(pick(&mut h, "Soultrapper |"));
        assert!(pick(&mut h, "blank soul plates"));
        assert_eq!(h.state.inventory.count(Item::Soultrapper), 1);
        assert_eq!(h.state.inventory.count(Item::BlankSoulPlate), znm::PLATES);
        assert_eq!(
            h.state.wallet.gil(),
            5_000 - znm::TRAPPER_GIL - znm::PLATES_GIL
        );
        // A second one is not offered.
        let menu = h.state.warp_menu().unwrap();
        assert!(!menu
            .entries
            .iter()
            .any(|e| e.label.contains("Soultrapper |")));
        h.state.conversation.close();
        // Without a fight there is nothing to take a picture of.
        assert_eq!(
            h.state.item_use_blocker(Item::BlankSoulPlate),
            Some("Used on the monster you are fighting")
        );
        assert!(!send(&mut h, Command::UseMedicine(Item::BlankSoulPlate)));
        assert_eq!(h.state.inventory.count(Item::BlankSoulPlate), znm::PLATES);
    }

    /// The plate crosses the intent protocol, as every used item must.
    #[test]
    fn a_plates_use_round_trips_as_an_intent() {
        let request = Request {
            sequence: 7,
            command: Command::UseMedicine(znm::PLATE),
        };
        let bytes = request.encode().unwrap();
        assert_eq!(Request::decode(&bytes).unwrap(), request);
        let camera = Request {
            sequence: 7,
            command: Command::UseMedicine(znm::TRAPPER),
        };
        assert!(camera.encode().is_err(), "the camera itself is not used");
    }

    #[test]
    fn a_picture_is_taken_of_the_monster_fought() {
        let mut h = beside(znm::RYO.1);
        assert!(h.state.inventory.add(Item::Soultrapper, 1));
        assert!(h.state.inventory.add(Item::BlankSoulPlate, 12));
        let mut taken = 0;
        for n in 0..12u64 {
            h.state.clock = crate::clock::WorldClock::decode(1_000_000 + n * 7_919).unwrap();
            h.state.practice = Some(crate::practice::Round::for_opponent(
                crate::practice::Opponent::Scout,
                h.state.health.hp,
            ));
            assert!(h.state.practice.unwrap().active());
            assert_eq!(h.state.picture_blocker(), None);
            assert!(picture(&mut h.state));
            assert!(h.state.picture_blocker().is_some(), "it must rest");
            taken = h.state.side.znm.pictures.len();
        }
        assert_eq!(h.state.inventory.count(Item::BlankSoulPlate), 0);
        assert!((1..12).contains(&taken), "{taken}");
    }

    #[test]
    fn sanraku_pays_for_pictures_and_climbs_the_tiers() {
        let mut h = beside(znm::SANRAKU.1);
        h.state.side.znm.pictures = vec![150; 12];
        assert!(send(&mut h, Command::Interact));
        assert!(pick(&mut h, "Hand in pictures"));
        assert_eq!(h.state.side.znm.zeni, 1_500);
        assert_eq!(h.state.side.znm.pictures.len(), 2);
        assert!(!pick(&mut h, "Hand in pictures"), "ten a day");
        // The second tier is not on his list without its seal.
        let shown = |h: &Authority, mob: &str| {
            let menu = h.state.warp_menu().unwrap();
            menu.entries.iter().any(|e| e.label.contains(mob))
        };
        assert!(shown(&h, "Vulpangue") && !shown(&h, "Iriz Ima"));
        assert!(pick(&mut h, "Vulpangue"));
        assert_eq!(h.state.fish_held(2580), 1);
        assert_eq!(h.state.side.znm.zeni, 500);
        // Its trophy earns the seal that opens the next.
        assert!(h.state.fish_give(2616, 1));
        assert!(pick(&mut h, "Maroon seal"));
        assert_eq!(h.state.fish_held(2616), 0);
        assert!(shown(&h, "Iriz Ima"));
        assert!(!pick(&mut h, "Iriz Ima"), "too few zeni");
        h.state.side.znm.zeni = 2_000;
        assert!(pick(&mut h, "Iriz Ima"));
        assert!(!h.state.side.znm.seal(0) && h.state.fish_held(2577) == 1);
        let record = h.state.side.encode();
        assert_eq!(
            crate::side_systems::Record::decode(&record).unwrap(),
            h.state.side
        );
    }
}
