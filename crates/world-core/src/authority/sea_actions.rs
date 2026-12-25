//! The Sea's Jailers in play (`crate::sea`): the ??? of Al'Taieu, the Grand
//! Palace of Hu'Xzoi and The Garden of Ru'Hmet (undrawn markers at
//! LandSandBoat's spots), the monsters they call (quest monsters,
//! `crate::quest_spawns`, caller `sea`) and the Garden's animosity. The
//! calls are session state (`State::sea`): an arrival or a restore sends
//! the called monsters away. A called monster's loot is its LandSandBoat
//! drop list, paid as any field monster's (`field_drop_actions::defeat`;
//! the first Jailer of Prudence to fall pays nothing); the palace Ix'aern's
//! Deed is drawn here (`crate::sea::placidity`). The Eo'zdei and Aw'aern
//! that hold Jailer of Temperance and the dragoon Ix'aern are field spawns
//! whose fall calls them (`crate::sea::Session::rose`).
use super::*;
use crate::sea::{self, Examined, Log};

fn zone(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

pub(super) fn log(state: &mut State, line: Log) {
    state
        .battle
        .push(state.clock.ticks(), crate::battle::Kind::Sea(line));
}

/// A uniform draw for `id` at this tick and win count.
fn draw(state: &State, id: u32) -> u64 {
    let mut x = state.clock.ticks().wrapping_mul(0x9e37_79b9_7f4a_7c15)
        ^ u64::from(state.progression.wins).rotate_left(29)
        ^ u64::from(id).rotate_left(41);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// The ??? of `zone` where their spot stands on this collision.
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    sea::markers(zone)
        .filter_map(|(id, at)| {
            let at = Vec3::new(at[0], -at[1], at[2]);
            let g = collision.ground(Vec2::new(at.x, at.z), at.y + 2.)?;
            ((g.height - at.y).abs() <= sea::FLOOR_REACH).then(|| Npc {
                id,
                name: "???".into(),
                position: Vec3::new(at.x, g.height, at.z),
                pages: vec!["Nothing out of the ordinary.".into()],
            })
        })
        .collect()
}

/// Examine `actor`: a ??? of the Sea. `true` when it answered.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = zone(state) else {
        return false;
    };
    if !sea::actor(zone, actor) {
        return false;
    }
    let now = state.clock.ticks();
    let mut session = state.sea;
    let examined = session.examine(zone, actor, |item| state.craft_held(item), now);
    let Examined::Calls { altar, count } = examined else {
        return false;
    };
    // No trade window: the items are handed over as the ??? is examined.
    for (item, n) in examined.takes() {
        state.craft_take(item, n);
        log(state, Log::Handed(item, n));
    }
    state.sea = session;
    for m in &altar.calls[..usize::from(count)] {
        log(state, Log::Called(*m));
    }
    true
}

/// Whether the Sea's called monster `id` stands (called, not yet
/// defeated).
pub(super) fn up(state: &State, id: u32) -> bool {
    state.sea.up(id)
}

/// Where a monster a fall called stands (engine frame): Jailer of
/// Temperance at his placeholder's spot, the dragoon Ix'aern at his
/// group's; `None` for the others (their quest spawn rows).
pub(super) fn spot(state: &State, id: u32) -> Option<Vec3> {
    state.sea.spot(id)
}

/// Whether called monster `id`'s fall pays nothing (the first Jailer of
/// Prudence to fall).
pub(super) fn withholds(state: &State, id: u32) -> bool {
    state.sea.withholds(id)
}

/// A defeated monster: an Aw'aern of the Garden's group may stir the
/// animosity; an Eo'zdei or Aw'aern that held Jailer of Temperance or the
/// dragoon Ix'aern calls him; a called monster is no longer called (Jailer
/// of Fortitude's and the palace Ix'aern's fall sends the others away,
/// Jailer of Love's may call Absolute Virtue), and the palace Ix'aern draws
/// his Deed.
pub(super) fn defeated(state: &mut State, id: u32) {
    let now = state.clock.ticks();
    let d = draw(state, id);
    let Some(zone) = zone(state) else {
        return;
    };
    let mut session = state.sea;
    if zone == sea::GARDEN && session.stir(id, now, d) {
        state.sea = session;
        log(state, Log::Animosity);
        return;
    }
    if let Some(m) = session.rose(zone, id, now, d) {
        state.sea = session;
        log(state, Log::Called(m));
        return;
    }
    let before = session;
    let organs = session.defeated(id, now, d >> 7);
    state.sea = session;
    for m in session.called().filter(|m| !before.up(*m)) {
        log(state, Log::Called(m));
    }
    if let Some(item) = organs
        .and_then(|n| sea::placidity(n, d >> 3))
        .and_then(|i| crate::inventory::Item::decode(u32::from(i)).ok())
    {
        super::field_drop_actions::pay(state, item);
    }
}

