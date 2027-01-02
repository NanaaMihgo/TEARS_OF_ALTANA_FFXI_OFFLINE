//! The expansion missions' beats carried out (`crate::story_beats`): a talk,
//! an arrival, a spot walked to or a fight won marks its beat, hands over its
//! key items and names its owned event; the last one completes the mission.
//!
//! The beats are played where the whole game is loaded
//! ([`Authority::with_content_policies`]). A mission without rows, and a
//! catalog without the later chapters, keeps the speakers of
//! `zilart_actions`, `cop_actions` and `toau_actions`.
//!
//! ENGINE: some of the fights' monsters stand away from the entrance the
//! client shows (the area plans staged them before the entrances had their
//! own places), and some stand where nobody can walk. The character is
//! carried to them while the fight is open ([`tick`]) and, from an arena
//! nobody can walk out of, back to the entrance when it closes. A character
//! saved in such a place by an earlier build is carried out the same way.
use super::*;
use crate::battle::Kind as Log;
use crate::story_beats::{self as sb, Beat, Kind, Line, Passage};

/// The part of the beats that is never saved.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Session {
    /// The whole game is loaded: the beats are played.
    pub(super) available: bool,
    /// The character has stood clear of every teleporter since the last one
    /// took it (or since it arrived).
    clear: bool,
    /// How many ticks the character has stood on the wrong side of a fight's
    /// entrance.
    astray: u16,
    /// Where a fight just won leaves the character, and the ticks left.
    leave: Option<(Vec3, u16)>,
}

impl Session {
    /// A new arrival or a loaded save.
    pub(super) fn arrived(&mut self) {
        (self.clear, self.astray, self.leave) = (false, 0, None);
    }
}

/// How far from a fight's monsters the character still counts as with them.
const WITH_THEM: f32 = 45.;
const LEVEL: f32 = 20.;
/// Ticks before the character is carried to an open fight, and out of a
/// closed one (the last blow and the spoils are seen first).
const CARRY_IN: u16 = 30;
const CARRY_OUT: u16 = 240;

const BLOCKED: &str = "The way is blocked. Try again in a moment.";

impl Authority {
    /// The beats are played: every area, person and fight they name is in
    /// this catalog. Set with the other content policies, before creation or
    /// restore.
    pub(super) fn with_story_beats(mut self, present: bool) -> Self {
        self.state.story.available = present;
        self.refresh_task_pages();
        self
    }
}

impl State {
    /// What `line` asks for next, in the engine's words; `None` while its
    /// mission in progress is not played by beats.
    pub fn story_next(&self, line: Line) -> Option<&'static str> {
        open(self, line)
            .into_iter()
            .find(|b| !b.extra)
            .map(|b| b.text)
    }

    /// The beats `line` is open at now (none while its mission in progress is
    /// not played by beats).
    pub fn story_open(&self, line: Line) -> Vec<&'static Beat> {
        open(self, line)
    }

    /// Whether a mission battlefield of an expansion line is under way.
    pub fn battlefield_open(&self) -> bool {
        Line::ALL
            .into_iter()
            .any(|line| active_field(self, line).is_some())
    }

    /// Whether the sea's ways are the client's own zone lines, walked.
    pub fn sea_on_foot(&self) -> bool {
        on(self, Line::Promathia)
    }

    /// The Promathia missions completed, as the ways of the sea count them:
    /// Garden of Antiquity ends inside the Grand Palace of Hu'Xzoi, so its
    /// way opens once nothing is left to do in Al'Taieu.
    pub fn sea_progress(&self) -> u8 {
        let done = self.cop.completed();
        let inside = done == crate::mission_line::GARDEN_OF_ANTIQUITY
            && covers(self, Line::Promathia)
            && with(self, Line::Promathia, |p| {
                p.remaining()
                    .all(|b| b.zone == crate::promathia_zones::GRAND_PALACE_OF_HU_XZOI.area)
            });
        done + u8::from(inside)
    }
}

fn zone(state: &State) -> Option<u16> {
    state.area.as_ref().map(|a| a.binding().area_ordinal)
}

