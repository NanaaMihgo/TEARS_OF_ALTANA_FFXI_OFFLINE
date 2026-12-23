//! Actual ordinary multiple-entry on defined native IDs. Prior Bard/caps and
//! scroll/gear supply are analytical inputs, not acquisition or job admission.
use super::*;
use crate::{
    area::{Actor, Binding, Definition, Role as AreaRole},
    bard_catalog::SongId,
    bard_music::{Aim, Source},
    party_battle::Order,
    practice::Outcome,
};
const SCENE: u64 = 42;
const IDS: [u32; 9] = [
    0x01064006, 0x01064007, 0x01064015, 0x01064016, 0x0106403c, 0x0106403d, 0x01064046, 0x01064057,
    0x010641c9,
];
fn send(h: &mut Authority, command: Command) -> bool {
    h.request(Request {
        sequence: h.next_sequence(),
        command,
    })
    .unwrap()
}
fn step(h: &mut Authority, ticks: u32) {
    for _ in 0..ticks {
        h.advance(1. / 60.).unwrap();
    }
}
pub(super) fn configured(level: u8, available: bool) -> Authority {
    configured_with_homes(level, available, None)
}
fn configured_with_homes(level: u8, available: bool, homes: Option<&[Vec3; 9]>) -> Authority {
    configured_sleep_with_homes(level, available, false, homes)
}
pub(super) fn configured_sleep_with_homes(
    level: u8,
    available: bool,
    sleep: bool,
    homes: Option<&[Vec3; 9]>,
) -> Authority {
    configured_actors(level, available, sleep, homes, 100, IDS)
}
/// The same analytical ring with an explicit typed native actor list.
pub(super) fn configured_actors(
    level: u8,
    available: bool,
    sleep: bool,
    homes: Option<&[Vec3; 9]>,
    area_ordinal: u16,
    ids: [u32; 9],
) -> Authority {
    let source = bard_actions::tests::enfeebling_fixture(level, true, false, false);
    let actors = ids
        .into_iter()
        .enumerate()
        .map(|(i, id)| {
            let angle = i as f32 * std::f32::consts::TAU / 9.;
            Actor {
                id,
                source_row: i as u32 + 1,
                name: format!("Analytical native {i}"),
                home: homes.map_or_else(
                    || Vec3::new(angle.cos() * 2.1, 0., angle.sin() * 2.1),
                    |homes| homes[i],
                ),
                radius: 0.3,
                height: 1.8,
                role: AreaRole::Hostile,
            }
        })
        .collect();
    let area = std::sync::Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: SCENE,
                area_ordinal,
                entity_slot: 6820,
                entity_source: 91,
                area_source: 92,
            },
            actors,
            Vec3::ZERO,
        )
        .unwrap(),
    );
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[-50., 0., -50.], [50., 0., 50.], [50., 0., -50.]],
            [[-50., 0., -50.], [-50., 0., 50.], [50., 0., 50.]],
        ]),
        Vec2::ZERO,
        SCENE,
        area,
    )
    .unwrap()
    .with_control_content(true)
    .unwrap()
    .with_clouds_content(true)
    .unwrap()
    .with_royal_content(true)
    .unwrap()
    .with_stars_content(true)
    .unwrap()
    .with_attribute_content(true)
    .unwrap()
    .with_physical_content(true)
    .unwrap()
    .with_party_ability_content(true)
    .unwrap()
    .with_progression_gear_content(true)
    .unwrap()
    .with_combat_family_content(true)
    .unwrap()
    .with_bard_content(true)
    .unwrap()
    .with_bard_hostile_content(true)
    .unwrap()
    .with_bard_sleep_content(sleep)
    .unwrap()
    .with_bard_tempo_content(true)
    .unwrap()
    .with_item_use_content(true)
    .unwrap()
    .with_ambient_content(available)
    .unwrap();
    let fresh = h.checkpoint();
    let mut cp = source.checkpoint();
    cp.area_identity = fresh.area_identity;
    cp.area_combat = fresh.area_combat;
    cp.area_motion = fresh.area_motion;
    cp.practice = None;
    cp.position = Vec3::ZERO;
    cp.motion = Default::default();
    cp.poison = Default::default();
    {
        let cp = cp.data_mut();
        cp.party_abilities
            .adopt(
                cp.career,
                cp.party_battle.physical,
                cp.tactical.abilities,
                true,
            )
            .unwrap();
    }
    cp.party_battle.set_order(Order::Hold);
    h.restore(cp.clone()).unwrap();
    h
}
fn engage(h: &mut Authority, id: u32) {
    assert!(send(h, Command::SelectTarget(Some(id))));
    assert!(send(h, Command::Engage));
    assert!(h
        .state
        .practice
        .is_some_and(|r| r.opponent.npc_id() == id && r.active()));
    // Explicit manual intent keeps target lives available for observation.
    send(h, Command::SetAutoAttack(false));
}
fn learn(h: &mut Authority, id: u16) {
    let song = SongId::new(id).unwrap();
    let item = crate::bard_items::scroll(song).unwrap();
    assert!(h.state.inventory.add(item, 1));
    assert!(send(h, Command::LearnBardSong(song)));
    assert_eq!(h.state.inventory.count(item), 0);
}
fn requiem(h: &mut Authority, id: u32) -> crate::bard_runtime::Pending {
    assert_eq!(
        h.state.bard_song_blocker(
            SongId::new(373).unwrap(),
            BardTarget::Hostile(crate::pets::Target::Enemy(id))
        ),
        None
    );
    assert!(send(
        h,
        Command::CastBardSong {
            song: SongId::new(373).unwrap(),
            target: BardTarget::Hostile(crate::pets::Target::Enemy(id))
        }
    ));
    h.state.bard_runtime.pending(Source::Player).unwrap()
}
#[test]
fn ambient_actual_parked_requiem_debits_its_own_hp_and_cold_continue_preserves_native_clocks() {
    let mut h = configured(75, true);
    learn(&mut h, 373);
    let p = requiem(&mut h, IDS[0]);
    step(&mut h, u32::from(p.remaining));
    let Aim::Hostile(key) = p.aim else {
        panic!("native life")
    };
    let hp = h.state.round_for_actor(IDS[0]).unwrap().enemy_hp;
    engage(&mut h, IDS[1]);
    engage(&mut h, IDS[2]);
    assert_eq!(h.state.ambient.len(), 2);
    assert!(!h.state.battle_group.active());
    let peer_hp = h.state.round_for_actor(IDS[1]).unwrap().enemy_hp;
    step(&mut h, 180);
    assert_eq!(
        h.state.round_for_actor(IDS[0]).unwrap().enemy_hp,
        hp - p.quote.power
    );
    assert_eq!(h.state.round_for_actor(IDS[1]).unwrap().enemy_hp, peer_hp);
    assert!(h.state.bard_effects.keys().any(|k| k == key));
    let checkpoint = Box::new(h.checkpoint());
    h.preflight_restore((*checkpoint).clone()).unwrap();
    let mut cold = configured(75, true);
    cold.restore((*checkpoint).clone()).unwrap();
    assert_eq!(cold.checkpoint(), *checkpoint);
    step(&mut h, 41);
    step(&mut cold, 41);
    assert_eq!(h.checkpoint(), cold.checkpoint());
    let mut absent = configured(75, false);
    let before = Box::new(absent.checkpoint());
    assert!(absent.restore((*checkpoint).clone()).is_err());
    assert_eq!(absent.checkpoint(), *before);
}
#[test]
fn ambient_actual_ninth_body_refuses_without_cost_clock_or_partial_ownership() {
    let mut h = configured(75, true);
    for id in IDS.into_iter().take(8) {
        engage(&mut h, id);
    }
    assert_eq!(h.state.ambient.len(), 7);
    assert_eq!(h.state.combat_rounds().into_iter().flatten().count(), 8);
    assert!(send(&mut h, Command::SelectTarget(Some(IDS[8]))));
    let before = Box::new(h.checkpoint());
    assert!(!send(&mut h, Command::Engage));
    assert_eq!(h.checkpoint(), *before);
    assert!(h.state.round_for_actor(IDS[8]).is_none());
    h.preflight_restore(h.checkpoint()).unwrap();
    // Existing peer switching still works at capacity, without a new body.
    engage(&mut h, IDS[0]);
    assert_eq!(h.state.ambient.len(), 7);
}
#[test]
fn ambient_actual_ninth_body_adopts_native_overflow_without_cost_or_partial_ownership() {
    // Area 102 has nine ordinary native spawns (area 100 has eight plus the
    // scripted Marauder, which correctly stays refused).
    let ids = [
        0x0106600d, 0x0106600e, 0x01066016, 0x010660ec, 0x010660ed, 0x010660ee, 0x0106605d,
        0x0106619b, 0x0106619c,
    ];
    let ninth = ids[8];
    let mut h = configured_actors(75, true, false, None, 102, ids);
    for id in ids.into_iter().take(8) {
        engage(&mut h, id);
    }
    assert_eq!(h.state.ambient.len(), 7);
    assert_eq!(h.state.combat_rounds().into_iter().flatten().count(), 8);
    assert!(!h.state.mixed.owners.used());
    let old = h.state.practice.unwrap();
    let resources = (
        h.state.career,
        h.state.wallet,
        h.state.inventory,
        h.state.magic.mana,
        h.state.tactical.amount(),
        h.state.health.hp,
    );
    // The ninth ordinary body enters through the native owner overflow: the
    // old focus parks with its own state and the player's paid recovery moves.
    assert!(send(&mut h, Command::SelectTarget(Some(ninth))));
    assert!(send(&mut h, Command::Engage));
    assert!(h.state.mixed.owners.used());
    let focus = h.state.practice.unwrap();
    assert_eq!(focus.opponent.npc_id(), ninth);
    let mut expected =
        crate::practice::Round::for_career(focus.opponent, h.state.health.hp, h.state.career)
            .unwrap();
    expected.carry_player_from(old);
    assert_eq!(
        focus, expected,
        "fresh life with the actual paid recovery only"
    );
    let parked = h.state.native_body(old.opponent.npc_id()).unwrap().unwrap();
    assert!(matches!(
        parked.owner,
        crate::native_owners::Owner::AmbientOverflow(_)
    ));
    assert_eq!(parked.body.round.enemy_hp, old.enemy_hp);
    assert_eq!(h.state.combat_rounds().into_iter().flatten().count(), 9);
    assert_eq!(h.state.ambient.len(), 7, "legacy peers keep their lanes");
    assert_eq!(
        (
            h.state.career,
            h.state.wallet,
            h.state.inventory,
            h.state.magic.mana,
            h.state.tactical.amount(),
            h.state.health.hp,
        ),
        resources,
        "admission costs, refunds and rewards nothing"
    );
    h.state.validate_native_owners().unwrap();
    // The used history persists: preflight, cold restore and frame parity.
    // One settling frame first: Engage starts a transient facing turn that
    // is not checkpoint state (as in the predecessor ambient parity proof).
    step(&mut h, 1);
    let checkpoint = Box::new(h.checkpoint());
    h.preflight_restore((*checkpoint).clone()).unwrap();
    let mut cold = configured_actors(75, true, false, None, 102, ids);
    cold.restore((*checkpoint).clone()).unwrap();
    assert_eq!(cold.checkpoint(), *checkpoint);
    step(&mut h, 41);
    step(&mut cold, 41);
    assert_eq!(h.checkpoint(), cold.checkpoint());
    // Switching to a legacy peer and back to the parked life uses focus only.
    engage(&mut h, ids[0]);
    assert_eq!(h.state.practice.unwrap().opponent.npc_id(), ids[0]);
    engage(&mut h, old.opponent.npc_id());
    assert_eq!(h.state.practice.unwrap().opponent, old.opponent);
    assert_eq!(h.state.combat_rounds().into_iter().flatten().count(), 9);
    h.state.validate_native_owners().unwrap();
}
#[test]
fn ambient_actual_secondary_dot_victory_awards_once_and_rearm_creates_fresh_life() {
    let mut h = configured(75, true);
    learn(&mut h, 373);
    let p = requiem(&mut h, IDS[0]);
    let Aim::Hostile(old_key) = p.aim else {
        panic!("life")
    };
    step(&mut h, u32::from(p.remaining));
    engage(&mut h, IDS[1]);
    engage(&mut h, IDS[2]);
    let wins = h.state.progression.wins;
    for _ in 0..2400 {
        if h.state.round_for_actor(IDS[0]).is_none() {
            break;
        }
        step(&mut h, 1);
    }
    assert!(h.state.round_for_actor(IDS[0]).is_none());
    assert_eq!(h.state.progression.wins, wins + 1);
    assert!(!h.state.area_combat.available(IDS[0]));
    assert!(!h.state.bard_effects.keys().any(|k| k == old_key));
    let mut cold = configured(75, true);
    cold.restore(h.checkpoint()).unwrap();
    step(&mut cold, 180);
    assert_eq!(cold.state.progression.wins, wins + 1);
    for _ in 0..12000 {
        if cold.state.area_combat.available(IDS[0]) {
            break;
        }
        step(&mut cold, 1);
    }
    assert!(cold.state.area_combat.available(IDS[0]));
    engage(&mut cold, IDS[0]);
    let fresh = cold.state.practice.unwrap();
    assert_eq!(fresh.enemy_hp, fresh.max_hp());
    let retry = requiem(&mut cold, IDS[0]);
    let Aim::Hostile(new_key) = retry.aim else {
        panic!("retrylife")
    };
    assert!(new_key.epoch > old_key.epoch);
    assert_ne!(retry.origin, p.origin);
    step(&mut cold, u32::from(retry.remaining));
    assert_eq!(cold.state.progression.wins, wins + 1);
    cold.preflight_restore(cold.checkpoint()).unwrap();
}
#[test]
fn ambient_actual_native_defeat_stops_every_peer_and_preserves_inert_history_on_recovery() {
    let mut h = configured(1, true);
    for id in IDS.into_iter().take(3) {
        engage(&mut h, id);
    }
    for _ in 0..7200 {
        if h.state.health.hp == 0 {
            break;
        }
        step(&mut h, 1);
    }
    assert_eq!(h.state.health.hp, 0);
    assert!(h.state.practice.is_some_and(|r| r.outcome == Outcome::Lost));
    assert!(!h.state.ambient.has_rounds());
    assert!(h.state.ambient.used());
    for id in IDS.into_iter().take(3) {
        assert!(h.state.area_motion.returning(id));
    }
    h.preflight_restore(h.checkpoint()).unwrap();
    let recovered = h.recovered_checkpoint().unwrap();
    assert!(recovered.ambient.used());
    assert!(!recovered.ambient.has_rounds());
    h.restore(recovered.clone()).unwrap();
    h.preflight_restore(h.checkpoint()).unwrap();
}
#[test]
fn ambient_actual_equipment_hp_cap_authorizes_rows_and_overcap_restore_is_atomic() {
    let mut h = configured(75, true);
    let item = crate::inventory::Item::ChoralRoundlet;
    assert!(h.state.inventory.add(item, 1));
    assert!(send(
        &mut h,
        Command::EquipSlot {
            slot: crate::loadout::Slot::Head,
            item: Some(item)
        }
    ));
    let base = crate::resources::caps(h.state.career).hp;
    assert!(h.state.resource_caps().hp > base);
    assert!(send(&mut h, Command::Rest));
    step(&mut h, 2400);
    assert!(h.state.health.hp > base);
    assert!(
        h.state.health.resting.is_none(),
        "full recovery ends rest normally"
    );
    engage(&mut h, IDS[0]);
    engage(&mut h, IDS[1]);
    h.preflight_restore(h.checkpoint()).unwrap();
    let before = Box::new(h.checkpoint());
    let mut invalid = (*before).clone();
    // Remove only the actual cap input on a candidate, leaving the paid bodies
    // above their now-authorized cap; no ordinary equipment command is bypassed.
    {
        let invalid = invalid.data_mut();
        assert!(invalid
            .inventory
            .equip_slot(crate::loadout::Slot::Head, None, invalid.career));
    }
    assert!(h.restore(invalid.clone()).is_err());
    assert_eq!(h.checkpoint(), *before);
}

