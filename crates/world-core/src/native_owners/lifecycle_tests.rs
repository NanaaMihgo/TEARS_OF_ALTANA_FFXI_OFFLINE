//! Domain lifecycle proofs use typed native dictionary references and qualified
//! prior caller-settled outcomes. Global capacity fixtures are not loaded-area
//! admission, earned victory, geometry or Host persistence evidence.
use super::*;
use crate::jobs::Job;

fn career() -> Career {
    Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria).unwrap()
}
fn ids() -> Vec<u32> {
    let mut ids: Vec<_> = include_str!("../../content/campaign/enemies.txt")
        .lines()
        .filter_map(|line| {
            let mut row = line.split_whitespace();
            if row.next()? != "spawn" {
                return None;
            }
            row.next()?;
            u32::from_str_radix(row.next()?.strip_prefix("0x")?, 16).ok()
        })
        .filter(|id| ordinary(*id).unwrap())
        .collect();
    ids.sort_unstable();
    ids.dedup();
    assert!(ids.len() >= 129);
    ids
}
fn round(id: u32) -> Round {
    let c = career();
    Round::for_career(Opponent::Area(id), crate::resources::caps(c).hp, c).unwrap()
}
fn body(id: u32, elapsed: u16) -> Body {
    let mut round = round(id);
    for _ in 0..17 {
        round.tick_events_with_enemy_recovery(
            false,
            false,
            crate::campaign_timing::enemy_recovery(career()),
        );
    }
    round.park_player();
    let mut poison = Poison::default();
    poison.apply(round.opponent, 1000);
    for _ in 0..elapsed {
        assert!(poison.tick().is_none());
    }
    Body { round, poison }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Saved {
    owners: Owners,
    primary: Option<Round>,
    poison: Poison,
    group: Group,
    ambient: Roster,
}
struct Rig {
    owners: Owners,
    primary: Option<Round>,
    poison: Poison,
    group: Group,
    ambient: Roster,
    world: (u64, u64),
}
impl Rig {
    fn new() -> Self {
        Self {
            owners: Owners::default(),
            primary: Some(round(ids()[0])),
            poison: Poison::default(),
            group: Group::default(),
            ambient: Roster::default(),
            world: (42, 91),
        }
    }
    fn view(&self) -> View<'_> {
        View {
            primary: self.primary,
            poison: self.poison,
            group: &self.group,
            ambient: &self.ambient,
        }
    }
    fn insert(&mut self, body: Body) {
        self.owners
            .insert(
                body,
                self.world,
                View {
                    primary: self.primary,
                    poison: self.poison,
                    group: &self.group,
                    ambient: &self.ambient,
                },
            )
            .unwrap();
    }
    fn snapshot(&self) -> Saved {
        Saved {
            owners: self.owners.clone(),
            primary: self.primary,
            poison: self.poison,
            group: self.group,
            ambient: self.ambient,
        }
    }
    fn advance(&mut self) -> Result<bool, String> {
        self.owners.advance_primary(
            &mut self.primary,
            &mut self.poison,
            &mut self.group,
            &mut self.ambient,
        )
    }
    fn terminal(&mut self, outcome: Outcome) -> Round {
        let primary = self.primary.as_mut().unwrap();
        assert!(primary.attack_with_timing(20, 210));
        // A real admitted swing owns the paid recovery. The settled caller
        // outcome below is an analytical boundary, not an earned kill producer.
        self.poison.apply(primary.opponent, 1000);
        for _ in 0..29 {
            assert!(self.poison.tick().is_none());
        }
        if outcome == Outcome::Won {
            primary.enemy_hp = 0;
        }
        if outcome == Outcome::Lost {
            primary.player_hp = 0;
        }
        primary.finish(outcome);
        *primary
    }
}

