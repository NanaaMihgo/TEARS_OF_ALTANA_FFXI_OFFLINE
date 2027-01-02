//! Treasures of Aht Urhgan (28A): the Mhaura ↔ Aht Urhgan Whitegate ferry
//! as a talk-triggered host teleport, with the trusted `toau.rules`
//! capability (`with_toau_content`).
//!
//! The ferry devices (`aht_urhgan_zones::FERRY_DEVICES`, Dieh Yamilsiah in
//! Mhaura and Tazhaal in Whitegate) are session actors the authority adds
//! to the loaded area, so no population identity changes. Examining one with
//! a nation campaign career leaves a one-way `teleport::Request` for its
//! `aht_urhgan_zones::Ferry` row, which the host takes once the page closes
//! (the 27N mechanism); any other character is turned away. Walking either
//! row is always refused (`aht_urhgan_zones::ferry_blocker`).
//!
//! Without the capability nothing here runs: no actor is added, no page or
//! request changes, and there is no saved field, so every save and journal
//! keeps its exact bytes.
//!
//! 28B adds the missions (`toau_missions`) behind the trusted mission
//! capability (`with_toau_missions`): a `toau.rules` catalog whose Whitegate
//! holds its mission residents. Speaking to the current step's speaker
//! completes it once, with its key items, in one commit; the line stops at
//! Immortal Sentries. Its AHT1 progress and BCF4 ledger exist only in
//! save149/journal131, written only when used; without the capability a save
//! holding either, or a Treasures of Aht Urhgan key item, is refused
//! unchanged.
//!
//! 28C adds the trusted `toau_chapter_one` capability
//! (`with_toau_chapter_one`): a mission catalog that also carries Wajaom
//! Woodlands and Bhaflau Thickets. It adds the Runic Portal devices
//! (`aht_urhgan_zones::RUNIC_PORTALS`, talk-triggered teleports that answer
//! once Immortal Sentries is complete) and the session speakers of missions 5
//! and 6 (`toau_missions::SESSION_SPEAKERS`), and moves the line's stop from
//! Immortal Sentries to Undersea Scouting. No record format changes.
//!
//! 28D adds the trusted `toau_chapter_two` capability
//! (`with_toau_chapter_two`): a 28C catalog that also carries Nashmau,
//! Caedarva Mire, Aydeewa Subterrane and the Alzadaal Undersea Ruins. It adds
//! the Silver Sea ferry and Undersea Scouting route devices
//! (`toau_chapter_two::DEVICES`, talk-triggered teleports), stages missions
//! 9 to 14 and moves the stop to The Black Coffin. Lost Kingdom is a real
//! fight: Jazaraat's Headstone opens `battlefield::AHT_URHGAN[0]` in the AHT
//! ledger (BCF4), Jazaraat (hidden until then) is woken in Caedarva Mire,
//! and the win completes the mission; a knockout or the timer loses it.
//! While Royal Puppeteer is due, defeating a Great Ameretat in Aydeewa
//! yields Jody's acid. No record format changes.
//!
//! 28E adds the trusted `toau_chapter_three` capability
//! (`with_toau_chapter_three`): a 28D catalog that also carries Arrapago
//! Reef. It adds the session speakers of missions 17 and 20
//! (`toau_chapter_three::SESSION_SPEAKERS`), stages missions 16 to 21 and
//! moves the stop to Shield of Diplomacy. The Black Coffin is a real fight on
//! the reef: the Cutter, shown the coin, opens `battlefield::AHT_URHGAN[1]`
//! and wakes the crew row (hidden until then); the win completes the mission,
//! a knockout or the timer loses it. No record format changes.
//!
//! 28F adds the trusted `toau_chapter_four` capability
//! (`with_toau_chapter_four`): a 28E catalog that also carries Mount Zhayolm
//! and the Navukgo Execution Chamber. It adds the session speaker of mission
//! 28 (`toau_chapter_four::SESSION_SPEAKERS`), stages missions 23 to 28 and
//! moves the stop to Puppet in Peril. Shield of Diplomacy is a real fight in
//! Navukgo: the Decorative Bronze Gate opens `battlefield::AHT_URHGAN[2]` and
//! wakes Khimaira 13 (hidden until then); the win completes the mission, a
//! knockout or the timer loses it. No record format changes.
//!
//! 28G adds the trusted `toau_chapter_five` capability
//! (`with_toau_chapter_five`): a 28F catalog that also carries the Jade
//! Sepulcher, Periqia and Talacca Cove. It adds the Periqia stand-in devices
//! (`toau_chapter_five::DEVICES`, talk-triggered teleports between a
//! Caedarva Runic Seal and Periqia's Rune of Release), stages missions 30 to
//! 37 and moves the stop to Stirrings of War. Puppet in Peril (the
//! Ornamental Door, Lancelord Gaheel Ja), Shades of Vengeance (an Iron Gate
//! in Periqia, three K23H1-LAMIA, with the permit) and Legacy of the Lost
//! (the Rock Slab in Talacca Cove, Gessho and three clones) are real fights
//! in `battlefield::AHT_URHGAN[3..6]`, each opponent hidden until opened. The
//! Cutter, a battlefield device for The Black Coffin, speaks for missions 30
//! and 34 once that fight is won. No record format changes.
//!
//! 28H adds the trusted `toau_chapter_six` capability
//! (`with_toau_chapter_six`): a 28G catalog that also carries Nyzul Isle. It
//! adds the Nyzul Isle stand-in devices (`toau_chapter_six::DEVICES`,
//! talk-triggered teleports between an Alzadaal Runic Portal and Nyzul
//! Isle's Rune of Transfer) and the 28H session speakers (Pherimociel,
//! shared with Chains of Promathia, Rodin-Comidin and the Wajaom Leypoint),
//! stages missions 38 to 43 and moves the stop to Ragnarok. Path of Darkness
//! (the Imperial Gears, then Amnaf, in waves) and Nashmeira's Plea
//! (Raubahn, his re-raise, Razfahd, then Alexander, one at a time) are real
//! fights in `battlefield::AHT_URHGAN[6..8]`, both opened at Nyzul Isle's
//! blank target, each opponent hidden until its wave or turn. No record
//! format changes.
//!
//! 28I adds the trusted `toau_finale` capability (`with_toau_finale`, the
//! exact `toau-finale.rules` policy beside a 28H catalog). No zone, device
//! or session actor is added: Naja Salaheem and the Imperial Whitegate (28E)
//! speak for missions 45, 46 and 48, and The Empress Crowned is completed by
//! `Command::ChooseAhtUrhganRing` at the Imperial Whitegate, which grants
//! the chosen ring and the Imperial Standard (owned items) in one commit;
//! Eternal Mercenary grants the Glory Crown and finishes the line. No record
//! format changes: the finale items live in the ordinary bag and storage
//! records, and a save may hold them only once their step is complete.
use super::*;

