//! The battle log's wording census: which lines the log writes in the
//! engine's own wording when the original wording is chosen.
//!
//! The host is driven headless through fights of several jobs (melee,
//! spells, abilities, weapon skills, a Steal, items, the target's attacks,
//! defeats on both sides) and every battle entry it logs is run through
//! [`crate::battle_log::lines_with`] with a stand-in table whose every
//! template renders. An entry without an original line falls back to the
//! engine's text; the census counts those by entry kind, and the field
//! notices (system lines) by text, and prints both, most frequent first.
//!
//! `cargo test -p viewer message_census -- --nocapture` prints the table.
use super::weapon_skills::tests::{engage, fixture, TARGET};
use super::*;
use std::collections::BTreeMap;
use world_core::battle::{Entry, Kind};
use world_core::inventory::Item;
use world_core::jobs::Job;
use world_core::melee_skills::Skill;

/// A table whose every template renders ("x"), with every status name the
/// cache can hold: a `None` from the log's mapping is then a line the
/// mapping does not give, not a template the install words otherwise.
pub(crate) fn stand_in_table() -> asset_cache::ui_combat::BattleMessages {
    let ids = asset_cache::ui_combat::status_ids();
    asset_cache::ui_combat::BattleMessages {
        entries: vec![b"x".to_vec(); formats::battle_message::ENTRIES],
        statuses: ids
            .into_iter()
            .map(|id| asset_cache::ui_combat::StatusName {
                id,
                noun: b"n".to_vec(),
                predicate: b"p".to_vec(),
            })
            .collect(),
        crafting: None,
        system: asset_cache::ui_combat::SYSTEM_MESSAGES
            .iter()
            .map(|id| (*id, b"x".to_vec()))
            .collect(),
        skills: asset_cache::ui_combat::COMBAT_SKILLS
            .iter()
            .map(|id| (*id, b"s".to_vec()))
            .collect(),
        trust: crate::battle_log::stand_in_trust_lines(),
    }
}

/// The entry kind's name ("Hit", "MonsterSkill").
fn kind_name(kind: &Kind) -> String {
    let debug = format!("{kind:?}");
    debug
        .split(|c: char| !c.is_alphanumeric())
        .next()
        .unwrap_or_default()
        .to_string()
}

struct Scenario {
    job: Job,
    item: Option<Item>,
    family: Skill,
    raw: u16,
    actions: Vec<Command>,
}

fn scenarios() -> Vec<Scenario> {
    use world_core::job_abilities::Ability;
    use world_core::spellbook::Spell;
    use world_core::weapon_skills::Id;
    vec![
        Scenario {
            job: Job::Warrior,
            item: Some(Item::BronzeAxe),
            family: Skill::Axe,
            raw: 400,
            actions: vec![
                Command::UseJobAbility(Ability::Berserk),
                Command::UseWeaponSkill(Id::from_id(64).unwrap()),
                Command::UseJobAbility(Ability::Defender),
                Command::UseMedicine(Item::Antidote),
            ],
        },
        Scenario {
            job: Job::Monk,
            item: None,
            family: Skill::HandToHand,
            raw: 1250,
            actions: vec![
                Command::UseJobAbility(Ability::Focus),
                Command::UseWeaponSkill(Id::from_id(1).unwrap()),
                Command::UseJobAbility(Ability::Chakra),
                Command::UseJobAbility(Ability::Dodge),
            ],
        },
        Scenario {
            job: Job::WhiteMage,
            item: Some(Item::OnionRod),
            family: Skill::Club,
            raw: 300,
            actions: vec![
                Command::CastReal(Spell::Dia),
                Command::CastReal(Spell::Cure),
                Command::CastReal(Spell::Banish),
                Command::CastReal(Spell::Protect),
                Command::CastReal(Spell::Paralyze),
            ],
        },
        Scenario {
            job: Job::BlackMage,
            item: None,
            family: Skill::Staff,
            raw: 0,
            actions: vec![
                Command::CastReal(Spell::Stone),
                Command::CastReal(Spell::Poison),
                Command::CastReal(Spell::Stone),
            ],
        },
        Scenario {
            job: Job::Thief,
            item: Some(Item::OnionDagger),
            family: Skill::Dagger,
            raw: 2000,
            actions: vec![
                Command::Steal,
                Command::UseWeaponSkill(Id::from_id(16).unwrap()),
                Command::UseMedicine(Item::EchoDrops),
            ],
        },
    ]
}