/// Arriving in an area: the called monsters are gone, and the animosity.
pub(super) fn arrive(state: &mut State) {
    state.sea.arrive();
}

impl Authority {
    /// The Sea's calls settle once nothing fights: the fallen (and those
    /// a leader's fall sent away) leave the population, and a called
    /// monster not yet standing joins it.
    pub(super) fn settle_sea(&mut self) {
        let state = self.state.as_ref();
        let Some(zone) = zone(state) else {
            return;
        };
        if ![sea::AL_TAIEU, sea::GRAND_PALACE, sea::GARDEN].contains(&zone)
            || super::bcnm_actions::fighting(state)
            || state.conversation.is_open()
        {
            return;
        }
        let fallen = sea::CALLED
            .iter()
            .any(|m| state.quest_spawn_present(*m) && !state.sea.up(*m));
        if fallen && self.dismiss_quest_spawns().is_err() {
            return;
        }
        let state = self.state.as_ref();
        let called: Vec<u32> = state.sea.called().collect();
        // No owned floor bears a monster that does not join: its call is
        // lost.
        if called.iter().any(|m| !state.quest_spawn_present(*m))
            && self.summon_quest_spawns().is_err()
        {
            let state = self.state.as_mut();
            for m in called {
                if !state.quest_spawn_present(m) {
                    let mut session = state.sea;
                    session.forget(m);
                    state.sea = session;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::Authority;
    use crate::collision::CollisionWorld;
    use crate::inventory::Item;
    use glam::{Vec2, Vec3};

    /// A host in `zone` on a floor under every ??? of the zone, every
    /// called monster and every field spawn (engine frame), the character
    /// beside the first ???.
    fn host(zone: u16) -> Authority {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap_or_else(|| panic!("zone {zone} is built"))
            .scene;
        let mut floors: Vec<Vec3> = sea::markers(zone)
            .map(|(_, a)| Vec3::new(a[0], -a[1], a[2]))
            .collect();
        // Jailer of Temperance and the dragoon Ix'aern stand where a fall
        // calls them.
        if zone == sea::GRAND_PALACE {
            floors.extend(
                sea::TEMPERANCE_PLACEHOLDERS.map(|p| crate::field_spawns::spawn(p).unwrap().home),
            );
        }
        if zone == sea::GARDEN {
            floors.extend(sea::DRG_SPOTS.map(|[x, y, z]| Vec3::new(x, -y, z)));
        }
        let near = floors.clone();
        floors.extend(
            crate::quest_spawns::zone_spawns(zone)
                .map(|s| s.at)
                .filter(|at| {
                    near.iter()
                        .all(|m| Vec2::new(m.x - at.x, m.z - at.z).length() > 30.)
                }),
        );
        let spawn = floors[0] + Vec3::new(0., 0., 3.);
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
        let mut triangles = Vec::new();
        for f in &floors {
            let (x, y, z, d) = (f.x, f.y, f.z, 14.);
            triangles.push([[x - d, y, z - d], [x + d, y, z + d], [x + d, y, z - d]]);
            triangles.push([[x - d, y, z - d], [x - d, y, z + d], [x + d, y, z + d]]);
        }
        let mut h = Authority::new_area(
            CollisionWorld::new(triangles),
            Vec2::new(spawn.x, spawn.z),
            scene,
            area,
        )
        .unwrap();
        arrive(h.state.as_mut());
        h
    }

    fn give(h: &mut Authority, item: u16, n: u16) {
        assert!(h.state.as_mut().craft_give(item, n), "{item}");
    }

    fn held(h: &Authority, item: u16) -> u16 {
        h.state.craft_held(item)
    }

    fn placed(h: &Authority, id: u32) -> bool {
        h.state.npcs.iter().any(|n| n.id == id)
    }

    /// Defeat called monster `id` the way a won round does: its drop list
    /// is paid, then the Sea's calls move on and settle.
    fn defeat(h: &mut Authority, id: u32) {
        assert!(h.state.quest_spawn_present(id), "{id}");
        assert!(up(&h.state, id));
        let state = h.state.as_mut();
        super::super::field_drop_actions::defeat(state, 1, id);
        defeated(state, id);
        h.settle_sea();
        // The gear goes, so the bag has room for the next fall.
        for item in crate::drop_gear::items() {
            let n = h.state.inventory.count(*item);
            if n > 0 {
                assert!(h.state.inventory.remove(*item, n));
            }
        }
    }

    /// Campaign play (outside it nothing drops).
    fn certain(h: &mut Authority) {
        h.state.as_mut().career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
    }

    /// Defeat field monster `id` until `item` drops (each defeat a new
    /// draw: the session's win count moves on).
    /// The other drops are thrown away (the bag would fill).
    fn hunt(h: &mut Authority, id: u32, item: u16, want: u16) {
        let wanted = Item::decode(u32::from(item)).unwrap();
        let bag = h.state.inventory;
        for wins in 0..40_000u32 {
            let state = h.state.as_mut();
            state.progression.wins = wins;
            super::super::field_drop_actions::defeat(state, 1, id);
            let got = state.inventory.count(wanted);
            state.inventory = bag;
            state
                .inventory
                .remove(wanted, state.inventory.count(wanted));
            assert!(got == 0 || state.inventory.add(wanted, got));
            state.treasure = Default::default();
            if got >= want {
                return;
            }
        }
        panic!("{id:#010x} never dropped {want} of {item}");
    }

    /// A field monster of `zone` whose template begins `template` (its
    /// first field spawn row).
    fn field(zone: u16, template: &str) -> u32 {
        let tables = crate::lsb_mobs::tables().unwrap();
        crate::field_spawns::zone_spawns(zone)
            .find(|s| {
                s.lsb
                    .and_then(|l| tables.spawn(l))
                    .is_some_and(|p| p.template.starts_with(template))
            })
            .unwrap_or_else(|| panic!("{zone} {template}"))
            .id
    }

    /// Carry `from`'s bag into `to` (the character walked over).
    fn walk(from: &Authority, to: &mut Authority) {
        to.state.as_mut().inventory = from.state.inventory;
    }

    #[test]
    fn the_field_monsters_drop_their_organs_and_chips() {
        // Rare drops: some draw yields each.
        use crate::field_drops::{roll, rolls};
        let rules = crate::session_rules::Rules::new(100, 1000, 100, 100, 100, 100, 100);
        for (zone, template, item) in [
            (sea::AL_TAIEU, "Ulxzomit_4088", Item::XzomitOrgan),
            (sea::AL_TAIEU, "Omxzomit_2978", Item::HQXzomitOrgan),
            (sea::AL_TAIEU, "Omaern_war", Item::AernOrgan),
            (sea::AL_TAIEU, "Ulaern_blm", Item::LuminianTissue),
            (sea::GRAND_PALACE, "Eoghrah", Item::GhrahMChip),
            (sea::GRAND_PALACE, "Indoor_aern_war", Item::HQAernOrgan),
            (sea::GARDEN, "Awghrah", Item::LuminionChip),
        ] {
            assert!(
                (0..4000u64).any(|seed| roll(rolls(zone, template), rules, seed).contains(&item)),
                "{template}"
            );
        }
        // Every placed field monster of the Sea has its drop list (but the
        // Qn'zdei, to which LandSandBoat gives none).
        for zone in [sea::AL_TAIEU, sea::GRAND_PALACE, sea::GARDEN] {
            for s in crate::field_spawns::zone_spawns(zone).filter(|s| s.name != "Qn'zdei") {
                let src = crate::field_drops::source(s.id).unwrap();
                assert!(!rolls(src.zone, &src.template).is_empty(), "{}", s.name);
            }
        }
    }

    /// Jailer of Fortitude: twelve Ghrah M chips at the Garden's ???; his
    /// fall pays the Second Virtue and sends his Kf'ghrah away.
    #[test]
    fn twelve_chips_call_fortitude_who_drops_the_second_virtue() {
        let mut h = host(sea::GARDEN);
        certain(&mut h);
        let qm = sea::ALTARS[1].id;
        assert!(placed(&h, qm));
        give(&mut h, sea::GHRAH_M_CHIP, 11);
        assert!(!talk(h.state.as_mut(), qm));
        give(&mut h, sea::GHRAH_M_CHIP, 1);
        assert!(talk(h.state.as_mut(), qm));
        assert_eq!(held(&h, sea::GHRAH_M_CHIP), 0);
        h.summon_quest_spawns().unwrap();
        for m in sea::ALTARS[1].calls {
            assert!(h.state.quest_spawn_present(*m), "{m}");
        }
        defeat(&mut h, sea::JAILER_OF_FORTITUDE);
        assert_eq!(held(&h, sea::SECOND_VIRTUE), 1);
        for m in sea::ALTARS[1].calls {
            assert!(!h.state.quest_spawn_present(*m), "{m}");
        }
        // His axe and torque are carried like any other drop.
        assert!(!h
            .state
            .battle
            .entries()
            .iter()
            .any(|e| matches!(e.kind, crate::battle::Kind::Sea(Log::LeftOut(_)))));
    }

    /// The Garden's Ix'aern: an Aw'aern of the group beside his ??? stirs
    /// the animosity; examining the ??? calls him with his two Qn'aern; he
    /// drops a Deed of Moderation or a Vice of Avarice.
    #[test]
    fn animosity_calls_the_gardens_ixaern_who_drops_his_deed() {
        let mut h = host(sea::GARDEN);
        certain(&mut h);
        let qm = sea::ALTARS[2].id;
        assert!(placed(&h, qm));
        assert!(!talk(h.state.as_mut(), qm));
        // Another Aw'aern never stirs it.
        for wins in 0..64 {
            let state = h.state.as_mut();
            state.progression.wins = wins;
            defeated(state, 16_920_651);
        }
        assert!(!h.state.sea.animosity(h.state.clock.ticks()));
        let mut falls = 0;
        while !h.state.sea.animosity(h.state.clock.ticks()) {
            let state = h.state.as_mut();
            state.progression.wins = falls;
            defeated(state, sea::ANIMOSITY_GROUP[falls as usize % 3]);
            falls += 1;
            assert!(falls < 200);
        }
        assert!(h
            .state
            .battle
            .entries()
            .iter()
            .any(|e| matches!(e.kind, crate::battle::Kind::Sea(Log::Animosity))));
        assert!(talk(h.state.as_mut(), qm));
        assert!(!h.state.sea.animosity(h.state.clock.ticks()));
        h.summon_quest_spawns().unwrap();
        defeat(&mut h, sea::IXAERN_DRK);
        assert_eq!(
            held(&h, sea::DEED_OF_MODERATION) + held(&h, sea::VICE_OF_AVARICE),
            1
        );
        // His Qn'aern stand on; the ??? answers nothing until they fall.
        for m in sea::QNAERN_DRK {
            assert!(h.state.quest_spawn_present(m));
        }
        for m in sea::QNAERN_DRK {
            defeat(&mut h, m);
        }
        assert_eq!(h.state.sea.called().count(), 0);
    }

    /// The palace's Ix'aern: a high-quality Aern organ calls him alone;
    /// he drops his Deed group a third of the time.
    #[test]
    fn an_organ_calls_the_palace_ixaern_who_may_drop_a_deed_of_placidity() {
        let mut h = host(sea::GRAND_PALACE);
        certain(&mut h);
        let qm = sea::ALTARS[3].id;
        assert!(placed(&h, qm));
        assert!(!talk(h.state.as_mut(), qm));
        give(&mut h, sea::HQ_AERN_ORGAN, 1);
        let mut wins = 0u32;
        loop {
            assert!(talk(h.state.as_mut(), qm));
            assert_eq!(held(&h, sea::HQ_AERN_ORGAN), 0);
            h.summon_quest_spawns().unwrap();
            assert!(h.state.quest_spawn_present(sea::IXAERN_MNK));
            assert!(!h.state.quest_spawn_present(sea::QNAERN_RDM));
            wins += 1;
            h.state.as_mut().progression.wins = wins;
            defeat(&mut h, sea::IXAERN_MNK);
            assert_eq!(h.state.sea.called().count(), 0);
            assert!(!h.state.quest_spawn_present(sea::IXAERN_MNK));
            if held(&h, sea::DEED_OF_PLACIDITY) + held(&h, sea::VICE_OF_ANTIPATHY) > 0 {
                break;
            }
            assert!(wins < 200);
            give(&mut h, sea::HQ_AERN_ORGAN, 1);
        }
    }

    /// Jailer of Justice end to end: Ghrah M chips from the Garden's
    /// Aw'ghrah calling Jailer of Fortitude and his Second Virtue; the
    /// Garden's Ix'aern (by animosity) until he drops a Deed of Moderation;
    /// a high-quality Xzomit organ from Al'Taieu's Xzomit; Jailer of
    /// Justice at his ??? and his Fourth Virtue.
    #[test]
    fn jailer_of_justice_is_reached_from_fortitude_the_ixaern_and_the_xzomit() {
        let mut garden = host(sea::GARDEN);
        certain(&mut garden);
        hunt(
            &mut garden,
            field(sea::GARDEN, "Awghrah"),
            sea::GHRAH_M_CHIP,
            12,
        );
        assert!(talk(garden.state.as_mut(), sea::ALTARS[1].id));
        garden.summon_quest_spawns().unwrap();
        defeat(&mut garden, sea::JAILER_OF_FORTITUDE);
        assert_eq!(held(&garden, sea::SECOND_VIRTUE), 1);
        let mut wins = 0u32;
        while held(&garden, sea::DEED_OF_MODERATION) == 0 {
            while !garden.state.sea.animosity(garden.state.clock.ticks()) {
                let state = garden.state.as_mut();
                wins += 1;
                state.progression.wins = wins;
                defeated(state, sea::ANIMOSITY_GROUP[0]);
            }
            assert!(talk(garden.state.as_mut(), sea::ALTARS[2].id));
            garden.summon_quest_spawns().unwrap();
            wins += 1;
            garden.state.as_mut().progression.wins = wins;
            defeat(&mut garden, sea::IXAERN_DRK);
            for m in sea::QNAERN_DRK {
                defeat(&mut garden, m);
            }
            assert!(wins < 5000);
        }
        let mut altaieu = host(sea::AL_TAIEU);
        certain(&mut altaieu);
        walk(&garden, &mut altaieu);
        hunt(
            &mut altaieu,
            field(sea::AL_TAIEU, "Omxzomit"),
            sea::HQ_XZOMIT_ORGAN,
            1,
        );
        let qm = sea::ALTARS[0].id;
        assert!(placed(&altaieu, qm));
        assert!(talk(altaieu.state.as_mut(), qm));
        for item in [
            sea::SECOND_VIRTUE,
            sea::DEED_OF_MODERATION,
            sea::HQ_XZOMIT_ORGAN,
        ] {
            assert_eq!(held(&altaieu, item), 0, "{item}");
        }
        altaieu.summon_quest_spawns().unwrap();
        // His six Qn'xzomit join with him, beside him unseen, waiting for
        // his calls (`crate::monster_pets`).
        let pets = sea::JAILER_OF_JUSTICE + 1..=sea::JAILER_OF_JUSTICE + 6;
        let at = altaieu.state.area_actor_position(sea::JAILER_OF_JUSTICE);
        for p in pets.clone() {
            assert!(altaieu.state.quest_spawn_present(p), "{p:#010x}");
            assert!(!altaieu.state.npc_visible(p));
            assert!(altaieu.state.area_actor_position(p).distance(at) < 10.);
        }
        defeat(&mut altaieu, sea::JAILER_OF_JUSTICE);
        // His fall sends them away with him.
        assert!(pets.clone().all(|p| !altaieu.state.quest_spawn_present(p)));
        assert_eq!(held(&altaieu, sea::FOURTH_VIRTUE), 1);
        assert_eq!(altaieu.state.sea.called().count(), 0);
    }

    /// The palace's high-quality Aern organs come from its Eo'aern.
    #[test]
    fn the_palace_ixaern_is_reached_from_the_eoaern() {
        let mut palace = host(sea::GRAND_PALACE);
        certain(&mut palace);
        hunt(
            &mut palace,
            field(sea::GRAND_PALACE, "Indoor_aern"),
            sea::HQ_AERN_ORGAN,
            1,
        );
        assert!(talk(palace.state.as_mut(), sea::ALTARS[3].id));
        palace.summon_quest_spawns().unwrap();
        // One organ: the Ix'aern alone.
        assert_eq!(palace.state.sea.called().count(), 1);
        defeat(&mut palace, sea::IXAERN_MNK);
    }

    /// Where called monster `id` stands in the population.
    fn standing(h: &Authority, id: u32) -> Vec3 {
        h.state.npcs.iter().find(|n| n.id == id).unwrap().position
    }

    /// Jailer of Hope end to end: the palace's still Eo'zdei until one
    /// calls Jailer of Temperance (his First Virtue); a high-quality Aern
    /// organ calling the palace's Ix'aern until he drops a Deed of
    /// Placidity; a high-quality Phuabo organ from Al'Taieu's Phuabo; Jailer
    /// of Hope at his ??? and his Fifth Virtue.
    #[test]
    fn jailer_of_hope_is_reached_from_temperance_the_palace_ixaern_and_the_phuabo() {
        let mut palace = host(sea::GRAND_PALACE);
        certain(&mut palace);
        let mut wins = 0u32;
        // Each of the five in turn: one of them holds him.
        let mut k = 0;
        while !up(&palace.state, sea::JAILER_OF_TEMPERANCE) {
            let ph = sea::TEMPERANCE_PLACEHOLDERS[k % 5];
            let state = palace.state.as_mut();
            wins += 1;
            state.progression.wins = wins;
            defeated(state, ph);
            k += 1;
            assert!(k < 100);
        }
        let from = sea::TEMPERANCE_PLACEHOLDERS[(k - 1) % 5];
        palace.summon_quest_spawns().unwrap();
        let home = crate::field_spawns::spawn(from).unwrap().home;
        let at = standing(&palace, sea::JAILER_OF_TEMPERANCE);
        assert!(Vec2::new(at.x - home.x, at.z - home.z).length() < 3.);
        defeat(&mut palace, sea::JAILER_OF_TEMPERANCE);
        assert_eq!(held(&palace, sea::FIRST_VIRTUE), 1);
        // The palace's Ix'aern until his Deed of Placidity.
        while held(&palace, sea::DEED_OF_PLACIDITY) == 0 {
            hunt(
                &mut palace,
                field(sea::GRAND_PALACE, "Indoor_aern"),
                sea::HQ_AERN_ORGAN,
                1,
            );
            assert!(talk(palace.state.as_mut(), sea::ALTARS[3].id));
            palace.summon_quest_spawns().unwrap();
            wins += 1;
            palace.state.as_mut().progression.wins = wins;
            defeat(&mut palace, sea::IXAERN_MNK);
            assert!(wins < 2000);
        }
        let mut altaieu = host(sea::AL_TAIEU);
        certain(&mut altaieu);
        walk(&palace, &mut altaieu);
        hunt(
            &mut altaieu,
            field(sea::AL_TAIEU, "Ulphuabo"),
            sea::HQ_PHUABO_ORGAN,
            1,
        );
        let qm = sea::ALTARS[4].id;
        assert!(placed(&altaieu, qm));
        assert!(talk(altaieu.state.as_mut(), qm));
        for item in [
            sea::FIRST_VIRTUE,
            sea::DEED_OF_PLACIDITY,
            sea::HQ_PHUABO_ORGAN,
        ] {
            assert_eq!(held(&altaieu, item), 0, "{item}");
        }
        altaieu.summon_quest_spawns().unwrap();
        defeat(&mut altaieu, sea::JAILER_OF_HOPE);
        assert_eq!(held(&altaieu, sea::FIFTH_VIRTUE), 1);
    }

    /// Jailer of Prudence end to end: a high-quality Euvhi organ (the
    /// Garden's Aw'euvhi) calling Jailer of Faith (his Third Virtue); the
    /// Aw'aern until one calls the dragoon Ix'aern, until he drops a Deed of
    /// Sensibility; a high-quality Hpemde organ (Al'Taieu's Hpemde); the two
    /// Jailers of Prudence at their ???, the second to fall dropping the
    /// Sixth Virtue.
    #[test]
    fn jailer_of_prudence_is_reached_from_faith_the_dragoon_ixaern_and_the_hpemde() {
        let mut garden = host(sea::GARDEN);
        certain(&mut garden);
        hunt(
            &mut garden,
            field(sea::GARDEN, "Aweuvhi"),
            sea::HQ_EUVHI_ORGAN,
            1,
        );
        let faith = sea::ALTARS[7].id;
        assert!(placed(&garden, faith));
        assert!(talk(garden.state.as_mut(), faith));
        assert_eq!(held(&garden, sea::HQ_EUVHI_ORGAN), 0);
        garden.summon_quest_spawns().unwrap();
        defeat(&mut garden, sea::JAILER_OF_FAITH);
        assert_eq!(held(&garden, sea::THIRD_VIRTUE), 1);
        let mut wins = 0u32;
        while held(&garden, sea::DEED_OF_SENSIBILITY) == 0 {
            // Every Aw'aern of the four groups falls in turn.
            let mut k = 0usize;
            while !up(&garden.state, sea::IXAERN_DRG) {
                let ph = sea::DRG_GROUPS[k % 4] + (k / 4 % 3) as u32;
                let state = garden.state.as_mut();
                wins += 1;
                state.progression.wins = wins;
                defeated(state, ph);
                k += 1;
                assert!(k < 200);
            }
            garden.summon_quest_spawns().unwrap();
            let at = standing(&garden, sea::IXAERN_DRG);
            assert!(sea::DRG_SPOTS
                .iter()
                .any(|[x, _, z]| Vec2::new(at.x - x, at.z - z).length() < 3.));
            wins += 1;
            garden.state.as_mut().progression.wins = wins;
            defeat(&mut garden, sea::IXAERN_DRG);
            assert!(wins < 5000);
        }
        let mut altaieu = host(sea::AL_TAIEU);
        certain(&mut altaieu);
        walk(&garden, &mut altaieu);
        hunt(
            &mut altaieu,
            field(sea::AL_TAIEU, "Omhpemde"),
            sea::HQ_HPEMDE_ORGAN,
            1,
        );
        let qm = sea::ALTARS[5].id;
        assert!(placed(&altaieu, qm));
        assert!(talk(altaieu.state.as_mut(), qm));
        altaieu.summon_quest_spawns().unwrap();
        let [first, second] = sea::JAILER_OF_PRUDENCE;
        defeat(&mut altaieu, first);
        assert_eq!(held(&altaieu, sea::SIXTH_VIRTUE), 0);
        assert!(altaieu.state.quest_spawn_present(second));
        defeat(&mut altaieu, second);
        assert_eq!(held(&altaieu, sea::SIXTH_VIRTUE), 1);
    }

    /// Jailer of Love takes the Fourth, Fifth and Sixth Virtues (the
    /// chains above win them); his fall calls Absolute Virtue one time in
    /// four, who drops his Sins.
    #[test]
    fn the_three_virtues_call_jailer_of_love_whose_fall_may_call_absolute_virtue() {
        let mut h = host(sea::AL_TAIEU);
        certain(&mut h);
        let qm = sea::ALTARS[6].id;
        assert!(placed(&h, qm));
        let mut wins = 0u32;
        while !up(&h.state, sea::ABSOLUTE_VIRTUE) {
            for item in [sea::FOURTH_VIRTUE, sea::FIFTH_VIRTUE, sea::SIXTH_VIRTUE] {
                give(&mut h, item, 1);
            }
            assert!(talk(h.state.as_mut(), qm));
            h.summon_quest_spawns().unwrap();
            wins += 1;
            h.state.as_mut().progression.wins = wins;
            defeat(&mut h, sea::JAILER_OF_LOVE);
            assert!(wins < 100);
        }
        // While he stands the ??? answers nothing.
        for item in [sea::FOURTH_VIRTUE, sea::FIFTH_VIRTUE, sea::SIXTH_VIRTUE] {
            give(&mut h, item, 1);
        }
        assert!(!talk(h.state.as_mut(), qm));
        assert!(h.state.quest_spawn_present(sea::ABSOLUTE_VIRTUE));
        defeat(&mut h, sea::ABSOLUTE_VIRTUE);
        assert_eq!(h.state.inventory.count(Item::SinOfInsolence), 1);
        assert_eq!(h.state.sea.called().count(), 0);
    }

    /// Whether monster `id` fights the character.
    fn fighting(h: &Authority, id: u32) -> bool {
        h.state.round_for_actor(id).is_some_and(|r| r.active())
    }

    /// One whole authority tick, the character kept whole.
    fn step(h: &mut Authority) {
        let caps = crate::resources::caps(h.state.career);
        h.state.as_mut().health.hp = caps.hp;
        h.advance(1. / 60.).unwrap();
    }

    /// The Garden's Ix'aern rises again (`crate::sea::reraise`): nine falls
    /// in ten raise him where he fell, 9 seconds later, at full HP, set on
    /// the character; a rising fall pays its EXP but no drop and he stays
    /// called; his last fall pays his Deed group and ends his call.
    #[test]
    fn the_gardens_ixaern_rises_until_his_last_fall() {
        let id = sea::IXAERN_DRK;
        let rule = sea::reraise(id).unwrap();
        assert_eq!(
            (rule.times, rule.chance, rule.hp, rule.seconds),
            (crate::monster_reraise::MAX_TIMES, 90, 100, 9)
        );
        assert_eq!(sea::reraise(sea::IXAERN_DRG), None);
        assert_eq!(sea::reraise(sea::IXAERN_MNK), None);
        let mut h = host(sea::GARDEN);
        certain(&mut h);
        let mut falls = 0u32;
        while !h.state.sea.animosity(h.state.clock.ticks()) {
            let state = h.state.as_mut();
            state.progression.wins = falls;
            defeated(state, sea::ANIMOSITY_GROUP[falls as usize % 3]);
            falls += 1;
            assert!(falls < 200);
        }
        assert!(talk(h.state.as_mut(), sea::ALTARS[2].id));
        h.summon_quest_spawns().unwrap();
        let deeds =
            |h: &Authority| held(h, sea::DEED_OF_MODERATION) + held(h, sea::VICE_OF_AVARICE);
        let (mut rises, mut last) = (0u32, false);
        for _ in 0..80 {
            let at = h.state.area_actor_position(id);
            if !fighting(&h, id) {
                let state = h.state.as_mut();
                state.move_battlefield_player(at + Vec3::new(3., 0., 0.), at);
                assert!(super::super::aggro_actions::admit(state, id, 0));
            }
            let state = h.state.as_mut();
            let mut round = state.practice.unwrap();
            assert_eq!(round.opponent, crate::practice::Opponent::Area(id));
            round.enemy_hp = 0;
            round.finish(crate::practice::Outcome::Won);
            state.practice = Some(round);
            state.area_combat.resolve(Some(round));
            state
                .area_motion
                .resolve(state.area.as_deref(), &state.area_combat, Some(round));
            super::super::award_victory(state).unwrap();
            assert!(h.state.battle.entries().iter().any(|e| matches!(
                e.kind,
                crate::battle::Kind::Won { opponent, .. } if opponent.npc_id() == id
            )));
            if !h.state.field_rises.rising(id) {
                // His last fall: his Deed group, and his call ends.
                assert_eq!(deeds(&h), 1);
                assert!(!up(&h.state, id));
                last = true;
                break;
            }
            // A rising fall: no drop, still called.
            rises += 1;
            assert_eq!(deeds(&h), 0);
            assert!(up(&h.state, id));
            let mut back = false;
            for t in 0..rule.delay_ticks() + 60 {
                step(&mut h);
                if fighting(&h, id) {
                    assert!(t + 2 >= rule.delay_ticks(), "risen after {t} ticks");
                    back = true;
                    break;
                }
            }
            assert!(back, "Ix'aern rises");
            let r = h.state.round_for_actor(id).unwrap();
            assert_eq!(r.enemy_hp, r.max_hp());
            assert!(h.state.area_actor_position(id).xz().distance(at.xz()) < 1.5);
            assert!(h.state.quest_spawn_present(id));
        }
        assert!(last, "his last fall within 80 falls");
        assert!(rises > 0, "nine falls in ten raise him");
        h.settle_sea();
        assert!(!h.state.quest_spawn_present(id) || !up(&h.state, id));
    }

    #[test]
    fn an_arrival_sends_the_called_monsters_away() {
        let mut h = host(sea::GARDEN);
        give(&mut h, sea::GHRAH_M_CHIP, 12);
        assert!(talk(h.state.as_mut(), sea::ALTARS[1].id));
        assert!(up(&h.state, sea::JAILER_OF_FORTITUDE));
        arrive(h.state.as_mut());
        assert!(!up(&h.state, sea::JAILER_OF_FORTITUDE));
    }
}
