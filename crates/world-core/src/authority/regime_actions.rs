//! Fields and Grounds of Valor in the authority (`crate::regimes`).
//!
//! A Field Manual or Grounds Tome is a warp-network site
//! (`warp_network::Role::Regime`): while its dialogue is open its menu
//! ([`State::regime_menu`]) offers the zone's pages and, with a regime under
//! way, its cancellation, as `Command::Warp(Choice::Regime(_))` rows. A
//! field monster's defeat counts toward the regime ([`defeat`]); the last
//! one pays the reward and ends it.
use super::*;
use crate::battle::Kind;
use crate::regimes as rg;
use crate::warp_network as wn;

impl State {
    /// The menu of a book whose dialogue is open.
    pub fn regime_menu(&self, site: &wn::Site) -> Option<wn::Menu> {
        if site.role != wn::Role::Regime {
            return None;
        }
        let book = rg::book(site.at.zone, site.id)?;
        let mut entries = Vec::new();
        if self.regime.is_some() {
            let choice = wn::Choice::Regime(rg::CANCEL);
            entries.push(wn::Entry {
                choice,
                label: "Cancel the training regime".into(),
                fee: 0,
                blocker: self.regime_blocker(site, choice),
            });
        }
        for p in rg::pages(book.zone) {
            let choice = wn::Choice::Regime(p.number);
            entries.push(wn::Entry {
                choice,
                label: p.label(),
                fee: 0,
                blocker: self.regime_blocker(site, choice),
            });
        }
        // The book's latest page (its own, or what an area's field practice
        // set on the same actor), then the regime under way.
        let mut lines = vec![self
            .npcs
            .iter()
            .find(|n| n.id == site.id)
            .and_then(|n| n.pages.last().cloned())
            .unwrap_or_else(|| rg::BOOK_PAGE.into())];
        lines.extend(self.regime.map(|a| a.progress()));
        Some(wn::Menu {
            site: site.id,
            title: format!("{} | {}", book.kind.book(), wn::zone_label(book.zone)),
            lines,
            entries,
        })
    }
    /// Why a book's row cannot be taken now.
    pub fn regime_blocker(&self, site: &wn::Site, choice: wn::Choice) -> Option<String> {
        if let Some(reason) = self.lifecycle_blocker(true) {
            return Some(reason.into());
        }
        let wn::Choice::Regime(code) = choice else {
            return Some("This book does not offer that".into());
        };
        if code == rg::CANCEL {
            return self
                .regime
                .is_none()
                .then(|| "No training regime is under way".into());
        }
        let page = rg::page(site.at.zone, code)?;
        self.regime
            .is_some_and(|a| a.regime == page.regime && a.killed == [0; rg::MAX_SLOTS])
            .then(|| "Under way".into())
    }
}

/// Take a book's row. `Ok(false)` when it cannot be taken now.
pub(super) fn choose(
    state: &mut State,
    site: &wn::Site,
    choice: wn::Choice,
) -> Result<bool, String> {
    if state.regime_blocker(site, choice).is_some() {
        return Ok(false);
    }
    let wn::Choice::Regime(code) = choice else {
        return Ok(false);
    };
    if code == rg::CANCEL {
        state.regime = None;
        return Ok(true);
    }
    let Some(page) = rg::page(site.at.zone, code) else {
        return Ok(false);
    };
    state.regime = Some(rg::Active::new(page));
    let grounds = rg::books()
        .iter()
        .any(|b| b.zone == site.at.zone && b.kind == rg::Kind::Grounds);
    super::roe_actions::count(state, crate::objectives::Deed::Regime(grounds));
    Ok(true)
}