/// The reason the field shows for a refused `command` (its blocker).
fn refusal(play: &PlayState, command: Command) -> Option<&'static str> {
    match command {
        Command::UseJobAbility(a) => play.job_ability_blocker(a),
        Command::UseWeaponSkill(id) => play.weapon_skill_blocker(id),
        Command::CastReal(s) => play.real_spell_blocker(s),
        Command::Steal => play.steal_blocker(),
        Command::UseMedicine(i) => play.medicine_item_blocker(i),
        Command::Engage => play.engage_blocker(),
        _ => None,
    }
}

/// The census: every entry and notice of the scripted fights.
pub(crate) fn run() -> (Vec<Entry>, Vec<String>) {
    let mut entries: Vec<Entry> = Vec::new();
    let mut notices = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for s in scenarios() {
        let (mut play, scene) = fixture(s.job, s.item, s.family, s.raw, true, false);
        let mut cp = play.snapshot(scene);
        let caps = world_core::resources::caps(cp.career);
        cp.health.hp = caps.hp;
        cp.magic.mana = caps.mp;
        // The scripted spells, learned (a refused one is reported).
        for s in [1, 23, 28, 43, 58, 159, 220] {
            let _ = cp.career.learn(
                world_core::jobs::SpellId::new(s).unwrap(),
                world_core::job_content::real_spell_rules().unwrap(),
            );
        }
        play.restore(cp, scene).unwrap();
        engage(&mut play);
        let mut last_notice = None;
        for tick in 0..60 * 150u32 {
            if tick % 90 == 45 {
                // Re-engage after a defeat (a no-op while engaged).
                play.command(Command::SelectTarget(Some(TARGET)));
                play.command(Command::Engage);
                let action = s.actions[(tick / 90) as usize % s.actions.len()];
                let refusal = refusal(&play, action);
                let accepted = play.command(action);
                if std::env::var_os("FFXI_CENSUS_TRACE").is_some() {
                    println!("{:?} {action:?} -> {accepted} {refusal:?}", s.job);
                }
                // A refused command's reason is the field's notice.
                if !accepted {
                    notices.extend(refusal.map(str::to_owned));
                }
            }
            if tick % 600 == 599 && play.health.hp == 0 {
                play.command(Command::Respawn);
            }
            play.update(Vec2::ZERO, 1. / 60.);
            for e in play.battle.entries() {
                if seen.insert((s.job as u8, e.sequence)) {
                    entries.push(*e);
                }
            }
            if play.notice != last_notice {
                last_notice = play.notice.clone();
                notices.extend(last_notice.clone());
            }
        }
    }
    (entries, notices)
}

