//! Rise of the Zilart missions driven through the ordinary Interact command:
//! speaking to a stage's speaker in its scene completes the current
//! `mission_line` step once, grants its key items and logs it. A battlefield
//! step's speaker is its entrance: the first examine enters the battlefield
//! (`battlefield::Record::enter`, timed). Where the battlefield stages
//! opponents, entering wakes them at their homes (fresh, full HP) and the
//! battlefield is won only when the last of them is defeated through the
//! ordinary combat round (`defeat`, called from the shared victory path); the
//! win completes the step and its key items in the same commit. The
//! battlefields without staged opponents keep the 26S authored outcome: the
//! second examine settles them. The timer expiring or being knocked out
//! inside is a loss, which also stops any fight against an opponent; nothing
//! is granted and the entrance can be examined again.
//!
//! A battlefield whose opponents wait in a separate arena zone
//! (`battlefield::Battlefield::arena`) opens the same way at its entrance,
//! but nothing is woken there: the host carries the player into the arena
//! through its typed passage (`zilart_zones::battlefield_transfer`), wakes the
//! opponents on that arrival (`battlefield::wake_arena`) and, once the
//! battlefield closes, carries the player back to the entrance zone. Leaving
//! the arena by other means (home point, warp) does not forfeit it, as for
//! the same-zone battlefields: the timer keeps running and the entrance
//! carries the player back in while it is open.
//!
//! Apocalypse Nigh (step 19) has two battlefields from checkpoint 27R: the
//! authored outcome (index 6) everywhere the catalog lacks
//! `zilart-paradox.rules`, and the Empyreal Paradox fight against
//! Kam'lanaut and Eald'narche (index 7, `zilart_paradox`) where it has it.
//! There the Pincerstone waits until Chains of Promathia 8-4 Dawn is
//! complete (retail needs 8-4), then opens the fight; a save holding the
//! authored record open is still settled there, and a save that won it
//! stays valid.
use super::*;

impl Authority {
    /// Trusted catalog capability; set before creation or restore, like the
    /// other content policies. Never a client command or saved grant.
    pub fn with_zilart_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Rise of the Zilart before creation or restore".into());
        }
        if available {
            crate::zilart_missions::validate_definition()?;
        }
        self.state.zilart_available = available;
        self.refresh_task_pages();
        Ok(self)
    }
    /// The one place the catalog-selected post-Puppetmaster job policies and
    /// the Zilart policy reach an authority. The shared content loader calls
    /// it after the Bard primitive/tempo/hostile/sleep/enfeebling policies.
    pub fn with_content_policies(
        self,
        selected: crate::content_policies::Selected,
    ) -> Result<Self, String> {
        self.with_bard_horde_content(selected.bard_horde)?
            .with_bard_elegy_content(selected.bard_elegy)?
            .with_ninja_content(selected.ninja)?
            .with_blue_content(selected.blue)?
            .with_corsair_content(selected.corsair)?
            .with_dancer_content(selected.dancer)?
            .with_scholar_content(selected.scholar)?
            .with_zilart_content(selected.zilart)?
            .with_cop_content(selected.cop)?
            .with_cop_spires(selected.cop_spires)?
            .with_cop_chapter_two(selected.cop_chapter_two)?
            .with_cop_chapter_three(selected.cop_chapter_three)?
            .with_cop_chapter_four(selected.cop_chapter_four)?
            .with_cop_chapter_five(selected.cop_chapter_five)?
            .with_cop_louverance(selected.cop_louverance)?
            .with_cop_three_paths(selected.cop_three_paths)?
            .with_cop_chapters_six_seven(selected.cop_chapters_six_seven)?
            .with_cop_chapter_eight(selected.cop_chapter_eight)?
            .with_cop_dawn(selected.cop_dawn)?
            .with_cop_bibiki(selected.cop_bibiki)?
            .with_cop_teleports(selected.cop_teleports)?
            .with_cop_psoxja(selected.cop_psoxja)?
            .with_cop_paradox(selected.cop_paradox)?
            .with_zilart_paradox(selected.zilart_paradox)?
            .with_toau_content(selected.toau)?
            .with_toau_missions(selected.toau_missions)?
            .with_toau_chapter_one(selected.toau_chapter_one)?
            .with_toau_chapter_two(selected.toau_chapter_two)?
            .with_toau_chapter_three(selected.toau_chapter_three)?
            .with_toau_chapter_four(selected.toau_chapter_four)?
            .with_toau_chapter_five(selected.toau_chapter_five)?
            .with_toau_chapter_six(selected.toau_chapter_six)?
            .with_toau_finale(selected.toau_finale)
            // The whole game's last chapters are loaded, so every area, person
            // and fight of the three lines is.
            .map(|h| {
                h.with_story_beats(
                    selected.zilart_paradox && selected.cop_paradox && selected.toau_finale,
                )
            })
    }
    /// Trusted catalog capability (27R): the exact `zilart-paradox.rules`
    /// policy beside a catalog whose Empyreal Paradox stages Promathia and
    /// Kam'lanaut and Eald'narche (`zilart_paradox::validate`), so Zilart's
    /// Apocalypse Nigh is fought there (`battlefield::ZILART[7]`). Needs the
    /// Zilart policy and 27Q's Empyreal Paradox capability; set before
    /// creation or restore, after `with_cop_paradox`. Without it Apocalypse
    /// Nigh keeps its authored outcome exactly.
    pub fn with_zilart_paradox(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Apocalypse Nigh before creation or restore".into());
        }
        if present && !(self.state.zilart_available && self.state.cop_paradox) {
            return Err(
                "Apocalypse Nigh in Empyreal Paradox requires the Zilart policy and the Empyreal Paradox policy; preserve saves"
                    .into(),
            );
        }
        if present {
            crate::zilart_paradox::validate_definition()?;
        }
        self.state.zilart_paradox = present;
        self.refresh_task_pages();
        Ok(self)
    }
}