impl Authority {
    /// Trusted catalog capability; set before creation or restore, like the
    /// other content policies. Never a client command or saved grant. Adds
    /// the ferry device of the loaded area, re-grounded on its collision
    /// floor.
    pub fn with_toau_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Treasures of Aht Urhgan before creation or restore".into());
        }
        if available {
            crate::aht_urhgan_zones::validate_ferries()?;
            cop_actions::add_session_actors(
                &mut self.state,
                &crate::aht_urhgan_zones::FERRY_DEVICES,
            )?;
        }
        self.state.toau_available = available;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (28B); set before creation or restore.
    /// Needs `toau.rules` (the catalog shape is checked by the content
    /// loader, `aht_urhgan_zones::missions_in`). Never a client command or
    /// saved grant.
    pub fn with_toau_missions(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err(
                "Configure Treasures of Aht Urhgan missions before creation or restore".into(),
            );
        }
        if available {
            if !self.state.toau_available {
                return Err(
                    "Treasures of Aht Urhgan missions require the toau.rules policy; preserve saves"
                        .into(),
                );
            }
            crate::toau_missions::validate_definition()?;
        }
        self.state.toau_missions = available;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (28C); set before creation or restore,
    /// after `with_toau_missions`. Needs the missions (the catalog shape is
    /// checked by the content loader, `aht_urhgan_zones::validate_chapter_one`
    /// and the viewer's `toau_chapter_one_markers`). Adds the Runic Portals
    /// and the session speakers of the loaded area, re-grounded on its floor.
    pub fn with_toau_chapter_one(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err(
                "Configure the Treasures of Aht Urhgan field zones before creation or restore"
                    .into(),
            );
        }
        if available {
            if !self.state.toau_missions {
                return Err(
                    "Wajaom Woodlands and Bhaflau Thickets require the Treasures of Aht Urhgan missions; preserve saves"
                        .into(),
                );
            }
            crate::aht_urhgan_zones::validate_portals()?;
            crate::toau_missions::validate_definition()?;
            cop_actions::add_session_actors(
                &mut self.state,
                &crate::aht_urhgan_zones::RUNIC_PORTALS,
            )?;
            cop_actions::add_session_actors(
                &mut self.state,
                &crate::toau_missions::SESSION_SPEAKERS,
            )?;
        }
        self.state.toau_chapter_one = available;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (28D); set before creation or restore,
    /// after `with_toau_chapter_one`. Needs the 28C zones (the catalog shape
    /// is checked by the content loader,
    /// `toau_chapter_two::validate_chapter_two` and the viewer's
    /// `toau_chapter_two_markers`). Adds the route devices of the loaded
    /// area, re-grounded on its floor.
    pub fn with_toau_chapter_two(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err(
                "Configure the Treasures of Aht Urhgan chapter two zones before creation or restore"
                    .into(),
            );
        }
        if available {
            if !self.state.toau_chapter_one {
                return Err(
                    "Nashmau, Caedarva Mire, Aydeewa Subterrane and the Alzadaal Undersea Ruins require Wajaom Woodlands and Bhaflau Thickets; preserve saves"
                        .into(),
                );
            }
            crate::toau_chapter_two::validate_routes()?;
            crate::toau_missions::validate_definition()?;
            cop_actions::add_session_actors(&mut self.state, &crate::toau_chapter_two::DEVICES)?;
        }
        self.state.toau_chapter_two = available;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (28E); set before creation or restore,
    /// after `with_toau_chapter_two`. Needs the 28D zones (the catalog shape
    /// is checked by the content loader,
    /// `toau_chapter_three::validate_chapter_three` and the viewer's
    /// `toau_chapter_three_markers`). Adds the 28E session speakers of the
    /// loaded area, re-grounded on its floor.
    pub fn with_toau_chapter_three(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Arrapago Reef before creation or restore".into());
        }
        if available {
            if !self.state.toau_chapter_two {
                return Err(
                    "Arrapago Reef requires Nashmau, Caedarva Mire, Aydeewa Subterrane and the Alzadaal Undersea Ruins; preserve saves"
                        .into(),
                );
            }
            crate::toau_chapter_three::validate_routes()?;
            crate::toau_missions::validate_definition()?;
            cop_actions::add_session_actors(
                &mut self.state,
                &crate::toau_chapter_three::SESSION_SPEAKERS,
            )?;
        }
        self.state.toau_chapter_three = available;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (28F); set before creation or restore,
    /// after `with_toau_chapter_three`. Needs Arrapago Reef (the catalog
    /// shape is checked by the content loader,
    /// `toau_chapter_four::validate_chapter_four` and the viewer's
    /// `toau_chapter_four_markers`). Adds the 28F session speaker of the
    /// loaded area, re-grounded on its floor.
    pub fn with_toau_chapter_four(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err(
                "Configure Mount Zhayolm and the Navukgo Execution Chamber before creation or restore"
                    .into(),
            );
        }
        if available {
            if !self.state.toau_chapter_three {
                return Err(
                    "Mount Zhayolm and the Navukgo Execution Chamber require Arrapago Reef; preserve saves"
                        .into(),
                );
            }
            crate::toau_chapter_four::validate_routes()?;
            crate::toau_missions::validate_definition()?;
            cop_actions::add_session_actors(
                &mut self.state,
                &crate::toau_chapter_four::SESSION_SPEAKERS,
            )?;
        }
        self.state.toau_chapter_four = available;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (28G); set before creation or restore,
    /// after `with_toau_chapter_four`. Needs Mount Zhayolm and the Navukgo
    /// Execution Chamber (the catalog shape is checked by the content loader,
    /// `toau_chapter_five::validate_chapter_five` and the viewer's
    /// `toau_chapter_five_markers`). Adds the Periqia stand-in devices of the
    /// loaded area, re-grounded on its floor.
    pub fn with_toau_chapter_five(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err(
                "Configure the Jade Sepulcher, Periqia and Talacca Cove before creation or restore"
                    .into(),
            );
        }
        if available {
            if !self.state.toau_chapter_four {
                return Err(
                    "The Jade Sepulcher, Periqia and Talacca Cove require Mount Zhayolm and the Navukgo Execution Chamber; preserve saves"
                        .into(),
                );
            }
            crate::toau_chapter_five::validate_routes()?;
            crate::toau_missions::validate_definition()?;
            cop_actions::add_session_actors(&mut self.state, &crate::toau_chapter_five::DEVICES)?;
        }
        self.state.toau_chapter_five = available;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (28H); set before creation or restore,
    /// after `with_toau_chapter_five`. Needs the Jade Sepulcher, Periqia and
    /// Talacca Cove (the catalog shape is checked by the content loader,
    /// `toau_chapter_six::validate_chapter_six` and the viewer's
    /// `toau_chapter_six_markers`). Adds the Nyzul Isle stand-in devices and
    /// the 28H session speakers of the loaded area, re-grounded on its floor.
    pub fn with_toau_chapter_six(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure Nyzul Isle before creation or restore".into());
        }
        if available {
            if !self.state.toau_chapter_five {
                return Err(
                    "Nyzul Isle requires the Jade Sepulcher, Periqia and Talacca Cove; preserve saves"
                        .into(),
                );
            }
            crate::toau_chapter_six::validate_routes()?;
            crate::toau_missions::validate_definition()?;
            cop_actions::add_session_actors(&mut self.state, &crate::toau_chapter_six::DEVICES)?;
            cop_actions::add_session_actors(
                &mut self.state,
                &crate::toau_chapter_six::SESSION_SPEAKERS,
            )?;
        }
        self.state.toau_chapter_six = available;
        self.refresh_task_pages();
        Ok(self)
    }
    /// Trusted catalog capability (28I): the exact `toau-finale.rules`
    /// policy beside a 28H catalog (checked by the content loader and the
    /// viewer's `toau_finale_markers`). Set before creation or restore, after
    /// `with_toau_chapter_six`. Adds no actor: the finale's speakers are Naja
    /// Salaheem and the 28E Imperial Whitegate.
    pub fn with_toau_finale(mut self, present: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err(
                "Configure the Treasures of Aht Urhgan finale before creation or restore".into(),
            );
        }
        if present {
            if !self.state.toau_chapter_six {
                return Err(
                    "The Treasures of Aht Urhgan finale requires Nyzul Isle; preserve saves".into(),
                );
            }
            crate::toau_missions::validate_definition()?;
        }
        self.state.toau_finale = present;
        self.refresh_task_pages();
        Ok(self)
    }
}