/// The actions the scripted fights cannot reach in a data-free fixture
/// (spells and their resists, items, statuses, Trusts, pets, a Steal that
/// took something, limit and capacity points), one entry each: counted
/// apart from the driven fights.
pub(crate) fn constructed() -> Vec<Kind> {
    use world_core::battle::{AddedKind, Source};
    use world_core::friendly_afflictions::{Action, Effect};
    use world_core::party::Member;
    use world_core::practice::Opponent;
    use world_core::spellbook::Spell;
    let foe = Opponent::Area(TARGET);
    let ally = Member::SanDoriaHealer;
    vec![
        Kind::Casting(Source::Real(Spell::Stone)),
        Kind::Hit {
            opponent: foe,
            outgoing: true,
            amount: 30,
            source: Source::Real(Spell::Stone),
            braced: false,
        },
        Kind::MagicResisted {
            spell: Spell::Stone,
            opponent: foe,
            divisor: 0,
        },
        Kind::Interrupted(Source::Real(Spell::Stone)),
        Kind::Healed {
            amount: 40,
            source: Source::Real(Spell::Cure),
        },
        Kind::SupportMagic {
            spell: Spell::Protect,
            member: None,
        },
        Kind::FriendlyMagic {
            spell: Spell::Cure,
            member: Some(ally),
            amount: 40,
            raised: false,
        },
        Kind::StatusRemoved {
            actor: 0,
            effect: Effect::Poison,
            spell: Spell::Poisona,
        },
        Kind::Afflicted {
            actor: 0,
            effect: Effect::Poison,
        },
        Kind::Paralyzed {
            actor: 0,
            action: Action::Melee,
        },
        Kind::MedicineUsed {
            actor: 0,
            item: Item::Antidote,
            removed: true,
        },
        Kind::Steal {
            target: TARGET,
            result: world_core::steal::Attempt::Stolen(Item::Antidote),
        },
        Kind::Mug {
            target: TARGET,
            damage: 12,
        },
        Kind::BlinkAbsorbed { remaining: 1 },
        Kind::UtsusemiAbsorbed { remaining: 2 },
        Kind::Counter {
            opponent: foe,
            amount: 9,
            retaliation: false,
        },
        Kind::AddedEffect {
            opponent: foe,
            outgoing: true,
            effect: AddedKind::Affliction(Effect::Poison),
        },
        Kind::Poisoned {
            opponent: foe,
            ticks: 600,
        },
        Kind::Lost(foe),
        Kind::Stopped(foe),
        Kind::LimitPoints {
            points: 120,
            merit_total: Some(3),
            chain: 0,
        },
        Kind::CapacityPoints {
            points: 80,
            job_point_total: Some(2),
            chain: 0,
        },
        Kind::CompanionJoined(ally),
        Kind::CompanionLeft(ally),
        Kind::CompanionAction(world_core::party_battle::Event::Hit(ally, 15)),
        Kind::CompanionAction(world_core::party_battle::Event::Cast(ally, Spell::Cure)),
        Kind::PetHit {
            pet: world_core::pets::Recipient::PlayerPet { generation: 1 },
            target: world_core::pets::Target::Enemy(TARGET),
            amount: 20,
            outgoing: true,
        },
        Kind::JobAbility {
            ability: world_core::job_abilities::Ability::Berserk,
            cancelled: true,
        },
        Kind::EnemyDrop {
            item: Item::Antidote,
            count: 1,
            delivery: world_core::loot::Delivery::Inventory,
        },
        // Added with the install-first wording pass (each fell back
        // before it).
        Kind::CompanionAction(world_core::party_battle::Event::Hurt(ally, 7)),
        Kind::CompanionAction(world_core::party_battle::Event::SpellHeal(
            ally,
            Spell::Cure,
            0,
            30,
        )),
        Kind::CompanionAction(world_core::party_battle::Event::Ability(
            ally,
            world_core::job_abilities::Ability::Berserk,
        )),
        Kind::CompanionAction(world_core::party_battle::Event::Barrier(ally, 40)),
        Kind::CompanionAbility {
            member: ally,
            ability: world_core::job_abilities::Ability::Focus,
        },
        Kind::SupportMagic {
            spell: Spell::Shell,
            member: Some(ally),
        },
        Kind::EnemyDrop {
            item: Item::Antidote,
            count: 1,
            delivery: world_core::loot::Delivery::Pending,
        },
        Kind::SatchelUsed {
            item: 4112,
            ate: false,
            hp: 50,
            mp: 0,
            removed: 0,
        },
        Kind::Item(world_core::item_uses::Event::Used(4199)),
        Kind::Item(world_core::item_uses::Event::Gained(80)),
        Kind::Item(world_core::item_uses::Event::WoreOff(80)),
        // Added with the pets and alter egos pass (each fell back before
        // it): an alter ego called, fallen and released, and a pet hit.
        Kind::Trust(world_core::trust::Event::Called("Shantotto")),
        Kind::Trust(world_core::trust::Event::Fell("Shantotto")),
        Kind::Trust(world_core::trust::Event::Released("Shantotto")),
        Kind::PetHit {
            pet: world_core::pets::Recipient::PlayerPet { generation: 1 },
            target: world_core::pets::Target::Enemy(TARGET),
            amount: 0,
            outgoing: false,
        },
    ]
}

