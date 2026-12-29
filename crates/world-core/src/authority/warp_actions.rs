//! re751: Home Points, Survival Guides and outpost warps
//! (`crate::warp_network`).
//!
//! The sites are owned zone entities the authority adds to their zone's
//! areas outside the population identity (as the town shopkeepers). Talking
//! to one registers it in the TEL1 book (character progress) and opens its
//! dialogue; while that dialogue is open the site's menu
//! ([`State::warp_menu`]) offers its rows, and `Command::Warp` takes one:
//! setting the home point changes the book at once; a warp leaves a session
//! [`crate::warp_network::Request`] that the host carries out (the fee is paid
//! only with the committed arrival, `Authority::paid_warp_network_checkpoint`).
use super::*;
use crate::warp_network as wn;

impl State {
    /// The warp site whose dialogue is open in this area.
    pub fn warp_site(&self) -> Option<&'static wn::Site> {
        let zone = self.area.as_ref()?.binding().area_ordinal;
        let id = self.conversation.npc_id()?;
        wn::site_for(zone, id).filter(|_| self.npcs.iter().any(|n| n.id == id))
    }
    /// The character's main level (outpost minimums).
    pub fn warp_level(&self) -> u8 {
        let career = self.career;
        crate::job_content::rules_for(career)
            .ok()
            .and_then(|rules| career.progress(career.main()?, rules).ok())
            .map_or(1, |p| p.level)
    }
    /// The single area gate every warp asks (the [S] lock).
    pub fn warp_gate(&self, zone: u16) -> Option<&'static str> {
        crate::zone_access::entry_blocker(zone, self)
    }
    fn warp_context<'a>(
        &self,
        gate: &'a dyn Fn(u16) -> Option<&'static str>,
        maw_open: &'a dyn Fn(u8) -> bool,
    ) -> wn::Context<'a> {
        wn::Context {
            book: self.warp_book,
            gil: self.wallet.gil(),
            white: crate::rhapsodies::white(&self.quest_log),
            level: self.warp_level(),
            gate,
            maw_open,
        }
    }
    /// re797: whether the passage of maw row `n` is open to this character.
    pub fn maw_open(&self, n: u8) -> bool {
        crate::shadowreign::maws()
            .get(usize::from(n))
            .is_some_and(|m| crate::shadowreign::passage_open(m, &self.key_items, self.wotg))
    }
    /// The menu of the site whose dialogue is open. re797: a maw whose
    /// passage is closed (and not under way) has no menu, only its page.
    pub fn warp_menu(&self) -> Option<wn::Menu> {
        self.side_menu(self.site_menu())
    }
    fn site_menu(&self) -> Option<wn::Menu> {
        let site = self.warp_site()?;
        // re803: Abyssea's maws, confluxes and Conflux Surveyor.
        if matches!(
            site.role,
            wn::Role::AbysseaMaw(_) | wn::Role::Conflux(_) | wn::Role::AbysseaService(_)
        ) {
            return self.abyssea_menu(site);
        }
        // re816: a Waypoint of Adoulin or its frontier.
        if matches!(site.role, wn::Role::Waypoint(_)) {
            return self.soa_menu(site);
        }
        // Dynamis's entry NPCs, Somnial Thresholds and goblins.
        if dynamis_site(site) {
            return self.dynamis_menu(site);
        }
        // Sagheera's Cosmo-Cleanse (`limbus`).
        if matches!(site.role, wn::Role::LimbusVendor | wn::Role::LimbusEntry(_)) {
            return self.limbus_menu(site);
        }
        // re839: a coalition's assignment desk.
        if matches!(site.role, wn::Role::Coalition(_)) {
            return self.coalition_menu(site);
        }
        // A Field Manual or Grounds Tome.
        if site.role == wn::Role::Regime {
            return self.regime_menu(site);
        }
        // A nation's gate or embassy guard (`conquest`).
        if site.role == wn::Role::Eminence {
            return self.eminence_menu(site);
        }
        if matches!(site.role, wn::Role::Guard(_)) {
            return self.guard_menu(site);
        }
        if let wn::Role::Maw(n) = site.role {
            if !self.maw_open(n) && self.warp_request.is_none_or(|r| r.site != site.id) {
                return None;
            }
        }
        let gate = |zone| self.warp_gate(zone);
        let maw = |n| self.maw_open(n);
        let mut menu = wn::menu(site, &self.warp_context(&gate, &maw));
        // An outpost overseer's conquest stock, a teleporter's warps for
        // conquest points (`conquest`).
        if let Some(rows) = self.conquest_entries(site) {
            if !rows.is_empty() {
                let nation = super::field_drop_actions::nation_rank(self).0;
                menu.lines.push(format!(
                    "{} | {} conquest points",
                    self.signet_line(),
                    self.conquest.points(nation)
                ));
            }
            if matches!(site.role, wn::Role::Overseer(..)) {
                menu.lines.extend(self.rank_line());
            }
            menu.entries.extend(rows);
        }
        if let Some(reason) = self.warp_lifecycle_blocker() {
            for e in &mut menu.entries {
                e.blocker.get_or_insert_with(|| reason.into());
            }
        }
        Some(menu)
    }
    pub(super) fn warp_lifecycle_blocker(&self) -> Option<&'static str> {
        if let Some(reason) = self.lifecycle_blocker(true) {
            return Some(reason);
        }
        if self.career.campaign().is_none() {
            return Some("Teleports require a campaign character");
        }
        if self.puppetmaster_instance.active() {
            return Some("Use the checked Puppetmaster trial exit first");
        }
        if self.player.motion.airborne() {
            return Some("Land first");
        }
        if self.warp_request.is_some() {
            return Some("A warp is already under way");
        }
        None
    }
    /// Why this menu row cannot be taken now, if it cannot.
    pub fn warp_blocker(&self, choice: wn::Choice) -> Option<String> {
        if let Some(reason) = self.warp_lifecycle_blocker() {
            return Some(reason.into());
        }
        // A side system's row (`side_systems`).
        if let wn::Choice::Side(row) = choice {
            return self.side_blocker(row);
        }
        let Some(site) = self.warp_site() else {
            return Some("Speak with a Home Point, Survival Guide or outpost teleporter".into());
        };
        if matches!(
            site.role,
            wn::Role::AbysseaMaw(_) | wn::Role::Conflux(_) | wn::Role::AbysseaService(_)
        ) {
            return self.abyssea_blocker(site, choice);
        }
        if matches!(site.role, wn::Role::Waypoint(_)) {
            return self.soa_blocker(site, choice);
        }
        if dynamis_site(site) {
            return self.dynamis_blocker(site, choice);
        }
        if matches!(site.role, wn::Role::LimbusVendor | wn::Role::LimbusEntry(_)) {
            return self.limbus_blocker(site, choice);
        }
        if matches!(site.role, wn::Role::Coalition(_)) {
            return self.coalition_blocker(site, choice);
        }
        if site.role == wn::Role::Regime {
            return self.regime_blocker(site, choice);
        }
        // A sparks seller (`roe`).
        if site.role == wn::Role::Eminence {
            return self.eminence_blocker(site, choice);
        }
        // A conquest row (`conquest`).
        if matches!(choice, wn::Choice::Conquest(_)) || matches!(site.role, wn::Role::Guard(_)) {
            return self.conquest_blocker(site, choice);
        }
        let gate = |zone| self.warp_gate(zone);
        let maw = |n| self.maw_open(n);
        wn::blocker(site, choice, &self.warp_context(&gate, &maw))
    }
}