#[test]
fn native_owner_advance_terminal_ordinary_to_overflow_preserves_life_poison_and_paid_recovery() {
    for outcome in [Outcome::Won, Outcome::Stopped] {
        let mut r = Rig::new();
        let selected = body(ids()[1], 43);
        let untouched = body(ids()[2], 61);
        r.insert(selected);
        r.insert(untouched);
        let history = r.owners.world();
        let old = r.terminal(outcome);
        let before_group = r.group.encode();
        let before_ambient = r.ambient.encode().unwrap();
        let before = r.snapshot();
        assert!(r.advance().unwrap());
        let mut expected = selected.round;
        expected.carry_player_from(old);
        assert_eq!(r.primary, Some(expected));
        assert_eq!(r.primary.unwrap().cooldown, 210);
        assert_eq!(r.primary.unwrap().cycle_ticks, 210);
        // The private enemy counter is covered by the whole-Round equality above.
        assert_eq!(r.primary.unwrap().enemy_hp, selected.round.enemy_hp);
        assert_eq!(r.poison, selected.poison);
        assert_eq!(r.owners.overflow(), &[untouched]);
        assert_eq!(r.owners.world(), history);
        assert_eq!(r.group.encode(), before_group);
        assert_eq!(r.ambient.encode().unwrap(), before_ambient);
        assert_eq!(
            before.owners.overflow(),
            &[selected, untouched],
            "COW branch retains old lives"
        );
        assert_eq!(r.owners.project(r.view()).unwrap().len(), 2);
        let bytes = r.owners.encode().unwrap();
        assert_eq!(Owners::decode(&bytes, career()).unwrap(), r.owners);
    }
}

#[test]
fn native_owner_advance_legacy_precedes_smaller_overflow_id_and_preserves_other_payloads() {
    let mut r = Rig::new();
    let overflow = body(ids()[1], 17);
    let legacy = body(ids()[3], 31);
    let other_legacy = body(ids()[4], 53);
    r.ambient
        .insert(legacy.round, legacy.poison, r.world)
        .unwrap();
    r.ambient
        .insert(other_legacy.round, other_legacy.poison, r.world)
        .unwrap();
    r.insert(overflow);
    let old = r.terminal(Outcome::Stopped);
    let old_owner_bytes = r.owners.encode().unwrap();
    let world = r.ambient.world();
    assert!(r.advance().unwrap());
    let mut expected = legacy.round;
    expected.carry_player_from(old);
    assert_eq!(r.primary, Some(expected));
    assert_eq!(r.poison, legacy.poison);
    assert_eq!(
        r.ambient.body(0),
        Some((other_legacy.round, other_legacy.poison))
    );
    assert_eq!(r.ambient.len(), 1);
    assert_eq!(r.ambient.world(), world);
    assert_eq!(r.owners.encode().unwrap(), old_owner_bytes);
    assert!(r.owners.used());
}

fn outside() -> Rig {
    let mut r = Rig::new();
    let f = crate::battle_group::builtin().unwrap().current(1).unwrap();
    let root = round(f.members[0]);
    r.primary = Some(root);
    r.poison = body(f.members[0], 17).poison;
    r.group = Group::begin(f, root, career()).unwrap();
    r.world = (f.scene, 91);
    r.insert(body(ids()[0], 43));
    r.insert(body(ids()[1], 59));
    assert!(r
        .owners
        .focus(
            &mut r.primary,
            &mut r.poison,
            &mut r.group,
            &mut r.ambient,
            ids()[0],
            r.world
        )
        .unwrap());
    r
}

#[test]
fn native_owner_advance_promotes_actual_formation_root_before_every_ordinary_peer() {
    let mut r = outside();
    let root = r.owners.root().unwrap();
    let old = r.terminal(Outcome::Won);
    let group = r.group.encode();
    let overflow = r.owners.overflow().to_vec();
    let world = r.owners.world();
    assert!(r.advance().unwrap());
    let mut expected = root.round;
    expected.carry_player_from(old);
    assert_eq!(r.primary, Some(expected));
    assert_eq!(r.poison, root.poison);
    assert!(r.owners.root().is_none());
    assert_eq!(r.group.encode(), group);
    assert_eq!(r.owners.overflow(), overflow);
    assert_eq!(r.owners.world(), world);
    assert_eq!(
        r.owners.formation_primary(r.primary, &r.group).unwrap(),
        r.primary
    );
}

#[test]
fn native_owner_advance_refuses_unsettled_formation_promotion_without_skipping_to_peer() {
    let mut r = outside();
    r.owners
        .formation_transition(
            &mut r.primary,
            &mut r.poison,
            &mut r.group,
            &r.ambient,
            |_, root, poison| {
                root.enemy_hp = 0;
                root.finish(Outcome::Won);
                poison.reconcile(Some(*root));
                Ok(())
            },
        )
        .unwrap();
    r.terminal(Outcome::Stopped);
    // A settled caller completes the terminal Wasp cleanup before any formation
    // promotion; formation_transition requires a canonical view.
    let mut settled = r.poison;
    settled.reconcile(r.primary);
    r.poison = settled;
    let before = r.snapshot();
    assert!(r.advance().is_err());
    assert_eq!(r.snapshot(), before);
    assert!(r
        .owners
        .formation_transition(
            &mut r.primary,
            &mut r.poison,
            &mut r.group,
            &r.ambient,
            |group, root, poison| Ok(group.advance_target(root, poison))
        )
        .unwrap());
    let selected = r.owners.root().unwrap();
    assert!(selected.round.active());
    assert!(r.advance().unwrap());
    assert_eq!(r.primary.unwrap().opponent, selected.round.opponent);
    assert_eq!(r.poison, selected.poison);
}