/// The line's catalog shape.
pub(super) fn shape(state: &State) -> crate::toau_missions::Shape {
    crate::toau_missions::Shape::of_seven(
        state.toau_chapter_one,
        state.toau_chapter_two,
        state.toau_chapter_three,
        state.toau_chapter_four,
        state.toau_chapter_five,
        state.toau_chapter_six,
        state.toau_finale,
    )
}

/// Whether the bag can take Eternal Mercenary's Glory Crown (28I).
pub(super) fn crown_room(state: &State) -> bool {
    let mut bag = state.inventory;
    bag.add(crate::toau_missions::CROWN, 1)
}

/// The Empress Crowned (28I): grant `ring` and the Imperial Standard and
/// complete the step, all in one commit. The caller has checked
/// `State::aht_ring_blocker`.
pub(super) fn choose_ring(state: &mut State, ring: crate::inventory::Item) -> Result<(), String> {
    use crate::toau_missions as tm;
    let mut bag = state.inventory;
    let mut progress = state.aht;
    let mut keys = state.key_items;
    if progress.completed() != crate::mission_line::THE_EMPRESS_CROWNED
        || !tm::RINGS.contains(&ring)
        || !bag.add(tm::STANDARD, 1)
        || !bag.add(ring, 1)
        || !progress.complete(&mut keys, &state.aht_battlefields)?
    {
        return Err("The Empress Crowned cannot be completed; preserve save".into());
    }
    state.inventory = bag;
    state.aht = progress;
    state.key_items = keys;
    let now = state.clock.ticks();
    state.battle.push(
        now,
        crate::battle::Kind::AhtUrhganMission(crate::mission_line::THE_EMPRESS_CROWNED),
    );
    state
        .battle
        .push(now, crate::battle::Kind::AhtUrhganItem(tm::STANDARD));
    state
        .battle
        .push(now, crate::battle::Kind::AhtUrhganItem(ring));
    // The completed step's owned event (Whitegate's second table).
    if let Some(cue) = crate::aht_urhgan_events::completed(crate::mission_line::THE_EMPRESS_CROWNED)
    {
        sandoria_event_actions::play(state, cue);
    }
    Ok(())
}