/// Touching a site (the Interact that opens its dialogue): register what it
/// registers and set its page.
pub(super) fn touch(state: &mut State, id: u32) {
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return;
    };
    let Some(site) = wn::site_for(zone, id) else {
        return;
    };
    // re797: a maw's page is its examination's (`shadowreign::examine`);
    // re803: so are Abyssea's sites' (`abyssea_actions::examine`).
    if state.career.campaign().is_none()
        || matches!(
            site.role,
            wn::Role::Maw(_)
                | wn::Role::AbysseaMaw(_)
                | wn::Role::Conflux(_)
                | wn::Role::AbysseaService(_)
                // re816: so is a Waypoint's (`soa_actions`).
                | wn::Role::Waypoint(_)
                // re839: and a coalition desk's (`coalition_actions`).
                | wn::Role::Coalition(_)
                // And Dynamis's sites' (`dynamis_actions`).
                | wn::Role::DynamisEntry(_)
                | wn::Role::DynamisThreshold(_)
                | wn::Role::DynamisVendor(_)
                // And Sagheera's and the sectors' entries' (`limbus_actions`).
                | wn::Role::LimbusVendor
                | wn::Role::LimbusEntry(_)
                // A conquest guard's is its talk's (`field_drop_actions`).
                | wn::Role::Guard(_)
        )
    {
        return;
    }
    let new = wn::registers(site).is_some_and(|key| state.warp_book.register(key));
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == id) {
        npc.pages = wn::pages(site, new);
    }
    // re817: an outpost's Conquest Overseer of the character's nation
    // bestows Signet.
    super::field_drop_actions::overseer(state, site);
}

