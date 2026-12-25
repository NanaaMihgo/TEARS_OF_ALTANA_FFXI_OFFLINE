//! Weapon skill points and Unlocking a Myth in the authority: a landed
//! weapon skill credits the Vigil weapon in hand, up to its count, and not
//! on a monster that checks "Too weak"; Zalsuhm begins the job's quest for
//! the worn weapon, answers by its points, completes it with all of them,
//! and the job's mythic weapon skill is then used.
use super::physical_authority_tests::{fixture_for_opponent, ranged_career};
use super::*;
use crate::{
    inventory::Item,
    jobs::Job,
    lsb_talk::Show,
    practice::{Opponent, Round},
    quest_log as ql,
    weapon_skills::Id,
};

/// Heir to the Light's first commander (level 73: not too weak for 75).
pub(super) const COMMANDER: u32 = 0x010ce016;
/// A Beadeaux camp monster (level 46: too weak for 75).
const WEAK: u32 = 0x01093112;
const LOWER_JEUNO: u16 = 245;

fn send(h: &mut Authority, c: Command) -> bool {
    h.receive(
        &Request {
            sequence: h.next_sequence(),
            command: c,
        }
        .encode()
        .unwrap(),
    )
    .unwrap()
}

/// A level-75 Warrior with weapon skills adopted, the Sturdy Axe in hand,
/// great axe skill trained and TP to spend, engaged with `enemy`.
pub(super) fn warrior(enemy: u32) -> Authority {
    let mut h = fixture_for_opponent(false, true, enemy);
    h.state.career = ranged_career(h.state.career, Job::Warrior, 75);
    h.state.health.hp = crate::resources::caps(h.state.career).hp;
    h.state.combat_families_available = true;
    h.state.weapon_skills_available = true;
    h.state
        .tactical
        .skills
        .adopt_extension(h.state.career, true)
        .unwrap();
    assert!(h.state.inventory.add(Item::SturdyAxe, 1));
    assert!(h
        .state
        .inventory
        .equip(Some(Item::SturdyAxe), h.state.career));
    let family = crate::melee_skills::Skill::GreatAxe;
    for _ in 0..16384 {
        if h.state.tactical.skills.effective(h.state.career, family) >= 200 {
            break;
        }
        h.state.tactical.skills.train(h.state.career, family, 75);
    }
    h.state
        .weapon_skills
        .adopt(
            h.state.career,
            h.state.party_battle.physical,
            h.state.tactical.skills,
            true,
        )
        .unwrap();
    for _ in 0..100 {
        h.state.tactical.normal_impact(true, 1, 240);
    }
    let mut r =
        Round::for_career(Opponent::Area(enemy), h.state.health.hp, h.state.career).unwrap();
    r.enemy_hp = 30000.min(r.enemy_hp.max(5000));
    h.state.practice = Some(r);
    h.state.selected_target = None;
    assert!(send(&mut h, Command::SelectTarget(Some(enemy))));
    h
}

/// Use `id` from the same staged state, a new seed each try, until its
/// first hit lands: the points it added to the Sturdy Axe and the state
/// after it. `None` when no try lands.
fn landed(h: &mut Authority, id: Id) -> Option<u16> {
    let mut staged = h.state.clone();
    for _ in 0..64 {
        h.state = staged.clone();
        let before = h.state.weapon_points.points(Item::SturdyAxe);
        let blocker = h.state.weapon_skill_blocker(id);
        assert!(send(h, Command::UseWeaponSkill(id)), "{id:?} {blocker:?}");
        let hit = h.state.battle.entries().iter().any(|e| {
            matches!(
                e.kind,
                crate::battle::Kind::Hit {
                    source: crate::battle::Source::WeaponSkill(s),
                    amount,
                    ..
                } if s == id && amount > 0
            )
        });
        if hit {
            return Some(h.state.weapon_points.points(Item::SturdyAxe) - before);
        }
        staged.tactical.skills.roll(100);
    }
    None
}

#[test]
fn a_landed_weapon_skill_credits_the_vigil_weapon_up_to_its_count() {
    let ws = crate::weapon_skills::first_for_family(crate::melee_skills::Skill::GreatAxe).unwrap();
    let mut h = warrior(COMMANDER);
    let start = h.state.clone();
    assert_eq!(landed(&mut h, ws), Some(crate::weapon_points::BASE));
    // Near its count: it stops there and says so.
    h.state = start.clone();
    h.state.weapon_points.credit(Item::SturdyAxe, 248);
    assert_eq!(landed(&mut h, ws), Some(2));
    assert_eq!(h.state.weapon_points.points(Item::SturdyAxe), 250);
    assert!(h.state.weapon_points.unlocked(Item::SturdyAxe));
    assert!(h
        .state
        .battle
        .entries()
        .iter()
        .any(|e| e.kind.line() == "Your Vigil weapon holds all its weapon skill points."));
    h.state = start.clone();
    h.state.weapon_points.credit(Item::SturdyAxe, 250);
    assert_eq!(landed(&mut h, ws), Some(0), "full: no more");
}