/// A field fight won against actor `id` (with experience when `gives_exp`):
/// the active regime counts it when it is a field monster of a slot's name
/// in the regime's zone; the last one pays and ends the regime.
pub(super) fn defeat(state: &mut State, gives_exp: bool, id: u32) {
    let Some(mut active) = state.regime else {
        return;
    };
    let Some(zone) = state.area.as_ref().map(|a| a.binding().area_ordinal) else {
        return;
    };
    let Some(s) = crate::field_spawns::spawn(id).filter(|s| s.zone == zone) else {
        return;
    };
    let Some(counted) = active.count(zone, &s.name, gives_exp) else {
        return;
    };
    let now = state.clock.ticks();
    match counted {
        rg::Counted::Slot { killed, needed } => {
            state.regime = Some(active);
            state
                .battle
                .push(now, Kind::RegimeProgress { killed, needed });
        }
        rg::Counted::Complete { killed, needed } => {
            state.regime = None;
            state
                .battle
                .push(now, Kind::RegimeProgress { killed, needed });
            let Some(page) = active.page() else {
                return;
            };
            let exp = award_exp(state, page.exp(state.warp_level()));
            state.battle.push(now, Kind::RegimeComplete { exp });
            // Tabs, prowess and repeating (`side_systems::valor`).
            let reward = super::side_actions::valor_actions::finished(state, page);
            let received = state.wallet.credit(reward);
            state.battle.push(
                now,
                Kind::EnemyGil {
                    amount: reward,
                    received,
                },
            );
        }
    }
}