/// The battlefield device `actor` of `scene` is, if its capability is on:
/// Jazaraat's Headstone (Lost Kingdom, 28D), the Cutter (The Black Coffin,
/// 28E), the Decorative Bronze Gate (Shield of Diplomacy, 28F), the
/// Ornamental Door, Periqia's Iron Gate or the Rock Slab (Puppet in Peril,
/// Shades of Vengeance, Legacy of the Lost, 28G) or Nyzul Isle's blank
/// target (Path of Darkness until it is won, then Nashmeira's Plea, 28H).
fn device_step(state: &State, scene: u64, actor: u32) -> Option<u8> {
    use crate::toau_missions as tm;
    if state.toau_chapter_six && scene == tm::NYZUL_SCENE && actor == tm::NYZUL_MARK {
        return Some(
            if state.aht.completed() <= crate::mission_line::PATH_OF_DARKNESS {
                crate::mission_line::PATH_OF_DARKNESS
            } else {
                crate::mission_line::NASHMEIRAS_PLEA
            },
        );
    }
    if state.toau_chapter_five {
        for (s, a, step) in [
            (
                tm::JADE_SCENE,
                tm::ORNAMENTAL_DOOR,
                crate::mission_line::PUPPET_IN_PERIL,
            ),
            (
                tm::PERIQIA_SCENE,
                tm::IRON_GATE,
                crate::mission_line::SHADES_OF_VENGEANCE,
            ),
            (
                tm::TALACCA_SCENE,
                tm::ROCK_SLAB,
                crate::mission_line::LEGACY_OF_THE_LOST,
            ),
        ] {
            if scene == s && actor == a {
                return Some(step);
            }
        }
    }
    if state.toau_chapter_two
        && scene == crate::toau_missions::CAEDARVA_SCENE
        && actor == crate::toau_missions::HEADSTONE
    {
        Some(crate::mission_line::LOST_KINGDOM)
    } else if state.toau_chapter_three
        && scene == crate::toau_missions::ARRAPAGO_SCENE
        && actor == crate::toau_missions::CUTTER
    {
        Some(crate::mission_line::THE_BLACK_COFFIN)
    } else if state.toau_chapter_four
        && scene == crate::toau_missions::NAVUKGO_SCENE
        && actor == crate::toau_missions::BRONZE_GATE
    {
        Some(crate::mission_line::SHIELD_OF_DIPLOMACY)
    } else {
        None
    }
}

/// A battlefield device (Jazaraat's Headstone, 28D; the Cutter, 28E): while
/// its step is due and the step's key item (the vial; the coin) is held, the
/// first examine opens the battlefield and wakes its opponents. `None` when
/// `actor` is not such a device of the loaded area or its capability is off.
fn battlefield_device(state: &mut State, scene: u64, actor: u32) -> Option<bool> {
    let device = device_step(state, scene, actor)?;
    use crate::mission_line::Line as _;
    let index = crate::mission_line::AhtUrhgan::battlefield_for(device)?;
    Some(open_field(state, index))
}

/// Open battlefield `index` of the step in progress, with its key items.
pub(super) fn open_field(state: &mut State, index: usize) -> bool {
    let b = &crate::battlefield::AHT_URHGAN[index];
    let step = &crate::mission_line::AHT_URHGAN[usize::from(b.step)];
    let mut fields = state.aht_battlefields;
    if state.aht.completed() != b.step
        || step.requires.iter().any(|k| !state.key_items.has(*k))
        || !fields.enter(index)
    {
        return false;
    }
    if wake_opponents(state, index).is_err() {
        return false;
    }
    state.aht_battlefields = fields;
    push_battlefield(state, index, crate::battlefield::Event::Entered);
    // The device's owned pre-battle event, if retail plays one there.
    if let Some(cue) = crate::aht_urhgan_events::entered(index) {
        sandoria_event_actions::play(state, cue);
    }
    true
}

/// Entry wakes each opponent as a fresh instance at its home, as the
/// Promathia same-zone battlefields do.
fn wake_opponents(state: &mut State, index: usize) -> Result<(), String> {
    let area = state.area.clone().ok_or("Battlefield area missing")?;
    let opponents = crate::battlefield::AHT_URHGAN[index].opponents;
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

fn push_battlefield(state: &mut State, index: usize, event: crate::battlefield::Event) {
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::AhtUrhganBattlefield {
            index: index as u8,
            event,
        },
    );
}

