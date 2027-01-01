//! The carried LandSandBoat quests in play (`crate::quest_log`): talking to
//! a quest's resident begins it or, with its items held, completes it; an
//! accepted quest's own drops go to the quest pouch.
use super::State;
use crate::battle::Kind;
use crate::lsb_talk::{Cue, Show};
use crate::quest_log::{self as ql, Quest};

pub(super) fn held(state: &State, item: u16) -> u16 {
    if ql::pouch_item(item) {
        state.quest_log.pouch(item)
    } else if let Some(offer) = state.trade_offer {
        // A trade: only what was offered counts (never more than is held).
        offer
            .iter()
            .find(|(i, _)| *i == item)
            .map_or(0, |(_, c)| u16::from(*c).min(state.fish_held(item)))
    } else {
        // The bag, the satchel, or the fishing creel (re878: a fish is
        // kept nowhere else).
        state.fish_held(item)
    }
}

/// Whether every item the step asks to be worn is equipped (`worn` row).
fn worn(state: &State, items: &[u16]) -> bool {
    items.iter().all(|i| {
        crate::inventory::Item::decode(u32::from(*i))
            .is_ok_and(|item| state.inventory.equipped_count(item) > 0)
    })
}

fn play(state: &mut State, zone: u16, actor: u32, event: u16) {
    play_with(state, zone, actor, event, [0; 8]);
}

pub(super) fn play_with(state: &mut State, zone: u16, actor: u32, event: u16, params: [i32; 8]) {
    let serial = state.resident_talk.map_or(1, |c| c.serial + 1);
    state.resident_talk = Some(Cue {
        zone,
        actor,
        show: Show::Event { event, params },
        serial,
    });
}

/// Say what a quest's person has taken.
pub(super) fn handed_over(state: &mut State, item: u16, count: u16) {
    state
        .battle
        .push(state.clock.ticks(), Kind::HandedOver(item, count));
}

fn complete(state: &mut State, quest: &Quest) -> bool {
    if quest.trade.iter().any(|(i, c)| held(state, *i) < *c) {
        return false;
    }
    let now = state.clock.ticks();
    let first = state.quest_log.status(quest.log, quest.id) != ql::Status::Completed;
    // The rewarded item must fit before anything is taken.
    if let Some(item) = quest.item.filter(|_| first) {
        if !state.craft_give(item, 1) {
            state.battle.push(
                now,
                Kind::LimitBreakEvent("Make room for the quest's reward first."),
            );
            return true;
        }
    }
    for (item, count) in &quest.trade {
        if !ql::pouch_item(*item) {
            state.fish_take(*item, *count);
        }
        handed_over(state, *item, *count);
    }
    state.quest_log.complete(quest);
    let gil = if state.wallet.credit(quest.gil) {
        quest.gil
    } else {
        0
    };
    if let Some(title) = quest.title.filter(|_| first) {
        state.titles.earn(title);
    }
    state.battle.push(
        now,
        Kind::QuestCompleted {
            id: quest.code(),
            gil,
        },
    );
    true
}

/// Talk to `actor`: `true` when a carried quest began or completed.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    // A point of a quest of several steps (a door, flowers).
    if let Some(point) = ql::point(zone, actor) {
        if (zone, point.name.as_str()) == TIGER_BONES {
            return tiger_bones(state, actor);
        }
        return chain_talk(state, zone, &point.name, actor);
    }
    // An Abyssea entrance maw (the maws are not resident rows; Jugner
    // Forest and North Gustaberg hold a second, WotG, one that answers no
    // Abyssea step).
    if crate::abyssea::entrance_maw(zone, actor) {
        return chain_talk(state, zone, "Cavernous Maw", actor);
    }
    let Some(row) = crate::lsb_npcs::row(actor).filter(|r| r.zone == zone) else {
        return false;
    };
    // A map vendor's menu.
    if let Some(vendor) = crate::map_vendors::vendor(row.zone, row.name) {
        // The maps held: the ledger's, and the engine's own Map of Norg.
        let (ledger, norg) = (
            state.quest_log,
            state.key_items.has(crate::key_items::KeyItem::MapOfNorg),
        );
        let params = crate::map_vendors::masks(|key| {
            ledger.has_key(key) || (norg && key == crate::map_vendors::MAP_OF_NORG)
        });
        play_with(state, row.zone, actor, vendor.event, params);
        state.event_answer = Some(crate::event_answer::Pending {
            zone: row.zone,
            event: vendor.event,
            serial: state.resident_talk.map_or(0, |c| c.serial),
            actor,
            keeps: crate::event_answer::Keeps::IsNot(i32::MIN),
            otherwise: crate::event_answer::Otherwise::MapVendor,
        });
        return true;
    }
    let here = |at: &(u16, String, u16)| at.0 == row.zone && at.1 == row.name;
    // Hand in first: an open quest whose items are held.
    for quest in ql::table().iter().filter(|q| here(&q.end)) {
        if state.quest_log.open(quest) && complete(state, quest) {
            if state.quest_log.status(quest.log, quest.id) == ql::Status::Completed {
                play(state, row.zone, actor, quest.end.2);
            }
            return true;
        }
    }
    if (row.zone, row.name) == BLUFFNIX {
        return bluffnix(state, row.zone, row.name, actor);
    }
    if weapon_skill_talk(state, row.zone, row.name, actor)
        || chain_talk(state, row.zone, row.name, actor)
    {
        return true;
    }
    let level = crate::melee_skills::career_level(state.career);
    if let Some(quest) = ql::table()
        .iter()
        .find(|q| here(&q.begin) && state.quest_log.begin_blocker(q, level).is_none())
    {
        state.quest_log.accept(quest);
        state
            .battle
            .push(state.clock.ticks(), Kind::QuestAccepted(quest.code()));
        play(state, row.zone, actor, quest.begin.2);
        return true;
    }
    if fanged_one_hint(state, row.zone, row.name, actor) {
        return true;
    }
    // Waiting for the items: the resident speaks as usual.
    if ql::table()
        .iter()
        .any(|q| here(&q.end) && state.quest_log.status(q.log, q.id) == ql::Status::Accepted)
    {
        state.battle.push(
            state.clock.ticks(),
            Kind::LimitBreakEvent("You do not hold what this quest asks for (F4 lists it)."),
        );
    }
    false
}

/// The Fanged One's old tiger (Windurst 31; LandSandBoat's
/// `The_Fanged_One.lua` and `Old_Sabertooth.lua` read as a reference): the
/// Tiger Bones of Sauromugue Champaign call it up, it dies of age while
/// nobody harms it, and then the bones hold its fang. One that was fought
/// leaves none: another comes five minutes later.
///
/// ENGINE-AUTHORED: the fang waits as long as it takes (LandSandBoat's is
/// gone after three minutes); the fang is the quest's step, not a key item
/// kept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OldTiger {
    /// The tick it was called at, while it stands.
    called: Option<u64>,
    /// No other comes before this tick.
    wait: u64,
}
const FANGED_ONE: (u8, u16) = (2, 31);
const TIGER_BONES: (u16, &str) = (120, "Tiger Bones");
/// LandSandBoat's poison: a twenty-fourth of its life every ten seconds.
const TIGER_LIFE: u64 = 24 * 10 * 60;
const TIGER_WAIT: u64 = 300 * 60;

fn fanged_one(state: &State) -> Option<(&'static ql::Chain, usize)> {
    let chain = ql::chain(FANGED_ONE.0, FANGED_ONE.1)?;
    (state.quest_log.status(chain.log, chain.id) == ql::Status::Accepted)
        .then(|| (chain, state.quest_log.steps_done(chain)))
}

/// Whether the old tiger stands.
pub(super) fn tiger_up(state: &State) -> bool {
    state.old_tiger.called.is_some()
}

fn tiger_bones(state: &mut State, actor: u32) -> bool {
    let now = state.clock.ticks();
    let line = match fanged_one(state) {
        Some((_, 1)) if state.old_tiger.called.is_some() => {
            "The old tiger is still about. Let it be."
        }
        Some((_, 1)) if now >= state.old_tiger.wait => {
            state.old_tiger.called = Some(now);
            "You hear the distant roar of a tiger."
        }
        Some((_, 2)) => {
            chain_talk(state, TIGER_BONES.0, TIGER_BONES.1, actor);
            "You find the old tiger's fang. Take it to Perih Vashai."
        }
        _ => "There are many tiger bones here.",
    };
    state.battle.push(now, Kind::LimitBreakEvent(line));
    true
}

/// Once a tick: the old tiger's age.
pub(super) fn tick_tiger(state: &mut State) {
    let Some(called) = state.old_tiger.called else {
        return;
    };
    let Some((chain, 1)) = fanged_one(state) else {
        state.old_tiger = OldTiger::default();
        return;
    };
    if state.clock.ticks() < called + TIGER_LIFE
        || super::monster_pet_actions::fighting(state, TIGER)
    {
        return;
    }
    state.old_tiger = OldTiger::default();
    move_on(
        state,
        chain,
        "The old tiger has died of age. Look among the tiger bones.",
    );
}

const TIGER: u32 = 0x0107_8048;

/// Perih Vashai's, Muhk Johldy's and Kapeh Myohrye's words while the
/// quest is under way.
fn fanged_one_hint(state: &mut State, zone: u16, name: &str, actor: u32) -> bool {
    let event = match (zone, name) {
        (241, "Perih Vashai") => 352,
        (241, "Muhk Johldy") => 353,
        (241, "Kapeh Myohrye") => 354,
        _ => return false,
    };
    if !matches!(fanged_one(state), Some((_, 1 | 2))) {
        return false;
    }
    play(state, zone, actor, event);
    true
}

/// Bluffnix of Lower Jeuno, who sews the Gobbiebag quests' larger bags.
const BLUFFNIX: (u16, &str) = (245, "Bluffnix");
/// The ten parts, in order (LandSandBoat's Jeuno quest ids).
const GOBBIEBAG: [u16; crate::inventory::GOBBIEBAGS as usize] =
    [27, 28, 29, 30, 74, 75, 93, 94, 123, 124];
/// His offer (parameters: the bag's slots and one, whether the quest is
/// taken, whether it can be) and his thanks (the new slots and one).
const GOBBIEBAG_OFFER: u16 = 43;
const GOBBIEBAG_SEWN: u16 = 73;

/// The bag as large as the Gobbiebag quests completed make it: after one is
/// completed, and for a character who completed them in an older build,
/// which kept only their fame.
pub(super) fn sew_bag(state: &mut State) -> bool {
    let parts = GOBBIEBAG
        .iter()
        .take_while(|id| state.quest_log.status(3, **id) == ql::Status::Completed)
        .count();
    state.inventory.sew(parts as u8)
}

/// Talk to Bluffnix: his next quest's step, else what he says of the bag.
fn bluffnix(state: &mut State, zone: u16, name: &str, actor: u32) -> bool {
    let serial = state.resident_talk.map_or(0, |c| c.serial);
    // Before this talk: it may take the quest itself.
    let taken = GOBBIEBAG
        .iter()
        .any(|id| state.quest_log.status(3, *id) == ql::Status::Accepted);
    if !chain_talk(state, zone, name, actor) {
        play(state, zone, actor, GOBBIEBAG_OFFER);
    }
    if sew_bag(state) {
        state.battle.push(
            state.clock.ticks(),
            Kind::LimitBreakEvent("Your inventory, satchel, sack and case hold five more stacks."),
        );
    }
    let slots = state.inventory.capacity() as i32 + 1;
    if let Some(cue) = state.resident_talk.as_mut().filter(|c| c.serial != serial) {
        if let Show::Event { event, params } = &mut cue.show {
            match *event {
                GOBBIEBAG_OFFER => *params = [slots, 0, i32::from(taken), 0, 0, 0, 0, 0],
                GOBBIEBAG_SEWN => params[0] = slots,
                _ => {}
            }
        }
    }
    true
}

/// Whether a carried quest needs the resident `name` of `zone`: someone
/// who must answer a talk even with no words of their own recorded.
pub(super) fn person(zone: u16, name: &str) -> bool {
    use std::{collections::HashSet, sync::OnceLock};
    static PEOPLE: OnceLock<HashSet<(u16, &'static str)>> = OnceLock::new();
    PEOPLE
        .get_or_init(|| {
            let simple = ql::table()
                .iter()
                .flat_map(|q| [&q.begin, &q.end])
                .map(|at| (at.0, at.1.as_str()));
            let steps = ql::chains().iter().flat_map(|c| &c.steps).flat_map(|s| {
                std::iter::once((s.zone, s.target.as_str()))
                    .chain(s.visits.iter().map(|v| (v.zone, v.name.as_str())))
            });
            let skills = ql::weapon_skill_quests()
                .iter()
                .map(|q| (q.zone, q.npc.as_str()));
            simple.chain(steps).chain(skills).collect()
        })
        .contains(&(zone, name))
}

/// Learn weapon skill `id` as its station step does, without the fee: the
/// shared record, and the job's own record where the main job keeps one
/// (Dragoon's polearm, Summoner's staff, Beastmaster's axe, Samurai's great
/// katana). `Ok(false)`: already learned.
fn learn_weapon_skill(state: &mut State, id: crate::weapon_skills::Id) -> Result<bool, String> {
    use crate::jobs::Job;
    use crate::melee_skills::Skill;
    use crate::retail_weapon_skills::{self as retail, Quest as Step};
    use crate::weapon_skills::Id;
    let (career, main) = (state.career, state.career.main());
    let skill = |s: Skill| state.tactical.skills.effective(career, s);
    match retail::quest(id) {
        Some(Step::Placeholder(p)) => {
            let own = match (p, main) {
                (Id::QuestedPolearm, Some(Job::Dragoon)) => state
                    .dragoon_rewards
                    .learn_quested_weapon_skill(career, skill(Skill::Polearm))?,
                (Id::QuestedStaff, Some(Job::Summoner)) => state
                    .summoner_rewards
                    .learn_quested_weapon_skill(career, skill(Skill::Staff))?,
                (Id::QuestedAxe, Some(Job::Beastmaster)) => state
                    .beastmaster_rewards
                    .learn_quested_weapon_skill(career, skill(Skill::Axe))?,
                _ => false,
            };
            Ok(state.weapon_skill_unlocks.learn(p) || own)
        }
        Some(Step::Samurai) => state
            .samurai_rewards
            .learn_quested_weapon_skill(career, state.tactical.skills),
        Some(Step::Own(bit)) => Ok(state.weapon_skill_unlocks.learn_bit(bit)),
        None => Err("This weapon skill has no quest".into()),
    }
}

/// Whether the character can begin the quest of weapon skill `id`: what the
/// engine's station step needs (the level cap, a job that uses the skill,
/// the weapon's skill), without its fee, and not learned yet.
fn weapon_skill_blocker(state: &State, id: crate::weapon_skills::Id) -> Option<&'static str> {
    use crate::retail_weapon_skills::{self as retail, Quest as Step};
    let row = retail::row(id)?;
    let Some(main) = state.career.main() else {
        return Some("Earned campaign job required");
    };
    if !row.permits(main) {
        return Some("Job does not permit this weapon skill");
    }
    if crate::melee_skills::career_level(state.career) < crate::weapon_skill_unlocks::LEVEL {
        return Some("Main job must reach the earned level cap");
    }
    let (family, threshold) = match retail::quest(id) {
        Some(Step::Placeholder(p)) => {
            let r = crate::weapon_skill_unlocks::row(p);
            (r.family, r.threshold)
        }
        _ => (row.family, row.level),
    };
    if state.tactical.skills.effective(state.career, family) < threshold {
        return Some("Earn the required combat skill");
    }
    // The step itself, tried on a copy.
    match learn_weapon_skill(&mut state.clone(), id) {
        Ok(true) => None,
        Ok(false) => Some("Weapon skill already awakened"),
        Err(_) => Some("The weapon skill's own step refuses"),
    }
}

/// A weapon-skill quest's resident: begin it, or with the Annals of Truth
/// held complete it and learn the weapon skill.
fn weapon_skill_talk(state: &mut State, zone: u16, npc: &str, actor: u32) -> bool {
    let now = state.clock.ticks();
    for quest in ql::weapon_skill_quests()
        .iter()
        .filter(|q| q.zone == zone && q.npc == npc)
    {
        let Some(id) = crate::retail_weapon_skills::from_id(quest.weapon_skill) else {
            continue;
        };
        if state.quest_log.weapon_skill_ready(quest) {
            // Awakened at the station meanwhile, or no longer learnable on
            // this job: the quest still ends.
            let learned = learn_weapon_skill(state, id).unwrap_or(false);
            state.quest_log.complete_weapon_skill(quest);
            state.battle.push(
                now,
                Kind::QuestCompleted {
                    id: quest.code(),
                    gil: 0,
                },
            );
            if learned {
                state.battle.push(
                    now,
                    Kind::LimitBreakEvent(
                        "You learn the weapon skill the Annals of Truth describe.",
                    ),
                );
            }
            play(state, zone, actor, quest.end);
            return true;
        }
        if state.quest_log.status(quest.log, quest.id) == ql::Status::Available
            && weapon_skill_blocker(state, id).is_none()
            && state.quest_log.begin_weapon_skill(quest)
        {
            state.battle.push(now, Kind::QuestAccepted(quest.code()));
            state.battle.push(
                now,
                Kind::LimitBreakEvent(
                    "Key items obtained: Weapon Training Guide, Map to the Annals of Truth (F4).",
                ),
            );
            play(state, zone, actor, quest.begin);
            return true;
        }
    }
    false
}