/// The regime's experience to the main job, through the Settings
/// experience rate; what was applied.
pub(super) fn award_exp(state: &mut State, amount: u32) -> u32 {
    if amount == 0 || state.career.main().is_none() {
        return 0;
    }
    let Ok(rules) = crate::job_content::rules_for(state.career) else {
        return 0;
    };
    let amount = state.session_rules.experience(amount);
    // In limit mode (or at the banked limit) it is limit points, as a won
    // fight's.
    if state.merits.retail.active() {
        if let Some((points, gained)) = super::retail_merit_actions::award(state, amount, rules) {
            state.battle.push(
                state.clock.ticks(),
                crate::battle::Kind::LimitPoints {
                    points,
                    merit_total: (gained > 0).then_some(state.merits.retail.points()),
                    chain: 0,
                },
            );
            return 0;
        }
    }
    state.career.award(amount, rules).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::collision::CollisionWorld;
    use glam::{Vec2, Vec3};

    /// An Authority in `zone` on a flat floor at the height of the zone's
    /// first book, so the book stands.
    fn host(zone: u16) -> Authority {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap()
            .scene;
        let b = rg::books().iter().find(|b| b.zone == zone).unwrap();
        let y = -b.at[1];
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
                Vec3::new(b.at[0], y, b.at[2] + 1.5),
            )
            .unwrap(),
        );
        let (x0, x1) = (-900., 900.);
        Authority::new_area(
            CollisionWorld::new([
                [[x0, y, x0], [x1, y, x1], [x1, y, x0]],
                [[x0, y, x0], [x0, y, x1], [x1, y, x1]],
            ]),
            Vec2::new(b.at[0], b.at[2] + 1.5),
            scene,
            area,
        )
        .unwrap()
    }

    fn spawn_of(zone: u16, name: &str) -> u32 {
        crate::field_spawns::zone_spawns(zone)
            .find(|s| s.name == name)
            .unwrap()
            .id
    }

    #[test]
    fn a_book_stands_and_offers_its_pages() {
        let h = host(100);
        let b = rg::books().iter().find(|b| b.zone == 100).unwrap();
        let npc = h.state.npcs.iter().find(|n| n.id == b.id).unwrap();
        assert_eq!(npc.name, "Field Manual");
        let site = wn::site_for(100, b.id).unwrap();
        assert_eq!(site.role, wn::Role::Regime);
        let menu = h.state.regime_menu(site).unwrap();
        assert_eq!(menu.entries.len(), rg::pages(100).count());
        assert_eq!(menu.entries[0].choice, wn::Choice::Regime(1));
        assert!(menu.title.starts_with("Field Manual"), "{}", menu.title);
        assert_eq!(
            crate::session_actors::presentation_kind(h.state.area.as_deref(), b.id),
            Some(crate::session_actors::SessionKind::Object)
        );
    }

    /// Garlaige Citadel's tome also gives its area's field practice; it offers
    /// its pages all the same.
    #[test]
    fn a_book_with_a_field_practice_offers_its_pages_too() {
        for b in rg::books() {
            let mut h = host(100);
            let site = wn::site_for(b.zone, b.id).unwrap();
            let pages = rg::pages(b.zone).count();
            assert!(pages > 0, "zone {}", b.zone);
            let menu = h.state.regime_menu(site).unwrap();
            assert_eq!(menu.entries.len(), pages, "zone {}", b.zone);
            assert!(menu.entries.iter().all(|e| e.blocker.is_none()));
            let first = menu.entries[0].choice;
            assert!(choose(&mut h.state, site, first).unwrap());
        }
    }

    #[test]
    fn choosing_a_page_sets_the_regime_and_cancel_ends_it() {
        let mut h = host(100);
        let site = wn::site_for(100, rg::books()[0].id).unwrap();
        // Cancelling without a regime is blocked.
        assert!(h
            .state
            .regime_blocker(site, wn::Choice::Regime(rg::CANCEL))
            .is_some());
        assert!(choose(&mut h.state, site, wn::Choice::Regime(2)).unwrap());
        assert_eq!(h.state.regime.unwrap().regime, 2);
        // The same page again is blocked; another page replaces it.
        assert!(!choose(&mut h.state, site, wn::Choice::Regime(2)).unwrap());
        assert!(choose(&mut h.state, site, wn::Choice::Regime(3)).unwrap());
        assert_eq!(h.state.regime.unwrap().regime, 3);
        // A page the book does not have.
        assert!(!choose(&mut h.state, site, wn::Choice::Regime(9)).unwrap());
        let menu = h.state.regime_menu(site).unwrap();
        assert_eq!(menu.entries[0].choice, wn::Choice::Regime(rg::CANCEL));
        assert!(menu.lines[1].starts_with("Page 3 under way"));
        assert!(choose(&mut h.state, site, wn::Choice::Regime(rg::CANCEL)).unwrap());
        assert_eq!(h.state.regime, None);
    }

    #[test]
    fn a_book_row_crosses_the_intent_protocol() {
        for code in [rg::CANCEL, 1, rg::MAX_PAGES] {
            let r = Request {
                sequence: 7,
                command: Command::Warp(wn::Choice::Regime(code)),
            };
            assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
        }
        let mut bytes = Request {
            sequence: 7,
            command: Command::Warp(wn::Choice::Regime(1)),
        }
        .encode()
        .unwrap();
        bytes[21] = rg::MAX_PAGES + 1;
        assert!(Request::decode(&bytes).is_err());
    }

    #[test]
    fn the_right_monsters_count_and_completion_pays_and_clears() {
        let mut h = host(100);
        h.state.wallet = h.state.wallet.prepare();
        h.state.side.tabs.repeat = false;
        let site = wn::site_for(100, rg::books()[0].id).unwrap();
        // Page 3: five Scarab Beetles and one Forest Funguar.
        assert!(choose(&mut h.state, site, wn::Choice::Regime(3)).unwrap());
        let beetle = spawn_of(100, "Scarab Beetle");
        let funguar = spawn_of(100, "Forest Funguar");
        let hare = spawn_of(100, "Forest Hare");
        // Another monster, and a defeat without experience, count nothing.
        defeat(&mut h.state, true, hare);
        defeat(&mut h.state, false, beetle);
        // Another zone's field monster counts nothing here.
        defeat(&mut h.state, true, spawn_of(101, "Forest Funguar"));
        assert_eq!(h.state.regime.unwrap().killed, [0; 4]);
        for _ in 0..5 {
            defeat(&mut h.state, true, beetle);
        }
        assert_eq!(h.state.regime.unwrap().killed, [5, 0, 0, 0]);
        assert!(h.state.battle.entries().iter().any(|e| e.kind
            == Kind::RegimeProgress {
                killed: 5,
                needed: 5
            }));
        let gil = h.state.wallet.gil();
        defeat(&mut h.state, true, funguar);
        assert_eq!(h.state.regime, None);
        assert_eq!(h.state.wallet.gil(), gil + 300);
        assert!(h
            .state
            .battle
            .entries()
            .iter()
            .any(|e| matches!(e.kind, Kind::RegimeComplete { .. })));
        // With no regime nothing counts.
        defeat(&mut h.state, true, funguar);
        assert_eq!(h.state.wallet.gil(), gil + 300);
    }
}