/// re797: examining a Cavernous Maw (the Interact that opens its dialogue).
/// WotG mission 1 at a "new" maw: the feather, the mission, a random [S]
/// twin registered and a warp request to it (taken once the dialogue and
/// its event close); a registered maw (or a past maw's first use) offers
/// its passage on the warp menu; otherwise nothing happens. The maw's owned
/// event is named for presentation (`State::maw_event`).
pub(super) fn examine_maw(state: &mut State, actor: u32) {
    let Some(binding) = state.area.as_ref().map(|a| a.binding()) else {
        return;
    };
    let zone = binding.area_ordinal;
    let Some(m) = crate::shadowreign::maw_for(zone, actor) else {
        return;
    };
    // A later mission's or a quest's scene at the maw comes before its
    // passage.
    if super::wotg_actions::epilogue_talk(state, actor)
        || super::quest_log_actions::maw_talk(state, actor)
    {
        return;
    }
    let fresh = !state
        .key_items
        .has(crate::key_items::KeyItem::PureWhiteFeather);
    if fresh && m.new.is_some() {
        if let Some(reason) = state.warp_lifecycle_blocker() {
            if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
                npc.pages = vec![reason.into()];
            }
            return;
        }
    }
    let roll = state.clock.ticks();
    let Some((examined, m)) =
        crate::shadowreign::examine(zone, actor, &mut state.key_items, &mut state.wotg, roll)
    else {
        return;
    };
    let (event, params) = match examined {
        crate::shadowreign::Examined::MissionOne { event, bit, to } => {
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::WingsMission(crate::wotg::CAVERNOUS_MAWS),
            );
            // The [S] twin of the present maw of bit `to`.
            let present = crate::shadowreign::maws()
                .iter()
                .position(|x| x.bit == to && x.side == crate::shadowreign::Side::Present)
                .and_then(|i| u8::try_from(i).ok());
            if let Some(index) = present {
                state.warp_request = Some(wn::Request {
                    key: wn::Key {
                        network: wn::Network::Maw,
                        index,
                    },
                    scene: binding.scene,
                    site: actor,
                    home: state.player.position,
                    fee: 0,
                });
                state.moving = false;
            }
            (Some(event), Some([i32::from(bit), 0, 0, 0, 0, 0, 0, 0]))
        }
        // re800: WotG mission 2 at a mission maw (the maw is registered).
        crate::shadowreign::Examined::MissionTwo { event, bit } => {
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::WingsMission(crate::wotg::BACK_TO_THE_BEGINNING),
            );
            (
                Some(event),
                Some(crate::shadowreign::mission_two_params(bit)),
            )
        }
        crate::shadowreign::Examined::Passage { event } => (Some(event), None),
        crate::shadowreign::Examined::Nothing => (None, None),
    };
    if let Some(event) = event {
        let serial = state.maw_event.map_or(1, |(_, _, s, _)| s + 1);
        state.maw_event = Some((zone, event, serial, params));
    }
    // re833: the passage follows the warp (or add) event's answer, as
    // LandSandBoat's `xi.maws.onEventFinish` reads it: option 1 goes (a past
    // maw registers its pair), any other answer stays. The passage is taken
    // now (an event that cannot play keeps it) and withdrawn on another
    // answer.
    if let crate::shadowreign::Examined::Passage { .. } = examined {
        take_maw_passage(state, actor, &m);
    }
    if let Some(npc) = state.npcs.iter_mut().find(|n| n.id == actor) {
        npc.pages = vec![crate::shadowreign::page(examined, &m)];
    }
}