#[test]
fn ambient_actual_requiem_victory_promotes_wounded_peer_and_refuses_combat_emote() {
    let mut h = configured(75, true);
    learn(&mut h, 369);
    learn(&mut h, 373);
    assert!(send(
        &mut h,
        Command::CastBardSong {
            song: SongId::new(369).unwrap(),
            target: BardTarget::Hostile(crate::pets::Target::Enemy(IDS[1])),
        }
    ));
    let peer_pending = h.state.bard_runtime.pending(Source::Player).unwrap();
    let Aim::Hostile(peer_key) = peer_pending.aim else {
        panic!("peer life")
    };
    step(&mut h, u32::from(peer_pending.remaining) + 180);
    assert!(h.state.practice.unwrap().enemy_hp < h.state.practice.unwrap().max_hp());
    let pending = requiem(&mut h, IDS[0]);
    step(&mut h, u32::from(pending.remaining));
    let hp = h.state.practice.unwrap().enemy_hp;
    let pulses = u32::from(hp.div_ceil(pending.quote.power));
    assert!(pulses > 1);
    step(&mut h, (pulses - 1) * 180);
    assert!(h.state.practice.unwrap().enemy_hp > 0);
    let peer = h.state.round_for_actor(IDS[1]).unwrap();
    let wins = h.state.progression.wins;
    let before_emote = Box::new(h.checkpoint());
    assert!(!send(&mut h, Command::Emote(crate::emote::Kind::Wave)));
    assert_eq!(h.checkpoint(), *before_emote);
    step(&mut h, 180);
    let promoted = h.state.practice.unwrap();
    assert_eq!(promoted.opponent, peer.opponent);
    assert_eq!(promoted.enemy_hp, peer.enemy_hp - peer_pending.quote.power);
    assert!(promoted.active());
    assert!(h.state.bard_effects.keys().any(|k| k == peer_key));
    assert!(!h.state.ambient.has_rounds());
    assert_eq!(h.state.progression.wins, wins + 1);
    h.preflight_restore(h.checkpoint()).unwrap();
    let mut resumed = configured(75, true);
    resumed.restore(h.checkpoint()).unwrap();
    step(&mut resumed, 1);
    assert_eq!(resumed.state.progression.wins, wins + 1);
}