fn on(state: &State, line: Line) -> bool {
    state.story.available
        && state.career.campaign().is_some()
        && match line {
            Line::Zilart => state.zilart_available,
            Line::Promathia => state.cop_available,
            Line::AhtUrhgan => state.toau_missions,
        }
}

fn step(state: &State, line: Line) -> u8 {
    match line {
        Line::Zilart => state.zilart.completed(),
        Line::Promathia => state.cop.completed(),
        Line::AhtUrhgan => state.aht.completed(),
    }
}

/// Whether the mission in progress of `line` is played by its beats, and not
/// at the line's own speakers.
pub(super) fn covers(state: &State, line: Line) -> bool {
    on(state, line) && sb::covers(line, step(state, line))
}

fn with<R>(state: &State, line: Line, f: impl FnOnce(sb::Progress) -> R) -> R {
    let step = step(state, line);
    match line {
        Line::Zilart => {
            use crate::zilart_paradox::{AUTHORED, FOUGHT};
            let fields = &state.battlefields;
            let won = |i| {
                fields.won(i)
                    || [AUTHORED, FOUGHT].contains(&i)
                        && (fields.won(AUTHORED) || fields.won(FOUGHT))
            };
            f(sb::Progress {
                line,
                step,
                done: state.zilart.beats(),
                branches: 0,
                won: &won,
            })
        }
        Line::Promathia => {
            let view = cop_actions::completion_fields(state, &state.cop_battlefields);
            f(sb::Progress {
                line,
                step,
                done: state.cop.beats(),
                branches: state.cop.branches(),
                won: &|i| view.won(i),
            })
        }
        Line::AhtUrhgan => f(sb::Progress {
            line,
            step,
            done: state.aht.beats(),
            branches: 0,
            won: &|i| state.aht_battlefields.won(i),
        }),
    }
}

pub(super) fn open(state: &State, line: Line) -> Vec<&'static Beat> {
    if !covers(state, line) {
        return Vec::new();
    }
    with(state, line, |p| p.open())
}

/// Whether the mission in progress of `line` asks for more, its won fights
/// counted.
pub(super) fn remains(state: &State, line: Line) -> bool {
    covers(state, line) && with(state, line, |p| p.remaining().next().is_some())
}

fn active_field(state: &State, line: Line) -> Option<usize> {
    match line {
        Line::Zilart => state.battlefields.active_index(),
        Line::Promathia => state.cop_battlefields.active_index(),
        Line::AhtUrhgan => state.aht_battlefields.active_index(),
    }
}

fn say(state: &mut State, text: &'static str) {
    state
        .battle
        .push(state.clock.ticks(), Log::LimitBreakEvent(text));
}

/// Name owned event `event` of the loaded area for the presentation, as an
/// arrival's.
fn scene(state: &mut State, zone: u16, event: u16, params: [i32; 8]) {
    let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
    state.maw_event = Some((zone, event, serial, Some(params)));
}

/// Talking to (or examining) `actor`: the beat or the passage it is.
pub(super) fn talk(state: &mut State, actor: u32) -> Result<bool, String> {
    let Some(here) = zone(state) else {
        return Ok(false);
    };
    for line in Line::ALL {
        for b in open(state, line) {
            if (b.zone, b.actor) == (here, actor) && carry_out(state, b)? {
                // Its event is the answer; the next page waits for the next
                // talk.
                if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
                    npc.pages = vec![crate::lsb_talk::page(&npc.name)];
                }
                return Ok(true);
            }
        }
    }
    let Some(p) = passages(state).find(|p| p.actor == actor) else {
        return Ok(false);
    };
    take(state, p)?;
    Ok(true)
}