/// re833: maw `m`'s passage taken from its event, waiting for the answer.
fn take_maw_passage(state: &mut State, actor: u32, m: &crate::shadowreign::Maw) {
    let Some(index) = crate::shadowreign::index_of(m) else {
        return;
    };
    let key = wn::Key {
        network: wn::Network::Maw,
        index,
    };
    // The dialogue opens after the examination: the maw's own site rules.
    let Some(binding) = state.area.as_ref().map(|a| a.binding()) else {
        return;
    };
    let Some(site) = wn::site_for(binding.area_ordinal, actor) else {
        return;
    };
    let gate = |zone| state.warp_gate(zone);
    let open = |n| state.maw_open(n);
    if state.warp_lifecycle_blocker().is_some()
        || wn::blocker(site, wn::Choice::Go(key), &state.warp_context(&gate, &open)).is_some()
    {
        return;
    }
    let scene = binding.scene;
    let before = state.wotg;
    crate::shadowreign::take_passage(m, &mut state.wotg);
    state.warp_request = Some(wn::Request {
        key,
        scene,
        site: actor,
        home: state.player.position,
        fee: 0,
    });
    state.moving = false;
    super::event_answer_actions::expect(
        state,
        actor,
        crate::event_answer::Keeps::Is(crate::shadowreign::PASSAGE_GOES),
        crate::event_answer::Otherwise::MawPassage {
            before: Box::new(before),
        },
    );
}

/// Take a menu row. `Ok(false)` when it cannot be taken now.
pub(super) fn choose(state: &mut State, choice: wn::Choice) -> Result<bool, String> {
    if state.warp_blocker(choice).is_some() {
        return Ok(false);
    }
    if let wn::Choice::Side(row) = choice {
        return super::side_actions::choose(state, row);
    }
    let site = state.warp_site().ok_or("Missing warp site")?;
    if matches!(
        site.role,
        wn::Role::AbysseaMaw(_) | wn::Role::Conflux(_) | wn::Role::AbysseaService(_)
    ) {
        return super::abyssea_actions::choose(state, site, choice);
    }
    if matches!(site.role, wn::Role::Waypoint(_)) {
        return super::soa_actions::choose(state, site, choice);
    }
    if dynamis_site(site) {
        return super::dynamis_actions::choose(state, site, choice);
    }
    if matches!(site.role, wn::Role::LimbusVendor | wn::Role::LimbusEntry(_)) {
        return super::limbus_actions::choose(state, site, choice);
    }
    // re839: a coalition's assignment desk.
    if matches!(site.role, wn::Role::Coalition(_)) {
        return super::coalition_actions::choose(state, site, choice);
    }
    // A Field Manual or Grounds Tome.
    if site.role == wn::Role::Regime {
        return super::regime_actions::choose(state, site, choice);
    }
    // A sparks seller's stock.
    if site.role == wn::Role::Eminence {
        return super::roe_actions::choose(state, site, choice);
    }
    // A conquest guard's stock, a warp paid in conquest points.
    if matches!(choice, wn::Choice::Conquest(_)) {
        return super::conquest_actions::choose(state, site, choice);
    }
    match choice {
        wn::Choice::Side(_) => return Ok(false),
        wn::Choice::SetHome => {
            let wn::Role::HomePoint(hp) = site.role else {
                return Ok(false);
            };
            if !state.warp_book.set_home(hp) {
                return Ok(false);
            }
        }
        wn::Choice::Go(key) => {
            let scene = state
                .area
                .as_ref()
                .ok_or("Warp source missing")?
                .binding()
                .scene;
            let mut home = state
                .npcs
                .iter()
                .find(|n| n.id == site.id)
                .ok_or("Missing warp site actor")?
                .position;
            // re797: a maw answers from its retail 6 m reach, so the request
            // holds by where the character stands; a past maw registers its
            // pair as its passage is taken.
            if let wn::Role::Maw(n) = site.role {
                home = state.player.position;
                let m = crate::shadowreign::maws()
                    .get(usize::from(n))
                    .ok_or("Missing maw row")?;
                crate::shadowreign::take_passage(m, &mut state.wotg);
            }
            state.warp_request = Some(wn::Request {
                key,
                scene,
                site: site.id,
                home,
                fee: wn::fee(site, key, crate::rhapsodies::white(&state.quest_log))
                    .ok_or("Warp fee unavailable")?,
            });
            state.moving = false;
        }
        wn::Choice::Abyssea(_)
        | wn::Choice::Dynamis(_)
        | wn::Choice::Limbus(_)
        | wn::Choice::Kinetic
        | wn::Choice::Coalition(_)
        | wn::Choice::Regime(_)
        | wn::Choice::Conquest(_)
        | wn::Choice::Eminence(_) => return Ok(false),
    }
    state.conversation.close();
    Ok(true)
}