/// Whether Chains of Promathia 8-4 Dawn is complete in `cop` (27R: the
/// Empyreal Paradox Apocalypse Nigh needs it, as retail does).
fn dawn_complete(cop: crate::mission_line::PromathiaProgress) -> bool {
    cop.completed() > crate::mission_line::DAWN
}

/// How the Pincerstone plays Apocalypse Nigh in this catalog and save.
pub(super) fn nigh(state: &State) -> crate::zilart_paradox::Nigh {
    crate::zilart_paradox::Nigh::of(
        state.zilart_paradox,
        state.cop_available && dawn_complete(state.cop),
    )
}

/// A character may take the line once it has a nation campaign career.
pub(super) fn eligible(state: &State) -> bool {
    state.career.campaign().is_some()
}

/// Complete the stage due at `actor` in the current scene, if any. Steps are
/// never skipped (only the current step's speaker advances) and a completed
/// step never re-grants. `Ok(true)` when a step completed.
pub(super) fn talk(state: &mut State, actor: u32) -> Result<bool, String> {
    if !state.zilart_available || !eligible(state) {
        return Ok(false);
    }
    let Some(scene) = state.area.as_ref().map(|a| a.binding().scene) else {
        return Ok(false);
    };
    // The mission's beats are played instead (`story_beat_actions`).
    let beats = story_beat_actions::covers(state, crate::story_beats::Line::Zilart);
    let due = crate::zilart_missions::due(state.zilart, scene, actor).filter(|_| !beats);
    let Some(stage) = due else {
        // re789: a Zilart speaker whose step is not due answers with the
        // owned line for the mission in progress, if retail has one.
        if let Some(cue) = crate::zilart_events::reminder(state.zilart.completed(), scene, actor) {
            sandoria_event_actions::play(state, cue);
        }
        return Ok(false);
    };
    let mut fields = state.battlefields;
    // Apocalypse Nigh (27R): where the catalog stages the Empyreal Paradox
    // fight, the Pincerstone opens it (once Dawn is complete) instead of the
    // authored outcome, unless the save holds the authored record open.
    let nigh = nigh(state);
    let battlefield = crate::battlefield::for_step(stage.step).map(|i| {
        if i == crate::zilart_paradox::AUTHORED {
            crate::zilart_paradox::index(nigh, fields.active_index())
        } else {
            i
        }
    });
    if battlefield == Some(crate::zilart_paradox::FOUGHT)
        && nigh != crate::zilart_paradox::Nigh::Fought
        && fields.active_index().is_none()
    {
        return Ok(false);
    }
    if let Some(index) = battlefield {
        match fields.active_index() {
            None => return open_field(state, index),
            // A fought battlefield is settled only by defeating its opponents.
            Some(open) if open == index && crate::battlefield::ZILART[index].fought() => {
                return Ok(false);
            }
            Some(open) if open == index => {
                // Authored resolution: this battlefield stages no opponents.
                fields.resolve(crate::battlefield::Outcome::Won);
            }
            Some(_) => return Ok(false),
        }
    }
    let mut progress = state.zilart;
    let mut keys = state.key_items;
    if !progress.complete(&mut keys, &fields)? {
        return Ok(false);
    }
    let won = fields != state.battlefields;
    state.zilart = progress;
    state.key_items = keys;
    state.battlefields = fields;
    if let Some(index) = battlefield.filter(|_| won) {
        push_battlefield(state, index, crate::battlefield::Event::Won);
    }
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::ZilartMission(stage.step),
    );
    // re789: the completed step's owned event, if retail plays one there.
    if let Some(cue) = crate::zilart_events::completed(stage.step) {
        sandoria_event_actions::play(state, cue);
    }
    Ok(true)
}