/// The target `name` of `zone`: the next step of a quest of several steps
/// that happens here is done, its items handed over, its event played.
/// A quest under way moves on before another begins at the same target
/// (Quelveuiat begins A Hard Day's Knight and is also a step of The Search
/// for Goldmane).
fn chain_talk(state: &mut State, zone: u16, name: &str, actor: u32) -> bool {
    let now = state.clock.ticks();
    let level = crate::melee_skills::career_level(state.career);
    let minute = (now / crate::clock::TICKS_PER_MINUTE % 1440) as u32;
    if visit(state, zone, name, actor) || call_talk(state, zone, name, actor) {
        return true;
    }
    let mut order: Vec<&ql::Chain> = ql::chains().iter().collect();
    order.sort_by_key(|c| state.quest_log.status(c.log, c.id) != ql::Status::Accepted);
    for chain in order {
        if super::support_quest_actions::owns(chain) {
            continue;
        }
        let Some(step) = state.quest_log.next_step(chain, level) else {
            continue;
        };
        if step.monster.is_some()
            || step.arrive
            || step.kills > 0
            || step.fell
            || !step.rainbow.is_empty()
            || !step.visits.is_empty()
            || step.zone != zone
            || step.target != name
            || (step.night && !ql::night(minute))
            || step.trade.iter().any(|(i, c)| held(state, *i) < *c)
            || step.party.is_some_and(|(least, most)| {
                // The character and the companions.
                state.career.party().members().count() + 1 < usize::from(least)
                    || most.is_some_and(|l| level > l)
            })
            || (!step.either.is_empty() && either(state, step).is_none())
            || step.amass.as_ref().is_some_and(|a| {
                state.trade_offer.is_none() || a.items.iter().all(|(i, _)| held(state, *i) == 0)
            })
            || !worn(state, &step.worn)
            || state.wallet.gil() < step.pay
            || step.needs_key.is_some_and(|k| !state.quest_log.has_key(k))
            || !state.quest_log.step_open(step, minute)
            || (step.stone && state.abyssea.stones() == 0)
        {
            continue;
        }
        let begins = state.quest_log.status(chain.log, chain.id) == ql::Status::Available;
        let last = state.quest_log.steps_done(chain) + 1 >= chain.steps.len();
        // A quest for one job begins only on that job (Unlocking a Myth
        // also goes on only on it).
        if (begins || chain.mythic.is_some())
            && chain
                .job
                .is_some_and(|job| state.career.main().map(|j| j as u8) != Some(job))
        {
            continue;
        }
        if begins && !wings_open(state, chain) {
            continue;
        }
        // An Assault promotion test begins only for the rank below its
        // badge with the promotion count asked.
        if begins && chain.promotion && !promotion_open(state, chain) {
            continue;
        }
        // Unlocking a Myth: the Vigil weapon not held, or short of its
        // points, has its own answer and the quest waits.
        if let Some(event) = step.myth.and_then(|m| myth_short(state, m)) {
            play(state, zone, actor, event);
            return true;
        }
        // Items handed over in any number: until the last of them the quest
        // waits.
        if let Some(a) = &step.amass {
            if !amass(state, chain, a) {
                play(state, zone, actor, a.event);
                return true;
            }
        }
        let one = either(state, step).cloned();
        // An artifact quest's last step hands out the engine's own piece:
        // it waits until the artifact module's gates let it be earned.
        let artifact = match artifact_gate(state, chain, last) {
            Ok(a) => a,
            Err(reason) => {
                state.battle.push(now, Kind::LimitBreakEvent(reason));
                return true;
            }
        };
        // The rewarded item must fit before anything is taken.
        if last && !give_reward(state, chain) {
            return true;
        }
        if let Some((c, piece)) = artifact {
            if !claim_artifact(state, c, piece) {
                return true;
            }
        }
        if let Some(item) = one.as_ref().and_then(|e| e.gift) {
            if !state.fish_give(item, 1) {
                state.battle.push(
                    now,
                    Kind::LimitBreakEvent("Make room for the quest's reward first."),
                );
                return true;
            }
        }
        let taken = one.as_ref().map_or(&step.trade, |e| &e.trade);
        for (item, count) in taken {
            if ql::pouch_item(*item) {
                state.quest_log.spend_pouch(*item, *count);
            } else {
                state.fish_take(*item, *count);
            }
            handed_over(state, *item, *count);
        }
        let fee = step.pay + one.as_ref().map_or(0, |e| e.pay);
        if fee > 0 && !state.wallet.debit(fee) {
            return true;
        }
        give(state, &step.gifts);
        let completed = state.quest_log.advance(chain);
        if begins {
            state.battle.push(now, Kind::QuestAccepted(chain.code()));
        }
        if completed {
            let gil = pay(state, chain);
            state.battle.push(
                now,
                Kind::QuestCompleted {
                    id: chain.code(),
                    gil,
                },
            );
            promoted(state, chain);
            if chain.mythic.is_some() {
                state.battle.push(
                    now,
                    Kind::LimitBreakEvent(
                        "You learn your job's mythic weapon skill (F8 lists it).",
                    ),
                );
            }
        }
        match one.and_then(|e| e.event).or(step.event) {
            // A scene that ends elsewhere plays on the maw channel, which
            // the way it leads to waits for.
            Some(event) if step.carry.is_some() => scene(state, zone, event, step.params),
            Some(event) => match step.table {
                Some(table) => {
                    let serial = state.resident_talk.map_or(1, |c| c.serial + 1);
                    state.resident_talk = Some(Cue {
                        zone,
                        actor,
                        show: Show::TableEvent {
                            table,
                            event,
                            params: step.params,
                        },
                        serial,
                    });
                }
                None => play_with(state, zone, actor, event, step.params),
            },
            // A step without an event of its own still says so.
            None if !completed => state.battle.push(
                now,
                Kind::LimitBreakEvent("You find what your quest asks for here (F4)."),
            ),
            None => {}
        }
        carry(state, actor, step.carry);
        return true;
    }
    // A way already taken, whose far side still waits (the character fell
    // there, or came back): it leads there again.
    let again = ql::chains().iter().find_map(|c| {
        let next = state.quest_log.next_step(c, level)?;
        let done = c.steps.get(state.quest_log.steps_done(c).checked_sub(1)?)?;
        let to = done.carry?;
        let there = crate::level99_areas::scene_spot(to)?.zone;
        (done.zone == zone && done.target == name && next.zone == there && there != zone)
            .then_some(to)
    });
    if again.is_some() {
        carry(state, actor, again);
        return true;
    }
    artifact_again(state, zone, name)
}

/// ENGINE-AUTHORED: whoever gave an artifact piece as the end of its quest
/// gives it again to one who has lost it: dropped, sold, or earned while the
/// piece was still the engine's own. One that is anywhere in the character's
/// keeping, or was made into its better one, is not lost.
fn artifact_again(state: &mut State, zone: u16, name: &str) -> bool {
    use crate::side_systems::armor_trades;
    let lost = ql::chains().iter().find_map(|c| {
        let end = c.steps.last()?;
        if state.quest_log.status(c.log, c.id) != ql::Status::Completed
            || end.zone != zone
            || end.target != name
        {
            return None;
        }
        let job = crate::jobs::Job::decode(c.artifact?).ok()?;
        let piece = crate::artifact_chains::Piece::decode(c.artifact_piece).ok()?;
        let item = artifact_item(job, piece)?;
        let better = armor_trades::table()
            .upgrades
            .iter()
            .filter(|t| t.takes.first().is_some_and(|(i, _)| *i == item as u16))
            .filter_map(|t| crate::inventory::Item::decode(t.gives.into()).ok());
        let kept = |i: crate::inventory::Item| state.owns(i) || state.side.slips.holds(i as u16);
        (!kept(item) && !better.into_iter().any(kept)).then_some(item)
    });
    let Some(item) = lost else {
        return false;
    };
    let now = state.clock.ticks();
    state.battle.push(
        now,
        if state.inventory.add(item, 1) {
            Kind::RewardObtained { item, count: 1 }
        } else {
            Kind::RewardWaiting(item)
        },
    );
    true
}

/// The piece `job`'s artifact quest for `piece` hands out.
fn artifact_item(
    job: crate::jobs::Job,
    piece: crate::artifact_chains::Piece,
) -> Option<crate::inventory::Item> {
    match crate::artifact_chains::Chain::decode(job as u8) {
        Ok(chain) => Some(crate::artifact_chains::step(chain, piece).item),
        Err(_) => super::artifact_quest_actions::piece(job, piece).map(|(item, _)| item),
    }
}

/// Examining the object that calls the monsters of a quest's next step
/// (`ql::Call`): they come up; once all have fallen, examining it again moves
/// the quest on where the step asks for that.
fn call_talk(state: &mut State, zone: u16, name: &str, actor: u32) -> bool {
    let now = state.clock.ticks();
    let Some((chain, _, call)) = state
        .quest_log
        .calls()
        .find(|(_, s, c)| s.zone == zone && c.target == name)
    else {
        return false;
    };
    let count = state.quest_log.count(chain);
    if call.won(count) {
        move_on_by(
            state,
            chain,
            call.steps,
            "You find what your quest asks for here (F4).",
        );
        return true;
    }
    if call.called(count) {
        state.battle.push(
            now,
            Kind::LimitBreakEvent("What you called is still here. Defeat it first (F4)."),
        );
        return true;
    }
    if !call.paid(count) {
        if call.trade.iter().any(|(i, c)| held(state, *i) < *c) {
            state.battle.push(
                now,
                Kind::LimitBreakEvent("Something is missing here (F4 lists what to bring)."),
            );
            return true;
        }
        for (item, n) in call.trade.iter().filter(|_| call.taken) {
            state.fish_take(*item, *n);
            handed_over(state, *item, *n);
        }
    }
    state.quest_log.call(chain);
    match &call.line {
        Some((message, _, _)) => {
            let serial = state.resident_talk.map_or(1, |c| c.serial + 1);
            state.resident_talk = Some(Cue {
                zone,
                actor,
                show: Show::Text { message: *message },
                serial,
            });
        }
        None => state.battle.push(
            now,
            Kind::LimitBreakEvent("You are not alone: something answers your call!"),
        ),
    }
    true
}

/// The hand-over of an `either` step the trade window offers in full.
/// Talking alone hands nothing over: which one is the player's choice.
fn either<'a>(state: &State, step: &'a ql::Step) -> Option<&'a ql::Either> {
    state.trade_offer?;
    step.either
        .iter()
        .find(|e| e.trade.iter().all(|(i, c)| held(state, *i) >= *c) && state.wallet.gil() >= e.pay)
}

/// Take every item offered that `a` asks for, paying for each. Returns whether
/// enough are now handed over.
fn amass(state: &mut State, chain: &ql::Chain, a: &ql::Amass) -> bool {
    let mut handed = 0;
    for (item, gil) in &a.items {
        let count = held(state, *item);
        if count > 0 {
            state.fish_take(*item, count);
            state.wallet.credit(gil.saturating_mul(u32::from(count)));
            handed += u32::from(count);
        }
    }
    let total = state.quest_log.count_more(chain, handed);
    state.battle.push(
        state.clock.ticks(),
        Kind::LimitBreakEvent("You hand your catch over (F4 shows the count)."),
    );
    total >= a.wanted
}

/// Examining a Cavernous Maw of the [S] passages: a quest's step there.
pub(super) fn maw_talk(state: &mut State, actor: u32) -> bool {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    crate::shadowreign::maw_for(zone, actor).is_some()
        && chain_talk(state, zone, "Cavernous Maw", actor)
}

/// Whether the Wings of the Goddess story lets `chain` begin (its `wings`
/// row): the mission reached, and the Crystal War's own quest completed.
/// A step of a Crystal War quest of the quest table that waits for `actor`
/// now (Mainchelite and Adelbrecht in Her Memories, Gentle Tiger in The Truth
/// Lies Hid and Bonds of Mythril). It is asked before `crate::crystal_war`,
/// whose people always have an idle line once their own quests are done.
pub(super) fn war_talk(state: &mut State, actor: u32) -> bool {
    const CRYSTAL_WAR: u8 = 7;
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return false;
    };
    let name = match ql::point(zone, actor) {
        Some(point) => point.name.as_str(),
        None => match crate::lsb_npcs::row(actor).filter(|r| r.zone == zone) {
            Some(row) => row.name,
            None => return false,
        },
    };
    let level = crate::melee_skills::career_level(state.career);
    let waits = ql::chains()
        .iter()
        .filter(|c| c.log == CRYSTAL_WAR && c.wings.is_some())
        .any(|c| {
            (state.quest_log.status(c.log, c.id) == ql::Status::Accepted || wings_open(state, c))
                && state.quest_log.next_step(c, level).is_some_and(|s| {
                    s.zone == zone
                        && s.target == name
                        && !s.arrive
                        && s.monster.is_none()
                        && s.trade.iter().all(|(i, n)| held(state, *i) >= *n)
                })
        });
    waits && talk(state, actor)
}

fn wings_open(state: &State, chain: &ql::Chain) -> bool {
    chain.wings.is_none_or(|(mission, quest)| {
        state
            .key_items
            .has(crate::key_items::KeyItem::PureWhiteFeather)
            && state.wotg.mission(&state.key_items) + 1 >= mission
            && quest.is_none_or(|q| state.wotg.quests().completed(q))
    })
}

/// A scene on the maw channel.
fn scene(state: &mut State, zone: u16, event: u16, params: [i32; 8]) {
    let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
    let params = (params != [0; 8]).then_some(params);
    state.maw_event = Some((zone, event, serial, params));
}

/// A step's end carries the character to scene point `to`: a same-area
/// re-entry within the zone, else a warp request; both go once the scene
/// has played.
pub(super) fn carry(state: &mut State, actor: u32, to: Option<u8>) {
    let Some((index, spot)) = to.and_then(|i| Some((i, crate::level99_areas::scene_spot(i)?)))
    else {
        return;
    };
    let zone = state.area.as_ref().map(|a| a.binding().area_ordinal);
    if zone == Some(spot.zone) {
        state.reentry = Some(crate::reentry::Request {
            at: spot,
            serial: state.reentry.map_or(1, |r| r.serial + 1),
        });
        state.moving = false;
    } else {
        super::level99_actions::request(state, actor, index);
    }
}

/// One of the residents or points a round of visits (`ql::Step::visits`)
/// still wants: it hands over what each does, its event plays, and the last
/// one moves the quest on.
fn visit(state: &mut State, zone: u16, name: &str, actor: u32) -> bool {
    let Some((chain, n, here)) = state.quest_log.visit(zone, name) else {
        return false;
    };
    let step = &chain.steps[state.quest_log.steps_done(chain)];
    // What each of them asks to see (a petition to sign) is held.
    if step.trade.iter().any(|(i, c)| held(state, *i) < *c) {
        return false;
    }
    let all = state.quest_log.visited(chain, n);
    let left = step.visits.len() as i32 - state.quest_log.count(chain).count_ones() as i32;
    let params = step.params.map(|p| if p == ql::LEFT { left } else { p });
    if all {
        // `move_on` gives this last visit's gifts.
        move_on(state, chain, "That was the last of them (F4).");
    } else {
        give(state, &step.gifts);
        state.battle.push(
            state.clock.ticks(),
            Kind::LimitBreakEvent("One more is done (F4 lists what is left)."),
        );
    }
    if let Some(event) = here.event {
        play_with(state, zone, actor, event, params);
    }
    true
}

/// What completing `chain` pays: its gil (returned), title, experience,
/// cruor and bayld.
fn pay(state: &mut State, chain: &ql::Chain) -> u32 {
    if let Some(title) = chain.title {
        state.titles.earn(title);
    }
    super::regime_actions::award_exp(state, chain.exp);
    if chain.cruor > 0 {
        let total = state.abyssea.add_cruor(chain.cruor);
        state.battle.push(
            state.clock.ticks(),
            Kind::Abyssea(crate::abyssea::Event::Cruor {
                gained: chain.cruor,
                total,
            }),
        );
    }
    if chain.bayld > 0 {
        state.soa.add_bayld(chain.bayld);
        state.battle.push(
            state.clock.ticks(),
            Kind::Adoulin(crate::soa::Event::Bayld(chain.bayld)),
        );
    }
    if state.wallet.credit(chain.gil) {
        chain.gil
    } else {
        0
    }
}

/// A `myth` step's answer while it waits (`ql::Myth`): its `waiting`
/// event with the Vigil weapon not held, else its first, second or third
/// `short` event as the weapon holds a fifth of its points or fewer, four
/// fifths or fewer, or fewer than all (LandSandBoat's `UnlockingAMyth`);
/// `None` with all its points.
fn myth_short(state: &State, myth: ql::Myth) -> Option<u16> {
    let item = crate::inventory::Item::decode(u32::from(myth.item)).ok()?;
    let row = crate::weapon_points::row(item)?;
    if state.inventory.count(item) == 0 {
        return Some(myth.waiting);
    }
    let (points, full) = (
        u32::from(state.weapon_points.points(item)),
        u32::from(row.wsp),
    );
    if points * 5 <= full {
        Some(myth.short[0])
    } else if points * 5 <= full * 4 {
        Some(myth.short[1])
    } else if points < full {
        Some(myth.short[2])
    } else {
        None
    }
}

/// Whether `chain`, an Assault promotion test, may begin: the rank below
/// its badge (`crate::assault::promotion_open`); Captain's, every mission
/// and the story's mission 48 instead of the count
/// (`crate::assault::captain_open`).
fn promotion_open(state: &State, chain: &ql::Chain) -> bool {
    let rank = crate::assault::rank(&state.key_items, &state.quest_log);
    chain.key_item.is_some_and(|badge| {
        if badge == crate::assault::CAPTAIN_BADGE {
            crate::assault::captain_open(rank, state.assault, state.aht.finished())
        } else {
            crate::assault::promotion_open(rank, state.assault.promotion(), badge)
        }
    })
}

/// A completed Assault promotion test (its badge already given): the badge
/// before is taken and the promotion count starts again (LandSandBoat's
/// `Promotion_*.lua`); the battle log names the new rank.
fn promoted(state: &mut State, chain: &ql::Chain) {
    let Some(badge) = chain.key_item.filter(|_| chain.promotion) else {
        return;
    };
    if let Some(before) = crate::assault::badge_before(badge) {
        state.quest_log.spend_key(before);
    }
    let mut record = state.assault;
    record.promote();
    state.assault = record;
    if let Some(rank) = crate::assault::badge_rank(badge) {
        state.battle.push(
            state.clock.ticks(),
            Kind::Assault(crate::assault::Event::Promoted(rank)),
        );
    }
}

/// What a mark says while nobody needs it.
pub(super) const NOTHING_HERE: &str = "Nothing out of the ordinary.";

/// The points of `zone` (`ql::points`) where they stand on this collision
/// (`ql::stand`): undrawn talk targets.
pub(super) fn markers(collision: &crate::collision::CollisionWorld, zone: u16) -> Vec<super::Npc> {
    ql::points()
        .iter()
        .filter(|p| p.zone == zone)
        .filter_map(|p| {
            ql::stand(collision, p.at).map(|position| super::Npc {
                id: p.id,
                name: p.shown.clone(),
                position,
                pages: vec![NOTHING_HERE.into()],
            })
        })
        .collect()
}

/// A map vendor's answer `option`: a confirmed purchase is paid and the map
/// kept as a key item. Returns whether the answer was a purchase (bought or
/// refused), so the menu stays open for the next.
pub(super) fn buy_map(state: &mut State, option: i32) -> bool {
    let Some(map) = crate::map_vendors::purchase(option) else {
        return false;
    };
    let now = state.clock.ticks();
    let norg = map.key_item == crate::map_vendors::MAP_OF_NORG
        && state.key_items.has(crate::key_items::KeyItem::MapOfNorg);
    let line = if norg || state.quest_log.has_key(map.key_item) {
        "You already hold that map."
    } else if !state.wallet.debit(map.price) {
        "You do not have enough gil for that map."
    } else {
        state.quest_log.buy_key(map.key_item);
        "You buy a map (Key Items in the main menu lists it)."
    };
    state.battle.push(now, Kind::LimitBreakEvent(line));
    true
}

/// Hand a step's items over: the pouch's, or the bag's and satchel's (one
/// that does not fit waits in no pool: it is lost, and the log says so).
fn give(state: &mut State, gifts: &[(u16, u16)]) {
    for (item, count) in gifts {
        let given = if ql::pouch_item(*item) {
            (0..*count).all(|_| state.quest_log.collect(*item))
        } else {
            state.fish_give(*item, *count)
        };
        if !given {
            state.battle.push(
                state.clock.ticks(),
                Kind::LimitBreakEvent("A quest's item did not fit and was lost."),
            );
        }
    }
}

/// The artifact piece the last step of `chain` hands out (the job and the
/// piece), if it is not earned yet; `Err` with the artifact module's reason
/// while its gates refuse (the step then waits).
fn artifact_gate(
    state: &State,
    chain: &ql::Chain,
    last: bool,
) -> Result<Option<(crate::jobs::Job, crate::artifact_chains::Piece)>, &'static str> {
    use crate::artifact_chains as ac;
    let Some(c) = chain.artifact.filter(|_| last) else {
        return Ok(None);
    };
    let (Ok(job), Ok(piece)) = (
        crate::jobs::Job::decode(c),
        ac::Piece::decode(chain.artifact_piece),
    ) else {
        return Ok(None);
    };
    // A starting job's chain.
    if let Ok(c) = ac::Chain::decode(c) {
        if state.artifacts.claimed(c, piece) {
            return Ok(None);
        }
        return match ac::quest_blocker(state.career, state.inventory, state.artifacts, c, piece) {
            Some(reason) => Err(reason),
            None => Ok(Some((job, piece))),
        };
    }
    // An advanced job's own set.
    if super::artifact_quest_actions::claimed(state, job, piece) {
        return Ok(None);
    }
    match super::artifact_quest_actions::blocker(state, job, piece) {
        Some(reason) => Err(reason),
        None => Ok(Some((job, piece))),
    }
}

/// Hand the artifact piece out; `false` (with a log line) when the bag has
/// no room.
fn claim_artifact(
    state: &mut State,
    job: crate::jobs::Job,
    piece: crate::artifact_chains::Piece,
) -> bool {
    let now = state.clock.ticks();
    let Ok(chain) = crate::artifact_chains::Chain::decode(job as u8) else {
        return match super::artifact_quest_actions::claim(state, job, piece) {
            Ok(Some(item)) => {
                state
                    .battle
                    .push(now, Kind::RewardObtained { item, count: 1 });
                true
            }
            Ok(None) => true,
            Err(_) => {
                state.battle.push(
                    now,
                    Kind::LimitBreakEvent("Make room for the quest's reward first."),
                );
                false
            }
        };
    };
    match crate::artifact_chains::claim_by_quest(
        state.career,
        &mut state.inventory,
        &mut state.artifacts,
        chain,
        piece,
    ) {
        Ok(Some(item)) => state
            .battle
            .push(now, Kind::RewardObtained { item, count: 1 }),
        Ok(None) => {}
        Err(_) => {
            state.battle.push(
                now,
                Kind::LimitBreakEvent("Make room for the quest's reward first."),
            );
            return false;
        }
    }
    true
}