#[test]
fn ambient_actual_movement_leashes_only_the_out_of_home_peer() {
    let mut homes = std::array::from_fn(|i| Vec3::new(-8. - i as f32 * 1.2, 0., 8.));
    homes[0] = Vec3::new(-2., 0., 0.);
    homes[1] = Vec3::new(14., 0., 0.);
    let mut h = configured_with_homes(75, true, Some(&homes));
    h.set_chase_range(0.);
    learn(&mut h, 373);
    engage(&mut h, IDS[0]);
    let p = requiem(&mut h, IDS[1]);
    step(&mut h, u32::from(p.remaining));
    assert_eq!(h.state.ambient.len(), 1);
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::ONE.normalize(),
            yaw: 0.
        }
    ));
    // re759: a field monster inside its roaming leash also holds a player in
    // engage range of it, so walk until both are left behind.
    for _ in 0..900 {
        if h.state.player.position.xz().distance_squared(homes[0].xz())
            > (crate::area_combat::HOME_RANGE + 0.2).powi(2)
            && h.state.round_for_actor(IDS[0]).is_none()
        {
            break;
        }
        step(&mut h, 1);
    }
    assert!(send(
        &mut h,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: 0.
        }
    ));
    assert!(
        h.state.player.position.xz().distance_squared(homes[0].xz())
            > crate::area_combat::HOME_RANGE.powi(2)
    );
    assert!(
        h.state.player.position.xz().distance_squared(homes[1].xz())
            < crate::area_combat::HOME_RANGE.powi(2)
    );
    assert!(h.state.round_for_actor(IDS[0]).is_none());
    assert!(h.state.area_motion.returning(IDS[0]));
    assert!(!h.state.area_combat.available(IDS[0]));
    assert!(h
        .state
        .practice
        .is_some_and(|r| r.opponent.npc_id() == IDS[1] && r.active()));
    h.preflight_restore(h.checkpoint()).unwrap();
}