/// Open battlefield `index` of the step in progress: with its key items, once,
/// with every opponent staged and nothing else open.
pub(super) fn open_field(state: &mut State, index: usize) -> Result<bool, String> {
    let step = state
        .zilart
        .current()
        .ok_or("Zilart stage beyond the line")?;
    let b = &crate::battlefield::ZILART[index];
    let mut fields = state.battlefields;
    if b.step != state.zilart.completed()
        || index == crate::zilart_paradox::FOUGHT
            && nigh(state) != crate::zilart_paradox::Nigh::Fought
        || step.requires.iter().any(|k| !state.key_items.has(*k))
        || fields.won(index)
        || fields.active_index().is_some()
        || !opponents_staged(state, index)
        || !fields.enter(index)
    {
        return Ok(false);
    }
    if !b.remote() {
        wake_opponents(state, index)?;
    }
    state.battlefields = fields;
    push_battlefield(state, index, crate::battlefield::Event::Entered);
    // re789: an arena's owned pre-battle event (on arrival).
    if let Some(cue) = crate::zilart_events::entered(b.step) {
        sandoria_event_actions::play(state, cue);
    }
    Ok(true)
}

fn push_battlefield(state: &mut State, index: usize, event: crate::battlefield::Event) {
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::ZilartBattlefield {
            index: index as u8,
            event,
        },
    );
}

/// Every opponent of battlefield `index` is a hostile of the current area
/// (always true for an authored-outcome battlefield). A catalog lacking them
/// cannot open the fight, since it could never be won. An arena battlefield's
/// opponents are in its arena zone instead, which the catalog loader requires
/// beside the Zilart policy (`zilart_zones::validate_arenas`).
fn opponents_staged(state: &State, index: usize) -> bool {
    let Some(area) = state.area.as_ref() else {
        return false;
    };
    if crate::battlefield::ZILART[index].remote() {
        return true;
    }
    crate::battlefield::ZILART[index].opponents.iter().all(|o| {
        area.actor(o.id)
            .is_some_and(|a| a.role == crate::area::Role::Hostile && a.name == o.name)
    })
}

/// Entry wakes each opponent as a fresh instance at its home, like the
/// repeatable wave battlefields. Other actors keep their own records.
fn wake_opponents(state: &mut State, index: usize) -> Result<(), String> {
    let area = state.area.clone().ok_or("Battlefield area missing")?;
    let opponents = crate::battlefield::ZILART[index].opponents;
    // A settled earlier fight against an opponent is cleared, as its own
    // respawn would, so it cannot re-apply that opponent's recovery.
    if state
        .practice
        .is_some_and(|r| !r.active() && opponents.iter().any(|o| o.id == r.opponent.npc_id()))
    {
        state.practice = None;
    }
    for o in opponents {
        let actor = area.actor(o.id).ok_or("Battlefield opponent missing")?;
        state.area_combat.prepare_trial_actor(o.id)?;
        state.area_motion.prepare_trial_actor(actor)?;
        if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == o.id) {
            npc.position = actor.home;
        }
    }
    Ok(())
}