#[test]
fn a_too_weak_monster_gives_no_points() {
    let ws = crate::weapon_skills::first_for_family(crate::melee_skills::Skill::GreatAxe).unwrap();
    let mut h = warrior(WEAK);
    assert!(crate::check::too_weak(
        crate::melee_skills::foe_level(h.state.practice.unwrap()),
        75
    ));
    assert_eq!(landed(&mut h, ws), Some(0));
    assert!(h.state.weapon_points.is_default());
}

#[test]
fn the_mythic_weapon_skill_opens_with_the_quest_or_the_unlocked_weapon() {
    let mut h = warrior(COMMANDER);
    let start = h.state.clone();
    assert_eq!(
        h.state.weapon_skill_blocker(Id::KingsJustice),
        Some("Learn it in Unlocking a Myth, or wear its unlocked Vigil weapon")
    );
    assert!(!h.state.mythic_open(Id::KingsJustice));
    // The Sturdy Axe with all its points, worn: King's Justice is used.
    h.state.weapon_points.credit(Item::SturdyAxe, 250);
    assert!(h.state.mythic_open(Id::KingsJustice));
    assert_eq!(h.state.weapon_skill_blocker(Id::KingsJustice), None);
    assert!(landed(&mut h, Id::KingsJustice).is_some());
    // Unlocking a Myth (Warrior) completed: open with no points at all.
    h.state = start;
    let chain = ql::chain(3, 102).unwrap();
    for _ in 0..chain.steps.len() {
        h.state.quest_log.advance(chain);
    }
    assert_eq!(h.state.quest_log.status(3, 102), ql::Status::Completed);
    assert!(h.state.mythic_open(Id::KingsJustice));
    assert_eq!(h.state.weapon_skill_blocker(Id::KingsJustice), None);
    assert!(landed(&mut h, Id::KingsJustice).is_some());
    // Another job's mythic weapon skill stays shut.
    assert!(!h.state.mythic_open(Id::Atonement));
    // A relic row still needs its relic weapon.
    assert_eq!(
        crate::weapon_skills::retail_gate(Id::KnightsOfRound, true),
        Some("Wield its relic weapon")
    );
}