const AREA_102: [u32; 9] = [
    0x0106600d, 0x0106600e, 0x01066016, 0x010660ec, 0x010660ed, 0x010660ee, 0x0106605d, 0x0106619b,
    0x0106619c,
];

fn horde_fixture() -> Authority {
    let mut h = configured_actors(75, true, true, None, 102, AREA_102);
    // Explicit adoption of the census policy (packaged sleep policies predate it).
    h.state.bard_horde_available = true;
    learn(&mut h, crate::bard_sleep::HORDE);
    h
}

#[test]
fn ambient_actual_horde_lullaby_census_admits_keys_and_resolves_every_member_atomically() {
    let mut h = horde_fixture();
    let anchor = AREA_102[0];
    engage(&mut h, anchor);
    assert!(
        AREA_102[1..]
            .iter()
            .all(|id| h.state.round_for_actor(*id).is_none()),
        "others are unengaged"
    );
    let song = SongId::new(crate::bard_sleep::HORDE).unwrap();
    let target = BardTarget::Hostile(crate::pets::Target::Enemy(anchor));
    assert_eq!(h.state.bard_song_blocker(song, target), None);
    let mp_before = h.state.magic.mana;
    assert!(send(&mut h, Command::CastBardSong { song, target }));
    let p = h.state.bard_runtime.pending(Source::Player).unwrap();
    assert!(p.quote.radius > 0, "captured Horde radius");
    let paid = (
        h.state.magic.mana,
        h.state.bard_runtime.song_recast(Source::Player, song),
    );
    assert!(paid.1 > 0 || h.state.magic.mana <= mp_before);
    let seq_before = h.state.battle.entries().back().map_or(0, |e| e.sequence);
    step(&mut h, u32::from(p.remaining));
    assert!(h.state.bard_runtime.pending(Source::Player).is_none());
    // The whole radius/LOS census entered native ownership and got its own
    // lifetime key and one resolution each; nothing was truncated.
    let keys: Vec<_> = h
        .state
        .bard_effects
        .expanded(&h.state.mixed.bard)
        .keys()
        .collect();
    for id in AREA_102 {
        assert!(h.state.round_for_actor(id).is_some_and(|r| r.active()));
        assert!(keys
            .iter()
            .any(|k| k.target == crate::pets::Target::Enemy(id)));
    }
    assert!(h.state.mixed.owners.used());
    let resolved: Vec<_> = h
        .state
        .battle
        .entries()
        .iter()
        .filter(|e| e.sequence > seq_before)
        .filter_map(|e| match e.kind {
            crate::battle::Kind::BardSongResolved {
                song: s, target, ..
            } if s == song => Some(target),
            _ => None,
        })
        .collect();
    assert_eq!(resolved.len(), AREA_102.len(), "one resolution per member");
    // Paid once: the batch neither re-charges nor refunds the cast.
    assert_eq!(h.state.magic.mana, paid.0);
    h.state.validate_native_owners().unwrap();
    // Durable: preflight, cold restore and frame parity with the policy.
    step(&mut h, 1);
    let checkpoint = Box::new(h.checkpoint());
    h.preflight_restore((*checkpoint).clone()).unwrap();
    let mut cold = configured_actors(75, true, true, None, 102, AREA_102);
    cold.state.bard_horde_available = true;
    cold.restore((*checkpoint).clone()).unwrap();
    assert_eq!(cold.checkpoint(), *checkpoint);
    step(&mut h, 30);
    step(&mut cold, 30);
    assert_eq!(h.checkpoint(), cold.checkpoint());
    // Without the census policy the same save is refused unchanged.
    let mut gated = configured_actors(75, true, true, None, 102, AREA_102);
    let before = Box::new(gated.checkpoint());
    if checkpoint
        .bard_effects
        .expanded(&checkpoint.mixed.bard)
        .harmful_songs()
        .any(|(_, s)| s == song)
    {
        assert!(gated.restore((*checkpoint).clone()).is_err());
        assert_eq!(gated.checkpoint(), *before);
    }
}