/// Arriving (or a save loaded) in the area: the scenes of the missions in
/// progress. One scene plays at a time, so nothing happens where another
/// one just began (`playing`), and the next arrival shows it.
pub(super) fn arrive(state: &mut State, playing: bool) -> Result<(), String> {
    state.story.arrived();
    let Some(here) = zone(state).filter(|_| !playing && state.health.hp > 0) else {
        return Ok(());
    };
    for line in Line::ALL {
        for b in open(state, line) {
            if b.zone == here && b.kind == Kind::Arrive && carry_out(state, b)? && b.event.is_some()
            {
                return Ok(());
            }
        }
    }
    Ok(())
}

/// Carry out beat `b`, one that is open now. `false` when it asks for
/// something the character does not have yet.
fn carry_out(state: &mut State, b: &'static Beat) -> Result<bool, String> {
    if let Kind::Fight(field) = b.kind {
        return fight(state, b, field);
    }
    // What an item is handed over for may be held already (Jody's acid, a key
    // item of earlier builds).
    let item = b
        .item
        .filter(|_| b.gives.is_empty() || !b.gives.iter().all(|k| state.key_items.has(*k)));
    let asks = b.rank > state.own_rank()
        || b.needs.iter().any(|k| !state.key_items.has(*k))
        || b.pay > state.wallet.gil()
        || item.is_some_and(|i| super::quest_log_actions::held(state, i) == 0);
    if asks {
        if b.kind == Kind::Talk {
            say(state, b.text);
        }
        return Ok(false);
    }
    if let Some(gift) = b.gift {
        // The room first: nothing is handed over in part.
        if !state.fish_give(gift, 1) {
            say(state, "Make room in your bag, then come back.");
            return Ok(false);
        }
        if let Ok(item) = crate::inventory::Item::decode(u32::from(gift)) {
            state
                .battle
                .push(state.clock.ticks(), Log::RewardObtained { item, count: 1 });
        }
    }
    if let Some(item) = item {
        state.fish_take(item, 1);
    }
    if b.pay > 0 {
        state.wallet.debit(b.pay);
    }
    for k in &b.takes {
        state.key_items.take(*k);
    }
    for k in &b.gives {
        grant(state, *k);
    }
    if b.gil > 0 {
        state.wallet.credit(b.gil);
    }
    if b.branch != 0 {
        state.cop.mark(b.branch)?;
    }
    // The last of several that come in any order shows their closing scene.
    let closes = !open(state, b.line)
        .iter()
        .any(|o| !o.extra && o.bit != b.bit && (o.track, o.order) == (b.track, b.order));
    let event = b.last.filter(|_| closes).or(b.event);
    match b.line {
        Line::Zilart => state.zilart.mark_beat(b.bit),
        Line::Promathia => state.cop.mark_beat(b.bit),
        Line::AhtUrhgan => state.aht.mark_beat(b.bit),
    }
    if let Some(event) = event {
        let mut params = b.params;
        if b.nation {
            let who = cop_actions::who(state);
            (params[0], params[1]) = (who.nation, i32::from(who.shadow_lord));
        }
        if b.kind == Kind::Arrive {
            scene(state, b.zone, event, params);
        } else if b.second {
            let table = crate::aht_urhgan_events::SECOND_TABLE;
            let cue = crate::sandoria_events::table_cue(b.zone, table, event, params);
            sandoria_event_actions::play(state, cue);
        } else {
            let cue = crate::sandoria_events::cue(b.zone, event, params);
            sandoria_event_actions::play(state, cue);
        }
    }
    if !settle(state, b.line)? && !b.extra {
        next(state, b.line);
    }
    Ok(true)
}

/// Tell what the line asks for next.
fn next(state: &mut State, line: Line) {
    for b in open(state, line).into_iter().filter(|b| !b.extra).take(3) {
        say(state, b.text);
    }
}