/// Whether `actor` is an opponent of the open battlefield that may be seen
/// and fought: hidden before entry, after its own defeat and once the
/// battlefield closes. `None` when `actor` is no Zilart opponent of the
/// current area, so ordinary visibility rules apply.
pub(super) fn opponent_visible(state: &State, actor: u32) -> Option<bool> {
    let area = state.area.as_ref()?;
    crate::zilart_zones::battlefield_foes(area.binding().area_ordinal)
        .iter()
        .any(|o| o.id == actor)
        .then(|| state.zilart_available && state.battlefields.standing(actor))
}

/// The shared victory path reports each actual win here. Defeating a standing
/// opponent of the open battlefield is recorded; the last one wins the
/// battlefield and completes its step with the step's key items in the same
/// commit. Any other victory is ignored.
pub(super) fn defeat(state: &mut State, actor: u32) -> Result<(), String> {
    if !state.zilart_available || opponent_visible(state, actor) != Some(true) {
        return Ok(());
    }
    let index = state
        .battlefields
        .active_index()
        .ok_or("Battlefield opponent without a battlefield")?;
    let mut fields = state.battlefields;
    if fields.defeat(actor) != Some(true) {
        state.battlefields = fields;
        return Ok(());
    }
    fields.resolve(crate::battlefield::Outcome::Won);
    let mut progress = state.zilart;
    let mut keys = state.key_items;
    let step = crate::battlefield::ZILART[index].step;
    if progress.completed() != step {
        return Err("Zilart battlefield win outside its mission step; preserve save".into());
    }
    if story_beat_actions::covers(state, crate::story_beats::Line::Zilart) {
        // The mission goes on, or ends here (`crate::story_beats`).
        state.battlefields = fields;
        push_battlefield(state, index, crate::battlefield::Event::Won);
        story_beat_actions::won(state, crate::story_beats::Line::Zilart, index)?;
    } else {
        if !progress.complete(&mut keys, &fields)? {
            return Err("Zilart battlefield win could not complete its step; preserve save".into());
        }
        state.zilart = progress;
        state.key_items = keys;
        state.battlefields = fields;
        push_battlefield(state, index, crate::battlefield::Event::Won);
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::ZilartMission(step),
        );
    }
    // re789: the won battlefield's owned event (ZM8: Kam'lanaut's defeat).
    if let Some(cue) = crate::zilart_events::completed(step) {
        sandoria_event_actions::play(state, cue);
    }
    // The opponents' pets leave with the closed battlefield before it
    // carries the character out (`crate::monster_pets`).
    super::monster_pet_actions::settle_closed(state)
}

/// A lost battlefield stops the player's fight against one of its opponents
/// (as Maat's trial does when it ends), so a hidden opponent is never left
/// engaged. The opponent recovers like any withdrawn enemy.
fn stop_opponent_fight(state: &mut State, index: usize) {
    let fought = |id: u32| {
        crate::battlefield::ZILART[index]
            .opponents
            .iter()
            .any(|o| o.id == id)
    };
    let Some(round) = state
        .practice
        .as_mut()
        .filter(|r| r.active() && fought(r.opponent.npc_id()))
    else {
        return;
    };
    round.finish(if state.health.hp == 0 {
        crate::practice::Outcome::Lost
    } else {
        crate::practice::Outcome::Stopped
    });
    state.auto_attack = None;
    state.party_battle.cancel_actions();
    state.magic.interrupt();
    state.real_magic.interrupt();
    state.summoner.cancel_summon();
    state.dark_knight.clear_sealed_cast();
    state.brace.cancel();
    state.area_combat.resolve(state.practice);
    state
        .area_motion
        .resolve(state.area.as_deref(), &state.area_combat, state.practice);
    state.poison.reconcile(state.practice);
}