/// Whether `actor` is an Aht Urhgan battlefield opponent of the loaded area
/// that may be seen and fought: hidden before its battlefield opens, after
/// its defeat and once the battlefield closes. Path of Darkness shows its
/// waves in order (`Ledger::in_wave`) and Nashmeira's Plea its opponents one
/// at a time (`Ledger::in_turn`, 28H). `None` for any other actor.
pub(super) fn opponent_visible(state: &State, actor: u32) -> Option<bool> {
    let area = state.area.as_ref()?;
    let (ordinal, scene) = (area.binding().area_ordinal, area.binding().scene);
    let jazaraat = crate::toau_chapter_two::battlefield_foes(ordinal)
        .iter()
        .any(|o| o.id == actor && scene == crate::toau_missions::CAEDARVA_SCENE);
    let crew = crate::toau_chapter_three::battlefield_foes(ordinal)
        .iter()
        .any(|o| o.id == actor && scene == crate::toau_missions::ARRAPAGO_SCENE);
    let khimaira = crate::toau_chapter_four::battlefield_foes(ordinal)
        .iter()
        .any(|o| o.id == actor && scene == crate::toau_missions::NAVUKGO_SCENE);
    let fifth = crate::toau_chapter_five::ZONES
        .iter()
        .any(|z| z.area == ordinal && z.scene == scene)
        && crate::toau_chapter_five::battlefield_foes(ordinal)
            .iter()
            .any(|o| o.id == actor);
    let sixth = crate::toau_chapter_six::ZONES
        .iter()
        .any(|z| z.area == ordinal && z.scene == scene)
        && crate::toau_chapter_six::battlefield_foes(ordinal).any(|o| o.id == actor);
    if sixth {
        let fields = &state.aht_battlefields;
        let visible = match fields.active_index() {
            Some(i) if i == DARKNESS_BATTLEFIELD => {
                fields.in_wave(actor, &crate::toau_chapter_six::DARKNESS_WAVES)
            }
            Some(i) if i == PLEA_BATTLEFIELD => fields.in_turn(actor),
            _ => fields.standing(actor),
        };
        return Some(state.toau_chapter_six && visible);
    }
    if jazaraat {
        Some(state.toau_chapter_two && state.aht_battlefields.standing(actor))
    } else if crew {
        Some(state.toau_chapter_three && state.aht_battlefields.standing(actor))
    } else if khimaira {
        Some(state.toau_chapter_four && state.aht_battlefields.standing(actor))
    } else if fifth {
        Some(state.toau_chapter_five && state.aht_battlefields.standing(actor))
    } else {
        None
    }
}

/// Path of Darkness's index in `battlefield::AHT_URHGAN` (28H).
pub(super) const DARKNESS_BATTLEFIELD: usize = 6;
/// Nashmeira's Plea's index in `battlefield::AHT_URHGAN` (28H).
pub(super) const PLEA_BATTLEFIELD: usize = 7;

/// The shared victory path reports each actual win here: defeating the last
/// standing opponent of the open battlefield wins it and completes its step
/// with its key items in the same commit; a Great Ameretat defeated while
/// Royal Puppeteer is due yields Jody's acid once.
pub(super) fn defeat(state: &mut State, actor: u32) -> Result<(), String> {
    if !state.toau_chapter_two || state.career.campaign().is_none() {
        return Ok(());
    }
    let area = state.area.as_ref().map(|a| a.binding().area_ordinal);
    if area.is_some_and(|a| crate::toau_chapter_two::acid_source(a, actor))
        && state.aht.completed() == crate::mission_line::ROYAL_PUPPETEER
        && state.key_items.grant(crate::key_items::KeyItem::JodysAcid)
    {
        state
            .battle
            .push(state.clock.ticks(), crate::battle::Kind::AhtUrhganAcid);
        return Ok(());
    }
    if opponent_visible(state, actor) != Some(true) {
        return Ok(());
    }
    let index = state
        .aht_battlefields
        .active_index()
        .ok_or("Aht Urhgan opponent without a battlefield")?;
    let mut fields = state.aht_battlefields;
    if fields.defeat(actor) != Some(true) {
        state.aht_battlefields = fields;
        return Ok(());
    }
    fields.resolve(crate::battlefield::Outcome::Won);
    let step = crate::battlefield::AHT_URHGAN[index].step;
    let mut progress = state.aht;
    let mut keys = state.key_items;
    if progress.completed() != step {
        return Err("Aht Urhgan battlefield win outside its mission step; preserve save".into());
    }
    if story_beat_actions::covers(state, crate::story_beats::Line::AhtUrhgan) {
        // The mission goes on, or ends here (`crate::story_beats`).
        state.aht_battlefields = fields;
        push_battlefield(state, index, crate::battlefield::Event::Won);
        story_beat_actions::won(state, crate::story_beats::Line::AhtUrhgan, index)?;
    } else {
        if !progress.complete(&mut keys, &fields)? {
            return Err(
                "Aht Urhgan battlefield win outside its mission step; preserve save".into(),
            );
        }
        state.aht = progress;
        state.key_items = keys;
        state.aht_battlefields = fields;
        push_battlefield(state, index, crate::battlefield::Event::Won);
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::AhtUrhganMission(step),
        );
    }
    // The won battlefield's owned event, if retail plays one there.
    if let Some(cue) = crate::aht_urhgan_events::won(index) {
        sandoria_event_actions::play(state, cue);
    }
    Ok(())
}