/// Complete the mission in progress of `line` once nothing is left to do.
pub(super) fn settle(state: &mut State, line: Line) -> Result<bool, String> {
    if !covers(state, line) || remains(state, line) {
        return Ok(false);
    }
    let step = step(state, line);
    let mut keys = state.key_items;
    let done = match line {
        Line::Zilart => state.zilart.complete(&mut keys, &state.battlefields)?,
        Line::Promathia => {
            let view = cop_actions::completion_fields(state, &state.cop_battlefields);
            state.cop.complete(&mut keys, &view)?
        }
        Line::AhtUrhgan => state.aht.complete(&mut keys, &state.aht_battlefields)?,
    };
    if !done {
        // A key item the mission spends is missing: say what blocks it.
        say(state, "A key item this mission needs is missing.");
        return Ok(false);
    }
    state.key_items = keys;
    state
        .battle
        .push(state.clock.ticks(), Log::StoryMission { line, step });
    next(state, line);
    Ok(true)
}

fn grant(state: &mut State, key: crate::key_items::KeyItem) {
    if state.key_items.grant(key) {
        state
            .battle
            .push(state.clock.ticks(), Log::StoryKeyItem(key));
    }
}

/// Battlefield `field` of `line` was just won (its record says so): the mission
/// completes, or goes on with what follows the fight. `false` where the
/// mission is not played by beats.
pub(super) fn won(state: &mut State, line: Line, field: usize) -> Result<bool, String> {
    if !covers(state, line) {
        return Ok(false);
    }
    let step = step(state, line);
    for b in sb::of(line, step) {
        if matches!(b.kind, Kind::Fight(f) if f == field) {
            for k in &b.gives {
                grant(state, *k);
            }
            if let Some(after) = b.after.filter(|_| !b.sealed) {
                state.story.leave = Some((after, CARRY_OUT));
            }
        }
    }
    if !settle(state, line)? {
        next(state, line);
    }
    Ok(true)
}

/// Examining a fight's entrance: it opens, or goes on.
fn fight(state: &mut State, b: &'static Beat, field: usize) -> Result<bool, String> {
    if active_field(state, b.line) == Some(field) {
        // Inside already: the tick carries the character back to it.
        return Ok(b.line.fields()[field].fought());
    }
    if b.needs.iter().any(|k| !state.key_items.has(*k)) {
        say(state, b.text);
        return Ok(false);
    }
    if let Some(event) = b.event {
        // A teleporter pad asks first, as a passage does.
        scene(state, b.zone, event, b.params);
        event_answer_actions::expect(
            state,
            b.actor,
            crate::event_answer::Keeps::Is(0),
            crate::event_answer::Otherwise::StoryFight(
                sb::beats()
                    .iter()
                    .position(|o| std::ptr::eq(o, b))
                    .ok_or("A fight of no table")?,
            ),
        );
        return Ok(true);
    }
    open_fight(state, b, field)
}

/// The answer at the teleporter pad of the fight of beat `row`: the fight
/// opens, and the host carries the character into its arena.
pub(super) fn pad_answered(state: &mut State, row: usize, keep: bool) {
    state.conversation.close();
    let Some(b) = sb::beats().get(row).filter(|_| keep) else {
        return;
    };
    let (Kind::Fight(field), true) = (b.kind, open(state, b.line).contains(&b)) else {
        return;
    };
    if open_fight(state, b, field).is_err() {
        say(state, BLOCKED);
    }
}

fn open_fight(state: &mut State, b: &'static Beat, field: usize) -> Result<bool, String> {
    let opened = match b.line {
        Line::Zilart => zilart_actions::open_field(state, field)?,
        Line::Promathia => cop_actions::enter(state, field)?,
        Line::AhtUrhgan => toau_actions::open_field(state, field),
    };
    if !opened {
        say(state, b.text);
    }
    Ok(opened)
}

/// The passages of the loaded area open to the character.
fn passages(state: &State) -> impl Iterator<Item = &'static Passage> {
    let here = zone(state).filter(|_| state.story.available);
    let at = Line::ALL.map(|l| if on(state, l) { step(state, l) } else { 0 });
    sb::passages().iter().filter(move |p| {
        let (line, from, until) = p.open;
        Some(p.zone) == here && (from..until).contains(&at[line as usize])
    })
}

