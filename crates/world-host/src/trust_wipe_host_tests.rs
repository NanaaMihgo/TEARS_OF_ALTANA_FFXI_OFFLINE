//! re851: alter egos that enhance the party (Kupipi's Protectra/Shellra,
//! Cherukiki, Apururu, Joachim's songs, ...) and every way one leaves:
//! dismissed alive, release all, defeated, a party wipe, another area. re850
//! found that a wipe with Kupipi out left her seat's enhancing skill behind
//! ("Enhancing resources belong to an absent companion"), so Save & Return
//! to Title kept failing; every case here saves, returns to the title and
//! continues.
use super::*;
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    area::{Actor, Binding, Definition, Role},
    authority::{Command, Request, TrustIntent},
    campaign::Campaign,
    collision::CollisionWorld,
    jobs::Job,
    party::Member,
    spellbook::Spell,
    trust, warp_network as wn,
};

const KUPIPI: u16 = 898;
/// West Ronfaure Wild Rabbits (LandSandBoat's 0x01064006-0x01064008)
/// beside the spawn.
const RABBITS: [u32; 3] = [0x0106_4006, 0x0106_4007, 0x0106_4008];

fn camera() -> save::Camera {
    save::Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    }
}
fn scene(area: u16) -> u64 {
    wn::scene(area).unwrap()
}
fn field(zone: u16) -> Authority {
    let r = 12.;
    let floors = CollisionWorld::new([
        [[-r, 0., -r], [r, 0., r], [r, 0., -r]],
        [[-r, 0., -r], [-r, 0., r], [r, 0., r]],
    ]);
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: scene(zone),
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            RABBITS
                .iter()
                .filter(|_| zone == 100)
                .enumerate()
                .map(|(i, id)| Actor {
                    id: *id,
                    source_row: i as u32 + 1,
                    name: "Wild Rabbit".into(),
                    home: Vec3::new(3., 0., i as f32 * 2. - 2.),
                    radius: 0.3,
                    height: 0.8,
                    role: Role::Hostile,
                })
                .collect(),
            Vec3::ZERO,
        )
        .unwrap(),
    );
    Authority::new_area(floors, Vec2::ZERO, scene(zone), definition)
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_additional_content(true)
        .unwrap()
        .with_absorption_content(true)
        .unwrap()
}
fn send(host: &mut Host, command: Command) -> bool {
    host.receive(
        &Request {
            sequence: host.next_sequence(),
            command,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}
fn advance(host: &mut Host, frames: usize) {
    for _ in 0..frames {
        host.advance(1. / 60.).unwrap();
    }
}
fn level(host: &mut Host, level: u8) {
    let mut cp = host.checkpoint();
    let rules = world_core::job_content::rules_for(cp.career).unwrap();
    let job = cp.career.main().unwrap();
    let xp = world_core::campaign::progression()
        .unwrap()
        .threshold(level)
        .unwrap()
        .saturating_sub(cp.career.xp_of(job));
    cp.career.award(xp, rules).unwrap();
    {
        let d = cp.data_mut();
        d.inventory.reconcile_loadout(d.career);
        d.party_battle.reconcile_level(d.career);
    }
    host.restore(cp).unwrap();
}
fn lines(host: &Host) -> Vec<String> {
    host.state()
        .battle
        .entries()
        .iter()
        .map(|e| e.kind.line())
        .collect()
}
fn temp_root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-trust-wipe-{tag}-{}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        crate::test_dir_serial()
    ));
    fs::create_dir(&root).unwrap();
    root
}
/// A Warrior at level 30 in West Ronfaure with the given alter egos
/// learned (additional magic adopted with the area's content).
fn character(root: &std::path::Path, name: &str, learn: &[u16]) -> (CharacterEntry, Host) {
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::new(
        field(100),
        entry.gate(),
        save::SaveStore::new(root, scene(100)),
    );
    entry
        .create_with_starting_job(name.into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    entry
        .enter_with_starting_job(name.into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    level(&mut host, 30);
    let mut cp = host.checkpoint();
    let mut record = trust::Record::verification_seed().unwrap();
    for s in learn {
        record.learn(*s);
    }
    cp.data_mut().trust = record;
    host.restore(cp).unwrap();
    assert!(host.state().real_magic.additional_enabled());
    (entry, host)
}
fn call(host: &mut Host, spell: u16) {
    assert!(
        send(host, Command::Trust(TrustIntent::Call(spell))),
        "{spell}"
    );
    advance(host, 180);
    assert!(
        host.state().trust.seat_of(spell).is_some(),
        "{spell} joined"
    );
}
/// Return to Title, then Continue: a new host reads the save back.
fn continued(root: &std::path::Path, zone: u16) -> (CharacterEntry, Host) {
    let mut entry = CharacterEntry::load(root);
    let mut host = Host::new(
        field(zone),
        entry.gate(),
        save::SaveStore::new(root, scene(zone)),
    );
    host.continue_character(&mut entry).unwrap();
    (entry, host)
}
/// Protect I-V or Protectra I-V on `target`.
fn protected(host: &Host, target: u8) -> bool {
    host.state().real_magic.effects.at(target).iter().any(|b| {
        b.spell
            .is_some_and(|s| matches!(s as u16, 43..=47 | 125..=129))
    })
}

#[test]
fn kupipi_party_wipe_then_save_return_to_title_and_continue() {
    let root = temp_root("kupipi");
    let store = || save::SaveStore::new(&root, scene(100));
    let (entry, mut host) = character(&root, "Wiped", &[KUPIPI, 916, 955]);
    for s in [KUPIPI, 916, 955] {
        call(&mut host, s);
    }
    let mut cp = host.checkpoint();
    cp.health.hp /= 3;
    host.restore(cp).unwrap();
    advance(&mut host, 1800);
    let log = lines(&host);
    assert!(
        log.iter().any(|l| l.contains("casts Protectra")),
        "{log:#?}"
    );
    assert!(log.iter().any(|l| l.contains("casts Shellra")), "{log:#?}");
    assert!(protected(&host, 0), "Protectra on the player");
    // Alter egos never learn: the seats' earned enhancing record stays the
    // authored companions' (none here). Before re851 Kupipi's Protectra
    // trained the Healer's seat and the wipe left it behind.
    let enhancing = host.state().party_battle.enhancing;
    assert!(Member::ALL.into_iter().all(|m| !enhancing.holds(m)));
    // A save with them out keeps them.
    host.save(&store(), camera()).unwrap();
    // The wipe: every alter ego and the player fall (death clears the
    // fallen's effects).
    let mut cp = host.checkpoint();
    {
        let d = cp.data_mut();
        for m in Member::ALL {
            if d.trust.seat(m).is_bound() {
                d.party_battle.hurt(m, u16::MAX);
                d.real_magic.effects.clear(m as u8);
            }
        }
        d.health.hp = 0;
        d.real_magic.effects.clear(0);
    }
    host.restore(cp).unwrap();
    advance(&mut host, 60);
    let log = lines(&host);
    assert!(
        log.iter()
            .any(|l| l == "Kupipi is defeated and leaves your party."),
        "{log:#?}"
    );
    assert_eq!(host.state().trust.called(), 0);
    assert!(!host.state().party_battle.used());
    // Save & Return to Title succeeds (re850: refused, the player stuck).
    host.save(&store(), camera()).unwrap();
    drop(host);
    drop(entry);
    // Continue: defeated where they fell, then the defeat return home.
    let (entry, mut host) = continued(&root, 100);
    assert_eq!(host.state().health.hp, 0);
    assert_eq!(host.state().trust.called(), 0);
    assert!(host.state().trust.learned(KUPIPI));
    assert!(send(&mut host, Command::Respawn));
    assert!(host.pending_home().is_some(), "a defeat return");
    host.save(&store(), camera()).unwrap();
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// Fights beside alter egos that cast party and self enhancements, then
/// every other way they leave, each followed by a save, and a Return to
/// Title and Continue after each group: one dismissed alive mid-fight (its
/// Protectra stays on the player, as a despawned Trust's buffs do in
/// retail), one defeated while the player lives, the rest released, and
/// another area.
#[test]
fn every_way_an_alter_ego_leaves_keeps_the_save_open() {
    let root = temp_root("leave");
    let store = |z| save::SaveStore::new(&root, scene(z));
    // Kupipi, Cherukiki, Apururu (UC); Joachim, Ayame, Naji; Koru-Moru,
    // Luzaf, Volker.
    let groups: [&[u16]; 3] = [&[KUPIPI, 916, 955], &[911, 900, 897], &[952, 928, 903]];
    let all: Vec<u16> = groups.iter().flat_map(|g| g.iter().copied()).collect();
    let (mut entry, mut host) = character(&root, "Leaver", &all);
    let mut log = Vec::new();
    for (n, group) in groups.iter().enumerate() {
        for s in *group {
            call(&mut host, *s);
        }
        // Wounded, so the healers answer (after a finished round the
        // record refuses a hand-set HP; that fight then wounds the player).
        let mut cp = host.checkpoint();
        // Joachim heals before he sings: his group finds nobody wounded.
        if n != 1 {
            cp.health.hp = cp.health.hp * 2 / 3;
        }
        let _ = host.restore(cp);
        assert!(send(&mut host, Command::SelectTarget(Some(RABBITS[n]))));
        send(&mut host, Command::Engage);
        send(&mut host, Command::SetAutoAttack(true));
        advance(&mut host, 900);
        log.extend(lines(&host));
        // Dismissed alive mid-fight; the others stay.
        let first = host.state().trust.seat_of(group[0]).unwrap();
        let had_protect = protected(&host, 0);
        assert!(send(&mut host, Command::Trust(TrustIntent::Release(first))));
        assert_eq!(protected(&host, 0), had_protect, "its buffs stay on you");
        host.save(&store(100), camera())
            .unwrap_or_else(|e| panic!("group {n} dismissed: {e}"));
        // One defeated while the player lives (where the round's record
        // admits a hand-set HP).
        let second = host.state().trust.seat_of(group[1]).unwrap();
        let mut cp = host.checkpoint();
        cp.data_mut().party_battle.hurt(second, u16::MAX);
        cp.data_mut().real_magic.effects.clear(second as u8);
        if host.restore(cp).is_ok() {
            advance(&mut host, 2);
            assert!(host.state().trust.seat_of(group[1]).is_none());
            host.save(&store(100), camera())
                .unwrap_or_else(|e| panic!("group {n} defeated: {e}"));
        }
        assert!(send(&mut host, Command::Trust(TrustIntent::ReleaseAll)));
        host.save(&store(100), camera())
            .unwrap_or_else(|e| panic!("group {n} released: {e}"));
        // The fight ends before the next calls (no enmity).
        for f in 0..7200 {
            if host.state().practice.is_none_or(|r| !r.active()) {
                break;
            }
            if f % 30 == 0 {
                send(&mut host, Command::Attack);
            }
            advance(&mut host, 1);
        }
        assert!(
            host.state().practice.is_none_or(|r| !r.active()),
            "group {n}: {:#?}",
            lines(&host)
        );
        host.save(&store(100), camera()).unwrap();
        drop(host);
        drop(entry);
        (entry, host) = continued(&root, 100);
        assert_eq!(host.state().trust.called(), 0);
    }
    for cast in [
        "casts Protectra",
        "casts Shellra",
        "Advancing March",
        "uses Hasso",
        "uses Provoke",
    ] {
        assert!(log.iter().any(|l| l.contains(cast)), "{cast}: {log:#?}");
    }
    // Another area: every alter ego leaves; the save and Continue there.
    // (Excenmille and Curilla: the others' recasts still run.)
    for s in [899, 902] {
        call(&mut host, s);
    }
    advance(&mut host, 600);
    host.travel(field(101), store(101), camera()).unwrap();
    advance(&mut host, 2);
    assert_eq!(host.state().trust.called(), 0);
    host.save(&store(101), camera()).unwrap();
    drop(host);
    drop(entry);
    let (entry, host) = continued(&root, 101);
    assert_eq!(host.state().trust.called(), 0);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// The effects Cherukiki and Apururu (UC) keep up (their gambits: Regen and
/// Haste on the master, Stoneskin on herself), set where the short fights
/// above do not reach them, then Apururu dismissed alive and Cherukiki
/// defeated: the player's Regen and Haste stay (retail), Apururu's own
/// Stoneskin goes with her, and the save, Return to Title and Continue go
/// through.
#[test]
fn enhancements_from_departed_alter_egos_stay_and_their_own_go() {
    let root = temp_root("effects");
    let store = || save::SaveStore::new(&root, scene(100));
    let (entry, mut host) = character(&root, "Effects", &[916, 955]);
    call(&mut host, 916);
    call(&mut host, 955);
    let cherukiki = host.state().trust.seat_of(916).unwrap();
    let apururu = host.state().trust.seat_of(955).unwrap();
    let mut cp = host.checkpoint();
    {
        let d = cp.data_mut();
        assert!(d.real_magic.effects.apply(0, Spell::Regen));
        assert!(d.real_magic.effects.apply(0, Spell::Haste));
        let career = d.career;
        d.party_battle.absorption.adopt(career, true).unwrap();
        assert!(d.party_battle.absorption.apply(apururu as u8, 120, 18000));
    }
    host.restore(cp).unwrap();
    assert!(send(
        &mut host,
        Command::Trust(TrustIntent::Release(apururu))
    ));
    assert_eq!(
        host.state()
            .party_battle
            .absorption
            .at(apururu as u8)
            .capacity,
        0
    );
    let held = |host: &Host, s: Spell| {
        host.state()
            .real_magic
            .effects
            .at(0)
            .iter()
            .any(|b| b.spell == Some(s))
    };
    assert!(held(&host, Spell::Regen) && held(&host, Spell::Haste));
    host.save(&store(), camera()).unwrap();
    let mut cp = host.checkpoint();
    cp.data_mut().party_battle.hurt(cherukiki, u16::MAX);
    host.restore(cp).unwrap();
    advance(&mut host, 2);
    assert_eq!(host.state().trust.called(), 0);
    assert!(held(&host, Spell::Regen) && held(&host, Spell::Haste));
    host.save(&store(), camera()).unwrap();
    drop(host);
    drop(entry);
    let (entry, host) = continued(&root, 100);
    assert!(held(&host, Spell::Regen) && held(&host, Spell::Haste));
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}