#[test]
fn native_owner_advance_terminal_still_counts_at_capacity_then_only_removes_that_life() {
    let mut r = Rig::new();
    let ids = ids();
    for id in &ids[1..128] {
        r.insert(body(*id, 17));
    }
    r.terminal(Outcome::Won);
    let mut canonical_poison = r.poison;
    canonical_poison.reconcile(r.primary);
    let before = r.snapshot();
    assert!(r
        .owners
        .insert(
            body(ids[128], 17),
            r.world,
            View {
                primary: r.primary,
                poison: canonical_poison,
                group: &r.group,
                ambient: &r.ambient,
            }
        )
        .is_err());
    assert_eq!(r.snapshot(), before);
    assert!(r.advance().unwrap());
    assert_eq!(r.primary.unwrap().opponent.npc_id(), ids[1]);
    assert_eq!(r.owners.project(r.view()).unwrap().len(), 127);
    assert!(r
        .owners
        .project(r.view())
        .unwrap()
        .iter()
        .all(|row| row.body.actor() != ids[0]));
    r.insert(body(ids[128], 17));
    assert_eq!(r.owners.project(r.view()).unwrap().len(), 128);
}

#[test]
fn native_owner_advance_absent_active_lost_and_no_successor_never_reset_or_promote() {
    let mut absent = Rig::new();
    absent.terminal(Outcome::Stopped);
    let before = absent.snapshot();
    assert!(absent.advance().is_err());
    assert_eq!(absent.snapshot(), before);
    for lost in [false, true] {
        let mut r = Rig::new();
        r.insert(body(ids()[1], 17));
        if lost {
            r.terminal(Outcome::Lost);
        }
        let before = r.snapshot();
        assert!(r.advance().is_err());
        assert_eq!(r.snapshot(), before);
    }
    let mut r = Rig::new();
    r.insert(body(ids()[1], 17));
    let mut ended = r.owners.overflow()[0];
    ended.round.finish(Outcome::Stopped);
    ended.poison.reconcile(Some(ended.round));
    r.owners
        .store(
            &mut r.primary,
            &mut r.poison,
            &mut r.group,
            &mut r.ambient,
            Owner::AmbientOverflow(0),
            ended,
        )
        .unwrap();
    r.terminal(Outcome::Stopped);
    let before = r.snapshot();
    assert!(!r.advance().unwrap());
    assert_eq!(
        r.snapshot(),
        before,
        "false does not even clear old terminal Poison"
    );
    r.primary = None;
    let before = r.snapshot();
    assert!(r.advance().is_err());
    assert_eq!(r.snapshot(), before);
}

#[test]
fn native_owner_advance_malformed_alias_poison_and_formation_focus_refuse_atomically() {
    let mut r = Rig::new();
    r.insert(body(ids()[1], 17));
    r.terminal(Outcome::Stopped);
    // A wrong-target effect is not silently cleansed by terminal reconciliation.
    r.poison = body(ids()[2], 31).poison;
    let before = r.snapshot();
    assert!(r.advance().is_err());
    assert_eq!(r.snapshot(), before);
    r.poison = Poison::default();
    let duplicate = r.owners.overflow()[0];
    Arc::make_mut(&mut r.owners.data).overflow.push(duplicate);
    let before = r.snapshot();
    assert!(r.advance().is_err());
    assert_eq!(r.snapshot(), before);
    let mut r = outside();
    let root = r.owners.root().unwrap().actor();
    assert!(r
        .owners
        .focus(
            &mut r.primary,
            &mut r.poison,
            &mut r.group,
            &mut r.ambient,
            root,
            r.world
        )
        .unwrap());
    r.terminal(Outcome::Stopped);
    let before = r.snapshot();
    assert!(
        r.advance().is_err(),
        "formation promotion remains the Group lifecycle's operation"
    );
    assert_eq!(r.snapshot(), before);
}