/// A lost battlefield stops the player's fight against its opponents, so a
/// hidden opponent is never left engaged.
fn stop_opponent_fight(state: &mut State, index: usize) {
    let fought = |id: u32| {
        crate::battlefield::AHT_URHGAN[index]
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

/// One 60 Hz tick of an open Aht Urhgan battlefield: being knocked out or the
/// authored time limit running out loses it. `true` when it closed.
pub(super) fn tick_battlefield(state: &mut State) -> bool {
    let Some(index) = state.aht_battlefields.active_index() else {
        return false;
    };
    let event = if state.health.hp == 0 {
        state
            .aht_battlefields
            .resolve(crate::battlefield::Outcome::Lost);
        crate::battlefield::Event::Fell
    } else if state.aht_battlefields.tick().is_some() {
        crate::battlefield::Event::TimedOut
    } else {
        return false;
    };
    stop_opponent_fight(state, index);
    push_battlefield(state, index, event);
    true
}

/// Complete the stage due at `actor` in the current scene, if any: check,
/// grant and advance in one commit. `Ok(true)` when a step completed.
pub(super) fn mission_talk(state: &mut State, actor: u32) -> Result<bool, String> {
    if !state.toau_missions
        || state.career.campaign().is_none()
        // The mission's beats are played instead (`story_beat_actions`).
        || story_beat_actions::covers(state, crate::story_beats::Line::AhtUrhgan)
    {
        return Ok(false);
    }
    let Some(scene) = state.area.as_ref().map(|a| a.binding().scene) else {
        return Ok(false);
    };
    if let Some(opened) = battlefield_device(state, scene, actor) {
        // A device that is also a later step's speaker (the Cutter, 28G)
        // speaks for that step once its own fight is behind it.
        if opened || crate::toau_missions::due(state.aht, scene, actor, shape(state)).is_none() {
            return Ok(opened);
        }
    }
    let Some(stage) = crate::toau_missions::due(state.aht, scene, actor, shape(state)) else {
        return Ok(false);
    };
    // Eternal Mercenary (28I) grants the Glory Crown with the step, or waits
    // for a free bag slot.
    let crown = stage.step == crate::mission_line::ETERNAL_MERCENARY;
    let mut bag = state.inventory;
    if crown && !bag.add(crate::toau_missions::CROWN, 1) {
        return Ok(false);
    }
    let mut progress = state.aht;
    let mut keys = state.key_items;
    if !progress.complete(&mut keys, &state.aht_battlefields)? {
        return Ok(false);
    }
    state.aht = progress;
    state.key_items = keys;
    state.inventory = bag;
    state.battle.push(
        state.clock.ticks(),
        crate::battle::Kind::AhtUrhganMission(stage.step),
    );
    if crown {
        state.battle.push(
            state.clock.ticks(),
            crate::battle::Kind::AhtUrhganItem(crate::toau_missions::CROWN),
        );
    }
    // The completed step's owned event, if retail plays one there.
    if let Some(cue) = crate::aht_urhgan_events::completed(stage.step) {
        sandoria_event_actions::play(state, cue);
    }
    Ok(true)
}

/// What the Aht Urhgan mission pages depend on; a change refreshes them.
pub(super) fn mission_view(
    state: &State,
) -> (
    crate::mission_line::AhtUrhganProgress,
    crate::key_items::KeyItems,
    crate::battlefield::Ledger<crate::mission_line::AhtUrhgan>,
) {
    (state.aht, state.key_items, state.aht_battlefields)
}

/// Mission pages for one speaker (they always speak while the capability is
/// on).
pub(super) fn refresh_mission_pages(
    cx: crate::toau_missions::Context,
    open: bool,
    crown_room: bool,
    area: &crate::area::Definition,
    npc: &mut Npc,
) {
    let scene = area.binding().scene;
    // Eternal Mercenary (28I) waits for a free bag slot for the crown.
    if cx.finale
        && cx.eligible
        && !crown_room
        && cx.progress.completed() == crate::mission_line::ETERNAL_MERCENARY
        && scene == crate::toau_missions::WHITEGATE_SCENE
        && npc.id == crate::toau_missions::NAJA_SALAHEEM
    {
        npc.pages = vec![crate::toau_missions::CROWN_ROOM.to_owned()];
        return;
    }
    if cx.chapter_two
        && scene == crate::toau_missions::CAEDARVA_SCENE
        && npc.id == crate::toau_missions::HEADSTONE
    {
        npc.pages = crate::toau_chapter_two::headstone_pages(
            cx.progress.completed(),
            cx.keys.has(crate::key_items::KeyItem::VialOfSpectralScent),
            open,
        );
        return;
    }
    if cx.chapter_three
        && scene == crate::toau_missions::ARRAPAGO_SCENE
        && npc.id == crate::toau_missions::CUTTER
        && !(cx.chapter_five && cx.progress.completed() > crate::mission_line::THE_BLACK_COFFIN)
    {
        npc.pages = crate::toau_chapter_three::cutter_pages(
            cx.progress.completed(),
            cx.keys.has(crate::key_items::KeyItem::EphramadianGoldCoin),
            open,
        );
        return;
    }
    if cx.chapter_four
        && scene == crate::toau_missions::NAVUKGO_SCENE
        && npc.id == crate::toau_missions::BRONZE_GATE
    {
        npc.pages = crate::toau_chapter_four::gate_pages(cx.progress.completed(), open);
        return;
    }
    if cx.chapter_five
        && crate::toau_chapter_five::ZONES
            .iter()
            .any(|z| z.scene == scene && z.area == area.binding().area_ordinal)
    {
        if let Some(lines) = crate::toau_chapter_five::device_pages(
            npc.id,
            cx.progress.completed(),
            cx.keys.has(crate::key_items::KeyItem::PeriqiaPermit),
            open,
        ) {
            npc.pages = lines;
            return;
        }
    }
    if cx.chapter_six {
        let ordinal = area.binding().area_ordinal;
        if crate::toau_chapter_six::ZONES
            .iter()
            .any(|z| z.scene == scene && z.area == ordinal)
        {
            if let Some(lines) = crate::toau_chapter_six::device_pages(
                npc.id,
                cx.progress.completed(),
                cx.keys.has(crate::key_items::KeyItem::NyzulIsleRoute),
                open,
            ) {
                // With the finale (28I) the mark points home instead of
                // naming the Ragnarok wait.
                npc.pages = lines
                    .into_iter()
                    .map(|l| {
                        if cx.finale && l == crate::toau_missions::RAGNAROK_NOTE {
                            crate::toau_missions::RAGNAROK_HINT.to_owned()
                        } else {
                            l
                        }
                    })
                    .collect();
                return;
            }
        }
        // Pherimociel (a Chains of Promathia session speaker) points to the
        // Leypoint while Unraveling Reason is due; otherwise his pages are
        // Promathia's.
        let p = crate::cop_missions::PHERIMOCIEL;
        if scene == p.scene && ordinal == p.area && npc.id == p.id {
            if let Some(lines) = crate::toau_chapter_six::pherimociel_pages(cx.progress.completed())
            {
                if cx.eligible {
                    npc.pages = lines;
                }
            }
            return;
        }
    }
    if let Some(lines) = crate::toau_missions::pages(cx, scene, npc.id) {
        npc.pages = lines;
    }
}

/// Saved Aht Urhgan progress, battlefields or key items require the mission
/// capability; records must be canonical, agree with each other and hold
/// exactly the key items their steps granted. Progress beyond the stop
/// (Immortal Sentries) belongs to content not in this build. `shape` is the
/// catalog's (`shape`).
pub(super) fn validate_checkpoint(
    cp: &Checkpoint,
    available: bool,
    shape: crate::toau_missions::Shape,
) -> Result<(), String> {
    cp.aht.validate()?;
    cp.aht_battlefields.validate()?;
    cp.aht_battlefields.consistent_with(cp.aht.completed())?;
    if (cp.aht.used() || cp.aht_battlefields.used() || cp.key_items.aht_urhgan_used()) && !available
    {
        return Err(
            "Saved Treasures of Aht Urhgan progress requires the Treasures of Aht Urhgan missions; preserve save"
                .into(),
        );
    }
    // The finale items (28I) live in the ordinary bag and storage records:
    // at most one ring, one Imperial Standard and one Glory Crown, each only
    // once its step is complete.
    let held = |item: crate::inventory::Item| {
        u32::from(cp.inventory.count(item)) + u32::from(cp.storage.count(item))
    };
    let rings: u32 = crate::toau_missions::RINGS.iter().map(|r| held(*r)).sum();
    let finale_items = [
        crate::toau_missions::RINGS[0],
        crate::toau_missions::RINGS[1],
        crate::toau_missions::RINGS[2],
        crate::toau_missions::STANDARD,
        crate::toau_missions::CROWN,
    ];
    if finale_items.iter().any(|i| held(*i) > 0) && !available {
        return Err(
            "Saved Treasures of Aht Urhgan rewards require the Treasures of Aht Urhgan missions; preserve save"
                .into(),
        );
    }
    if rings > 1
        || finale_items.iter().any(|i| {
            held(*i) > 1
                || (held(*i) > 0
                    && crate::toau_missions::reward_allowed(*i, cp.aht.completed()) != Some(true))
        })
    {
        return Err(
            "Saved Treasures of Aht Urhgan rewards disagree with mission progress; preserve save"
                .into(),
        );
    }
    if cp.aht.completed() > crate::toau_missions::stop(shape) {
        return Err(match shape {
            crate::toau_missions::Shape::Finale => "Saved Treasures of Aht Urhgan progress beyond the line's end; preserve save",
            crate::toau_missions::Shape::ChapterSix => "Saved Treasures of Aht Urhgan progress beyond Ragnarok belongs to content not in this world; preserve save",
            crate::toau_missions::Shape::ChapterFive => "Saved Treasures of Aht Urhgan progress beyond Stirrings of War belongs to content not in this world; preserve save",
            crate::toau_missions::Shape::ChapterFour => "Saved Treasures of Aht Urhgan progress beyond Puppet in Peril belongs to content not in this world; preserve save",
            crate::toau_missions::Shape::ChapterThree => "Saved Treasures of Aht Urhgan progress beyond Shield of Diplomacy belongs to content not in this world; preserve save",
            crate::toau_missions::Shape::ChapterTwo => "Saved Treasures of Aht Urhgan progress beyond The Black Coffin belongs to content not in this world; preserve save",
            crate::toau_missions::Shape::ChapterOne => "Saved Treasures of Aht Urhgan progress beyond Undersea Scouting belongs to content not in this world; preserve save",
            crate::toau_missions::Shape::Missions => "Saved Treasures of Aht Urhgan progress beyond Immortal Sentries needs a Staging Point; preserve save",
        }
        .into());
    }
    // A fight at the stop (The Black Coffin before 28E, Shield of Diplomacy
    // before 28F) is not in this world, so it cannot be open.
    if cp
        .aht_battlefields
        .active()
        .is_some_and(|(b, _)| b.step >= crate::toau_missions::stop(shape))
    {
        return Err(
            "Saved Treasures of Aht Urhgan battlefield belongs to content not in this world; preserve save"
                .into(),
        );
    }
    // Jody's acid (28D) is a field drop held only while Royal Puppeteer is
    // due; every other Aht Urhgan key item is exactly the line's replay.
    let mut held = cp.key_items.aht_urhgan_only();
    if held.take(crate::key_items::KeyItem::JodysAcid)
        && !crate::toau_missions::acid_allowed(cp.aht.completed())
    {
        return Err(
            "Saved Jody's acid disagrees with Treasures of Aht Urhgan progress; preserve save"
                .into(),
        );
    }
    let mut expected = crate::toau_missions::expected_keys(cp.aht.completed())?;
    // What the mission in progress has handed over already, step by step.
    for b in crate::story_beats::of(crate::story_beats::Line::AhtUrhgan, cp.aht.completed()) {
        if cp.aht.beats() & (1 << b.bit) != 0 {
            for k in &b.takes {
                expected.take(*k);
            }
            for k in &b.gives {
                expected.grant(*k);
            }
        }
    }
    expected.take(crate::key_items::KeyItem::JodysAcid);
    if held != expected {
        return Err(
            "Saved Treasures of Aht Urhgan key items disagree with mission progress; preserve save"
                .into(),
        );
    }
    Ok(())
}

/// Examining a ferry device or (28C) a Runic Portal: an eligible character
/// (a nation campaign career; for a portal, once Immortal Sentries is
/// complete) leaves the host a one-way request; anyone else only reads why
/// not. Returns whether a request was left.
pub(super) fn talk(state: &mut State, actor: u32) -> bool {
    let Some(scene) = state.area.as_ref().map(|a| a.binding().scene) else {
        return false;
    };
    // The 28H Nyzul Isle stand-in devices.
    if let Some(route) =
        crate::toau_chapter_six::device_route(scene, actor).filter(|_| state.toau_chapter_six)
    {
        let home = state
            .npcs
            .iter()
            .find(|n| n.id == actor)
            .map(|n| n.position);
        let open = crate::toau_chapter_six::open(route, state.aht.completed());
        return match home {
            Some(home) if open && state.career.campaign().is_some() => {
                state.teleport = Some(crate::toau_chapter_six::request(route, actor, home));
                true
            }
            _ => {
                state.teleport = None;
                false
            }
        };
    }
    // The 28G Periqia stand-in devices, unless Assault answers them (the
    // Dvucca Isle seal with a Periqia mission taken, the rune with one
    // under way).
    if let Some(route) = crate::toau_chapter_five::device_route(scene, actor)
        .filter(|_| state.toau_chapter_five && !super::assault_actions::claims(state, actor))
    {
        let home = state
            .npcs
            .iter()
            .find(|n| n.id == actor)
            .map(|n| n.position);
        let open = crate::toau_chapter_five::open(route, state.aht.completed());
        return match home {
            Some(home) if open && state.career.campaign().is_some() => {
                state.teleport = Some(crate::toau_chapter_five::request(route, actor, home));
                true
            }
            _ => {
                state.teleport = None;
                false
            }
        };
    }
    // The 28D route devices: the Silver Sea ferry and the Undersea Scouting
    // route.
    if let Some(route) =
        crate::toau_chapter_two::device_route(scene, actor).filter(|_| state.toau_chapter_two)
    {
        let home = state
            .npcs
            .iter()
            .find(|n| n.id == actor)
            .map(|n| n.position);
        let open = crate::toau_chapter_two::open(route, state.aht.completed());
        return match home {
            Some(home) if open && state.career.campaign().is_some() => {
                state.teleport = Some(crate::toau_chapter_two::request(route, actor, home));
                true
            }
            _ => {
                state.teleport = None;
                false
            }
        };
    }
    if let Some(portal) =
        crate::aht_urhgan_zones::portal_passage(scene, actor).filter(|_| state.toau_chapter_one)
    {
        let home = state
            .npcs
            .iter()
            .find(|n| n.id == actor)
            .map(|n| n.position);
        let open = crate::aht_urhgan_zones::portal_open(state.aht.completed());
        return match home {
            Some(home) if open && state.career.campaign().is_some() => {
                state.teleport = Some(crate::aht_urhgan_zones::portal_request(portal, actor, home));
                true
            }
            _ => {
                state.teleport = None;
                false
            }
        };
    }
    let Some(ferry) = crate::aht_urhgan_zones::ferry_passage(scene, actor) else {
        return false;
    };
    if state.career.campaign().is_none() {
        state.teleport = None;
        return false;
    }
    let Some(home) = state
        .npcs
        .iter()
        .find(|n| n.id == actor)
        .map(|n| n.position)
    else {
        return false;
    };
    state.teleport = Some(crate::aht_urhgan_zones::ferry_request(ferry, actor, home));
    true
}

/// What a ferry device in the loaded area says.
pub(super) fn refresh_pages(eligible: bool, area: &crate::area::Definition, npc: &mut Npc) {
    if let Some(ferry) = crate::aht_urhgan_zones::ferry_passage(area.binding().scene, npc.id) {
        npc.pages = crate::aht_urhgan_zones::ferry_pages(ferry, eligible);
    }
}
/// What a 28D route device in the loaded area says.
pub(super) fn refresh_route_pages(
    eligible: bool,
    completed: u8,
    area: &crate::area::Definition,
    npc: &mut Npc,
) {
    if let Some(route) = crate::toau_chapter_two::device_route(area.binding().scene, npc.id) {
        npc.pages = crate::toau_chapter_two::pages(
            route,
            crate::toau_chapter_two::open(route, completed),
            eligible,
        );
    }
}
/// What a 28G Periqia stand-in device in the loaded area says.
pub(super) fn refresh_assault_pages(
    eligible: bool,
    completed: u8,
    area: &crate::area::Definition,
    npc: &mut Npc,
) {
    if let Some(route) = crate::toau_chapter_five::device_route(area.binding().scene, npc.id) {
        npc.pages = crate::toau_chapter_five::pages(
            route,
            crate::toau_chapter_five::open(route, completed),
            eligible,
        );
    }
}
/// What a 28H Nyzul Isle stand-in device in the loaded area says.
pub(super) fn refresh_nyzul_pages(
    eligible: bool,
    completed: u8,
    area: &crate::area::Definition,
    npc: &mut Npc,
) {
    if let Some(route) = crate::toau_chapter_six::device_route(area.binding().scene, npc.id) {
        npc.pages = crate::toau_chapter_six::pages(
            route,
            crate::toau_chapter_six::open(route, completed),
            eligible,
        );
    }
}
/// What a Runic Portal in the loaded area says (28C).
pub(super) fn refresh_portal_pages(
    eligible: bool,
    completed: u8,
    area: &crate::area::Definition,
    npc: &mut Npc,
) {
    if let Some(portal) = crate::aht_urhgan_zones::portal_passage(area.binding().scene, npc.id) {
        npc.pages = crate::aht_urhgan_zones::portal_pages(
            portal,
            crate::aht_urhgan_zones::portal_open(completed),
            eligible,
        );
    }
}