/// A step of `chain` done away from a resident (a defeat, an arrival): the
/// quest moves on, and a quest that ends there gives its gil and title (a
/// rewarded item needs a resident's step; `parse_chains` sees to it).
fn move_on(state: &mut State, chain: &'static ql::Chain, line: &'static str) -> bool {
    let now = state.clock.ticks();
    let gifts = chain.steps[state.quest_log.steps_done(chain)].gifts.clone();
    give(state, &gifts);
    let completed = state.quest_log.advance(chain);
    state.battle.push(now, Kind::LimitBreakEvent(line));
    if completed {
        let gil = pay(state, chain);
        state.battle.push(
            now,
            Kind::QuestCompleted {
                id: chain.code(),
                gil,
            },
        );
        promoted(state, chain);
    }
    completed
}

/// [`move_on`] over `steps` steps at once (the defeats of one call).
fn move_on_by(state: &mut State, chain: &'static ql::Chain, steps: usize, line: &'static str) {
    for _ in 1..steps {
        let gifts = chain.steps[state.quest_log.steps_done(chain)].gifts.clone();
        give(state, &gifts);
        state.quest_log.advance(chain);
    }
    move_on(state, chain, line);
}

/// Arriving in a field under a weather colour a rainbow step has not seen,
/// with the step's item held: the colour is kept and the area's event plays.
fn rainbow(state: &mut State, zone: u16) {
    let now = state.clock.ticks();
    let Some(colour) = crate::zone_weather::table()
        .id_at(zone, now)
        .and_then(ql::colour)
    else {
        return;
    };
    // The item is asked of the quest whose step would count.
    let level = crate::melee_skills::career_level(state.career);
    let holds = ql::chains().iter().any(|c| {
        state.quest_log.status(c.log, c.id) == ql::Status::Accepted
            && state.quest_log.next_step(c, level).is_some_and(|s| {
                !s.rainbow.is_empty() && s.trade.iter().all(|(i, n)| held(state, *i) >= *n)
            })
    });
    if !holds {
        return;
    }
    let Some((chain, event, all)) = state.quest_log.see_colour(zone, colour) else {
        return;
    };
    state.battle.push(
        now,
        Kind::LimitBreakEvent("The weather shows your quest a new colour (F4)."),
    );
    let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
    state.maw_event = Some((zone, event, serial, None));
    if all {
        move_on(
            state,
            chain,
            "You have seen every colour of the rainbow (F4).",
        );
    }
}

/// Hand over the item `chain` is completed for, if it has one. `false`, with
/// the log saying so, where there is no room for it.
fn give_reward(state: &mut State, chain: &ql::Chain) -> bool {
    let given = match chain.item {
        None => true,
        Some(item) if ql::pouch_item(item) => state.quest_log.collect(item),
        Some(item) => state.fish_give(item, 1),
    };
    if !given {
        state.battle.push(
            state.clock.ticks(),
            Kind::LimitBreakEvent("Make room for the quest's reward first."),
        );
    }
    given
}

#[cfg(test)]
pub(super) fn arrive(state: &mut State) {
    arrive_beside(state, false);
}

/// Arriving in an area: a quest whose next step is arriving here moves on
/// and plays the step's event, unless another scene is `playing`.
pub(super) fn arrive_beside(state: &mut State, playing: bool) {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return;
    };
    rainbow(state, zone);
    state.quest_log.end_calls();
    if playing {
        return;
    }
    // A quest under way whose next step is arriving here, or one that
    // begins by arriving here (on its job, at its level).
    let level = crate::melee_skills::career_level(state.career);
    let minute = (state.clock.ticks() / crate::clock::TICKS_PER_MINUTE % 1440) as u32;
    let begun = || {
        ql::chains().iter().find(|c| {
            state.quest_log.status(c.log, c.id) == ql::Status::Available
                && c.steps[0].arrive
                && c.steps[0].zone == zone
                && state.quest_log.step_open(&c.steps[0], minute)
                && c.job
                    .is_none_or(|job| state.career.main().map(|j| j as u8) == Some(job))
                && wings_open(state, c)
                && state.quest_log.next_step(c, level).is_some()
        })
    };
    let Some(chain) = state.quest_log.chain_arrival(zone, minute).or_else(begun) else {
        return;
    };
    let begins = state.quest_log.status(chain.log, chain.id) == ql::Status::Available;
    let done = state.quest_log.steps_done(chain);
    let step = &chain.steps[done];
    if begins {
        state
            .battle
            .push(state.clock.ticks(), Kind::QuestAccepted(chain.code()));
    }
    // So does a quest whose reward has no room: it ends on a later arrival.
    if done + 1 >= chain.steps.len() && !give_reward(state, chain) {
        return;
    }
    // An artifact quest that ends on this arrival waits for the gates.
    match artifact_gate(state, chain, done + 1 >= chain.steps.len()) {
        Ok(Some((c, piece))) => {
            if !claim_artifact(state, c, piece) {
                return;
            }
        }
        Ok(None) => {}
        Err(reason) => {
            state
                .battle
                .push(state.clock.ticks(), Kind::LimitBreakEvent(reason));
            return;
        }
    }
    let completed = move_on(state, chain, "Your quest moves on as you arrive (F4).");
    // An Abyssea area's quest pays its key item by how many are done.
    let reward = completed
        .then(|| super::abyssea_actions::zone_quest_reward(state, chain))
        .flatten();
    if let Some(event) = step.event {
        let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
        let mut params = step.params;
        if let Some(key) = reward {
            params[0] = i32::from(key);
        }
        let params = (params != [0; 8]).then_some(params);
        state.maw_event = Some((zone, event, serial, params));
    }
    carry(state, 0, step.carry);
}

/// A defeated monster: a weapon-skill quest's monster yields the Annals of
/// Truth.
pub(super) fn defeated(state: &mut State, id: u32) {
    if id == TIGER && state.old_tiger.called.is_some() {
        // Killed, not dead of age: no fang.
        state.old_tiger = OldTiger {
            called: None,
            wait: state.clock.ticks() + TIGER_WAIT,
        };
        state.battle.push(
            state.clock.ticks(),
            Kind::LimitBreakEvent(
                "The tiger did not die of age: its fang is worthless. Another may come in a while.",
            ),
        );
        return;
    }
    if let Some(chain) = state.quest_log.chain_hunts(id) {
        let step = &chain.steps[state.quest_log.steps_done(chain)];
        match &step.call {
            None => {
                carry(state, 0, step.carry);
                move_on(state, chain, "A quest moves on with this victory (F4).");
            }
            Some(call) if state.quest_log.call_fell(chain, call, id) => {
                if call.again {
                    state.battle.push(
                        state.clock.ticks(),
                        Kind::LimitBreakEvent(
                            "All you called have fallen. Examine the same spot again (F4).",
                        ),
                    );
                } else {
                    move_on_by(
                        state,
                        chain,
                        call.steps,
                        "A quest moves on with this victory (F4).",
                    );
                }
            }
            Some(_) => {}
        }
    }
    // A step that is the defeat of a monster of a kind (by its name).
    let named = state.area.as_ref().and_then(|a| {
        a.actor(id)
            .map(|actor| (a.binding().area_ordinal, actor.name.clone()))
    });
    if let Some((zone, name)) = named {
        for chain in state.quest_log.chain_fells(zone, &name) {
            move_on(state, chain, "A quest moves on with this victory (F4).");
        }
    }
    // A step that is a count of defeats.
    for chain in state.quest_log.count_defeat() {
        move_on(
            state,
            chain,
            "You have defeated enough for your quest (F4).",
        );
    }
    if state.quest_log.take_annals(id).is_some() {
        state.battle.push(
            state.clock.ticks(),
            Kind::LimitBreakEvent(
                "Key item obtained: Annals of Truth. Return to the quest's giver.",
            ),
        );
    }
}

impl super::Authority {
    /// A quest's or mission's monster that is wanted here and not standing
    /// comes up (after an arrival, a restore, or the one before it fell):
    /// looked at once a second.
    pub(super) fn settle_hunts(&mut self) {
        let state = self.state.as_mut();
        if state.clock.ticks() % 60 != 0 || state.conversation.is_open() {
            return;
        }
        super::wotg_actions::gather_memories(state);
        let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
            return;
        };
        let tiger = tiger_up(state);
        let missing = crate::quest_spawns::zone_spawns(zone).any(|s| {
            (state.quest_log.chain_hunts(s.id).is_some() && (s.id != TIGER || tiger)
                || matches!(s.caller, crate::quest_spawns::Caller::Mission(_))
                    && super::crystal_war_actions::quest_spawn_up(state, s.id)
                || state.wotg.epilogue_foe_up(s.id)
                || (s.id == crate::soa::chapter_four::ADUMBRATION
                    && state.soa.gates_battle_wanted()))
                && !state.quest_spawn_present(s.id)
        });
        if missing {
            // A spot without an owned floor brings nobody up; a later look
            // tries again.
            let _ = self.summon_quest_spawns();
        }
    }
}