impl Authority {
    /// The departure of a committed warp: the item Warp's settled departure
    /// with the fee paid instead of the item. Only the live request issues
    /// it.
    pub fn paid_warp_network_checkpoint(&self, request: wn::Request) -> Result<Checkpoint, String> {
        self.departing(|a| {
            if a.state.warp_request != Some(request)
                || a.state.health.hp == 0
                || a.state.paused
                || a.state.player.motion.airborne()
            {
                return Err("Warp requires the live request of a living character".into());
            }
            let mut next = a.settled_departure_checkpoint()?;
            if request.fee > 0 && !next.data_mut().wallet.debit(request.fee) {
                return Err("Not enough gil for the warp; nothing was spent".into());
            }
            // An outpost warp paid in conquest points spends them with the
            // arrival (`conquest`).
            if let Some(points) = super::conquest_actions::warp_points(request) {
                let (nation, _) = super::field_drop_actions::nation_rank(&a.state);
                if !next.data_mut().conquest.debit(nation, points) {
                    return Err("Not enough conquest points for the warp; nothing was spent".into());
                }
            }
            // re803: a conflux warp spends its cruor with the arrival; leaving
            // Abyssea through its maw with visitant status stores the time
            // left (an eject has none left).
            // re816: a Waypoint warp spends its kinetic units with the
            // arrival (Onward to Adoulin's passage none).
            if request.key.network == wn::Network::Waypoint {
                let units = super::soa_actions::passage_units(&a.state, request)
                    .ok_or("Waypoint warp route unavailable")?;
                if !next.data_mut().soa.spend_kinetic(units) {
                    return Err(crate::soa::text::INSUFFICIENT_UNITS.into());
                }
            }
            if request.key.network == wn::Network::Abyssea {
                let cruor = super::abyssea_actions::passage_cruor(request.key);
                if cruor > 0 && !next.data_mut().abyssea.spend_cruor(cruor) {
                    return Err("Not enough cruor for the warp; nothing was spent".into());
                }
                let leaving = wn::destination(request.key)
                    .is_some_and(|d| !crate::abyssea::is_abyssea(d.arrival.zone));
                if let Some(v) = a.state.abyssea_visit.filter(|v| leaving && v.visitant) {
                    next.data_mut()
                        .abyssea
                        .store(if v.expired { 0 } else { v.seconds() });
                }
            }
            Ok(next)
        })
    }
}

/// Whether `site` is one of Dynamis's (`dynamis_actions`).
fn dynamis_site(site: &wn::Site) -> bool {
    matches!(
        site.role,
        wn::Role::DynamisEntry(_) | wn::Role::DynamisThreshold(_) | wn::Role::DynamisVendor(_)
    )
}