/// A passage taken: its event asks first, where it has one.
fn take(state: &mut State, p: &'static Passage) -> Result<(), String> {
    let Some(event) = p.event else {
        return carry(state, p.to, p.heading);
    };
    scene(state, p.zone, event, [0; 8]);
    event_answer_actions::expect(
        state,
        p.actor,
        crate::event_answer::Keeps::Is(0),
        crate::event_answer::Otherwise::StoryPassage(
            sb::passages()
                .iter()
                .position(|o| std::ptr::eq(o, p))
                .ok_or("A passage of no table")?,
        ),
    );
    Ok(())
}

/// The answer to the question of passage `row` (`None`: the event could not
/// be played, and the way is taken).
pub(super) fn answered(state: &mut State, row: usize, option: Option<i32>) {
    state.conversation.close();
    let Some(asked) = sb::passages().get(row) else {
        return;
    };
    let option = option.unwrap_or(asked.answer);
    let Some(p) = passages(state).find(|p| {
        (p.zone, p.actor, p.at, p.event) == (asked.zone, asked.actor, asked.at, asked.event)
            && p.answer == option
    }) else {
        return;
    };
    if carry(state, p.to, p.heading).is_err() {
        say(state, BLOCKED);
    }
}

/// Set the character down at `to`, on the floor nearest it.
fn carry(state: &mut State, to: Vec3, heading: f32) -> Result<(), String> {
    let Some(at) = clear_spot(state, to) else {
        say(state, BLOCKED);
        return Ok(());
    };
    state.move_battlefield_player(at, at);
    state.player.heading = heading;
    state.story.arrived();
    pet_actions::local_arrival(state)
}

/// A free spot at `at` or a few steps around it.
fn clear_spot(state: &State, at: Vec3) -> Option<Vec3> {
    let level = [0., 1.2, -1.2, 2.4, -2.4, 3.6, -3.6];
    (0..=12).find_map(|ring| {
        let turns = if ring == 0 { 1 } else { 16 };
        (0..turns).find_map(|turn| {
            let way = Vec2::from_angle(turn as f32 * std::f32::consts::TAU / turns as f32)
                * ring as f32
                * 0.5;
            level
                .into_iter()
                .find_map(|up| state.supported_battlefield_pose(at + Vec3::new(way.x, up, way.y)))
        })
    })
}

/// Where the monsters of a fight stand, if the loaded area holds them.
fn monsters(state: &State, b: &Beat) -> Option<Vec<Vec3>> {
    let Kind::Fight(field) = b.kind else {
        return None;
    };
    let area = state.area.as_ref()?;
    let spots = b.line.fields()[field]
        .opponents
        .iter()
        .map(|o| area.actor(o.id).map(|a| a.home))
        .collect::<Option<Vec<_>>>()?;
    (!spots.is_empty()).then_some(spots)
}

fn among(at: Vec3, spots: &[Vec3]) -> bool {
    spots
        .iter()
        .any(|s| s.xz().distance(at.xz()) <= WITH_THEM && (s.y - at.y).abs() <= LEVEL)
}

/// A start in sight of the monsters: the arena's own, else a clear spot a
/// few steps from them.
fn start(state: &State, spots: &[Vec3]) -> Option<(Vec3, Vec3)> {
    let middle = spots.iter().sum::<Vec3>() / spots.len() as f32;
    state
        .arena_start_at(spots)
        .filter(|(at, _)| among(*at, spots))
        .or_else(|| {
            [14., 12., 10., 16., 18., 8., 6., 20.]
                .into_iter()
                .flat_map(|radius| (0..32).map(move |turn| (radius, turn)))
                .find_map(|(radius, turn)| {
                    let way = Vec2::from_angle(turn as f32 * std::f32::consts::TAU / 32.) * radius;
                    let at = [0., 1., -1., 2., -2.].into_iter().find_map(|up| {
                        state.supported_battlefield_pose(middle + Vec3::new(way.x, up, way.y))
                    })?;
                    spots
                        .iter()
                        .all(|s| {
                            state
                                .collision
                                .segment_hit(at + Vec3::Y, *s + Vec3::Y)
                                .is_none()
                        })
                        .then_some((at, middle))
                })
        })
}