/// A level-75 `job` character in Lower Jeuno, its loadout open.
fn jeuno(job: Job) -> Authority {
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == LOWER_JEUNO)
        .unwrap()
        .scene;
    let area = std::sync::Arc::new(
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: LOWER_JEUNO,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            Vec::new(),
            Vec3::new(0., 0., 1.5),
        )
        .unwrap(),
    );
    let mut h = Authority::new_area(
        crate::collision::CollisionWorld::new([
            [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
            [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
        ]),
        Vec2::new(0., 1.5),
        scene,
        area,
    )
    .unwrap();
    h.state.career = career(job, 75);
    assert!(h
        .state
        .inventory
        .enable_loadout(h.state.career, crate::journey::Journey::Available)
        .unwrap());
    h
}

fn career(job: Job, level: u8) -> crate::jobs::Career {
    let c = crate::jobs::Career::start_campaign_encounters(
        Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    ranged_career(c, job, level)
}

fn zalsuhm() -> u32 {
    crate::lsb_npcs::rows()
        .iter()
        .find(|r| r.zone == LOWER_JEUNO && r.name == "Zalsuhm")
        .unwrap()
        .id
}

fn event(h: &Authority) -> (u16, [i32; 8]) {
    match h.state.resident_talk.unwrap().show {
        Show::Event { event, params } => (event, params),
        other => panic!("{other:?}"),
    }
}

#[test]
fn unlocking_a_myth_runs_from_the_worn_weapon_to_the_full_one() {
    use super::quest_log_actions::talk;
    let z = zalsuhm();
    let mut h = jeuno(Job::Warrior);
    // Not worn: Zalsuhm only speaks.
    assert!(!talk(&mut h.state, z));
    assert!(h.state.inventory.add(Item::SturdyAxe, 1));
    assert!(!talk(&mut h.state, z));
    assert_eq!(h.state.quest_log.status(3, 102), ql::Status::Available);
    // Worn: 10086, the job's number passed.
    assert!(h
        .state
        .inventory
        .equip(Some(Item::SturdyAxe), h.state.career));
    assert!(talk(&mut h.state, z));
    assert_eq!(h.state.quest_log.status(3, 102), ql::Status::Accepted);
    assert_eq!(event(&h), (10086, [1, 0, 0, 0, 0, 0, 0, 0]));
    // His answer follows the weapon's points.
    for (points, answer) in [
        (0, 10091),
        (45, 10091),
        (50, 10091),
        (51, 10092),
        (200, 10092),
        (201, 10093),
        (249, 10093),
    ] {
        h.state.weapon_points = Default::default();
        h.state.weapon_points.credit(Item::SturdyAxe, points);
        assert!(talk(&mut h.state, z));
        assert_eq!(event(&h).0, answer, "{points} points");
        assert_eq!(h.state.quest_log.status(3, 102), ql::Status::Accepted);
    }
    // Not held: 10087.
    let held = h.state.clone();
    assert!(h.state.inventory.equip(None, h.state.career));
    assert!(h.state.inventory.remove(Item::SturdyAxe, 1));
    assert!(talk(&mut h.state, z));
    assert_eq!(event(&h).0, 10087);
    // On another job the quest waits.
    h.state = held.clone();
    h.state.career = career(Job::Paladin, 75);
    h.state.weapon_points.credit(Item::SturdyAxe, 250);
    talk(&mut h.state, z);
    assert_eq!(h.state.quest_log.status(3, 102), ql::Status::Accepted);
    // All its points: 10088, the quest done, the weapon handed back.
    h.state = held;
    h.state.weapon_points.credit(Item::SturdyAxe, 250);
    assert!(talk(&mut h.state, z));
    assert_eq!(event(&h), (10088, [1, 0, 0, 0, 0, 0, 0, 0]));
    assert_eq!(h.state.quest_log.status(3, 102), ql::Status::Completed);
    assert_eq!(h.state.inventory.count(Item::SturdyAxe), 1);
    assert!(h
        .state
        .battle
        .entries()
        .iter()
        .any(|e| e.kind.line() == "You learn your job's mythic weapon skill (F8 lists it)."));
    assert!(h.state.quest_log.mythic_learned(90, 1));
    // Learned: open for a Warrior at 75 without the weapon's points.
    h.state.weapon_points = Default::default();
    assert!(h.state.mythic_open(Id::KingsJustice));
    // Done once: Zalsuhm speaks as usual.
    assert!(!talk(&mut h.state, z));
    // Thrown away, the weapon loses its points.
    h.state.weapon_points.credit(Item::SturdyAxe, 30);
    assert!(h.state.inventory.equip(None, h.state.career));
    assert!(h.state.inventory.remove(Item::SturdyAxe, 1));
    super::weapon_point_actions::discarded(&mut h.state, Item::SturdyAxe);
    assert!(h.state.weapon_points.is_default());
}

/// Every job's Unlocking a Myth is its own quest, on its own Vigil weapon
/// and weapon skill (`content/lsb/vigil-weapons.tsv`).
#[test]
fn each_job_has_its_unlocking_a_myth() {
    for row in crate::weapon_points::rows() {
        let chain = ql::chain(crate::weapon_points::JEUNO_LOG, row.quest).unwrap();
        assert_eq!(chain.job, Some(row.job));
        assert_eq!(chain.mythic, Some(row.ws));
        assert_eq!(chain.steps.len(), 2);
        assert_eq!(chain.steps[0].worn, vec![row.item as u16]);
        assert_eq!(chain.steps[0].event, Some(10086));
        assert_eq!(chain.steps[1].event, Some(10088));
        let myth = chain.steps[1].myth.unwrap();
        assert_eq!(
            (myth.item, myth.short, myth.waiting),
            (row.item as u16, [10091, 10092, 10093], 10087)
        );
        assert!(chain.steps[1].trade.is_empty(), "the weapon is not taken");
    }
}

/// A Puppetmaster's Unlocking a Myth opens Stringing Pummel, the toolkit's
/// own row of the shared id.
#[test]
fn the_puppetmasters_myth_opens_stringing_pummel() {
    let mut h = jeuno(Job::Puppetmaster);
    assert!(!h.state.mythic_open(Id::PupStringingPummel));
    let chain = ql::chain(3, 119).unwrap();
    for _ in 0..chain.steps.len() {
        h.state.quest_log.advance(chain);
    }
    assert!(h.state.mythic_open(Id::PupStringingPummel));
    // Below 75 a learned mythic weapon skill waits.
    h.state.career = career(Job::Puppetmaster, 74);
    assert!(!h.state.mythic_open(Id::PupStringingPummel));
}

/// A weapon skill that closes a skillchain adds 2 points per chain level:
/// Sturmwind (reverberation) then Shield Break (impaction) closes
/// Impaction, a level-1 chain, for 5 + 2.
#[test]
fn a_closed_skillchain_adds_points_per_level() {
    let base = warrior(COMMANDER);
    let mut staged = base.state.clone();
    let mut h = base;
    for _ in 0..256 {
        h.state = staged.clone();
        assert!(send(&mut h, Command::UseWeaponSkill(Id::Sturmwind)));
        for _ in 0..40 {
            h.state.tactical.normal_impact(true, 1, 240);
        }
        for _ in 0..61 {
            h.advance(1. / 60.).unwrap();
        }
        let before = h.state.weapon_points.points(Item::SturdyAxe);
        assert!(send(&mut h, Command::UseWeaponSkill(Id::ShieldBreak)));
        let closed = h.state.battle.entries().iter().find_map(|e| match e.kind {
            crate::battle::Kind::Skillchain { chain, .. } => Some(chain),
            _ => None,
        });
        if let Some(chain) = closed {
            assert_eq!(chain, crate::skillchains::Chain::Impaction);
            assert_eq!(crate::skillchains::level(chain), 1);
            assert_eq!(h.state.weapon_points.points(Item::SturdyAxe) - before, 7);
            return;
        }
        staged.tactical.skills.roll(100);
    }
    panic!("a bounded seed search closes the chain");
}
