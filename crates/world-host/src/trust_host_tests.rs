//! re823: Trust through the host: "Trust: San d'Oria" (Gondebaud's 3500
//! and the Red Institute Card at level 5, Excenmille's 893 teaching Trust:
//! Excenmille, the call refused in town and taken in West Ronfaure (no MP,
//! its casting time, the recast), Excenmille's 895 with the permit),
//! Curilla's 573, a character companion read read-only from another
//! character of the same saves folder (its save untouched), the three-
//! alter-ego cap, Save/Continue as save166 in journal148 with the seats
//! kept in the same area, and every alter ego leaving in another area.
use super::*;
use crate::identity::{Appearance, CharacterEntry};
use glam::{Vec2, Vec3};
use std::{fs, sync::Arc};
use world_core::{
    area::{Binding, Definition},
    authority::{Command, Request, TrustIntent},
    campaign::Campaign,
    collision::CollisionWorld,
    gambit::Preset,
    jobs::Job,
    party::Member,
    trust::{self, Kind, Status},
    warp_network as wn,
};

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
fn floors(centres: &[Vec3]) -> CollisionWorld {
    CollisionWorld::new(centres.iter().flat_map(|c| {
        let (x, y, z, r) = (c.x, c.y, c.z, 12.);
        [
            [[x - r, y, z - r], [x + r, y, z + r], [x + r, y, z - r]],
            [[x - r, y, z - r], [x - r, y, z + r], [x + r, y, z + r]],
        ]
    }))
}
fn area(zone: u16, centres: &[Vec3], spawn: Vec3) -> Authority {
    let definition = Arc::new(
        Definition::new_with_spawn(
            Binding {
                scene: scene(zone),
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            vec![],
            spawn,
        )
        .unwrap(),
    );
    Authority::new_area(floors(centres), Vec2::ZERO, scene(zone), definition).unwrap()
}
fn npc(zone: u16, name: &str) -> u32 {
    world_core::lsb_npcs::area_npcs(zone)
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("{name} in {zone}"))
        .id
}
fn at(id: u32) -> Vec3 {
    let r = world_core::lsb_npcs::row(id).unwrap();
    Vec3::new(r.position.x, r.position.y, r.position.z)
}
fn town(zone: u16, name: &str) -> Authority {
    let p = at(npc(zone, name));
    area(zone, &[p], p)
}
fn field(zone: u16) -> Authority {
    let p = Vec3::new(0., 0., 0.);
    area(zone, &[p], p)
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
fn talk(host: &mut Host, id: u32) -> Option<u16> {
    let at = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == id)
        .expect("the actor stands in its area")
        .position;
    let mut cp = host.checkpoint();
    cp.position = at + Vec3::new(0.8, 0., 0.);
    host.restore(cp).unwrap();
    let before = host.state().maw_event.map(|(_, _, s, _)| s);
    assert!(send(host, Command::Interact));
    let played = host
        .state()
        .maw_event
        .filter(|(_, _, s, _)| Some(*s) != before)
        .map(|(_, e, _, _)| e);
    assert!(send(host, Command::CloseDialogue));
    played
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
/// Cast a call and let its casting time pass.
fn call(host: &mut Host, intent: TrustIntent) -> bool {
    if !send(host, Command::Trust(intent)) {
        return false;
    }
    for _ in 0..180 {
        host.advance(1. / 60.).unwrap();
    }
    true
}
fn temp_root(tag: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ffxi-trust-{tag}-{}-{}-{}",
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

#[test]
fn trust_san_doria_permit_calls_companions_saves_and_leaves_with_the_area() {
    let root = temp_root("sandoria");
    let store = |z| save::SaveStore::new(&root, scene(z));
    // A second character of the same saves folder, saved once: the
    // companion the first character calls later.
    {
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(town(230, "Gondebaud"), entry.gate(), store(230));
        entry
            .enter_with_starting_job("Ayla".into(), Appearance::Default, Some(Job::WhiteMage))
            .unwrap();
        host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
            .unwrap();
        level(&mut host, 20);
        host.save(&store(230), camera()).unwrap();
    }
    let ayla_save = fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "journeys"))
        .collect::<Vec<_>>();
    assert_eq!(ayla_save.len(), 1);
    let ayla_bytes = fs::read(&ayla_save[0]).unwrap();

    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(town(230, "Gondebaud"), entry.gate(), store(230));
    entry
        .create_with_starting_job("Pathfinder".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    entry
        .enter_with_starting_job("Pathfinder".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    assert_eq!(entry.name(), Some("Pathfinder"));
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    let gondebaud = npc(230, "Gondebaud");
    // Level 1: the quest is not offered.
    assert_eq!(talk(&mut host, gondebaud), None);
    assert!(!host.state().trust.used());
    level(&mut host, 5);
    assert_eq!(talk(&mut host, gondebaud), Some(3500));
    assert_eq!(
        host.state().trust.status(Campaign::SanDoria),
        Status::Accepted
    );
    assert_eq!(talk(&mut host, gondebaud), Some(3501));
    // Excenmille teaches the first alter ego.
    host.travel(town(231, "Excenmille"), store(231), camera())
        .unwrap();
    let excenmille = npc(231, "Excenmille");
    assert_eq!(talk(&mut host, excenmille), Some(893));
    assert!(host.state().trust.learned(899));
    assert_eq!(talk(&mut host, excenmille), Some(894));
    // Not in town (LandSandBoat's zone flag).
    assert!(!send(&mut host, Command::Trust(TrustIntent::Call(899))));
    // West Ronfaure: the call casts, costs no MP and fills a seat.
    host.travel(field(100), store(100), camera()).unwrap();
    let mp = host.state().magic.mana;
    assert!(call(&mut host, TrustIntent::Call(899)));
    let s = host.state();
    assert!(s.magic.mana >= mp, "no MP paid");
    let seat = s.trust.seat_of(899).expect("Excenmille joined");
    assert_eq!(seat, Member::SanDoriaGuardian);
    assert!(s.career.party().is_active(seat));
    assert_eq!(s.party_battle.seat_job(seat), Job::Paladin);
    assert_eq!(s.trust.first[0], 2, "cast in Ronfaure");
    // The same alter ego once; the recast holds after a release.
    assert!(!send(&mut host, Command::Trust(TrustIntent::Call(899))));
    // Save and load: save166 in journal148, Excenmille still out.
    host.save(&store(100), camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    assert_eq!(fs::read(&path).unwrap()[8..12], 148u32.to_le_bytes());
    let record = host.state().trust;
    let before = host.state().party_battle.actor(Member::SanDoriaGuardian);
    assert!(before.mp > 0, "a Paladin alter ego has MP");
    host.load(&store(100)).unwrap();
    assert_eq!(host.state().trust, record);
    assert_eq!(
        host.state().party_battle.seat_job(Member::SanDoriaGuardian),
        Job::Paladin
    );
    // Its own HP and MP came back with TRU1 (the Warrior seat has no MP).
    let after = host.state().party_battle.actor(Member::SanDoriaGuardian);
    assert_eq!((after.hp, after.mp), (before.hp, before.mp));
    host.advance(1. / 60.).unwrap();
    assert_eq!(host.state().trust.called(), 1, "same area: still out");
    // Who leaves the game and comes back (a tester's wish) comes back alone,
    // and can call and save again.
    let alone = |s: &world_core::authority::State| {
        assert_eq!(s.trust.called(), 0);
        assert!(!s.career.party().is_active(Member::SanDoriaGuardian));
        assert!(!s.party_battle.used());
        assert!(s.trust.learned(899));
    };
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(field(100), entry.gate(), store(100));
    host.continue_character(&mut entry).unwrap();
    alone(host.state());
    host.advance(1. / 60.).unwrap();
    host.save(&store(100), camera()).unwrap();
    let mut cp = host.checkpoint();
    cp.data_mut().trust = cp.trust.with_recasts([]);
    host.restore(cp).unwrap();
    assert!(call(&mut host, TrustIntent::Call(899)));
    // Another area: every alter ego leaves.
    host.travel(town(231, "Excenmille"), store(231), camera())
        .unwrap();
    host.advance(1. / 60.).unwrap();
    let s = host.state();
    assert_eq!(s.trust.called(), 0);
    assert!(!s.career.party().is_active(Member::SanDoriaGuardian));
    assert!(!s.career.party().is_recruited(Member::SanDoriaGuardian));
    assert!(
        !s.party_battle.used(),
        "the alter-ego battle returned to unused"
    );
    // Excenmille's 895: the permit.
    assert_eq!(talk(&mut host, excenmille), Some(895));
    let s = host.state();
    assert_eq!(s.trust.status(Campaign::SanDoria), Status::Completed);
    assert!(s.trust.permit());
    // Curilla (Chateau d'Oraguille) teaches hers with the permit.
    host.travel(town(233, "Curilla"), store(233), camera())
        .unwrap();
    assert_eq!(talk(&mut host, npc(233, "Curilla")), Some(573));
    assert!(host.state().trust.learned(902));
    // A character companion: Ayla, read read-only, as a healer.
    host.travel(field(101), store(101), camera()).unwrap();
    assert!(call(&mut host, TrustIntent::Call(902)));
    // Curilla's gambit (party member under 75 % HP: the highest Cure she
    // (the log names the seat; the viewer shows her name)
    // knows at her level) heals the wounded player.
    let mut cp = host.checkpoint();
    let full = cp.health.hp;
    cp.health.hp = full / 3;
    host.restore(cp).unwrap();
    for _ in 0..600 {
        host.advance(1. / 60.).unwrap();
    }
    let lines: Vec<String> = host
        .state()
        .battle
        .entries()
        .iter()
        .map(|e| e.kind.line())
        .collect();
    let s = host.state();
    assert!(
        lines.iter().any(|l| l.contains("casts Cure on you")),
        "{lines:?} {:?} caps {:?} seat {:?} hp {}/{full} used {} tiered {}",
        s.party_battle.actor(Member::SanDoriaGuardian),
        s.party_battle.member_caps(Member::SanDoriaGuardian),
        s.party_battle.seat(Member::SanDoriaGuardian),
        s.health.hp,
        s.party_battle.used(),
        s.party_battle.tiered_magic(),
    );
    assert!(host.state().health.hp > full / 3);
    let ayla_row = alter_egos::list(&root, "Pathfinder")
        .into_iter()
        .find(|c| c.profile.name == "Ayla")
        .unwrap();
    let ego = ayla_row.ego.clone().unwrap();
    assert_eq!(ego.job, Job::WhiteMage);
    assert!(ego.level >= 5, "its own saved level");
    let called = call(
        &mut host,
        TrustIntent::CallCharacter {
            row: ayla_row.row,
            preset: Preset::Healer,
        },
    );
    assert!(
        called,
        "{:?}",
        host.state()
            .battle
            .entries()
            .iter()
            .rev()
            .take(4)
            .map(|e| e.kind.line())
            .collect::<Vec<_>>()
    );
    let s = host.state();
    let m = s.trust.seat_of_alter_ego("Ayla").expect("Ayla joined");
    assert_eq!(m, Member::SanDoriaHealer);
    assert_eq!(s.trust.seat(m).kind, Kind::AlterEgo);
    assert_eq!(s.party_battle.seat_job(m), Job::WhiteMage);
    assert_eq!(s.trust.called(), 2);
    // A character never calls itself.
    assert!(alter_egos::list(&root, "Pathfinder")
        .iter()
        .all(|c| c.profile.name != "Pathfinder"));
    // Release one; the other stays.
    assert!(send(&mut host, Command::Trust(TrustIntent::Release(m))));
    assert_eq!(host.state().trust.called(), 1);
    assert!(send(&mut host, Command::Trust(TrustIntent::ReleaseAll)));
    assert_eq!(host.state().trust.called(), 0);
    // Ayla's own save was never written.
    assert_eq!(fs::read(&ayla_save[0]).unwrap(), ayla_bytes);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn trust_calls_obey_the_three_alter_ego_cap_and_the_learned_set() {
    let mut r = trust::Record::default();
    r.quests[0] = Status::Completed;
    for s in [899, 902, 897, 898] {
        r.learn(s);
    }
    assert!(r.learned(898) && !r.learned(896));
    assert_eq!(trust::MAX_CALLED, 3);
}

/// re824: a Trust cipher traded to a Trust giver in dialogue (LandSandBoat's
/// onTradeCipher: a permit held, the alter ego not learned): Halver's cipher
/// at Gondebaud plays 3503 with the cipher's item and teaches Trust: Halver;
/// without a permit, or once learned, nothing is taken.
#[test]
fn trust_cipher_trade_teaches_its_alter_ego_at_a_giver() {
    use world_core::inventory::Item;
    let root = temp_root("cipher");
    let store = |z| save::SaveStore::new(&root, scene(z));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(town(230, "Gondebaud"), entry.gate(), store(230));
    entry
        .create_with_starting_job("Cipherer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    entry
        .enter_with_starting_job("Cipherer".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    level(&mut host, 10);
    let gondebaud = npc(230, "Gondebaud");
    let open = |host: &mut Host| {
        let at = host
            .state()
            .npcs
            .iter()
            .find(|n| n.id == gondebaud)
            .unwrap()
            .position;
        let mut cp = host.checkpoint();
        cp.position = at + Vec3::new(0.8, 0., 0.);
        host.restore(cp).unwrap();
        assert!(send(host, Command::Interact));
    };
    let mut cp = host.checkpoint();
    {
        let d = cp.data_mut();
        assert!(d.inventory.add(Item::CipherHalver, 1));
    }
    host.restore(cp).unwrap();
    // No permit: Gondebaud takes nothing.
    open(&mut host);
    assert!(host.state().cipher_trade().is_none());
    assert!(!send(&mut host, Command::Trust(TrustIntent::TradeCipher)));
    assert!(send(&mut host, Command::CloseDialogue));
    let mut cp = host.checkpoint();
    cp.data_mut().trust.quests[0] = Status::Completed;
    host.restore(cp).unwrap();
    let before = host.state().maw_event.map(|(_, _, s, _)| s);
    // Speaking to him hands it over.
    open(&mut host);
    let s = host.state();
    assert!(s.trust.learned(972), "Trust: Halver learned");
    assert_eq!(s.inventory.count(Item::CipherHalver), 0, "the cipher taken");
    let (zone, csid, serial, params) = s.maw_event.unwrap();
    assert_eq!((zone, csid), (230, 3503));
    assert_ne!(Some(serial), before);
    assert_eq!(params.unwrap()[3], 10158);
    assert!(!send(&mut host, Command::Trust(TrustIntent::TradeCipher)));
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// The Rhapsodies of Vana'diel, Abquhbah and conquest ciphers are bag items a save
/// keeps through Save/Continue, and each one traded at a giver teaches its
/// alter ego (Bastok's Clarion Star, 437).
#[test]
fn trust_rhapsodies_ciphers_save_and_trade() {
    use world_core::inventory::Item;
    let ciphers = [
        (Item::CipherLionII, 1009),
        (Item::CipherZeidII, 1010),
        (Item::CipherPrisheII, 1011),
        (Item::CipherNashmeiraII, 1012),
        (Item::CipherLilisetteII, 1013),
        (Item::CipherTenzenII, 1014),
        (Item::CipherAbquhbah, 982),
        (Item::CipherRahal, 951),
        (Item::CipherKukki, 961),
        (Item::CipherMakki, 988),
    ];
    let root = temp_root("rov-cipher");
    let store = |z| save::SaveStore::new(&root, scene(z));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(town(236, "Clarion Star"), entry.gate(), store(236));
    entry
        .create_with_starting_job("Rhapsode".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    entry
        .enter_with_starting_job("Rhapsode".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::Bastok))
        .unwrap();
    level(&mut host, 10);
    let mut cp = host.checkpoint();
    {
        let d = cp.data_mut();
        d.trust.quests[1] = Status::Completed;
        for (item, _) in ciphers {
            assert!(d.inventory.add(item, 1));
        }
    }
    host.restore(cp).unwrap();
    host.save(&store(236), camera()).unwrap();
    drop(host);
    drop(entry);
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(town(236, "Clarion Star"), entry.gate(), store(236));
    host.continue_character(&mut entry).unwrap();
    for (item, _) in ciphers {
        assert_eq!(host.state().inventory.count(item), 1, "{item:?} kept");
    }
    let clarion = npc(236, "Clarion Star");
    for _ in ciphers {
        let at = host
            .state()
            .npcs
            .iter()
            .find(|n| n.id == clarion)
            .unwrap()
            .position;
        let mut cp = host.checkpoint();
        cp.position = at + Vec3::new(0.8, 0., 0.);
        host.restore(cp).unwrap();
        let left = |host: &Host| -> u32 {
            ciphers
                .iter()
                .map(|(item, _)| u32::from(host.state().inventory.count(*item)))
                .sum()
        };
        let before = left(&host);
        assert!(send(&mut host, Command::Interact));
        assert_eq!(host.state().maw_event.map(|(_, e, _, _)| e), Some(437));
        assert_eq!(left(&host), before - 1);
        send(&mut host, Command::CloseDialogue);
    }
    for (_, spell) in ciphers {
        assert!(host.state().trust.learned(spell), "{spell}");
    }
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re830: a Trust's call recast survives zoning, a checkpoint restore and
/// Save/Continue (TRU1 carries it after byte 204's count), counting down
/// from where it stood; a save without running recasts keeps the re823
/// TRU1 bytes.
#[test]
fn trust_call_recasts_survive_zoning_and_save_continue() {
    let root = temp_root("recast");
    let store = |z| save::SaveStore::new(&root, scene(z));
    let mut entry = CharacterEntry::load(&root);
    let mut host = Host::new(field(100), entry.gate(), store(100));
    entry
        .create_with_starting_job("Recaster".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    entry
        .enter_with_starting_job("Recaster".into(), Appearance::Default, Some(Job::Warrior))
        .unwrap();
    host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
        .unwrap();
    level(&mut host, 10);
    let mut cp = host.checkpoint();
    cp.data_mut().trust = trust::Record::verification_seed().unwrap();
    host.restore(cp).unwrap();
    // Before any call: the TRU1 core carries no recast entries.
    assert_eq!(host.checkpoint().trust.recast_count(), 0);
    let excenmille = world_core::authority::TrustCalling::Trust(899);
    assert!(call(&mut host, TrustIntent::Call(899)));
    assert!(host.state().trust.seat_of(899).is_some());
    let full = u64::from(trust::get(899).unwrap().recast_ticks());
    let left = host.state().trust_recast(&excenmille);
    assert!(left > 0 && left <= full);
    assert!(send(&mut host, Command::Trust(TrustIntent::ReleaseAll)));
    assert!(!send(&mut host, Command::Trust(TrustIntent::Call(899))));
    // A checkpoint carries it; the restore resumes it.
    let cp = host.checkpoint();
    assert_eq!(cp.trust.recasts().collect::<Vec<_>>(), [(899, left as u16)]);
    host.restore(cp).unwrap();
    assert_eq!(host.state().trust_recast(&excenmille), left);
    assert_eq!(host.state().trust.recast_count(), 0, "live in the session");
    // Zoning (another field that admits alter egos).
    host.travel(field(101), store(101), camera()).unwrap();
    let after_zone = host.state().trust_recast(&excenmille);
    assert!(after_zone > 0 && after_zone <= left);
    assert!(!send(&mut host, Command::Trust(TrustIntent::Call(899))));
    for _ in 0..60 {
        host.advance(1. / 60.).unwrap();
    }
    let counted = host.state().trust_recast(&excenmille);
    assert_eq!(counted, after_zone - 60, "it counts down");
    // Save/Continue: save166 in journal148, every TRU1 the re823 record
    // that v116 and earlier read; the recast rides in the sidecar.
    host.save(&store(101), camera()).unwrap();
    let path = host.character_save_path().unwrap().to_owned();
    let journal = fs::read(&path).unwrap();
    assert_eq!(journal[8..12], 148u32.to_le_bytes());
    assert_old_readers_accept(&journal);
    let sidecar = crate::trust_recasts::path(&path);
    assert!(sidecar.is_file());
    drop(host);
    drop(entry);
    let continued = |root: &std::path::Path| {
        let mut entry = CharacterEntry::load(root);
        let mut host = Host::new(field(101), entry.gate(), store(101));
        host.continue_character(&mut entry).unwrap();
        (entry, host)
    };
    let (entry, mut host) = continued(&root);
    assert_eq!(host.state().trust_recast(&excenmille), counted);
    assert!(!send(&mut host, Command::Trust(TrustIntent::Call(899))));
    assert!(host.state().trust.learned(902));
    let profile = entry.view().profile.clone().unwrap();
    drop(host);
    drop(entry);
    // Without (or with a stale or damaged) sidecar the save still loads,
    // recast-free.
    let kept = fs::read(&sidecar).unwrap();
    fs::remove_file(&sidecar).unwrap();
    let (entry, host) = continued(&root);
    assert_eq!(host.state().trust_recast(&excenmille), 0);
    drop(host);
    drop(entry);
    for byte in [20, kept.len() - 1] {
        let mut stale = kept.clone();
        stale[byte] ^= 1;
        fs::write(&sidecar, &stale).unwrap();
        let (entry, host) = continued(&root);
        assert_eq!(host.state().trust_recast(&excenmille), 0);
        drop(host);
        drop(entry);
    }
    // An re830 journal (entries after TRU1, byte 204 counting them) still
    // loads with its recast and no sidecar; the next save writes the re823
    // TRU1 and the sidecar instead.
    fs::write(&sidecar, &kept).unwrap();
    let loaded = journal::Store::new(&root, &profile)
        .unwrap()
        .load()
        .unwrap()
        .unwrap();
    fs::remove_file(&sidecar).unwrap();
    let re830 = loaded.encode_re830().unwrap();
    assert_eq!(re830.len(), journal.len() + 2 * trust::RECAST_ENTRY);
    fs::write(&path, &re830).unwrap();
    let (entry, mut host) = continued(&root);
    assert_eq!(host.state().trust_recast(&excenmille), counted);
    host.save(&store(101), camera()).unwrap();
    let rewritten = fs::read(&path).unwrap();
    assert_old_readers_accept(&rewritten);
    assert!(sidecar.is_file());
    drop(host);
    drop(entry);
    let (entry, mut host) = continued(&root);
    assert_eq!(host.state().trust_recast(&excenmille), counted);
    // Curilla has no recast: she answers at once.
    assert!(call(&mut host, TrustIntent::Call(902)));
    // Once the recasts have run out the active record's entry goes with the
    // next save (Ronfaure's record keeps the ones it was left with).
    let held = |bytes: &[u8]| {
        crate::trust_recasts::decode(&fs::read(&sidecar).unwrap(), bytes)
            .unwrap()
            .len()
    };
    assert_eq!(held(&rewritten), 2);
    let mut cp = host.checkpoint();
    cp.data_mut().trust = cp.trust.with_recasts([(899, 5)]);
    host.restore(cp).unwrap();
    assert_eq!(host.state().trust_recast(&excenmille), 5);
    for _ in 0..6 {
        host.advance(1. / 60.).unwrap();
    }
    assert_eq!(host.state().trust_recast(&excenmille), 0);
    assert!(send(&mut host, Command::Trust(TrustIntent::ReleaseAll)));
    host.save(&store(101), camera()).unwrap();
    let last = fs::read(&path).unwrap();
    assert_old_readers_accept(&last);
    assert_eq!(held(&last), 1);
    drop(host);
    drop(entry);
    let (entry, host) = continued(&root);
    assert_eq!(host.state().trust_recast(&excenmille), 0);
    drop(host);
    drop(entry);
    let _ = fs::remove_dir_all(&root);
}

/// re831: what a v116-era (re823-re829) reader asks of every save166
/// record in a journal: TRU1 is exactly 208 bytes with bytes 204..208 zero
/// (`Record::decode` before re830), and the mixed envelope's length follows
/// it at once, the envelope ending at the record's fingerprint ("tail save
/// envelope length mismatch" otherwise).
fn assert_old_readers_accept(journal: &[u8]) {
    let mut seen = 0;
    let mut at = 0;
    while let Some(o) = journal[at..].windows(4).position(|w| w == b"TRU1") {
        let o = at + o;
        at = o + 4;
        let Some(tru) = journal.get(o..o + trust::RECORD_SIZE) else {
            continue;
        };
        if tru[4] != 1 || tru[204..] != [0; 4] {
            // Only a whole record counts; a stray "TRU1" in other data
            // would not start the 208-byte record.
            assert!(trust::Record::decode_full(tru, &[]).is_err());
            continue;
        }
        assert!(trust::Record::decode(tru).unwrap().used());
        let env = o + trust::RECORD_SIZE;
        let len = u32::from_le_bytes(journal[env..env + 4].try_into().unwrap()) as usize;
        let end = env + 4 + len;
        // The record's own fingerprint covers exactly what precedes it.
        let start = (0..o)
            .rev()
            .find(|s| {
                journal[*s..].starts_with(b"FFXI")
                    && save::fingerprint(&journal[*s..end]).to_le_bytes() == journal[end..end + 8]
            })
            .expect("the envelope ends at the record's fingerprint");
        assert_eq!(journal[start + 8..start + 12], 166u32.to_le_bytes());
        seen += 1;
    }
    assert!(seen > 0, "a save166 record");
}