/// A fight that is not the line's holds the character (an orb battlefield, a
/// nation mission's).
fn elsewhere(state: &State) -> bool {
    state.arena_wait.is_some()
        || state.battle_group.active()
        || state.stars.inside()
        || state.puppetmaster_instance.active()
        || bcnm_actions::inside(state)
}

/// Each tick: the spots walked to, the teleporters, and the fights the
/// character is carried to and from.
pub(super) fn tick(state: &mut State) -> Result<(), String> {
    if !state.story.available
        || state.health.hp == 0
        || state.career.campaign().is_none()
        || state.event_answer.is_some()
    {
        return Ok(());
    }
    let Some(here) = zone(state) else {
        return Ok(());
    };
    if let Some((to, left)) = state.story.leave {
        if state.practice.is_some_and(|r| r.active()) || elsewhere(state) {
            return Ok(());
        }
        state.story.leave = left.checked_sub(1).map(|left| (to, left));
        if state.story.leave.is_none() {
            carry(state, to, state.player.heading)?;
        }
        return Ok(());
    }
    follow_fights(state, here)?;
    if !state.clock.ticks().is_multiple_of(10)
        || state.conversation.is_open()
        || state.practice.is_some_and(|r| r.active())
    {
        return Ok(());
    }
    let at = state.player.position;
    let near = |spot: Vec3, radius: f32| {
        spot.xz().distance(at.xz()) <= radius && (spot.y - at.y).abs() <= 8.
    };
    let pad = Line::ALL
        .into_iter()
        .flat_map(|l| open(state, l))
        .find(|b| b.pad > 0. && b.zone == here && near(b.at, b.pad));
    let way = passages(state).find(|p| p.actor == 0 && near(p.at, p.radius));
    if way.is_none() && pad.is_none() {
        state.story.clear = true;
    } else if state.story.clear {
        state.story.clear = false;
        if let Some(p) = way {
            return take(state, p);
        }
        if let Some(b) = pad {
            return carry_out(state, b).map(|_| ());
        }
    }
    for line in Line::ALL {
        for b in open(state, line) {
            if b.zone == here && matches!(b.kind, Kind::Walk(r) if near(b.at, r)) {
                carry_out(state, b)?;
                return Ok(());
            }
        }
    }
    Ok(())
}

/// Carry the character to an open fight whose monsters stand elsewhere, and
/// out of a closed one it cannot walk out of.
fn follow_fights(state: &mut State, here: u16) -> Result<(), String> {
    let at = state.player.position;
    let carried = sb::beats()
        .iter()
        .filter(|b| b.carried && b.zone == here && on(state, b.line));
    for b in carried {
        let (Kind::Fight(field), Some(spots)) = (b.kind, monsters(state, b)) else {
            continue;
        };
        let inside = among(at, &spots);
        let open = active_field(state, b.line) == Some(field);
        if open == inside || !open && !b.sealed {
            continue;
        }
        if !open
            && (elsewhere(state) || Line::ALL.iter().any(|l| active_field(state, *l).is_some()))
        {
            continue;
        }
        state.story.astray += 1;
        if state.story.astray < if open { CARRY_IN } else { CARRY_OUT } {
            return Ok(());
        }
        if open {
            let Some((pose, face)) = start(state, &spots) else {
                return Err(format!("{}: no floor beside the monsters", b.name));
            };
            state.move_battlefield_player(pose, face);
            state.story.arrived();
            return pet_actions::local_arrival(state);
        }
        let won = step(state, b.line) > b.step || with(state, b.line, |p| (p.won)(field));
        let out = b.after.filter(|_| won).unwrap_or_else(|| {
            state
                .npcs
                .iter()
                .find(|n| n.id == b.actor)
                .map_or(b.at, |n| n.position)
        });
        return carry(state, out, state.player.heading);
    }
    state.story.astray = 0;
    Ok(())
}