/// The fallback count: entries the original wording leaves in the
/// engine's text, by kind (most frequent first), and the total.
pub(crate) fn fallbacks(entries: &[Entry]) -> (Vec<(String, usize, String)>, usize) {
    let table = stand_in_table();
    let foe = |o: world_core::practice::Opponent| (o.label().into_owned(), true);
    let names = crate::battle_log::Names {
        player: "Tester",
        player_female: false,
        opponent: &foe,
        pet: &crate::battle_log::generic_pet,
    };
    let refs: Vec<&Entry> = entries.iter().collect();
    let annotations = world_core::battle::annotate(refs.iter().copied());
    let mut by_kind: BTreeMap<String, (usize, String)> = BTreeMap::new();
    let mut total = 0;
    let mut skip = false;
    // The opponent the census's later entries concern (the scripted
    // fights' target before any entry names it).
    let mut recent = Some(world_core::practice::Opponent::Area(TARGET));
    for (i, e) in refs.iter().enumerate() {
        recent = crate::battle_log::named_opponent(&e.kind).or(recent);
        if std::mem::take(&mut skip) {
            continue;
        }
        if annotations[i] == world_core::battle::Annotation::Joined
            || matches!(e.kind, Kind::Critical { .. })
        {
            continue;
        }
        let next = refs
            .get(i + 1)
            .filter(|n| n.tick == e.tick)
            .map(|n| &n.kind);
        match crate::battle_log::lines_with(&table, &e.kind, next, &names, annotations[i], recent) {
            Some((_, folded)) => skip = folded,
            None if e.kind.line().is_empty() => {}
            None => {
                total += 1;
                let slot = by_kind
                    .entry(kind_name(&e.kind))
                    .or_insert((0, e.kind.line()));
                slot.0 += 1;
            }
        }
    }
    let mut ranked: Vec<_> = by_kind.into_iter().map(|(k, (n, l))| (k, n, l)).collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    (ranked, total)
}

/// The census before the wording work: 74 of the scripted fights' 306
/// entries fell back to the engine's wording (48 encounter starts, 25
/// skill-ups, 1 Chakra), and none of the 490 refusal notices had an
/// original line (measured with the same script).
const FALLBACKS_BEFORE: usize = 74;
/// The constructed actions that fell back before the wording work (22 of
/// 29: only the spell lines, Mug and the defeat had original lines).
const CONSTRUCTED_BEFORE: usize = 22;
/// Before the install-first pass (encounter starts and stops, enhancing
/// spells, cancelled abilities, poison, drops and alter egos' actions in
/// the original wording): 48 of the scripted fights' entries (every one
/// an encounter start) and 18 of the 37 constructed actions (the first 29
/// and the 8 added with the pass) fell back.
const FALLBACKS_BEFORE_INSTALL_FIRST: usize = 48;
const CONSTRUCTED_BEFORE_INSTALL_FIRST: usize = 18;
/// The constructed actions still in the engine's wording after it: an
/// engine companion joining and leaving, and a pet's hit.
const CONSTRUCTED_AFTER_INSTALL_FIRST: usize = 3;
/// Before the pets and alter egos pass: those three and the four actions
/// added with it (an alter ego called, fallen and released, which the
/// census did not hold before, and a pet hit by the enemy) fell back.
const CONSTRUCTED_BEFORE_PETS: usize = 7;
/// After it: an engine companion (`party::Member`, an ENGINE feature, not
/// an alter ego) joining and leaving. The client has no line for a party
/// member joining or leaving (its party list shows it; LandSandBoat sends
/// no message), so those keep the engine's text.
const CONSTRUCTED_AFTER_PETS: usize = 2;