#[test]
fn ambient_actual_horde_lullaby_refused_member_leaves_batch_unchanged_and_keeps_recast() {
    let mut h = horde_fixture();
    let anchor = AREA_102[0];
    engage(&mut h, anchor);
    let song = SongId::new(crate::bard_sleep::HORDE).unwrap();
    let target = BardTarget::Hostile(crate::pets::Target::Enemy(anchor));
    assert!(send(&mut h, Command::CastBardSong { song, target }));
    let p = h.state.bard_runtime.pending(Source::Player).unwrap();
    step(&mut h, u32::from(p.remaining) - 1);
    // An unengaged member can no longer be admitted: the whole batch refuses.
    h.state.ambient_available = false;
    let owners = h.state.mixed.owners.clone();
    let enmity = (h.state.enmity, h.state.mixed.enmity.clone());
    let harmful_before: Vec<_> = h
        .state
        .bard_effects
        .expanded(&h.state.mixed.bard)
        .harmful_songs()
        .collect();
    step(&mut h, 1);
    assert!(
        h.state.bard_runtime.pending(Source::Player).is_none(),
        "release consumed"
    );
    assert!(
        h.state.bard_runtime.song_recast(Source::Player, song) > 0,
        "the paid recast is retained"
    );
    assert_eq!(h.state.mixed.owners, owners, "no partial admission");
    assert_eq!((h.state.enmity, h.state.mixed.enmity.clone()), enmity);
    let harmful_after: Vec<_> = h
        .state
        .bard_effects
        .expanded(&h.state.mixed.bard)
        .harmful_songs()
        .collect();
    assert_eq!(harmful_after, harmful_before, "no member or anchor slept");
    assert!(AREA_102[1..]
        .iter()
        .all(|id| h.state.round_for_actor(*id).is_none()));
}