/// The people and objects of the missions stand at their retail places, also
/// those an area plan put elsewhere, unless nobody can walk to them there.
pub(super) fn move_to_posts(collision: &CollisionWorld, zone: u16, npcs: &mut [Npc]) {
    for (id, _, at) in sb::actors(zone) {
        let Some(npc) = npcs.iter_mut().find(|n| n.id == id) else {
            continue;
        };
        if npc.position.xz().distance(at.xz()) < 3.
            || at == Vec3::ZERO
            || crate::lsb_npcs::OUT_OF_REACH.contains(&id)
        {
            continue;
        }
        if let Some(spot) = crate::quest_log::stand(collision, [at.x, -at.y, at.z]) {
            npc.position = spot;
        }
    }
}

/// What is examined for the beats and the passages in `zone`, where no
/// resident, point or marker of another table is that actor: undrawn talk
/// targets, silent until they are asked for.
pub(super) fn markers(collision: &CollisionWorld, zone: u16) -> Vec<Npc> {
    let mut out: Vec<Npc> = Vec::new();
    for (id, name, at) in sb::actors(zone) {
        if out.iter().any(|n| n.id == id) || crate::lsb_npcs::row(id).is_some() {
            continue;
        }
        // The points table's rule, which takes the server frame.
        if let Some(position) = crate::quest_log::stand(collision, [at.x, -at.y, at.z]) {
            out.push(Npc {
                id,
                name: name.to_owned(),
                position,
                pages: Vec::new(),
            });
        }
    }
    out
}

/// Whether stand-in `id` stays away: the beats are played without it.
pub(super) fn hidden(state: &State, id: u32) -> bool {
    state.story.available && state.career.campaign().is_some() && sb::stand_in(id)
}

/// What the pages depend on, with the lines' own views.
pub(super) fn view(state: &State) -> [(u8, u32); 3] {
    [
        (state.zilart.completed(), state.zilart.beats()),
        (state.cop.completed(), state.cop.beats()),
        (state.aht.completed(), state.aht.beats()),
    ]
}

/// The pages of the beats' people and points, after every other rule: one
/// that is asked for now says what the mission wants of it, the speakers the
/// beats replace say where to go, and one that is not asked for any more
/// gets its own page back.
pub(super) fn refresh_pages(state: &mut State) {
    let Some(area) = state
        .area
        .clone()
        .filter(|_| state.story.available && state.career.campaign().is_some())
    else {
        return;
    };
    let (here, room) = (area.binding().area_ordinal, area.binding().scene);
    let mut wanted: Vec<(u32, &'static str)> = Vec::new();
    for line in Line::ALL.into_iter().filter(|l| covers(state, *l)) {
        let now = open(state, line);
        wanted.extend(
            now.iter()
                .filter(|b| b.zone == here && b.actor != 0)
                .map(|b| (b.actor, b.text)),
        );
        let Some(next) = now.iter().find(|b| !b.extra) else {
            continue;
        };
        for npc in &state.npcs {
            let speaks = match line {
                Line::Zilart => crate::zilart_missions::for_actor(room, npc.id).is_some(),
                Line::Promathia => crate::cop_missions::speaks(room, npc.id),
                Line::AhtUrhgan => crate::toau_missions::speaks(room, npc.id),
            };
            if speaks && !wanted.iter().any(|(id, _)| *id == npc.id) {
                wanted.push((npc.id, next.text));
            }
        }
    }
    let ways: Vec<u32> = passages(state).map(|p| p.actor).collect();
    for npc in &mut state.npcs {
        if let Some((_, text)) = wanted.iter().find(|(id, _)| *id == npc.id) {
            npc.pages = vec![(*text).to_owned()];
        } else if sb::is_actor(npc.id) {
            let stale =
                matches!(&npc.pages[..], [one] if sb::beats().iter().any(|b| b.text == one));
            if stale {
                npc.pages.clear();
            }
            let resident = crate::lsb_talk::talk(npc.id).is_some();
            if npc.pages.is_empty() && (resident || ways.contains(&npc.id)) {
                npc.pages = vec![crate::lsb_talk::page(&npc.name)];
            }
        }
    }
}