/// A defeated monster's rolls: an accepted quest's own item goes to the
/// pouch.
pub(super) fn drops(state: &mut State, rolls: &[crate::field_drops::Roll], seed: u64) {
    for item in crate::field_drops::chosen(rolls, state.session_rules, seed) {
        if state.quest_log.wants(item) && state.quest_log.collect(item) {
            state.battle.push(
                state.clock.ticks(),
                Kind::LimitBreakEvent("You find an item for a quest (F4 lists it)."),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authority::Authority;
    use crate::collision::CollisionWorld;
    use glam::{Vec2, Vec3};

    fn host(zone: u16) -> Authority {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap()
            .scene;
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
                Vec3::new(0., 0., 1.5),
            )
            .unwrap(),
        );
        Authority::new_area(
            CollisionWorld::new([
                [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
                [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
            ]),
            Vec2::new(0., 1.5),
            scene,
            area,
        )
        .unwrap()
    }
    fn resident(zone: u16, name: &str) -> u32 {
        crate::lsb_npcs::rows()
            .iter()
            .find(|r| r.zone == zone && r.name == name)
            .unwrap()
            .id
    }

    /// The defeat step `chain` stands at, by its object where it has one.
    fn beat(state: &mut State, chain: &ql::Chain) {
        let step = &chain.steps[state.quest_log.steps_done(chain)];
        let Some(call) = &step.call else {
            return defeated(state, step.monster.unwrap());
        };
        for (item, count) in &call.trade {
            assert!(state.craft_give(*item, *count));
        }
        assert!(call_talk(state, step.zone, &call.target, 1));
        for foe in &call.foes {
            assert!(state.quest_log.chain_hunts(*foe).is_some());
            defeated(state, *foe);
        }
        if call.again {
            assert!(call_talk(state, step.zone, &call.target, 1));
        }
    }
    /// `chain` begun and moved on to the step before `step`.
    fn at_step(h: &mut Authority, log: u8, id: u16, step: usize) -> &'static ql::Chain {
        let chain = ql::chain(log, id).unwrap();
        for _ in 0..step {
            assert!(!h.state.quest_log.advance(chain));
        }
        assert_eq!(h.state.quest_log.steps_done(chain), step);
        chain
    }
    fn task(h: &Authority, chain: &ql::Chain) -> String {
        ql::pages(&h.state.quest_log, |_| 0)
            .into_iter()
            .find(|p| p.key == Some((chain.log, chain.id)))
            .unwrap()
            .body
    }

    /// Ayame and Kaede (Bastok 60): the ??? of Korroloka Tunnel calls three
    /// leeches; the coral is there once they are beaten.
    #[test]
    fn a_quest_spot_calls_its_monsters_and_is_examined_again() {
        let mut h = host(173);
        let chain = at_step(&mut h, 1, 60, 3);
        let spot = ql::points()
            .iter()
            .find(|p| p.zone == 173 && p.name == "qm2")
            .unwrap();
        assert_eq!(spot.shown, "???");
        let leeches = [17486187, 17486188, 17486189];
        let wanted = |h: &Authority| leeches.map(|l| h.state.quest_log.chain_hunts(l).is_some());
        // Not there until called: the guide says where.
        assert_eq!(wanted(&h), [false; 3]);
        assert!(
            task(&h, chain).contains(
                "examine the ??? in Korroloka Tunnel (map 5, K/L-8), which calls Korroloka Leech x3"
            ),
            "{}",
            task(&h, chain)
        );
        assert!(talk(&mut h.state, spot.id));
        assert_eq!(wanted(&h), [true; 3]);
        assert!(matches!(
            h.state.resident_talk.unwrap().show,
            Show::Text { .. }
        ));
        // Again while they stand: nothing more.
        assert!(talk(&mut h.state, spot.id));
        // In any order.
        defeated(&mut h.state, leeches[1]);
        assert_eq!(wanted(&h), [true, false, true]);
        assert!(task(&h, chain).contains("defeat Korroloka Leech x2"));
        // Leaving ends the call.
        arrive(&mut h.state);
        assert_eq!(wanted(&h), [false; 3]);
        assert!(talk(&mut h.state, spot.id));
        for l in leeches {
            defeated(&mut h.state, l);
        }
        assert_eq!(h.state.quest_log.steps_done(chain), 3);
        assert_eq!(wanted(&h), [false; 3]);
        assert!(task(&h, chain).contains("again"));
        // The victory is kept over a journey and a save.
        arrive(&mut h.state);
        h.state.quest_log = ql::Ledger::decode(&h.state.quest_log.encode()).unwrap();
        assert!(talk(&mut h.state, spot.id));
        assert_eq!(h.state.quest_log.steps_done(chain), 4);
    }

    /// Several defeat steps of one call are done together, also from the
    /// middle of them (an older build's save); an item is asked for once.
    #[test]
    fn a_call_of_several_steps_and_one_with_an_item() {
        let first = ql::chain(1, 56)
            .unwrap()
            .steps
            .iter()
            .position(|s| s.monster.is_some())
            .unwrap();
        for done in 0..3 {
            let mut h = host(173);
            let chain = at_step(&mut h, 1, 56, first + done);
            assert!(call_talk(&mut h.state, 127, "qm talekeeper", 1));
            for foe in (17297446..=17297448).rev().take(3 - done) {
                assert_eq!(h.state.quest_log.steps_done(chain), first + done);
                defeated(&mut h.state, foe);
            }
            assert_eq!(h.state.quest_log.steps_done(chain), first + 3);
        }
        let step = |log, id| {
            ql::chain(log, id)
                .unwrap()
                .steps
                .iter()
                .position(|s| s.call.as_ref().is_some_and(|c| !c.trade.is_empty()))
                .unwrap()
        };
        for (log, id, zone, name, item, left) in [
            (1, 51, 196, "qm4", 605, 1),
            (3, 64, 195, "Sarcophagus", 4154, 0),
        ] {
            let mut h = host(173);
            let chain = at_step(&mut h, log, id, step(log, id));
            let up = |h: &Authority| {
                h.state
                    .quest_log
                    .calls()
                    .any(|(c, _, call)| c == chain && call.called(h.state.quest_log.count(c)))
            };
            assert!(call_talk(&mut h.state, zone, name, 1));
            assert!(!up(&h));
            assert!(h.state.craft_give(item, 1));
            assert!(call_talk(&mut h.state, zone, name, 1));
            assert!(up(&h));
            assert_eq!(h.state.craft_held(item), left);
            // Called again after leaving, without another.
            h.state.quest_log.end_calls();
            assert!(!up(&h));
            h.state.fish_take(item, left);
            assert!(call_talk(&mut h.state, zone, name, 1));
            assert!(up(&h));
        }
    }

    /// Every object that calls monsters is a point of its zone, every
    /// monster has a place to stand, and every defeat step either has such a
    /// call, follows a step at an object of the zone, or is one of those
    /// known to be called otherwise (docs/STATUS.md).
    #[test]
    fn every_called_monster_has_its_object() {
        let mut free = Vec::new();
        for c in ql::chains() {
            for (n, s) in c.steps.iter().enumerate() {
                let Some(monster) = s.monster else { continue };
                let Some(call) = &s.call else {
                    let before = c.steps[..n].iter().rev().find(|b| b.monster.is_none());
                    let object = before.is_some_and(|b| b.zone == s.zone && !b.arrive);
                    if !object && !free.contains(&(c.log, c.id)) {
                        free.push((c.log, c.id));
                    }
                    continue;
                };
                assert_eq!(call.foes[0], monster);
                let known = ql::points()
                    .iter()
                    .any(|p| p.zone == s.zone && p.name == call.target);
                assert!(known, "{}: {}", c.name, call.target);
                for foe in &call.foes {
                    let spawn = crate::quest_spawns::spawn(*foe).unwrap();
                    assert_eq!(spawn.zone, s.zone, "{}", c.name);
                    assert_eq!(
                        spawn.caller,
                        crate::quest_spawns::Caller::Quest(c.log, c.id)
                    );
                }
            }
        }
        assert_eq!(free, FREE);
    }
    /// The quests with a monster nothing calls: those of battlefields and the
    /// avatars' trials, fought outside them, and the four that are called by
    /// walking in (The Fanged One, The Crimson Trial, Peace for the Spirit,
    /// Transformations) or by the story (Face of the Future).
    #[rustfmt::skip]
    const FREE: [(u8, u16); 25] = [
        (2, 31), (0, 93), (0, 84), (0, 86), (5, 142), (6, 22), (6, 23), (6, 29), (2, 81),
        (2, 82), (2, 83), (1, 61), (1, 72), (5, 194), (5, 197), (4, 27), (4, 28), (0, 59),
        (0, 107), (5, 12), (5, 15), (5, 133), (5, 148), (2, 9), (7, 61),
    ];

    /// The Quadav's Curse (Bastok 4): Corann of Port Bastok takes a Quadav
    /// backplate for a bronze subligar and Bastok fame.
    #[test]
    fn talking_begins_a_quest_and_talking_with_its_item_completes_it() {
        let mut h = host(236);
        let corann = resident(236, "Corann");
        let q = ql::quest(1, 4).unwrap();
        assert!(talk(&mut h.state, corann));
        assert_eq!(h.state.quest_log.status(1, 4), ql::Status::Accepted);
        assert!(matches!(
            h.state.resident_talk.unwrap().show,
            Show::Event { event: 80, .. }
        ));
        assert!(matches!(
            h.state.battle.entries().back().unwrap().kind,
            Kind::QuestAccepted(c) if c == q.code()
        ));
        // Without the backplate nothing completes; the resident speaks.
        assert!(!talk(&mut h.state, corann));
        assert_eq!(h.state.quest_log.status(1, 4), ql::Status::Accepted);
        assert!(h.state.craft_give(596, 1));
        assert!(talk(&mut h.state, corann));
        assert_eq!(h.state.quest_log.status(1, 4), ql::Status::Completed);
        assert_eq!((h.state.craft_held(596), h.state.craft_held(12832)), (0, 1));
        assert_eq!(h.state.quest_log.fame_points(1), 120);
        let cue = h.state.resident_talk.unwrap();
        assert!(matches!(cue.show, Show::Event { event: 81, .. }));
        assert_eq!(cue.serial, 2);
        let line = h.state.battle.entries().back().unwrap().kind.line();
        assert_eq!(line, "The Quadavs Curse complete.");
        // Done once: nothing more begins or completes.
        assert!(h.state.craft_give(596, 1));
        assert!(!talk(&mut h.state, corann));
        assert_eq!(h.state.craft_held(596), 1);
        // A resident of another zone, or no resident, is not a quest's.
        assert!(!talk(&mut h.state, resident(234, "Detzo")));
        assert!(!talk(&mut h.state, 7));
    }

    /// Buckets of Gold (Bastok 41): five Rusty Buckets come from the
    /// fishing creel, which is the only place the engine keeps a fish
    /// (re878). The trade is met and spent there.
    #[test]
    fn a_trade_may_be_met_from_the_fishing_creel() {
        let mut h = host(235);
        let foss = resident(235, "Foss");
        assert!(talk(&mut h.state, foss));
        assert_eq!(h.state.quest_log.status(1, 41), ql::Status::Accepted);
        // Four are not five: the resident speaks instead of completing.
        assert!(h.state.fishing.creel.add(90, 4));
        assert!(!talk(&mut h.state, foss));
        assert_eq!(h.state.quest_log.status(1, 41), ql::Status::Accepted);
        assert!(h.state.fishing.creel.add(90, 1));
        assert!(talk(&mut h.state, foss));
        assert_eq!(h.state.quest_log.status(1, 41), ql::Status::Completed);
        assert_eq!(h.state.fishing.creel.count(90), 0, "the trade took them");
        assert!(h.state.titles.has(83), "Bucket Fisher");
    }

    /// Brygid the Stylist (Bastok 44): the completing scene plays only while
    /// a Robe and a Bronze Subligar are worn (the `worn` row, ENGINE-AUTHORED
    /// as "equipped" rather than LandSandBoat's body and leg slots).
    #[test]
    fn a_step_may_ask_for_an_item_to_be_worn() {
        use crate::inventory::Item;
        use crate::loadout::Slot;
        let mut h = host(235);
        let brygid = resident(235, "Brygid");
        assert!(talk(&mut h.state, brygid));
        assert_eq!(h.state.quest_log.status(1, 44), ql::Status::Accepted);
        // In his own clothes the resident only speaks.
        assert!(!talk(&mut h.state, brygid));
        assert_eq!(h.state.quest_log.status(1, 44), ql::Status::Accepted);
        // The loadout needs a campaign career (`Bag::expand`) and the two
        // pieces are level 3.
        let mut career = crate::jobs::Career::start_campaign(
            crate::jobs::Job::RedMage,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        career.award(400, rules).unwrap();
        assert!(h
            .state
            .inventory
            .enable_loadout(career, crate::journey::Journey::Available)
            .unwrap());
        assert!(h.state.inventory.add(Item::Robe, 1));
        assert!(h.state.inventory.add(Item::BronzeSubligar, 1));
        assert!(h
            .state
            .inventory
            .equip_slot(Slot::Body, Some(Item::Robe), career));
        // One of the two is not enough.
        assert!(!talk(&mut h.state, brygid));
        assert!(h
            .state
            .inventory
            .equip_slot(Slot::Legs, Some(Item::BronzeSubligar), career));
        assert!(talk(&mut h.state, brygid));
        assert_eq!(h.state.quest_log.status(1, 44), ql::Status::Completed);
        assert_eq!(h.state.craft_held(12720), 1, "the Gloves");
        assert!(h.state.titles.has(103), "Brygid Approved");
    }

    /// Old Wounds (San d'Oria 102): Curilla hands out the guide and the
    /// map, Girtablulu of the Quicksand Caves holds the Annals of Truth, and
    /// bringing them back teaches Savage Blade.
    #[test]
    fn a_weapon_skill_quest_runs_from_its_resident_to_its_monster_and_back() {
        use crate::weapon_skills::Id;
        let q = ql::weapon_skill_quest(0, 102).unwrap();
        assert_eq!((q.name.as_str(), q.weapon_skill), ("Old Wounds", 42));
        let girtablulu = crate::quest_spawns::spawn(q.monster).unwrap();
        assert_eq!(
            (girtablulu.zone, girtablulu.name.as_str()),
            (208, "Girtablulu")
        );
        assert_eq!(
            girtablulu.caller,
            crate::quest_spawns::Caller::Quest(0, 102)
        );
        let mut h = host(233);
        let curilla = resident(233, "Curilla");
        // A new character lacks the level and the skill.
        assert!(weapon_skill_blocker(&h.state, Id::SavageBlade).is_some());
        assert!(!talk(&mut h.state, curilla));
        // The ledger's own steps.
        let l = &mut h.state.quest_log;
        assert!(!l.hunts(0, 102));
        assert!(l.begin_weapon_skill(q));
        assert!(l.hunts(0, 102) && l.has_key(ql::WEAPON_TRAINING_GUIDE));
        // Another weapon-skill quest waits while the guide is held.
        assert!(!l.begin_weapon_skill(ql::weapon_skill_quest(1, 68).unwrap()));
        assert!(l.take_annals(7).is_none());
        defeated(&mut h.state, q.monster);
        let l = &mut h.state.quest_log;
        assert!(l.has_key(ql::ANNALS_OF_TRUTH) && !l.hunts(0, 102));
        assert!(l.weapon_skill_ready(q));
        // Curilla completes it: Savage Blade's station row is learned.
        assert!(talk(&mut h.state, curilla));
        assert_eq!(h.state.quest_log.status(0, 102), ql::Status::Completed);
        assert_eq!(h.state.quest_log.keys().count(), 0);
        assert_eq!(h.state.quest_log.fame_points(0), 30);
        assert!(h.state.weapon_skill_unlocks.learned(Id::QuestedSword));
        assert!(matches!(
            h.state.resident_talk.unwrap().show,
            Show::Event { event: 48, .. }
        ));
        assert!(!talk(&mut h.state, curilla), "done");
        // Every weapon-skill quest names a resident, a weapon skill with a
        // station step and a monster of the quest-spawn table.
        for q in ql::weapon_skill_quests() {
            assert!(
                crate::lsb_npcs::rows()
                    .iter()
                    .any(|r| r.zone == q.zone && r.name == q.npc),
                "{}",
                q.name
            );
            let id = crate::retail_weapon_skills::from_id(q.weapon_skill).unwrap();
            assert!(crate::retail_weapon_skills::quest(id).is_some());
            let s = crate::quest_spawns::spawn(q.monster).unwrap();
            assert_eq!(s.caller, crate::quest_spawns::Caller::Quest(q.log, q.id));
            assert_eq!(ql::name_by_code(q.code()), Some(q.name.as_str()));
        }
        assert_eq!(ql::weapon_skill_quests().len(), 14);
    }

    /// Chocobo's Wounds, Save My Son and Path of the Beastmaster (Jeuno 4,
    /// 5 and 19): steps at residents, at a door and at flowers by night.
    #[test]
    fn a_quest_of_several_steps_runs_through_its_residents_and_points() {
        let wounds = ql::chain(3, 4).unwrap();
        let son = ql::chain(3, 5).unwrap();
        let path = ql::chain(3, 19).unwrap();
        assert_eq!(
            (wounds.steps.len(), son.steps.len(), path.steps.len()),
            (7, 3, 1)
        );
        // Every step names a resident or a point of its zone, and so does
        // every visit of a round.
        let stands = |zone: u16, name: &str| {
            crate::lsb_npcs::rows()
                .iter()
                .any(|r| r.zone == zone && r.name == name)
                || ql::points()
                    .iter()
                    .any(|p| p.zone == zone && p.name == name)
        };
        for c in ql::chains() {
            for s in c.steps.iter().filter(|s| {
                s.monster.is_none() && !s.fell && !s.arrive && s.kills == 0 && s.rainbow.is_empty()
            }) {
                assert!(
                    !s.visits.is_empty() || stands(s.zone, &s.target),
                    "{} {}",
                    c.name,
                    s.target
                );
                for v in &s.visits {
                    assert!(stands(v.zone, &v.name), "{} {}", c.name, v.name);
                }
            }
        }
        // Every quest a small one waits for is carried.
        for q in ql::table() {
            for (log, id) in &q.begun {
                assert!(ql::chain(*log, *id).is_some(), "{}", q.name);
            }
        }
        let mut h = host(244);
        let brutus = resident(244, "Brutus");
        let chocobo = resident(244, "Chocobo");
        // Level 1: Brutus has nothing to begin.
        assert!(!talk(&mut h.state, brutus));
        // The ledger's own steps (the level is the caller's).
        let l = &mut h.state.quest_log;
        assert!(l.next_step(son, 75).is_none(), "needs Chocobo's Wounds");
        assert_eq!(l.next_step(wounds, 20).unwrap().target, "Brutus");
        assert!(l.next_step(wounds, 19).is_none());
        assert!(!l.advance(wounds));
        assert_eq!(
            (l.status(3, 4), l.steps_done(wounds)),
            (ql::Status::Accepted, 1)
        );
        // The chocobo takes one grass per feeding.
        assert!(!talk(&mut h.state, chocobo), "no grass");
        for fed in 0..6 {
            assert!(h.state.craft_give(534, 1));
            assert!(talk(&mut h.state, chocobo), "feeding {fed}");
            assert_eq!(h.state.craft_held(534), 0);
        }
        assert_eq!(h.state.quest_log.status(3, 4), ql::Status::Completed);
        assert!(h.state.quest_log.has_key(138) && h.state.titles.has(145));
        assert_eq!(h.state.quest_log.fame_points(3), 30);
        // The last feeding plays no event (its own does not end in the
        // engine's event player): the cue is still the fifth feeding's.
        assert!(matches!(
            h.state.resident_talk.unwrap().show,
            Show::Event { event: 60, .. }
        ));
        h.state.quest_log.validate().unwrap();
        let bytes = h.state.quest_log.encode();
        assert_eq!(ql::Ledger::decode(&bytes).unwrap(), h.state.quest_log);
        // Save My Son: the door, the flowers by night, the door.
        let l = &mut h.state.quest_log;
        assert_eq!(l.next_step(son, 30).unwrap().target, " 6t2");
        assert!(!l.advance(son));
        let flowers = l.next_step(son, 30).unwrap();
        assert!(flowers.night && flowers.zone == 126);
        assert!(ql::night(22 * 60) && ql::night(60) && !ql::night(12 * 60));
        let mid = l.encode();
        assert_eq!(ql::Ledger::decode(&mid).unwrap().steps_done(son), 1);
        assert!(!l.advance(son));
        assert!(l.advance(son));
        assert_eq!(l.status(3, 5), ql::Status::Completed);
        // Path of the Beastmaster: one talk.
        assert!(l.next_step(path, 29).is_none());
        assert!(l.advance(path));
        assert!(l.has_key(1746));
        l.validate().unwrap();
        // The points are examined in their own zones.
        assert_eq!(
            ql::point(245, 0x010f_5068).unwrap().shown,
            "Door:Merchant's House"
        );
        assert_eq!(ql::point(126, 0x0107_e185).unwrap().name, "Nightflowers");
        // An older build's record (no step progress) still reads.
        assert_eq!(
            ql::Ledger::decode(&l.encode_as(1)).unwrap().status(3, 19),
            ql::Status::Completed
        );
    }

    /// The Fanged One (Windurst 31): Perih Vashai, the old tiger of
    /// Sauromugue Champaign, Perih Vashai.
    #[test]
    fn a_defeat_is_a_step_of_a_quest() {
        use crate::quest_spawns::Caller;
        let fanged = ql::chain(2, 31).unwrap();
        let tiger = fanged.steps[1].monster.unwrap();
        let spawn = crate::quest_spawns::spawn(tiger).unwrap();
        assert_eq!((spawn.zone, spawn.name.as_str()), (120, "Old Sabertooth"));
        assert_eq!(spawn.caller, Caller::Quest(2, 31));
        // Every hunt names a monster of its own quest and zone.
        for c in ql::chains() {
            for s in c.steps.iter().filter(|s| s.monster.is_some() && !s.fell) {
                // The Guardian Treant already stands in its area.
                let Some(m) = crate::quest_spawns::spawn(s.monster.unwrap()) else {
                    // ... and the Nepionic Soulflayer in its Alzadaal Undersea
                    // Ruins.
                    assert!(matches!(s.monster, Some(0x0107_9006 | 0x0104_8001)));
                    continue;
                };
                assert_eq!((m.zone, m.caller), (s.zone, Caller::Quest(c.log, c.id)));
                assert_eq!(m.name, s.target);
            }
        }
        let mut h = host(241);
        let perih = resident(241, "Perih Vashai");
        let l = &mut h.state.quest_log;
        assert!(l.chain_hunts(tiger).is_none(), "not begun");
        assert!(!l.advance(fanged));
        assert_eq!(l.chain_hunts(tiger), Some(fanged));
        // While the tiger lives Perih Vashai only says her word again.
        let event = |s: &State| match s.resident_talk.unwrap().show {
            Show::Event { event, .. } => event,
            _ => 0,
        };
        assert!(talk(&mut h.state, perih));
        assert_eq!(event(&h.state), 352);
        let steps = |h: &Authority| h.state.quest_log.steps_done(fanged);
        // The bones call the tiger; one that is fought leaves no fang, and
        // the next waits.
        assert_eq!(tiger, TIGER);
        assert!(ql::point(120, 0x0107_81e7).is_some_and(|p| p.name == TIGER_BONES.1));
        let now = h.state.clock.ticks();
        assert!(tiger_bones(&mut h.state, 0x0107_81e7) && tiger_up(&h.state));
        defeated(&mut h.state, 7);
        defeated(&mut h.state, tiger);
        assert!(!tiger_up(&h.state) && steps(&h) == 1);
        tiger_bones(&mut h.state, 0x0107_81e7);
        assert!(!tiger_up(&h.state));
        // One left alone dies of age.
        h.state.old_tiger = OldTiger {
            called: Some(now),
            wait: 0,
        };
        tick_tiger(&mut h.state);
        assert!(tiger_up(&h.state) && steps(&h) == 1);
        h.state.clock = crate::clock::WorldClock::decode(now + TIGER_LIFE).unwrap();
        tick_tiger(&mut h.state);
        assert!(!tiger_up(&h.state) && steps(&h) == 2);
        // Its fang lies at the bones; Perih Vashai waits for it.
        assert!(talk(&mut h.state, perih));
        assert_eq!((event(&h.state), steps(&h)), (352, 2));
        assert!(chain_talk(&mut h.state, 120, TIGER_BONES.1, 0x0107_81e7));
        assert!(talk(&mut h.state, perih));
        assert_eq!(event(&h.state), 357);
        // The necklace is hers too, for a quest an older build ended also.
        let done = crate::authority::titles_done(&h.state);
        assert!(
            crate::item_awards::owed(&done, crate::item_awards::Claimed::default())
                .any(|a| a.items == [crate::inventory::Item::RangersNecklace])
        );
        assert_eq!(h.state.quest_log.status(2, 31), ql::Status::Completed);
        assert!(h.state.quest_log.has_key(1748) && h.state.titles.has(211));
        assert_eq!(h.state.quest_log.fame_points(2), 20);
    }

    /// The Crimson Trial (San d'Oria 84): Sharzalion, Purpleflash Brukdok of
    /// Davoi, the Storage Hole, Sharzalion. The Orc comes up by himself while
    /// his defeat is the next step, as often as Davoi is entered, and leaves
    /// with a departure.
    #[test]
    fn the_crimson_trials_orc_stands_in_davoi_while_wanted() {
        const ORC: u32 = 0x0109_51c1;
        let look = |h: &mut Authority| {
            while !h.state.clock.ticks().is_multiple_of(60) {
                h.state.clock.tick();
            }
            h.settle_hunts();
        };
        let chain = ql::chain(0, 84).unwrap();
        let steps = |h: &Authority| h.state.quest_log.steps_done(chain);
        // Nobody before the quest.
        let begun = moved(230, None);
        let mut davoi = moved(149, Some(&begun.state));
        look(&mut davoi);
        assert!(!davoi.state.quest_spawn_present(ORC));
        let mut town = moved(230, Some(&davoi.state));
        let sharzalion = resident(230, "Sharzalion");
        assert!(talk(&mut town.state, sharzalion));
        assert_eq!(town.state.quest_log.status(0, 84), ql::Status::Accepted);
        assert!(matches!(
            town.state.resident_talk.unwrap().show,
            Show::Event { event: 70, .. }
        ));
        assert_eq!(steps(&town), 1);
        assert!(task(&town, chain).contains("Purpleflash Brukdok"));
        // Davoi again and again: he is up each time, and the guide and the
        // map name him.
        for _ in 0..2 {
            davoi = moved(149, Some(&town.state));
            look(&mut davoi);
            assert!(davoi.state.quest_spawn_present(ORC));
            assert!(davoi.state.npc_visible(ORC));
            let orc = davoi.state.area.as_ref().unwrap().actor(ORC).unwrap();
            assert_eq!(orc.name, "Purpleflash Brukdok");
            assert!(orc.home.distance(Vec3::new(-135.469, 0., -184.703)) < 0.1);
            // LandSandBoat's spot is in F-9 by the map's own grid, 25 yalms
            // east of the E-9 that players' guides give; he roams 45.
            let square = |x: f32| {
                let at = Vec3::new(x, orc.home.y, orc.home.z);
                crate::map_grid::grid(149, at).and_then(|g| g.square(at))
            };
            assert_eq!(square(orc.home.x).as_deref(), Some("F-9"));
            assert_eq!(square(orc.home.x - 26.).as_deref(), Some("E-9"));
            let hint = crate::quest_guide::open(&davoi.state)
                .into_iter()
                .find(|h| h.zones == [149])
                .unwrap();
            assert_eq!(hint.who, crate::quest_guide::Who::Id(ORC));
            davoi.dismiss_quest_spawns().unwrap();
            assert!(!davoi.state.quest_spawn_present(ORC));
        }
        look(&mut davoi);
        assert_eq!(
            crate::enemies::builtin().unwrap().actor(ORC).unwrap().level,
            45
        );
        // He yields the storage key, once, and is gone.
        defeated(&mut davoi.state, ORC);
        assert_eq!(steps(&davoi), 2);
        assert_eq!(held(&davoi.state, 1103), 1);
        assert!(!davoi.state.npc_visible(ORC));
        look(&mut davoi);
        assert!(!davoi.state.npc_visible(ORC));
        // The Storage Hole takes it; Sharzalion ends the quest.
        let hole = ql::points()
            .iter()
            .find(|p| p.zone == 149 && p.name == "Storage Hole")
            .unwrap();
        assert!(talk(&mut davoi.state, hole.id));
        assert_eq!((steps(&davoi), held(&davoi.state, 1103)), (3, 0));
        let mut town = moved(230, Some(&davoi.state));
        // The weapon needs the bag a played character has.
        let mut bag = crate::inventory::Bag::default();
        bag.enable_loadout(town.state.career, crate::journey::Journey::Available)
            .unwrap();
        town.state.inventory = bag;
        assert!(talk(&mut town.state, sharzalion));
        use crate::artifact_chains::{Chain, Piece};
        assert!(town.state.artifacts.claimed(Chain::RedMage, Piece::Weapon));
        assert!(matches!(
            town.state.resident_talk.unwrap().show,
            Show::Event { event: 75, .. }
        ));
        assert_eq!(town.state.quest_log.status(0, 84), ql::Status::Completed);
    }

    /// The quests of 0.142.0-rc21 (log, id): each is walked from its first
    /// step to its reward, every resident and point found by its own name,
    /// every trade in the bag, creel or pouch.
    const RC21: [(u8, u16); 43] = [
        (6, 3),
        (6, 31),
        (6, 65),
        (2, 17),
        (2, 38),
        (0, 105),
        (4, 65),
        (4, 79),
        (0, 113),
        (1, 84),
        (2, 94),
        (3, 90),
        (0, 109),
        (1, 2),
        (1, 3),
        (1, 82),
        (1, 78),
        (3, 69),
        (3, 71),
        (3, 93),
        (3, 94),
        (3, 123),
        (3, 124),
        (3, 31),
        (3, 32),
        (4, 68),
        (4, 78),
        (5, 135),
        (5, 160),
        (5, 161),
        (5, 162),
        (6, 9),
        (6, 20),
        (6, 63),
        (8, 2),
        (8, 9),
        (8, 3),
        (3, 10),
        (3, 13),
        (3, 67),
        (4, 71),
        (5, 10),
        (5, 201),
    ];

    /// A host in `zone` of a level 75 character with every fame, carrying
    /// `from`'s ledger, bag and purse on.
    fn moved(zone: u16, from: Option<&State>) -> Authority {
        let mut h = host(zone);
        match from {
            None => {
                h.state.career = career(crate::jobs::Job::RedMage, 75);
                for area in 0..ql::AREAS as u8 {
                    for _ in 0..3 {
                        h.state.quest_log.add_fame(area, 1000);
                    }
                }
                assert!(h.state.wallet.credit(50_000));
            }
            Some(old) => {
                h.state.career = old.career;
                h.state.quest_log = old.quest_log;
                h.state.inventory = old.inventory;
                h.state.crafts = old.crafts;
                h.state.fishing = old.fishing;
                h.state.wallet = old.wallet;
                h.state.titles = old.titles;
                h.state.abyssea = old.abyssea;
                h.state.soa = old.soa;
                h.state.key_items = old.key_items;
                h.state.wotg = old.wotg;
            }
        }
        h
    }

    /// The people of the old Crystal War quests: a step of the quest table
    /// that waits for one of them comes before his idle line.
    #[test]
    fn a_waiting_war_quest_is_answered_before_the_idle_line() {
        use crate::wotg as w;
        for (zone, name, mission, quest, event) in [
            (80, "Mainchelite", 41, 69, 171),
            (87, "Adelbrecht", 41, 70, 359),
            (87, "Gentle Tiger", 38, 58, 211),
        ] {
            let mut h = host(zone);
            h.state.career = career(crate::jobs::Job::RedMage, 75);
            h.state
                .key_items
                .grant(crate::key_items::KeyItem::PureWhiteFeather);
            // The Truth Lies Hid also waits for another war quest.
            let before = ql::chains()
                .iter()
                .find(|c| (c.log, c.id) == (7, quest))
                .and_then(|c| c.wings?.1);
            h.state.wotg = w::Progress::epilogue_seed(mission - 1, 0, before);
            let id = resident(zone, name);
            h.state.npcs.retain(|n| n.id != id);
            h.state.npcs.push(super::super::Npc {
                id,
                name: name.to_owned(),
                position: Vec3::new(1., 0., 0.),
                pages: vec![String::new()],
            });
            h.state.player.position = Vec3::ZERO;
            let asked = |h: &Authority| {
                ql::chains()
                    .iter()
                    .find(|c| (c.log, c.id) == (7, quest))
                    .and_then(|c| h.state.quest_log.next_step(c, 75))
                    .is_some_and(|s| !s.arrive && s.target == name)
            };
            // The quest's scene on arriving comes first, where it has one.
            arrive(&mut h.state);
            arrive(&mut h.state);
            assert!(asked(&h), "{name}");
            let sequence = h.next_sequence();
            assert!(h
                .request(super::super::Request {
                    sequence,
                    command: super::super::Command::Interact,
                })
                .unwrap());
            let shown = h.state.resident_talk.map(|c| c.show);
            assert!(
                matches!(shown, Some(Show::Event { event: e, .. }) if e == event),
                "{name}: {shown:?}"
            );
            // Then his own answers are back.
            assert!(!war_talk(&mut h.state, id), "{name}");
        }
    }

    /// The quests of Wings of the Goddess, of Adoulin and those that ask
    /// for a party, a choice or a great many items.
    const RC21_LATE: [(u8, u16); 26] = [
        (7, 60),
        (7, 61),
        (7, 58),
        (7, 59),
        (7, 64),
        (7, 68),
        (7, 70),
        (7, 69),
        (9, 54),
        (9, 55),
        (9, 76),
        (9, 84),
        (9, 78),
        (9, 91),
        (9, 79),
        (9, 93),
        (9, 96),
        (0, 63),
        (0, 64),
        (0, 65),
        (1, 45),
        (5, 195),
        (3, 70),
        (3, 91),
        (0, 75),
        (0, 76),
    ];

    fn target(zone: u16, name: &str) -> u32 {
        if name == "Cavernous Maw" {
            return crate::shadowreign::maw(zone).unwrap().id;
        }
        ql::points()
            .iter()
            .find(|p| p.zone == zone && p.name == name)
            .map_or_else(|| resident(zone, name), |p| p.id)
    }

    #[test]
    fn the_rc21_quests_run_from_the_first_step_to_the_reward() {
        let walk = |(log, id): (u8, u16)| {
            let chain = ql::chain(log, id).unwrap_or_else(|| panic!("{log}:{id}"));
            let mut h = moved(230, None);
            let tallied = chain.steps.iter().filter_map(|s| s.tally.as_ref());
            let reached = chain.reached.map(|(l, q, _)| (l, q));
            for (l, q) in chain
                .after
                .iter()
                .chain(&chain.begun)
                .chain(&reached)
                .chain(tallied.flat_map(|t| &t.1))
            {
                h.state.quest_log.mark(*l, *q, ql::Status::Completed);
            }
            // A resident offers one quest at a time: the others of this one's
            // residents are done.
            let mine = |zone: u16, name: &str| {
                chain
                    .steps
                    .iter()
                    .any(|s| (s.zone, s.target.as_str()) == (zone, name))
            };
            for c in ql::chains() {
                let other = (c.log, c.id) != (log, id) && chain.instead != Some((c.log, c.id));
                if other && c.steps.iter().any(|s| mine(s.zone, &s.target)) {
                    h.state.quest_log.mark(c.log, c.id, ql::Status::Completed);
                }
            }
            for q in ql::weapon_skill_quests() {
                if mine(q.zone, &q.npc) {
                    h.state.quest_log.mark(q.log, q.id, ql::Status::Completed);
                }
            }
            if let Some((mission, quest)) = chain.wings {
                h.state
                    .key_items
                    .grant(crate::key_items::KeyItem::PureWhiteFeather);
                let m = mission.max(crate::wotg::ADIEU_LILISETTE + 1) - 1;
                let seed = |q| crate::wotg::Progress::epilogue_seed(m, 0, q);
                h.state.wotg = seed(None);
                assert!(!wings_open(&h.state, chain) || quest.is_none());
                h.state.wotg = seed(quest);
                assert!(wings_open(&h.state, chain), "{}", chain.name);
            }
            if chain.steps.iter().any(|s| s.party.is_some()) {
                h.state.career = career(crate::jobs::Job::RedMage, 15);
            }
            let fame = h.state.quest_log;
            for (n, step) in chain.steps.iter().enumerate() {
                let here = format!("{} step {n}", chain.name);
                if step.monster.is_some() && h.state.quest_log.steps_done(chain) > n {
                    // Fell with the monster called beside it.
                    continue;
                }
                assert_eq!(h.state.quest_log.steps_done(chain), n, "{here}");
                for (item, count) in &step.trade {
                    let have = held(&h.state, *item);
                    for _ in have..*count {
                        if ql::pouch_item(*item) {
                            assert!(h.state.quest_log.collect(*item), "{here} {item}");
                        } else {
                            assert!(h.state.fish_give(*item, 1), "{here} {item}");
                        }
                    }
                }
                if step.party.is_some() {
                    // Alone, nothing happens.
                    h = moved(step.zone, Some(&h.state));
                    talk(&mut h.state, target(step.zone, &step.target));
                    assert_eq!(h.state.quest_log.steps_done(chain), n, "{here}");
                    let friend = crate::party::Member::SanDoriaHealer;
                    let mut c = career(crate::jobs::Job::RedMage, 15);
                    c.recruit_companion(friend).unwrap();
                    assert!(c.invite_companion(friend).unwrap());
                    h.state.career = c;
                    assert!(
                        talk(&mut h.state, target(step.zone, &step.target)),
                        "{here}"
                    );
                } else if !step.either.is_empty() || step.amass.is_some() {
                    h = moved(step.zone, Some(&h.state));
                    let actor = target(step.zone, &step.target);
                    let first = step.either.first();
                    let asked: Vec<(u16, u16)> = match (&step.amass, first) {
                        (Some(a), _) => vec![(a.items[0].0, 3)],
                        (_, Some(e)) => e.trade.iter().take(4).copied().collect(),
                        _ => unreachable!(),
                    };
                    // The Road to Aht Urhgan's first set is six items: its
                    // third fits the trade window's four slots.
                    let asked = match first {
                        Some(e) if e.trade.len() > 4 => step.either[2].trade.clone(),
                        _ => asked,
                    };
                    let mut offer = [(0u16, 0u8); 4];
                    for (slot, (i, c)) in offer.iter_mut().zip(&asked) {
                        assert!(h.state.fish_give(*i, *c), "{here} {i}");
                        *slot = (*i, *c as u8);
                    }
                    // Talking hands nothing over.
                    talk(&mut h.state, actor);
                    assert_eq!(h.state.quest_log.steps_done(chain), n, "{here}");
                    let gil = h.state.wallet.gil();
                    h.state.trade_offer = Some(offer);
                    if let Some(a) = &step.amass {
                        assert!(talk(&mut h.state, actor));
                        assert_eq!(h.state.quest_log.count(chain), 3);
                        assert_eq!(h.state.wallet.gil(), gil + 3 * a.items[0].1);
                        assert_eq!(h.state.quest_log.steps_done(chain), n, "{here}");
                        h.state.quest_log.count_more(chain, a.wanted - 4);
                        assert!(h.state.fish_give(asked[0].0, 1));
                        // The other brother's quest cannot begin now.
                        let (l, q) = chain.instead.unwrap();
                        let other = ql::chain(l, q).unwrap();
                        assert!(h.state.quest_log.next_step(other, 75).is_none());
                    }
                    assert!(talk(&mut h.state, actor), "{here}");
                    h.state.trade_offer = None;
                    for (i, _) in &asked {
                        assert_eq!(held(&h.state, *i), 0, "{here} {i}");
                    }
                    if let Some(gift) = first.and_then(|e| e.gift) {
                        assert_eq!(held(&h.state, gift), 1, "{here}");
                    }
                } else if !step.visits.is_empty() {
                    // In the reverse of the written order: any will do.
                    for v in step.visits.iter().rev() {
                        h = moved(v.zone, Some(&h.state));
                        let name = &v.name;
                        assert!(talk(&mut h.state, target(v.zone, name)), "{here} {name}");
                        assert!(v.event.is_none_or(|event| matches!(
                            h.state.resident_talk.unwrap().show,
                            Show::Event { event: e, .. } if e == event
                        )));
                    }
                } else if step.monster.is_some() {
                    beat(&mut h.state, chain);
                } else if step.fell || !step.worn.is_empty() {
                    // Another table's monster, and the gear of two quests.
                    h.state.quest_log.advance(chain);
                } else if step.arrive {
                    h = moved(step.zone, Some(&h.state));
                    arrive(&mut h.state);
                } else {
                    h = moved(step.zone, Some(&h.state));
                    if step.night {
                        while !ql::night(
                            (h.state.clock.ticks() / crate::clock::TICKS_PER_MINUTE % 1440) as u32,
                        ) {
                            h.state.clock.tick();
                        }
                    }
                    let actor = target(step.zone, &step.target);
                    if step.target == "Cavernous Maw" {
                        assert!(maw_talk(&mut h.state, actor), "{here}");
                    } else {
                        assert!(talk(&mut h.state, actor), "{here}");
                    }
                }
                if let Some(to) = step.carry {
                    let spot = crate::level99_areas::scene_spot(to).unwrap();
                    let same = h.state.area.as_ref().unwrap().binding().area_ordinal == spot.zone;
                    assert_eq!(
                        h.state.reentry.is_some_and(|r| r.at == spot),
                        same,
                        "{here}"
                    );
                    assert_eq!(
                        h.state.warp_request.is_some_and(|r| r.key.index == to),
                        !same,
                        "{here}"
                    );
                }
            }
            let l = &h.state.quest_log;
            assert_eq!(l.status(log, id), ql::Status::Completed, "{}", chain.name);
            assert!(
                chain.key_item.is_none_or(|k| l.has_key(k)),
                "{}",
                chain.name
            );
            assert!(
                chain.item.is_none_or(|i| held(&h.state, i) > 0),
                "{}",
                chain.name
            );
            assert!(
                chain.title.is_none_or(|t| h.state.titles.has(t)),
                "{}",
                chain.name
            );
            assert_eq!(h.state.abyssea.cruor(), chain.cruor, "{}", chain.name);
            assert_eq!(h.state.soa.bayld(), chain.bayld, "{}", chain.name);
            if let Some((area, _)) = chain.fame_gain {
                assert!(
                    l.fame_points(area) > fame.fame_points(area),
                    "{}",
                    chain.name
                );
            }
        };
        std::thread::Builder::new()
            .stack_size(16 << 20)
            .spawn(move || {
                // The Opo-opo and I and the two Adoulin quests.
                let more = [(5, 11), (9, 88), (9, 75)];
                let failed: Vec<_> = RC21
                    .into_iter()
                    .chain(RC21_LATE)
                    .chain(more)
                    .filter(|q| {
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| walk(*q))).is_err()
                    })
                    .collect();
                assert!(failed.is_empty(), "{failed:?}");
            })
            .unwrap()
            .join()
            .unwrap();
    }

    /// Wings of the Goddess missions 38 to 54 at the spots a player uses:
    /// the door, the maws, the arena and the earring.
    #[test]
    fn the_wings_epilogue_is_reached_at_its_own_spots() {
        use super::super::wotg_actions::{epilogue_talk, gather_memories};
        use crate::warp_network::Network;
        use crate::wotg::{self as w, Progress};
        let at = |zone: u16, mission: u8, status: u8| {
            let mut h = host(zone);
            h.state
                .key_items
                .grant(crate::key_items::KeyItem::PureWhiteFeather);
            h.state.wotg = Progress::epilogue_seed(mission - 1, status, None);
            h
        };
        let now = |h: &Authority| h.state.wotg.mission(&h.state.key_items) + 1;
        let hall = crate::level99_areas::scene_spot(
            crate::level99_areas::scene_point("wings-hall").unwrap(),
        );
        // 38: the Lion Springs door, once a nation's last quest is done.
        let mut h = at(80, 38, 0);
        assert!(!epilogue_talk(&mut h.state, w::LION_SPRINGS));
        h.state.quest_log.mark(7, 61, ql::Status::Completed);
        assert!(epilogue_talk(&mut h.state, w::LION_SPRINGS));
        assert_eq!(now(&h), 39);
        assert_eq!(h.state.maw_event.map(|e| (e.0, e.1)), Some((80, 166)));
        // 40: a Cavernous Maw's scene, then through it.
        let mut h = at(105, 40, 0);
        let maw = crate::shadowreign::maw(105).unwrap().id;
        super::super::warp_actions::examine_maw(&mut h.state, maw);
        assert_eq!(now(&h), 41);
        assert_eq!(h.state.warp_request.unwrap().key.network, Network::Maw);
        // 41: its four quests.
        for q in [64, 72, 68] {
            h.state.quest_log.mark(7, q, ql::Status::Completed);
        }
        gather_memories(&mut h.state);
        assert_eq!(now(&h), 41);
        h.state.quest_log.mark(7, 70, ql::Status::Completed);
        gather_memories(&mut h.state);
        assert_eq!(now(&h), 42);
        // 42: to Grauberg, and back through the same maw.
        h.state.warp_request = None;
        super::super::warp_actions::examine_maw(&mut h.state, maw);
        assert_eq!(h.state.warp_request.unwrap().key.network, Network::Level99);
        let mut there = at(89, 42, 1);
        there.state.wotg = h.state.wotg;
        assert!(there.wings_arrival(None));
        assert_eq!(now(&there), 43);
        let back = there.state.warp_request.unwrap().key;
        assert_eq!(back.network, Network::Maw);
        assert_eq!(
            crate::shadowreign::maws()[usize::from(back.index)].zone,
            105
        );
        // 46: the Ornate Door, the arena, the three, the hall.
        let mut h = at(182, 46, 0);
        let door = crate::rov::ORNATE_DOOR;
        assert!(epilogue_talk(&mut h.state, door));
        assert!(h.state.reentry.is_none());
        assert!(epilogue_talk(&mut h.state, door));
        assert!(h.state.reentry.is_some());
        for id in w::SPITEWARDENS {
            assert!(super::super::crystal_war_actions::quest_spawn_up(
                &h.state, id
            ));
            super::super::wotg_actions::epilogue_defeated(&mut h.state, id);
        }
        assert_eq!(h.state.reentry.map(|r| r.at), hall);
        assert!(h.wings_arrival(None));
        assert_eq!(now(&h), 47);
        // 45: the bug is taken.
        assert!(crate::lsb_shops::obtainable(2977));
        let mut h = at(89, 45, 0);
        let conflux = crate::level99_areas::ways()
            .iter()
            .find(|w| w.zone == 89)
            .unwrap()
            .id;
        assert!(epilogue_talk(&mut h.state, conflux));
        assert_eq!(now(&h), 45);
        assert!(h.state.inventory.add(crate::inventory::Item::PunchBug, 1));
        assert!(epilogue_talk(&mut h.state, conflux));
        assert_eq!(now(&h), 46);
        assert_eq!(h.state.inventory.count(crate::inventory::Item::PunchBug), 0);
        // 54: the earring, once.
        let mut h = at(89, 54, 0);
        assert!(epilogue_talk(&mut h.state, conflux));
        assert!(!epilogue_talk(&mut h.state, conflux));
        let earring = crate::inventory::Item::MoonshadeEarring;
        assert_eq!(h.state.inventory.count(earring), 1);
    }

    /// Everything the quests of rc21 ask for can be come by.
    #[test]
    fn the_rc21_quests_ask_for_nothing_out_of_reach() {
        for (log, id) in RC21.into_iter().chain(RC21_LATE) {
            let chain = ql::chain(log, id).unwrap();
            for step in &chain.steps {
                let sets = step.either.iter().map(|e| &e.trade);
                let given =
                    |i: u16| ql::given_items().contains(&i) || crate::lsb_shops::obtainable(i);
                let ok = |t: &Vec<(u16, u16)>| t.iter().all(|(i, _)| given(*i));
                assert!(ok(&step.trade), "{}: {:?}", chain.name, step.trade);
                if !step.either.is_empty() {
                    let bad: Vec<_> = sets.clone().filter(|t| !ok(t)).collect();
                    assert!(bad.is_empty(), "{}: {bad:?}", chain.name);
                }
                for (i, _) in step.amass.iter().flat_map(|a| &a.items) {
                    assert!(given(*i), "{}: {i}", chain.name);
                }
            }
        }
    }

    /// Lure of the Wildcat (Bastok 84): twenty people in any order, each
    /// once; who is left is listed and kept with the record.
    #[test]
    fn a_round_of_visits_counts_each_person_once() {
        let lure = ql::chain(1, 84).unwrap();
        let mut h = host(236);
        let (kaede, hilda) = (resident(236, "Kaede"), resident(236, "Hilda"));
        assert!(h.state.quest_log.visit(236, "Kaede").is_none(), "not begun");
        assert!(talk(&mut h.state, resident(236, "Alib-Mufalib")));
        assert!(talk(&mut h.state, hilda));
        assert!(talk(&mut h.state, kaede));
        assert_eq!(h.state.quest_log.count(lure).count_ones(), 2);
        // Kaede has said her piece: she speaks as she always does.
        assert!(h.state.quest_log.visit(236, "Kaede").is_none());
        assert!(h.state.quest_log.visit(236, "Tilian").is_some());
        let pages = ql::pages(&h.state.quest_log, |_| 0);
        let page = pages.iter().find(|p| p.key == Some((1, 84))).unwrap();
        assert!(page.body.contains("2 / 20 done"), "{}", page.body);
        assert!(!page.body.contains("Kaede") && page.body.contains("Tilian"));
        // All twenty bits ride in the record.
        for n in 0..19 {
            h.state.quest_log.visited(lure, n);
        }
        let kept = ql::Ledger::decode(&h.state.quest_log.encode()).unwrap();
        assert_eq!(kept.count(lure), (1 << 19) - 1);
        assert_eq!(kept.steps_done(lure), 1);
        let mut metalworks = kept;
        assert!(metalworks.visited(lure, 19), "the last one moves it on");
    }

    /// A save of 0.142.0-rc20 (record version 3: counts of 16 bits) keeps
    /// its quests, its place in each and its counts.
    #[test]
    fn an_rc20_record_loads_with_its_quests_intact() {
        let blade = ql::chain(1, 28).unwrap();
        let wounds = ql::chains()
            .iter()
            .find(|c| c.steps.len() > 4 && c.steps[1].kills == 0)
            .unwrap();
        let mut l = ql::Ledger::default();
        l.add_fame(1, 120);
        l.mark(1, 4, ql::Status::Completed);
        for _ in 0..2 {
            l.advance(blade);
        }
        for _ in 0..300 {
            l.count_defeat();
        }
        l.advance(wounds);
        // The version 3 bytes: the same fields, with 16-bit counts.
        let mut old = l.encode_as(3);
        assert_eq!(old.len(), ql::RECORD_SIZE_V3);
        let loaded = ql::Ledger::decode(&old).unwrap();
        assert_eq!(loaded, l);
        assert_eq!((loaded.steps_done(blade), loaded.count(blade)), (2, 300));
        assert_eq!(loaded.steps_done(wounds), 1);
        // Only its own length is taken for each version.
        old[0] = 4;
        assert!(ql::Ledger::decode(&old).is_err());
    }

    /// A save of 0.142.0-rc29 (record version 4) inside a quest whose steps
    /// have changed since finds its place again: what was done stays done.
    #[test]
    fn an_rc29_record_finds_its_place_in_a_changed_quest() {
        // Its record with quest `log`:`id` at `done` steps.
        let at = |log: u8, id: u16, done: u8| {
            let mut l = ql::Ledger::default();
            let chain = ql::chain(log, id).unwrap();
            l.advance(chain);
            let mut old = l.encode_as(4);
            old[ql::RECORD_SIZE_V1 + 2] = done;
            (ql::Ledger::decode(&old).unwrap(), chain)
        };
        // Grimy Signposts: two of the four cleaned, and all four.
        let (l, signs) = at(0, 66, 3);
        assert_eq!((l.steps_done(signs), l.count(signs)), (1, 0b11));
        assert!(l.visit(104, "Signpost 2").is_none());
        assert!(l.visit(104, "Signpost 3").is_some());
        let (l, signs) = at(0, 66, 5);
        assert_eq!((l.steps_done(signs), l.count(signs)), (2, 0));
        // Save the Clock Tower and An Explorer's Footsteps: the last one left.
        let (l, tower) = at(3, 3, 10);
        assert_eq!((l.steps_done(tower), l.count(tower)), (1, (1 << 9) - 1));
        let (l, steps) = at(4, 19, 18);
        assert_eq!((l.steps_done(steps), l.count(steps)), (2, 0));
        // A fight already won is not fought again.
        let (l, kaede) = at(1, 60, 4);
        assert_eq!(l.steps_done(kaede), 5);
        assert!(l.keys().any(|k| k == 257), "the coral found there");
        let (l, taste) = at(5, 3, 2);
        assert_eq!(l.steps_done(taste), 4);
        // Cook's Pride with the soup already made.
        let (l, pride) = at(3, 16, 3);
        assert_eq!(l.steps_done(pride), 1);
        assert_eq!(l.status(2, 51), ql::Status::Completed);
        let (l, _) = at(3, 16, 2);
        assert_eq!(l.status(2, 51), ql::Status::Available);
        // Every older place of every changed quest reads.
        for (log, id, steps) in [
            (0, 66, 6),
            (1, 62, 6),
            (3, 3, 12),
            (3, 61, 8),
            (5, 9, 6),
            (4, 19, 19),
            (1, 60, 7),
            (1, 73, 4),
            (5, 3, 4),
            (3, 16, 4),
        ] {
            for done in 1..steps {
                let (l, chain) = at(log, id, done);
                assert!(l.steps_done(chain) > 0, "{log}:{id} {done}");
            }
        }
    }

    /// Save the Clock Tower (Jeuno 3): the ten sign in any order, each only
    /// with the petition in hand, and their lines count who is left.
    #[test]
    fn the_petition_is_signed_in_any_order() {
        let tower = ql::chain(3, 3).unwrap();
        let mut h = host(244);
        h.state.quest_log.advance(tower);
        let (souren, baudin) = (resident(244, "Souren"), resident(244, "Baudin"));
        assert!(!visit(&mut h.state, 244, "Souren", souren), "no petition");
        give(&mut h.state, &[(555, 1)]);
        assert!(visit(&mut h.state, 244, "Souren", souren));
        let said = |h: &Authority| match h.state.resident_talk.unwrap().show {
            Show::Event { event, params } => (event, params[0]),
            _ => panic!("an event"),
        };
        assert_eq!(said(&h), (182, 9));
        assert!(!visit(&mut h.state, 244, "Souren", souren), "once");
        assert!(visit(&mut h.state, 244, "Baudin", baudin));
        assert_eq!(said(&h), (177, 8));
        assert_eq!(held(&h.state, 555), 1, "he hands it back");
        let pages = ql::pages(&h.state.quest_log, |_| 1);
        let page = pages.iter().find(|p| p.key == Some((3, 3))).unwrap();
        assert!(page.body.contains("2 / 10 done"), "{}", page.body);
    }

    /// An Explorer's Footsteps (other areas 19): each monument gives its
    /// tablet, whichever is found first. The Opo-opo and I opens with the
    /// three flowers of Even More Gullible's Travels, before its end.
    #[test]
    fn each_monument_gives_a_tablet_and_a_half_done_quest_opens_another() {
        let steps = ql::chain(4, 19).unwrap();
        let mut h = host(103);
        h.state.quest_log.advance(steps);
        let here = ql::points()
            .iter()
            .find(|p| p.zone == 103 && p.name == "Stone Monument")
            .unwrap()
            .id;
        assert!(visit(&mut h.state, 103, "Stone Monument", here));
        assert!(!visit(&mut h.state, 103, "Stone Monument", here));
        assert_eq!(held(&h.state, 570), 1);
        assert_eq!(h.state.quest_log.count(steps), 0b1000);
        let (travels, opo) = (ql::chain(5, 9).unwrap(), ql::chain(5, 11).unwrap());
        let l = &mut h.state.quest_log;
        for done in 1..=3 {
            assert!(l.next_step(opo, 75).is_none());
            l.advance(travels);
            assert_eq!(l.steps_done(travels), done);
        }
        assert!(l.next_step(opo, 75).is_some());
        assert_eq!(l.status(5, 9), ql::Status::Accepted);
    }

    /// Far more quests than sixteen can be under way at once.
    #[test]
    fn forty_quests_are_under_way_at_once() {
        let mut l = ql::Ledger::default();
        let begun: Vec<&ql::Chain> = ql::chains()
            .iter()
            .filter(|c| c.steps.len() > 1)
            .take(40)
            .collect();
        for c in &begun {
            l.advance(c);
        }
        let kept = ql::Ledger::decode(&l.encode()).unwrap();
        assert_eq!(kept, l);
        assert!(begun.iter().all(|c| kept.steps_done(c) == 1));
    }

    /// A quest that ends as the character arrives hands over its reward there,
    /// and waits for a later arrival while there is no room.
    #[test]
    fn a_quest_that_ends_on_an_arrival_pays_its_item() {
        let future = ql::chain(7, 61).unwrap();
        let last = future.steps.len() - 1;
        assert!(future.steps[last].arrive);
        let ring = future.item.unwrap();
        for room in [false, true] {
            let mut h = host(future.steps[last].zone);
            for _ in 0..last {
                h.state.quest_log.advance(future);
            }
            if !room {
                // It is Rare: no room for a second.
                assert!(h.state.fish_give(ring, 1));
            }
            arrive(&mut h.state);
            assert_eq!(held(&h.state, ring), 1);
            let done = h.state.quest_log.status(7, 61) == ql::Status::Completed;
            assert_eq!(done, room);
        }
    }

    /// Entering an area puts the character's saved bag, job and log back
    /// first: what a quest pays on arriving comes on top of them.
    #[test]
    fn what_an_arrival_pays_stays_with_the_character() {
        use crate::area::{Actor, Binding, Definition, Role};
        let future = ql::chain(7, 61).unwrap();
        let last = future.steps.len() - 1;
        let (zone, ring) = (future.steps[last].zone, future.item.unwrap());
        let other = 0x0100_0000 | u32::from(zone) << 12 | 1;
        let area = Definition::new(
            Binding {
                scene: 0xfed0_0000_0000_0000 | u64::from(zone),
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 1,
                area_source: 1,
            },
            vec![Actor {
                id: other,
                source_row: 1,
                name: "Fixture".into(),
                role: Role::Hostile,
                home: Vec3::new(10., 0., 10.),
                radius: 0.3,
                height: 1.8,
            }],
        )
        .unwrap();
        let mut h = crate::steal::tests::fixture_in(area, other, Vec3::ZERO, None);
        for _ in 0..last {
            h.state.as_mut().quest_log.advance(future);
        }
        assert_eq!(held(&h.state, ring), 0);
        let arriving = h.checkpoint();
        h.restore(arriving).unwrap();
        assert_eq!(h.state.quest_log.status(7, 61), ql::Status::Completed);
        assert_eq!(held(&h.state, ring), 1);
        assert!(!h.state.battle.entries().is_empty(), "the log tells of it");
        // And only once.
        let again = h.checkpoint();
        h.restore(again).unwrap();
        assert_eq!(held(&h.state, ring), 1);
    }

    /// Blade of Darkness (Bastok 28): Gumbah, the Zeruhn Mines, a hundred
    /// defeats, Beadeaux.
    #[test]
    fn arrivals_and_counted_defeats_are_steps_of_a_quest() {
        let blade = ql::chain(1, 28).unwrap();
        assert_eq!(blade.steps.len(), 4);
        assert!(blade.steps[1].arrive && blade.steps[2].kills == 100);
        // Arriving in Beadeaux before the quest asks for it does nothing.
        let mut early = host(147);
        early.state.quest_log.advance(blade);
        arrive(&mut early.state);
        assert_eq!(early.state.quest_log.steps_done(blade), 1);
        let mut h = host(172);
        h.state.quest_log.advance(blade);
        arrive(&mut h.state);
        assert_eq!(h.state.quest_log.steps_done(blade), 2);
        assert_eq!(h.state.maw_event.map(|e| (e.0, e.1)), Some((172, 130)));
        arrive(&mut h.state);
        assert_eq!(h.state.quest_log.steps_done(blade), 2, "once");
        for n in 1..100 {
            defeated(&mut h.state, 7);
            assert_eq!(h.state.quest_log.count(blade), n);
        }
        // The count rides in the record.
        let bytes = h.state.quest_log.encode();
        assert_eq!(ql::Ledger::decode(&bytes).unwrap().count(blade), 99);
        let old = ql::Ledger::decode(&h.state.quest_log.encode_as(2)).unwrap();
        assert_eq!((old.steps_done(blade), old.count(blade)), (2, 0));
        defeated(&mut h.state, 7);
        assert_eq!(
            (
                h.state.quest_log.steps_done(blade),
                h.state.quest_log.count(blade)
            ),
            (3, 0)
        );
        // Beadeaux completes it.
        let mut beadeaux = host(147);
        beadeaux.state.quest_log = h.state.quest_log;
        arrive(&mut beadeaux.state);
        assert_eq!(
            beadeaux.state.quest_log.status(1, 28),
            ql::Status::Completed
        );
        assert!(beadeaux.state.quest_log.has_key(1745) && beadeaux.state.titles.has(210));
        assert_eq!(
            beadeaux.state.maw_event.map(|e| (e.0, e.1)),
            Some((147, 121))
        );
    }

    /// Isacio's lines name what he asks for, and other residents' lines
    /// what they sell or want; the log names every item a quest takes.
    #[test]
    fn every_item_a_line_or_a_step_names_has_a_name() {
        let items = ql::message_items();
        for item in [537, 538, 539, 542, 5154] {
            assert!(items.contains(&item), "{item}");
        }
        assert_eq!(ql::item_name(537), "Damselfly Worm");
        let bare: Vec<u16> = ql::chains()
            .iter()
            .flat_map(|c| &c.steps)
            .flat_map(|s| s.trade.iter().chain(&s.gifts))
            .map(|(item, _)| *item)
            .chain(ql::chains().iter().filter_map(|c| c.item))
            .filter(|i| ql::item_name(*i).starts_with("item "))
            .collect();
        assert_eq!(bare, Vec::<u16>::new());
    }

    /// Forge Your Destiny (Outlands 129): the steel and the branch are
    /// handed out, carried in the pouch and handed in.
    #[test]
    fn a_step_hands_out_items_the_next_steps_take() {
        let forge = ql::chain(5, 129).unwrap();
        assert_eq!(forge.steps[1].gifts, vec![(1151, 1)]);
        assert_eq!(forge.steps[0].params[..3], [1153, 1152, 1153]);
        assert!(ql::message_items().contains(&1152) && ql::message_items().contains(&17809));
        assert!(ql::pouch_item(1151) && ql::pouch_item(1153) && !ql::pouch_item(1021));
        let mut h = host(252);
        let (jaucribaix, aeka) = (resident(252, "Jaucribaix"), resident(252, "Aeka"));
        h.state.quest_log.advance(forge);
        assert!(talk(&mut h.state, aeka));
        assert_eq!(h.state.quest_log.pouch(1151), 1);
        assert!(matches!(
            h.state.resident_talk.unwrap().show,
            Show::Event { event: 44, params } if params[..3] == [1152, 1151, 1152]
        ));
        // The ??? of Konschtat takes the steel; the Forger yields the bomb steel.
        let l = &mut h.state.quest_log;
        l.spend_pouch(1151, 1);
        assert!(!l.advance(forge));
        defeated(&mut h.state, forge.steps[3].monster.unwrap());
        assert_eq!(h.state.quest_log.pouch(1152), 1);
        assert_eq!(h.state.quest_log.steps_done(forge), 4);
        // To the last hand-in: both made items go.
        let l = &mut h.state.quest_log;
        for _ in 4..8 {
            assert!(!l.advance(forge));
        }
        assert!(l.collect(1153));
        assert!(talk(&mut h.state, jaucribaix));
        assert_eq!(
            (h.state.quest_log.pouch(1152), h.state.quest_log.pouch(1153)),
            (0, 0)
        );
        assert!(talk(&mut h.state, jaucribaix));
        assert_eq!(h.state.quest_log.status(5, 129), ql::Status::Completed);
        assert!(h.state.quest_log.has_key(1749) && h.state.titles.has(193));
        h.state.quest_log.validate().unwrap();
    }

    /// I Can Hear a Rainbow (Windurst 75): seven weather colours seen on
    /// arrival with the ruby held.
    #[test]
    fn the_rainbow_step_keeps_each_weather_colour_once() {
        let rainbow = ql::chain(2, 75).unwrap();
        assert_eq!(rainbow.steps[1].rainbow.len(), 25);
        assert_eq!(rainbow.steps[0].gifts, vec![(1125, 1)], "shown, not taken");
        // Clear skies are a colour; clouds and mist are none.
        let id = |tag: &[u8; 4]| crate::zone_weather::id_of(tag).unwrap();
        assert_eq!(ql::colour(id(b"suny")), Some(6));
        assert_eq!(ql::colour(id(b"rain")), Some(5));
        assert_eq!(ql::colour(id(b"clod")), None);
        assert_eq!(ql::colour(id(b"aura")), None);
        // The engine's own weather brings every colour to some listed area.
        for colour in 0..ql::RAINBOW {
            assert!(
                rainbow.steps[1].rainbow.iter().any(|(zone, _)| {
                    crate::zone_weather::table()
                        .weathers(*zone)
                        .is_some_and(|w| w.iter().any(|(id, _)| ql::colour(*id) == Some(colour)))
                }),
                "colour {colour}"
            );
        }
        let mut l = ql::Ledger::default();
        assert!(l.see_colour(107, 0).is_none(), "not begun");
        l.advance(rainbow);
        assert!(l.see_colour(230, 0).is_none(), "a town shows none");
        assert_eq!(
            l.see_colour(107, 0).map(|(_, e, all)| (e, all)),
            Some((901, false))
        );
        assert!(l.see_colour(107, 0).is_none(), "once");
        for colour in 1..6 {
            assert_eq!(l.see_colour(100, colour).map(|r| r.2), Some(false));
        }
        assert_eq!(l.count(rainbow).count_ones(), 6);
        let bytes = l.encode();
        assert_eq!(ql::Ledger::decode(&bytes).unwrap(), l);
        assert_eq!(
            l.see_colour(102, 6).map(|(_, e, all)| (e, all)),
            Some((123, true))
        );
        // The arrival hook: without the ruby nothing is seen.
        let mut h = host(107);
        h.state.quest_log.advance(rainbow);
        arrive(&mut h.state);
        assert_eq!(h.state.quest_log.count(rainbow), 0);
    }

    /// Ghosts of the Past (Bastok 51), Monk's first artifact quest: it
    /// begins only on a Monk, and its last step waits for the artifact
    /// module's own gates before it hands the chain's weapon out.
    #[test]
    fn an_artifact_quest_is_job_bound_and_waits_for_the_chains_gates() {
        use crate::artifact_chains::{Chain, Piece};
        let ghosts = ql::chain(1, 51).unwrap();
        assert_eq!(
            (ghosts.job, ghosts.artifact, ghosts.level),
            (Some(2), Some(2), 40)
        );
        let doorman = ql::chain(1, 54).unwrap();
        assert_eq!((doorman.job, doorman.artifact), (Some(1), Some(1)));
        assert_eq!(ql::chain(0, 84).unwrap().artifact, Some(5));
        let mut h = host(236);
        let oggbi = resident(236, "Oggbi");
        // No main job in this fixture: the quest does not begin.
        assert!(h.state.career.main().is_none());
        assert_eq!(
            h.state.quest_log.next_step(ghosts, 40).unwrap().target,
            "Oggbi"
        );
        assert!(!chain_talk(&mut h.state, 236, "Oggbi", oggbi));
        assert_eq!(h.state.quest_log.status(1, 51), ql::Status::Available);
        // Begun and hunted by its steps: the pendant is in the pouch.
        h.state.quest_log.advance(ghosts);
        beat(&mut h.state, ghosts);
        assert_eq!(h.state.quest_log.pouch(13122), 1);
        // The last step: the chain's gates refuse (no Monk here), nothing
        // is taken and the quest waits.
        assert!(chain_talk(&mut h.state, 236, "Oggbi", oggbi));
        assert_eq!(h.state.quest_log.status(1, 51), ql::Status::Accepted);
        assert_eq!(h.state.quest_log.pouch(13122), 1);
        assert!(!h.state.artifacts.claimed(Chain::Monk, Piece::Weapon));
        assert!(crate::artifact_chains::blocker(
            h.state.career,
            h.state.inventory,
            h.state.artifacts,
            Chain::Monk,
            Piece::Weapon
        )
        .is_some());
        // The quest route keeps the module's gates.
        let (mut bag, mut book) = (h.state.inventory, h.state.artifacts);
        assert!(crate::artifact_chains::claim_by_quest(
            h.state.career,
            &mut bag,
            &mut book,
            Chain::Monk,
            Piece::Weapon
        )
        .is_err());
        assert_eq!((bag, book), (h.state.inventory, h.state.artifacts));
    }

    /// A career on `job` at `level`, as each job's own artifact tests build it.
    fn career(job: crate::jobs::Job, level: u8) -> crate::jobs::Career {
        use crate::jobs::Career;
        let mut c =
            Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap();
        let rules = crate::job_content::rules_for(c).unwrap();
        let curve = crate::campaign::progression().unwrap();
        c.award(curve.threshold(15).unwrap(), rules).unwrap();
        for unlock in [
            Career::unlock_first_limit_break,
            Career::unlock_mountains,
            Career::unlock_crests,
            Career::unlock_clouds,
            Career::unlock_stars,
        ] {
            unlock(&mut c).unwrap();
        }
        let rules = crate::job_content::rules_for(c).unwrap();
        c.award(
            curve.threshold(level).unwrap().saturating_sub(c.xp_of(job)),
            rules,
        )
        .unwrap();
        c
    }

    /// An advanced job's artifact quest pays from that job's own engine set
    /// (`artifact_quest_actions`): on its job and level only, once, the
    /// weapon first where the set asks it, and in each job's own record.
    #[test]
    fn an_advanced_jobs_artifact_quest_pays_from_its_own_set() {
        use crate::artifact_chains::Piece;
        use crate::authority::artifact_quest_actions as aq;
        use crate::jobs::Job;
        let jobs = [
            Job::Paladin,
            Job::DarkKnight,
            Job::Beastmaster,
            Job::Bard,
            Job::Ranger,
            Job::Samurai,
            Job::Ninja,
            Job::Dragoon,
            Job::Summoner,
            Job::BlueMage,
            Job::Corsair,
            Job::Puppetmaster,
            Job::Dancer,
            Job::Scholar,
        ];
        for job in jobs {
            let mut h = host(236);
            let c = career(job, 75);
            let mut bag = crate::inventory::Bag::default();
            bag.enable_loadout(c, crate::journey::Journey::Available)
                .unwrap();
            // Without the job nothing is earned.
            let any = Piece::EVERY
                .into_iter()
                .find(|p| aq::piece(job, *p).is_some())
                .unwrap();
            assert!(aq::blocker(&h.state, job, any).is_some(), "{job:?}");
            h.state.career = c;
            h.state.inventory = bag;
            if job == Job::Puppetmaster {
                h.state
                    .puppetmaster_rewards
                    .acquire_component(crate::puppetmaster_rewards::Component::Starter)
                    .unwrap();
            }
            // The engine's order: the weapon, then (Puppetmaster's quest
            // pieces) the legs and the head, then the rest.
            let order = [
                Piece::Weapon,
                Piece::Legs,
                Piece::Head,
                Piece::Body,
                Piece::Hands,
                Piece::Feet,
            ];
            let mut earned = 0;
            for part in order {
                let Some((item, _)) = aq::piece(job, part) else {
                    assert_eq!((job, part), (Job::Scholar, Piece::Weapon));
                    continue;
                };
                let before = h.state.inventory.count(item);
                assert_eq!(aq::blocker(&h.state, job, part), None, "{job:?} {part:?}");
                assert_eq!(aq::claim(&mut h.state, job, part), Ok(Some(item)));
                assert_eq!(h.state.inventory.count(item), before + 1);
                assert!(aq::claimed(&h.state, job, part));
                // Once only.
                assert_eq!(aq::claim(&mut h.state, job, part), Ok(None));
                assert_eq!(h.state.inventory.count(item), before + 1);
                earned += 1;
            }
            assert!(earned >= 5, "{job:?}");
        }
        // Dark Knight's three quests name its scythe, its feet and its head.
        for (id, piece) in [(57, 1), (58, 6), (59, 2)] {
            let q = ql::chain(1, id).unwrap();
            assert_eq!(
                (q.job, q.artifact, q.artifact_piece),
                (Some(8), Some(8), piece)
            );
        }
        // Blade of Evil begins on arriving in Beadeaux.
        assert!(ql::chain(1, 59).unwrap().steps[0].arrive);
    }

    /// A save of 0.142.0-rc29 with a Fish Scale Shield in the creel and a Bowl
    /// of Nashmau Stew in the quest pouch opens, and both go where they are
    /// kept now.
    #[test]
    fn what_an_older_build_kept_elsewhere_moves_over() {
        let mut creel = crate::fishing::Record::default().encode();
        let count = creel.len() - 2;
        creel[count..].copy_from_slice(&1u16.to_le_bytes());
        creel.extend_from_slice(&12316u16.to_le_bytes());
        creel.extend_from_slice(&2u16.to_le_bytes());
        let mut h = host(172);
        h.state.fishing = crate::fishing::Record::decode(&creel).unwrap().0;
        assert!(h.state.quest_log.collect(5595));
        crate::authority::crafting_actions::settle_dropped_gear(&mut h.state);
        assert!(h.state.fishing.creel.is_empty());
        assert_eq!(h.state.fish_held(12316), 2);
        assert_eq!(h.state.quest_log.pouch(5595), 0);
        assert_eq!(h.state.fish_held(5595), 1);
    }

    /// Fallen Comrades' silver name tag (13116) is a piece monsters drop: a bag
    /// item the step's trade counts, never one the pouch wants. A copy an older
    /// build kept in the pouch or the satchel moves to the bag.
    #[test]
    fn a_dropped_piece_a_quest_takes_is_a_bag_item() {
        let rescue = ql::chain(1, 19).unwrap();
        let (step, item) = rescue
            .steps
            .iter()
            .enumerate()
            .find_map(|(i, s)| s.trade.first().map(|(item, _)| (i, *item)))
            .unwrap();
        assert_eq!(item, 13116);
        assert!(!ql::pouch_item(item) && crate::field_drops::yields(item));
        assert!(!ql::item_name(item).is_empty());
        let mut h = host(234);
        for _ in 0..step {
            h.state.quest_log.advance(rescue);
        }
        assert!(!h.state.quest_log.wants(item));
        assert_eq!(held(&h.state, item), 0);
        // The older build's copies: one in the pouch, one satchel piece.
        assert!(h.state.quest_log.collect(item));
        let crafted = crate::drop_gear::items()
            .iter()
            .map(|i| *i as u16)
            .find(|i| crate::crafting::satchel_item(*i))
            .unwrap();
        assert!(h.state.crafts.satchel_for_mut(crafted).add(crafted, 1));
        assert_eq!(h.state.craft_held(crafted), 1);
        crate::authority::crafting_actions::settle_dropped_gear(&mut h.state);
        assert_eq!(h.state.quest_log.pouch(item), 0);
        assert_eq!(held(&h.state, item), 1);
        assert_eq!(h.state.crafts.satchel_for(crafted).count(crafted), 0);
        assert_eq!(h.state.craft_held(crafted), 1);
        assert!(h.state.craft_take(crafted, 1));
        assert_eq!(h.state.craft_held(crafted), 0);
        // An item nothing drops is still refused by the table.
        assert!(!crate::field_drops::yields(u16::MAX));
    }

    /// A step may ask for another quest's key item: A Candlelight Vigil
    /// (Jeuno 6) ends at Ilumida only while Candle Making's holy candle
    /// (key item 50) is held, and the candle is kept.
    #[test]
    fn a_step_may_need_another_quests_key_item() {
        let vigil = ql::chain(3, 6).unwrap();
        assert_eq!(vigil.steps[1].needs_key, Some(50));
        assert_eq!(ql::quest(3, 22).unwrap().key_item, Some(50));
        let mut h = host(244);
        let ilumida = resident(244, "Ilumida");
        h.state.quest_log.add_fame(3, 2000);
        assert!(chain_talk(&mut h.state, 244, "Ilumida", ilumida));
        assert_eq!(h.state.quest_log.status(3, 6), ql::Status::Accepted);
        // Without the candle the last step does not happen.
        assert!(!chain_talk(&mut h.state, 244, "Ilumida", ilumida));
        assert_eq!(h.state.quest_log.status(3, 6), ql::Status::Accepted);
        h.state.quest_log.buy_key(50);
        assert!(chain_talk(&mut h.state, 244, "Ilumida", ilumida));
        assert_eq!(h.state.quest_log.status(3, 6), ql::Status::Completed);
        assert!(h.state.quest_log.has_key(50), "kept");
    }

    /// A step may take gil (the `pay` row): Gullible's Travels (Outlands 8)
    /// ends at Magriffon only once 20,000 gil is held, and takes it.
    #[test]
    fn a_step_may_take_gil() {
        let travels = ql::chain(5, 8).unwrap();
        assert_eq!(travels.steps[1].pay, 20_000);
        let mut h = host(250);
        let magriffon = resident(250, "Magriffon");
        h.state.quest_log.add_fame(2, u16::MAX);
        assert!(chain_talk(&mut h.state, 250, "Magriffon", magriffon));
        assert_eq!(h.state.quest_log.status(5, 8), ql::Status::Accepted);
        // Short of the sum the last step does not happen, and nothing is taken.
        assert!(h.state.wallet.credit(19_999));
        assert!(!chain_talk(&mut h.state, 250, "Magriffon", magriffon));
        assert_eq!(h.state.quest_log.status(5, 8), ql::Status::Accepted);
        assert_eq!(h.state.wallet.gil(), 19_999);
        assert!(h.state.wallet.credit(1_001));
        assert!(chain_talk(&mut h.state, 250, "Magriffon", magriffon));
        assert_eq!(h.state.quest_log.status(5, 8), ql::Status::Completed);
        assert_eq!(h.state.wallet.gil(), 1_000);
        assert!(h.state.titles.has(285), "Gullible's Travels");
    }

    /// Bluffnix answers for himself, with no quest open to him too, and
    /// each Gobbiebag he sews makes the bag five slots larger: kept by its
    /// record, held through a save, and given to a character who completed
    /// the quest before the bag grew.
    #[test]
    fn bluffnix_sews_a_larger_bag() {
        use crate::inventory::{Bag, Item, Stack, CAPACITY};
        let mut h = host(245);
        h.state.career = crate::jobs::Career::start_campaign(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        h.state
            .inventory
            .expand(h.state.career, h.state.journey)
            .unwrap();
        let bluffnix = resident(245, "Bluffnix");
        let npc = h.state.npcs.iter().find(|n| n.id == bluffnix);
        assert!(npc.is_none_or(|n| !n.pages.is_empty()));
        assert!(person(245, "Bluffnix"));
        // His own words, offering the first.
        assert!(talk(&mut h.state, bluffnix));
        let shown = |s: &State| match s.resident_talk.unwrap().show {
            Show::Event { event, params } => (event, params[0], params[1], params[2]),
            _ => panic!(),
        };
        assert_eq!(shown(&h.state), (43, 31, 0, 0));
        let part = ql::chain(3, 27).unwrap();
        while !h.state.quest_log.advance(part) {}
        assert_eq!(h.state.inventory.capacity(), CAPACITY);
        assert!(sew_bag(&mut h.state), "completed in an older build");
        assert!(!sew_bag(&mut h.state), "once");
        assert_eq!(h.state.inventory.capacity(), 35);
        assert_eq!(crate::mog_bags::capacity(0, &h.state.inventory), 35);
        // The slots past the 30 of the main record.
        let mut bag = h.state.inventory;
        bag.stacks[33] = Stack {
            item: Some(Item::RabbitHide),
            count: 4,
        };
        bag.validate(h.state.journey).unwrap();
        let (main, kept) = bag.split_beside();
        assert_eq!(kept.last(), Some(&(33, Item::RabbitHide, 4)));
        let mut back = Bag::decode(&main.encode(), h.state.journey).unwrap();
        assert_eq!(back.capacity(), 35);
        back.merge_beside(&kept, h.state.journey);
        assert_eq!(back, bag);
        bag.stacks.swap(33, 35);
        assert!(bag.validate(h.state.journey).is_err(), "past the bag");
    }

    /// Elesca of Port San d'Oria sells maps through her owned menu: its
    /// masks hide the maps held, and each confirmed purchase is an answer.
    #[test]
    fn a_map_vendor_sells_maps_as_key_items() {
        use crate::authority::event_answer_actions::answer;
        let mut h = host(231);
        let elesca = resident(231, "Elesca");
        assert!(talk(&mut h.state, elesca));
        let cue = h.state.resident_talk.unwrap();
        assert!(matches!(cue.show, Show::Event { event: 567, params } if params[..3] == [0, 0, 0]));
        assert!(h.state.event_answer.is_some());
        // No gil: the purchase is refused, the menu stays open.
        let gil = h.state.wallet.gil();
        assert_eq!(gil, 0);
        assert!(answer(&mut h.state, 231, 567, true, 1, 0));
        assert!(!h.state.quest_log.has_key(385) && h.state.event_answer.is_some());
        // With gil: the San d'Oria area map (number 0, 200 gil).
        assert!(h.state.wallet.credit(1000));
        assert!(answer(&mut h.state, 231, 567, true, 1, 0));
        assert!(h.state.quest_log.has_key(385));
        assert_eq!(h.state.wallet.gil(), 800);
        // Again: already held, nothing paid.
        assert!(answer(&mut h.state, 231, 567, true, 1, 0));
        assert_eq!(h.state.wallet.gil(), 800);
        // Map 3 (the Jeuno area, 600 gil), then the menu closes.
        assert!(answer(&mut h.state, 231, 567, true, 3 << 16 | 1, 0));
        assert_eq!(h.state.wallet.gil(), 200);
        assert!(answer(&mut h.state, 231, 567, true, 0, 0));
        assert!(h.state.event_answer.is_none());
        assert!(!answer(&mut h.state, 231, 567, true, 1, 0), "closed");
        // The next visit's masks hide both.
        assert!(talk(&mut h.state, elesca));
        assert!(matches!(
            h.state.resident_talk.unwrap().show,
            Show::Event { params, .. } if params[0] == 0b1001
        ));
        assert!(ql::pages(&h.state.quest_log, |_| 0)[0]
            .body
            .contains("Map of the San Doria Area"));
    }

    /// The Tenshodo Showdown (Windurst 69): a Quadav of Beadeaux yields the
    /// stew Elfriede asks for.
    #[test]
    fn a_defeat_of_a_kind_of_monster_is_a_step() {
        let showdown = ql::chain(2, 69).unwrap();
        assert_eq!((showdown.job, showdown.artifact), (Some(6), Some(6)));
        assert!(showdown.steps[3].fell && showdown.steps[3].gifts == vec![(4569, 1)]);
        assert!(ql::pouch_item(4569));
        const QUADAV: u32 = 0x0109_3010;
        const LEECH: u32 = 0x0109_3011;
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == 147)
            .unwrap()
            .scene;
        let actor = |id: u32, name: &str| crate::area::Actor {
            id,
            source_row: id & 0xfff,
            name: name.into(),
            home: Vec3::new(8. + (id & 0xf) as f32 * 6., 0., 8.),
            radius: 0.3,
            height: 1.8,
            role: crate::area::Role::Interactable,
        };
        let area = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene,
                    area_ordinal: 147,
                    entity_slot: 6964,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![actor(QUADAV, "Bronze Quadav"), actor(LEECH, "Marsh Leech")],
                Vec3::new(0., 0., 1.5),
            )
            .unwrap(),
        );
        let mut h = Authority::new_area(
            CollisionWorld::new([
                [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
                [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
            ]),
            Vec2::new(0., 1.5),
            scene,
            area,
        )
        .unwrap();
        for _ in 0..3 {
            h.state.quest_log.advance(showdown);
        }
        defeated(&mut h.state, LEECH);
        assert_eq!(h.state.quest_log.steps_done(showdown), 3, "not a Quadav");
        defeated(&mut h.state, QUADAV);
        assert_eq!(h.state.quest_log.steps_done(showdown), 4);
        assert_eq!(h.state.quest_log.pouch(4569), 1);
        defeated(&mut h.state, QUADAV);
        assert_eq!(h.state.quest_log.pouch(4569), 1, "once");
    }

    /// With the session's job quests on, an advanced job waits for its
    /// original quest; off (the default), every job is open as before.
    #[test]
    fn the_job_quests_setting_puts_advanced_jobs_behind_their_quests() {
        use crate::jobs::Job;
        // Every advanced job has its quest in the table.
        for job in [
            Job::Paladin,
            Job::DarkKnight,
            Job::Beastmaster,
            Job::Bard,
            Job::Ranger,
            Job::Samurai,
            Job::Ninja,
            Job::Dragoon,
            Job::Summoner,
            Job::BlueMage,
            Job::Corsair,
            Job::Puppetmaster,
            Job::Dancer,
            Job::Scholar,
        ] {
            assert!(ql::job_quest(job as u8).is_some(), "{job:?}");
        }
        assert!(ql::job_quest(Job::Warrior as u8).is_none());
        assert_eq!(
            ql::job_quest(Job::Beastmaster as u8).unwrap().name,
            "Path of the Beastmaster"
        );
        let mut h = host(244);
        assert!(!h.state.session_rules.job_quests(), "off by default");
        assert_eq!(h.state.job_quest_blocker(Job::Beastmaster), None);
        h.state.session_rules = h.state.session_rules.with_job_quests(true);
        assert!(h.state.job_quest_blocker(Job::Beastmaster).is_some());
        assert_eq!(
            h.state.job_quest_blocker(Job::Warrior),
            None,
            "a starting job"
        );
        // The quest done: the job is open.
        let l = &mut h.state.quest_log;
        for c in [ql::chain(3, 4).unwrap(), ql::chain(3, 5).unwrap()] {
            while !l.advance(c) {}
        }
        assert!(
            h.state.job_quest_blocker(Job::Beastmaster).is_some(),
            "not yet"
        );
        assert!(h.state.quest_log.advance(ql::chain(3, 19).unwrap()));
        assert_eq!(h.state.job_quest_blocker(Job::Beastmaster), None);
        assert!(h.state.job_quest_blocker(Job::Bard).is_some());
    }

    /// The Old Monument's Poetic Parchment has no engine item: the pouch
    /// keeps it until A Minstrel in Despair hands it to Mertaire.
    #[test]
    fn a_quests_reward_another_quest_takes_rides_in_the_pouch() {
        let old = ql::chain(3, 11).unwrap();
        let minstrel = ql::chain(3, 12).unwrap();
        assert_eq!(
            (old.item, minstrel.steps[0].trade.clone()),
            (Some(634), vec![(634, 1)])
        );
        assert!(ql::pouch_item(634));
        let mut h = host(245);
        let mertaire = resident(245, "Mertaire");
        assert!(!talk(&mut h.state, mertaire), "level 1: nothing begins");
        // The Old Monument done by its steps; its last step's reward.
        let l = &mut h.state.quest_log;
        assert!(!l.advance(old) && !l.advance(old));
        assert!(l.advance(old));
        assert!(!talk(&mut h.state, mertaire), "no parchment");
        assert!(h.state.quest_log.collect(634));
        let gil = h.state.wallet.gil();
        assert!(talk(&mut h.state, mertaire));
        assert_eq!(h.state.quest_log.status(3, 12), ql::Status::Completed);
        assert_eq!(h.state.quest_log.pouch(634), 0);
        assert_eq!(h.state.wallet.gil(), gil + 2100);
        assert!(matches!(
            h.state.resident_talk.unwrap().show,
            Show::Event { event: 101, .. }
        ));
        // Path of the Bard is then open at the Song Runes of Valkurm.
        let bard = ql::chain(3, 20).unwrap();
        let step = h.state.quest_log.next_step(bard, 1).unwrap();
        assert_eq!((step.zone, step.target.as_str()), (103, "Song Runes"));
        assert_eq!(ql::chains().len(), 509);
    }

    /// The Antique Collector (Jeuno 25): its sword has no engine item and is
    /// kept in the pouch from a drop. Minesweeper (Bastok 39) repeats.
    #[test]
    fn an_accepted_quests_drop_fills_the_bag_and_a_repeatable_quest_repeats() {
        let mut h = host(234);
        let gerbaum = resident(234, "Gerbaum");
        let sword = [crate::field_drops::Roll {
            rate: 1000,
            items: vec![(16631, 1)],
        }];
        h.state.quest_log.accept(ql::quest(3, 25).unwrap());
        for seed in 0..5 {
            drops(&mut h.state, &sword, seed);
        }
        assert_eq!(h.state.quest_log.pouch(16631), 0, "a bag item");
        assert!(h.state.craft_give(16631, 1));
        assert_eq!(held(&h.state, 16631), 1);
        assert!(h.state.craft_take(16631, 1));
        // Minesweeper: three pinches of soot from the bag, twice.
        assert!(talk(&mut h.state, gerbaum));
        assert!(!talk(&mut h.state, gerbaum), "no soot");
        let gil = h.state.wallet.gil();
        assert!(h.state.craft_give(560, 3));
        assert!(talk(&mut h.state, gerbaum));
        assert_eq!(h.state.craft_held(560), 0);
        assert_eq!(h.state.wallet.gil(), gil + 150);
        assert_eq!(h.state.quest_log.fame_points(1), 8);
        assert!(h.state.titles.has(98));
        assert!(h.state.craft_give(560, 3));
        assert!(talk(&mut h.state, gerbaum));
        assert_eq!(h.state.wallet.gil(), gil + 300);
        assert_eq!(h.state.quest_log.fame_points(1), 16);
        // The checkpoint carries the ledger.
        let cp = h.checkpoint();
        let mut other = host(234);
        other.restore(cp).unwrap();
        assert_eq!(other.state.quest_log, h.state.quest_log);
    }

    /// Marks completed every quest of the table but `keep` (a person who
    /// begins several quests then begins the one under test).
    fn others_done(s: &mut State, keep: &[(u8, u16)]) {
        for c in ql::chains() {
            if !keep.contains(&(c.log, c.id)) {
                s.quest_log.mark(c.log, c.id, ql::Status::Completed);
            }
        }
    }

    /// The serpent generals (Aht Urhgan 44-46): Ode to the Serpents begins
    /// after Saga of the Skyserpent; When the Bow Breaks and Fist of the
    /// People begin only while it is under way (`begun`), and Fari-Wari
    /// closes it once both are completed (`tally`). Their items come from
    /// the Auction House's quest-supply rule.
    #[test]
    fn the_serpent_generals_count_two_quests_begun_under_the_ode() {
        use crate::inventory::Item;
        let mut h = host(238);
        let s = &mut h.state;
        let fari = resident(50, "Fari-Wari");
        let gaweesh = resident(48, "Gaweesh");
        let talhaal = resident(48, "Talhaal");
        let tower = ql::points()
            .iter()
            .find(|p| p.zone == 51 && p.name == "Giwahb Watchtower")
            .unwrap()
            .id;
        let leypoint = ql::points()
            .iter()
            .find(|p| p.zone == 51 && p.name == "Leypoint")
            .unwrap()
            .id;
        for item in [
            Item::RustyMedal,
            Item::FrayedArrow,
            Item::TuftOfColorfulHair,
        ] {
            assert!(crate::lsb_shops::obtainable(item as u16), "{item:?}");
        }
        // The other quests these people begin are out of the way.
        others_done(s, &[(6, 44), (6, 45), (6, 46), (6, 47), (6, 48)]);
        // Gaweesh and Talhaal have nothing to begin before the Ode.
        assert!(!chain_talk(s, 48, "Gaweesh", gaweesh));
        assert!(!chain_talk(s, 48, "Talhaal", talhaal));
        assert!(chain_talk(s, 50, "Fari-Wari", fari));
        assert_eq!(s.quest_log.status(6, 44), ql::Status::Accepted);
        assert!(!chain_talk(s, 50, "Fari-Wari", fari), "neither general yet");
        assert!(chain_talk(s, 48, "Gaweesh", gaweesh));
        assert!(chain_talk(s, 48, "Talhaal", talhaal));
        assert_eq!(
            (s.quest_log.status(6, 45), s.quest_log.status(6, 46)),
            (ql::Status::Accepted, ql::Status::Accepted)
        );
        // Fari-Wari's scene of the Fist comes before the Leypoint.
        assert!(s.craft_give(2461, 1) && s.craft_give(2462, 1));
        assert!(!chain_talk(s, 51, "Leypoint", leypoint));
        assert!(chain_talk(s, 50, "Fari-Wari", fari));
        assert_eq!(s.quest_log.status(6, 44), ql::Status::Accepted);
        assert!(chain_talk(s, 51, "Giwahb Watchtower", tower));
        assert_eq!(s.quest_log.status(6, 45), ql::Status::Completed);
        assert!(!chain_talk(s, 50, "Fari-Wari", fari), "one of two");
        assert!(chain_talk(s, 51, "Leypoint", leypoint));
        assert_eq!(s.quest_log.status(6, 46), ql::Status::Completed);
        assert_eq!((s.craft_held(2461), s.craft_held(2462)), (0, 0));
        assert!(s.titles.has(507) && s.titles.has(508));
        assert!(chain_talk(s, 50, "Fari-Wari", fari));
        assert_eq!(s.quest_log.status(6, 44), ql::Status::Completed);
        assert_eq!(s.craft_held(2187), 1, "Imperial Gold Piece");
        // Soothing Waters follows; its Fari-Wari steps play no scene (they
        // are on Whitegate's second table).
        assert!(chain_talk(s, 50, "Fari-Wari", fari));
        assert_eq!(s.quest_log.status(6, 47), ql::Status::Accepted);
        assert!(s
            .resident_talk
            .is_none_or(|c| !matches!(c.show, Show::Event { event: 894, .. })));
        // Embers of His Past's Mount Zhayolm steps wait for dusk.
        let embers = ql::chain(6, 48).unwrap();
        assert!(embers.steps[1].arrive && embers.steps[2].dusk);
        assert_eq!(embers.steps[5].gifts, vec![(2729, 1)]);
        assert_eq!(embers.steps[6].trade, vec![(2729, 1)]);
    }

    /// The Moonlit Path (Windurst 9): Leepe-Hoppe's second scene waits for
    /// the six avatar trials (`tally`), then Fenrir Prime stands in Full
    /// Moon Fountain until defeated, and the last talk pays the gil choice.
    #[test]
    fn the_moonlit_path_waits_for_the_six_trials_and_fenrir() {
        use crate::quest_spawns::Caller;
        let moonlit = ql::chain(2, 9).unwrap();
        let fenrir = moonlit.steps[2].monster.unwrap();
        let spawn = crate::quest_spawns::spawn(fenrir).unwrap();
        assert_eq!(
            (spawn.zone, spawn.name.as_str(), spawn.caller),
            (170, "Fenrir Prime", Caller::Quest(2, 9))
        );
        let mut h = host(238);
        let leepe = resident(238, "Leepe-Hoppe");
        let s = &mut h.state;
        let trials = [(5, 12), (1, 61), (5, 133), (5, 194), (0, 59), (4, 27)];
        let mut keep = trials.to_vec();
        keep.push((2, 9));
        others_done(s, &keep);
        // All three nations and Norg.
        for area in [2, 0, 1, 5] {
            assert!(!chain_talk(s, 238, "Leepe-Hoppe", leepe), "fame {area}");
            s.quest_log.add_fame(area, u16::MAX);
        }
        assert!(chain_talk(s, 238, "Leepe-Hoppe", leepe));
        assert_eq!(s.quest_log.status(2, 9), ql::Status::Accepted);
        for (log, id) in &trials[..5] {
            s.quest_log.mark(*log, *id, ql::Status::Completed);
            assert!(!chain_talk(s, 238, "Leepe-Hoppe", leepe), "five of six");
        }
        s.quest_log.mark(4, 27, ql::Status::Completed);
        assert!(chain_talk(s, 238, "Leepe-Hoppe", leepe));
        assert_eq!(s.quest_log.chain_hunts(fenrir), Some(moonlit));
        assert!(!chain_talk(s, 238, "Leepe-Hoppe", leepe), "Fenrir stands");
        defeated(s, fenrir);
        let gil = s.wallet.gil();
        assert!(chain_talk(s, 238, "Leepe-Hoppe", leepe));
        assert_eq!(s.quest_log.status(2, 9), ql::Status::Completed);
        assert_eq!(s.wallet.gil(), gil + 15_000);
        assert!(s.titles.has(287), "Heir of the New Moon");
    }

    /// Fistful of Fury (Jeuno 41): Vola takes a Nue Fang, a Morbolger Vine
    /// and a Dodo Skin; the vine comes from the quest-supply rule.
    #[test]
    fn fistful_of_fury_takes_three_notorious_monsters_items() {
        let mut h = host(238);
        let vola = resident(245, "Vola");
        let s = &mut h.state;
        // Morbolger stands in Ordelle's Caves (field spawn revision 29) and
        // drops its vine, so no shop stands in for it.
        assert!(crate::field_drops::yields(1012));
        assert!(!crate::lsb_shops::quest_supply(
            crate::inventory::Item::MorbolgerVine
        ));
        s.quest_log.add_fame(5, u16::MAX);
        assert!(
            !chain_talk(s, 245, "Vola", vola),
            "needs Silence of the Rams"
        );
        s.quest_log.mark(1, 48, ql::Status::Completed);
        assert!(chain_talk(s, 245, "Vola", vola));
        assert_eq!(s.quest_log.status(3, 41), ql::Status::Accepted);
        assert!(s.craft_give(1012, 1) && s.craft_give(1013, 1));
        assert!(!chain_talk(s, 245, "Vola", vola), "two of three");
        assert!(s.craft_give(1014, 1));
        assert!(chain_talk(s, 245, "Vola", vola));
        assert_eq!(s.quest_log.status(3, 41), ql::Status::Completed);
        assert!(s.titles.has(163), "Brown Belt");
    }

    /// A point of `content/lsb/quest-points.tsv` by zone and name.
    fn point(zone: u16, name: &str) -> u32 {
        ql::points()
            .iter()
            .find(|p| p.zone == zone && p.name == name)
            .unwrap()
            .id
    }

    /// A host of `zone` with one monster `name` (a `fell` step's kind).
    fn with_monster(zone: u16, id: u32, name: &str) -> Authority {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap()
            .scene;
        let actor = crate::area::Actor {
            id,
            source_row: id & 0xfff,
            name: name.into(),
            home: Vec3::new(8., 0., 8.),
            radius: 0.3,
            height: 1.8,
            role: crate::area::Role::Interactable,
        };
        let area = std::sync::Arc::new(
            crate::area::Definition::new_with_spawn(
                crate::area::Binding {
                    scene,
                    area_ordinal: zone,
                    entity_slot: 6964,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![actor],
                Vec3::new(0., 0., 1.5),
            )
            .unwrap(),
        );
        Authority::new_area(
            CollisionWorld::new([
                [[-200., 0., -200.], [200., 0., 200.], [200., 0., -200.]],
                [[-200., 0., -200.], [-200., 0., 200.], [200., 0., 200.]],
            ]),
            Vec2::new(0., 1.5),
            scene,
            area,
        )
        .unwrap()
    }

    /// Heaven Cent (Windurst 49, client only): Ropunono's offer, an Ahriman
    /// Lens, a Wight's Rusty Key for the Iron Door's Shelling Piece, then
    /// the piece for 4,800 gil and Night Sky Navigator.
    #[test]
    fn heaven_cent_passes_a_key_and_a_coin_through_the_pouch() {
        let ropunono = resident(238, "Ropunono");
        let door = point(198, "Iron Door");
        let mut h = host(238);
        let s = &mut h.state;
        assert!(chain_talk(s, 238, "Ropunono", ropunono));
        assert_eq!(s.quest_log.status(2, 49), ql::Status::Accepted);
        assert!(!chain_talk(s, 238, "Ropunono", ropunono), "the lens");
        assert!(s.craft_give(557, 1));
        assert!(chain_talk(s, 238, "Ropunono", ropunono));
        assert_eq!(s.craft_held(557), 0);
        assert!(!chain_talk(s, 198, "Iron Door", door), "the key");
        let mut maze = with_monster(198, 0x010c_6010, "Wight");
        maze.state.quest_log = s.quest_log;
        maze.state.wallet = s.wallet;
        defeated(&mut maze.state, 0x010c_6010);
        assert_eq!(maze.state.quest_log.pouch(543), 1, "Rusty Key");
        let s = &mut maze.state;
        assert!(chain_talk(s, 198, "Iron Door", door));
        assert_eq!((s.quest_log.pouch(543), s.quest_log.pouch(545)), (0, 1));
        let gil = s.wallet.gil();
        assert!(chain_talk(s, 238, "Ropunono", ropunono));
        assert_eq!(s.quest_log.status(2, 49), ql::Status::Completed);
        assert_eq!(s.wallet.gil(), gil + 4800);
        assert!(s.titles.has(131), "Night Sky Navigator");
    }

    /// Babban Ny Mheillea (Windurst 95, client only): Khoto Rokkorah's
    /// story, the three Peculiar Rootprints (Rolanberry Fields [S] by
    /// arrival), her second half and Babban's Traveling Companion.
    #[test]
    fn babban_ny_mheillea_follows_three_rootprints() {
        let khoto = resident(238, "Khoto Rokkorah");
        let mut h = host(238);
        assert!(chain_talk(&mut h.state, 238, "Khoto Rokkorah", khoto));
        let babban = ql::chain(2, 95).unwrap();
        let mut rolanberry = host(91);
        rolanberry.state.quest_log = h.state.quest_log;
        arrive(&mut rolanberry.state);
        assert_eq!(rolanberry.state.quest_log.steps_done(babban), 2);
        assert_eq!(
            rolanberry.state.maw_event.map(|e| (e.0, e.1)),
            Some((91, 5))
        );
        let s = &mut rolanberry.state;
        assert!(!chain_talk(s, 238, "Khoto Rokkorah", khoto));
        let gustaberg = point(88, "Peculiar Rootprints");
        assert!(chain_talk(s, 88, "Peculiar Rootprints", gustaberg));
        let meriphataud = point(97, "Peculiar Rootprints");
        assert!(chain_talk(s, 97, "Peculiar Rootprints", meriphataud));
        assert!(chain_talk(s, 238, "Khoto Rokkorah", khoto));
        assert_eq!(s.quest_log.status(2, 95), ql::Status::Completed);
        assert!(s.titles.has(595));
    }

    /// All by Myself (Bastok 76, client only): Marin's offer, Dangruf Wadi,
    /// then 1,500 gil and Ken's Escort Award.
    #[test]
    fn all_by_myself_is_marins_offer_dangruf_wadi_and_her_thanks() {
        let marin = resident(235, "Marin");
        let mut h = host(235);
        assert!(!chain_talk(&mut h.state, 235, "Marin", marin), "fame 2");
        h.state.quest_log.add_fame(1, 50);
        assert!(chain_talk(&mut h.state, 235, "Marin", marin));
        assert!(!chain_talk(&mut h.state, 235, "Marin", marin), "the wadi");
        let mut wadi = host(191);
        wadi.state.quest_log = h.state.quest_log;
        wadi.state.wallet = h.state.wallet;
        arrive(&mut wadi.state);
        let s = &mut wadi.state;
        let gil = s.wallet.gil();
        assert!(chain_talk(s, 235, "Marin", marin));
        assert_eq!(s.quest_log.status(1, 76), ql::Status::Completed);
        assert_eq!(s.wallet.gil(), gil + 1500);
        assert!(s.quest_log.has_key(993), "Ken's Escort Award");
    }

    /// Fisherman's Heart (Other Areas 11, client only), Mithran Delicacies
    /// (Other Areas 97) and Forest for the Trees (San d'Oria 118): an offer
    /// and the goods asked for (a tuna; a siredon and 100 gil; five logs,
    /// handed back).
    #[test]
    fn three_client_quests_take_fish_gil_and_logs() {
        let mut h = host(249);
        let s = &mut h.state;
        let katsunaga = resident(249, "Katsunaga");
        assert!(!chain_talk(s, 249, "Katsunaga", katsunaga), "fame 2");
        s.quest_log.add_fame(2, 50);
        assert!(chain_talk(s, 249, "Katsunaga", katsunaga));
        assert!(s.fish_give(4480, 1));
        assert!(chain_talk(s, 249, "Katsunaga", katsunaga));
        assert_eq!(s.quest_log.status(4, 11), ql::Status::Completed);
        assert_eq!(s.fish_held(4480), 0);

        let anguenet = resident(2, "Anguenet");
        let lourdaude = resident(2, "Lourdaude");
        assert!(chain_talk(s, 2, "Anguenet", anguenet));
        assert!(!chain_talk(s, 2, "Lourdaude", lourdaude), "the siredon");
        assert!(s.fish_give(5126, 1));
        assert!(chain_talk(s, 2, "Lourdaude", lourdaude));
        assert!(!chain_talk(s, 2, "Lourdaude", lourdaude), "100 gil");
        assert!(s.wallet.credit(150));
        let gil = s.wallet.gil();
        assert!(chain_talk(s, 2, "Lourdaude", lourdaude));
        assert_eq!(s.quest_log.status(4, 97), ql::Status::Completed);
        assert_eq!(s.wallet.gil(), gil - 100);

        let ramua = resident(231, "Ramua");
        assert!(chain_talk(s, 231, "Ramua", ramua));
        assert_eq!(s.craft_held(1021), 1, "a hatchet");
        let logs = [688, 698, 696, 695, 693];
        for log in &logs[..4] {
            assert!(s.craft_give(*log, 1));
        }
        assert!(!chain_talk(s, 231, "Ramua", ramua), "four of five");
        assert!(s.craft_give(693, 1));
        assert!(chain_talk(s, 231, "Ramua", ramua));
        assert_eq!(s.quest_log.status(0, 118), ql::Status::Completed);
        assert!(logs.iter().all(|l| s.craft_held(*l) == 1), "handed back");
    }

    /// The Firebloom Tree (Outlands 1, client only): Soun Abralah, the four
    /// roots' vines, three Flame Spouts, the blessed root, 5,000 gil.
    #[test]
    fn the_firebloom_tree_visits_its_roots_and_the_flame_spouts() {
        let soun = resident(250, "Soun Abralah");
        let mut h = host(250);
        let s = &mut h.state;
        assert!(!chain_talk(s, 250, "Soun Abralah", soun), "Kazham fame 6");
        s.quest_log.add_fame(2, u16::MAX);
        assert!(chain_talk(s, 250, "Soun Abralah", soun));
        let spout = point(205, "Flame Spout 1");
        assert!(!chain_talk(s, 205, "Flame Spout 1", spout), "vines first");
        for n in 1..=4 {
            let name = format!("Firebloom Tree Root {n}");
            assert!(chain_talk(s, 123, &name, point(123, &name)), "{name}");
        }
        for n in 1..=3 {
            let name = format!("Flame Spout {n}");
            assert!(chain_talk(s, 205, &name, point(205, &name)), "{name}");
        }
        let root = point(123, "Firebloom Tree Root 4");
        assert!(chain_talk(s, 123, "Firebloom Tree Root 4", root));
        assert!(matches!(
            s.resident_talk.unwrap().show,
            Show::Event { event: 20, .. }
        ));
        let gil = s.wallet.gil();
        assert!(chain_talk(s, 250, "Soun Abralah", soun));
        assert_eq!(s.quest_log.status(5, 1), ql::Status::Completed);
        assert_eq!(s.wallet.gil(), gil + 5000);
    }

    /// The Search for Goldmane (Outlands 200, client only): Zoriboh,
    /// Quelveuiat, Riverne - Site A01 (a vulture's Copper Key for the
    /// Trunk), Vladinek, the Weathered Boat twice, Zoriboh: 3,000 gil, the
    /// Deluxe Carbine and Rookie Hero Instructor.
    #[test]
    fn the_search_for_goldmane_crosses_five_areas() {
        let zoriboh = resident(247, "Zoriboh");
        let quelveuiat = resident(26, "Quelveuiat");
        let mut h = host(247);
        assert!(
            !chain_talk(&mut h.state, 247, "Zoriboh", zoriboh),
            "after Chasing Dreams"
        );
        h.state.quest_log.mark(5, 199, ql::Status::Completed);
        assert!(chain_talk(&mut h.state, 247, "Zoriboh", zoriboh));
        assert!(chain_talk(&mut h.state, 26, "Quelveuiat", quelveuiat));
        assert_eq!(
            h.state.quest_log.status(4, 64),
            ql::Status::Available,
            "Goldmane moves on before A Hard Day's Knight begins"
        );
        let mut riverne = with_monster(30, 0x0101_e010, "Riverne Vulture");
        riverne.state.quest_log = h.state.quest_log;
        riverne.state.wallet = h.state.wallet.prepare();
        arrive(&mut riverne.state);
        assert_eq!(riverne.state.maw_event.map(|e| (e.0, e.1)), Some((30, 40)));
        defeated(&mut riverne.state, 0x0101_e010);
        let s = &mut riverne.state;
        assert_eq!(s.quest_log.pouch(1665), 1, "Copper Key");
        assert!(chain_talk(s, 30, "Trunk", point(30, "Trunk")));
        assert_eq!(s.quest_log.pouch(1665), 0);
        assert!(chain_talk(s, 237, "Vladinek", resident(237, "Vladinek")));
        let boat = point(4, "Weathered Boat");
        assert!(chain_talk(s, 4, "Weathered Boat", boat));
        assert!(chain_talk(s, 4, "Weathered Boat", boat));
        let gil = s.wallet.gil();
        assert!(chain_talk(s, 247, "Zoriboh", zoriboh));
        assert_eq!(s.quest_log.status(5, 200), ql::Status::Completed);
        assert_eq!(s.wallet.gil(), gil + 3000);
        assert_eq!(s.craft_held(17274), 1, "Deluxe Carbine");
        assert!(s.titles.has(372));
    }

    /// Rat Race and Not Meant to Be pay LandSandBoat's Imperial coins on
    /// their last step.
    #[test]
    fn rat_race_and_not_meant_to_be_pay_imperial_coins() {
        let rat = ql::chain(6, 66).unwrap();
        assert_eq!(
            rat.steps.last().unwrap().gifts,
            vec![(2187, 2), (2186, 2), (2185, 3)]
        );
        let not_meant = ql::chain(6, 64).unwrap();
        assert_eq!(not_meant.steps.last().unwrap().gifts, vec![(2187, 3)]);
        let mut h = host(53);
        let s = &mut h.state;
        for _ in 0..not_meant.steps.len() - 1 {
            s.quest_log.advance(not_meant);
        }
        let last = not_meant.steps.last().unwrap();
        let actor = crate::lsb_npcs::rows()
            .iter()
            .find(|r| r.zone == last.zone && r.name == last.target)
            .map_or_else(|| point(last.zone, &last.target), |r| r.id);
        assert!(chain_talk(s, last.zone, &last.target, actor));
        assert_eq!(s.quest_log.status(6, 64), ql::Status::Completed);
        assert_eq!(s.craft_held(2187), 3);
    }
}