#[test]
fn message_census_prints_the_fallback_lines_most_frequent_first() {
    let (entries, notices) = run();
    assert!(entries.len() > 100, "the fights logged too little");
    let (ranked, total) = fallbacks(&entries);
    println!(
        "census: {} entries, {total} in the engine's wording (before: {FALLBACKS_BEFORE})",
        entries.len()
    );
    for (kind, n, example) in &ranked {
        println!("  {n:5}  {kind:24} {example}");
    }
    // The constructed actions, one each.
    let made: Vec<Entry> = constructed()
        .into_iter()
        .enumerate()
        .map(|(i, kind)| Entry {
            tick: 1_000_000 + 10 * i as u64,
            sequence: i as u64,
            kind,
            presentation: None,
        })
        .collect();
    let (made_ranked, made_total) = fallbacks(&made);
    println!(
        "constructed: {} actions, {made_total} in the engine's wording (before: {CONSTRUCTED_BEFORE})",
        made.len()
    );
    for (kind, _, example) in &made_ranked {
        println!("         {kind:24} {example}");
    }
    let mut all: BTreeMap<String, usize> = BTreeMap::new();
    for e in &entries {
        *all.entry(kind_name(&e.kind)).or_default() += 1;
    }
    println!("every entry kind: {all:?}");
    let mut by_text: BTreeMap<&str, usize> = BTreeMap::new();
    for n in &notices {
        *by_text.entry(n.as_str()).or_default() += 1;
    }
    let mut texts: Vec<_> = by_text.into_iter().collect();
    texts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));
    let table = stand_in_table();
    let foe = |o: world_core::practice::Opponent| (o.label().into_owned(), true);
    let names = crate::battle_log::Names {
        player: "Tester",
        player_female: false,
        opponent: &foe,
        pet: &crate::battle_log::generic_pet,
    };
    let original = |n: &str| {
        crate::battle_log::system_notice(&table, n, &names, Some(("Target", true))).is_some()
    };
    let originals = notices.iter().filter(|n| original(n)).count();
    println!(
        "notices: {} shown, {originals} with an original system line",
        notices.len()
    );
    for (text, n) in texts {
        let mark = if original(text) { "original" } else { "engine" };
        println!("  {n:5}  {mark:8} {text}");
    }
    assert!(
        total < FALLBACKS_BEFORE,
        "the fallback count did not fall: {total}"
    );
    assert!(made_total < CONSTRUCTED_BEFORE);
    println!(
        "install-first pass: fights {FALLBACKS_BEFORE_INSTALL_FIRST} -> {total}, \
         constructed {CONSTRUCTED_BEFORE_INSTALL_FIRST} -> {made_total}"
    );
    println!(
        "pets and alter egos pass: constructed {CONSTRUCTED_BEFORE_PETS} -> {made_total} \
         (after the install-first pass: {CONSTRUCTED_AFTER_INSTALL_FIRST})"
    );
    assert_eq!(total, 0, "{ranked:?}");
    assert_eq!(made_total, CONSTRUCTED_AFTER_PETS, "{made_ranked:?}");
    // No line, original or the engine's, shows a host id (a pet's Debug
    // form).
    let table = stand_in_table();
    let foe = |o: world_core::practice::Opponent| (o.label().into_owned(), true);
    let names = crate::battle_log::Names {
        player: "Tester",
        player_female: false,
        opponent: &foe,
        pet: &crate::battle_log::generic_pet,
    };
    let refs: Vec<&Entry> = entries.iter().chain(&made).collect();
    let shown = crate::battle_log::render_entries(Some(&table), &refs, &names, &|e| {
        crate::battle_log::pet_hit_text(&e.kind, &names).unwrap_or_else(|| e.kind.line())
    });
    let engine = crate::battle_log::render_entries(None, &refs, &names, &|e| {
        crate::battle_log::pet_hit_text(&e.kind, &names).unwrap_or_else(|| e.kind.line())
    });
    for l in shown.iter().chain(&engine) {
        assert!(
            !l.contains("{ generation") && !l.contains("PlayerPet"),
            "{l}"
        );
    }
}