/// One 60 Hz tick of an open Zilart battlefield: being knocked out inside or
/// the authored time limit running out loses it (nothing is granted; the
/// entrance can be examined again). `true` when it closed this tick.
pub(super) fn tick_battlefield(state: &mut State) -> bool {
    let Some(index) = state.battlefields.active_index() else {
        return false;
    };
    let event = if state.health.hp == 0 {
        state
            .battlefields
            .resolve(crate::battlefield::Outcome::Lost);
        crate::battlefield::Event::Fell
    } else if state.battlefields.tick().is_some() {
        crate::battlefield::Event::TimedOut
    } else {
        return false;
    };
    stop_opponent_fight(state, index);
    // The opponents' pets leave with it (`crate::monster_pets`); should a
    // pet's fight fail to end here, the next tick's answer to its closed
    // battlefield ends it and reports the failure.
    let _ = super::monster_pet_actions::settle_closed(state);
    push_battlefield(state, index, event);
    true
}

/// What the Zilart pages depend on; a change refreshes them.
pub(super) fn view(
    state: &State,
) -> (
    crate::mission_line::Progress,
    Option<usize>,
    Vec<&'static str>,
) {
    (
        state.zilart,
        state.battlefields.active_index(),
        state.battlefields.remaining(),
    )
}

/// Zilart pages for one resident. Kazham's resident keeps its passage pages
/// after the mission text; Norg residents speak only the mission text. Takes
/// fields, not the state, because the caller holds `npcs` mutably.
pub(super) struct PageContext<'a> {
    pub zilart: crate::mission_line::Progress,
    pub key_items: crate::key_items::KeyItems,
    pub battlefields: crate::battlefield::Record,
    pub eligible: bool,
    /// How the Pincerstone plays Apocalypse Nigh (27R).
    pub nigh: crate::zilart_paradox::Nigh,
    pub kazham: Option<&'a crate::kazham::Book>,
    pub inventory: crate::inventory::Bag,
    pub wallet: crate::currency::Wallet,
}
pub(super) fn refresh_pages(cx: PageContext, area: &crate::area::Definition, npc: &mut Npc) {
    let scene = area.binding().scene;
    let Some(mut lines) = crate::zilart_missions::pages(
        crate::zilart_missions::Context {
            progress: cx.zilart,
            keys: cx.key_items,
            fields: cx.battlefields,
            eligible: cx.eligible,
            nigh: cx.nigh,
        },
        scene,
        npc.id,
    ) else {
        return;
    };
    if let Some(base) = cx
        .kazham
        .and_then(|k| k.pages(area.binding().area_ordinal, npc.id, cx.inventory, cx.wallet))
    {
        lines.extend(base);
    }
    npc.pages = lines;
}

/// Saved Zilart key items, mission progress or battlefields require the
/// policy; progress and records must also be canonical. Apocalypse Nigh's
/// Empyreal Paradox fight (27R: a win or an open fight at index 7) exists
/// only where the catalog carries `zilart-paradox.rules` (`paradox`) and
/// only once Chains of Promathia 8-4 Dawn is complete; a save that won the
/// authored outcome (index 6) stays valid everywhere.
pub(super) fn validate_checkpoint(
    cp: &Checkpoint,
    available: bool,
    paradox: bool,
) -> Result<(), String> {
    cp.key_items.validate()?;
    cp.zilart.validate()?;
    cp.battlefields.validate()?;
    cp.battlefields.consistent_with(cp.zilart.completed())?;
    // Every key item but the Treasures of Aht Urhgan ones (28B, which its own
    // capability checks) needs the policy, exactly as before 28B.
    let keys = cp.key_items.zilart_used() || cp.key_items.promathia_used();
    if (keys || cp.zilart.used() || cp.battlefields.used()) && !available {
        return Err(
            "Saved Rise of the Zilart progress requires the Zilart policy; preserve save".into(),
        );
    }
    let fought = crate::zilart_paradox::FOUGHT;
    let touched = cp.battlefields.won(fought) || cp.battlefields.active_index() == Some(fought);
    if touched && !paradox {
        return Err(
            "Saved Apocalypse Nigh fight progress requires a catalog with zilart-paradox.rules and Empyreal Paradox; preserve save"
                .into(),
        );
    }
    if touched && !dawn_complete(cp.cop) {
        return Err(
            "Saved Apocalypse Nigh fight progress requires Chains of Promathia 8-4 Dawn complete; preserve save"
                .into(),
        );
    }
    Ok(())
}
