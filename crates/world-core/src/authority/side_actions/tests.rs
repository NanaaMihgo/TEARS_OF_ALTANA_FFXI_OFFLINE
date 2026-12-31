use super::*;
use crate::collision::CollisionWorld;
use glam::{Vec2, Vec3};

/// An Authority in `zone` on a flat floor, beside `at` (engine frame).
pub(super) fn host(zone: u16, at: Vec3) -> Authority {
    let scene = crate::landscapes::VERIFIED
        .iter()
        .find(|l| l.area == zone)
        .unwrap()
        .scene;
    let spawn = at + Vec3::Z * 1.5;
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
            spawn,
        )
        .unwrap(),
    );
    let (x0, x1, y) = (-900., 900., at.y);
    let mut h = Authority::new_area(
        CollisionWorld::new([
            [[x0, y, x0], [x1, y, x1], [x1, y, x0]],
            [[x0, y, x0], [x0, y, x1], [x1, y, x1]],
        ]),
        Vec2::new(spawn.x, spawn.z),
        scene,
        area,
    )
    .unwrap();
    h.state.career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    h.state.wallet = h.state.wallet.prepare();
    h
}

fn cop_at(completed: u8) -> crate::mission_line::PromathiaProgress {
    use crate::mission_line::{Line, Promathia, PromathiaProgress, RECORD_SIZE};
    let mut b = [0u8; RECORD_SIZE];
    b[..8].copy_from_slice(&Promathia::MAGIC);
    b[8] = completed;
    b[9..11].copy_from_slice(&Promathia::BRANCHES.to_le_bytes());
    PromathiaProgress::decode(&b).unwrap()
}

pub(super) fn send(h: &mut Authority, command: Command) -> bool {
    let r = Request {
        sequence: h.next_sequence(),
        command,
    };
    h.receive(&r.encode().unwrap()).unwrap()
}

pub(super) fn row(h: &Authority, label: &str) -> wn::Entry {
    let menu = h.state.warp_menu().expect("a menu");
    menu.entries
        .iter()
        .find(|e| e.label.contains(label))
        .unwrap_or_else(|| panic!("{label}: {:?}", menu.entries))
        .clone()
}

pub(super) fn pick(h: &mut Authority, label: &str) -> bool {
    let choice = row(h, label).choice;
    send(h, Command::Warp(choice))
}

/// Field monsters fall beside the player until one leaves a casket of the
/// wanted kind.
fn casket(h: &mut Authority, brown: bool) -> u32 {
    let at = h.state.player.position + Vec3::X;
    let id = crate::field_spawns::zone_spawns(100).next().unwrap().id;
    h.state.npcs.push(super::super::Npc {
        id,
        name: "Fallen".into(),
        position: at,
        pages: Vec::new(),
    });
    let first = caskets::zone(100).unwrap().first;
    let mut found = None;
    for n in 0..20_000u64 {
        h.state.clock = crate::clock::WorldClock::decode(1_000_000 + n * 7919).unwrap();
        side_actions::tick(&mut h.state);
        side_actions::defeated(&mut h.state, id);
        found = (first..first + 16).find(|c| {
            h.state
                .side_run
                .caskets
                .get(*c)
                .is_some_and(|k| k.brown == brown)
        });
        if found.is_some() {
            break;
        }
    }
    h.state.npcs.retain(|n| n.id != id);
    let found = found.expect("a casket");
    h.state
        .npcs
        .retain(|n| n.id == found || !caskets::is_casket(100, n.id));
    found
}

/// A tester with the drop rate raised saw a casket after every defeat: one
/// in five leaves one, whatever the rate. Wide Scan never lists them.
#[test]
fn one_defeat_in_five_leaves_a_casket_whatever_the_drop_rate() {
    for drops in [100, 1000] {
        let mut h = host(100, Vec3::ZERO);
        h.state.session_rules =
            crate::session_rules::Rules::new(100, drops, 100, 100, 100, 100, 100);
        let id = crate::field_spawns::zone_spawns(100).next().unwrap().id;
        h.state.npcs.push(super::super::Npc {
            id,
            name: "Fallen".into(),
            position: h.state.player.position + Vec3::X,
            pages: Vec::new(),
        });
        let first = caskets::zone(100).unwrap().first;
        let mut left = 0;
        for n in 0..2_000u64 {
            h.state.clock =
                crate::clock::WorldClock::decode(1_000_000 + n * caskets::REUSE).unwrap();
            side_actions::tick(&mut h.state);
            side_actions::defeated(&mut h.state, id);
            let up: Vec<u32> = (first..first + caskets::PLACES)
                .filter(|c| h.state.side_run.caskets.get(*c).is_some())
                .collect();
            left += up.len();
            for c in up {
                assert!(h.state.npc_visible(c));
                assert!(h.state.wide_scan().iter().all(|f| f.id != c));
            }
        }
        assert!((340..460).contains(&left), "{left} at drop rate {drops}");
    }
}

#[test]
fn a_fallen_monsters_blue_casket_shows_opens_and_gives_temporary_items() {
    let mut h = host(100, Vec3::ZERO);
    let first = caskets::zone(100).unwrap().first;
    assert!(h.state.npcs.iter().any(|n| n.id == first), "placed");
    assert!(
        !h.state.npc_visible(first),
        "not seen before a monster falls"
    );
    let id = casket(&mut h, false);
    assert!(h.state.npc_visible(id));
    assert!(send(&mut h, Command::Interact));
    assert_eq!(h.state.conversation.npc_id(), Some(id));
    while h.state.side_run.caskets.get(id).is_some() {
        let item = h.state.side_run.caskets.get(id).unwrap().items[0];
        let choice = h.state.warp_menu().unwrap().entries[0].choice;
        assert!(send(&mut h, Command::Warp(choice)));
        assert!(h.state.temporary.has(item));
    }
    assert!(!h.state.conversation.is_open(), "it closes with the casket");
    assert!(!h.state.npc_visible(id));
}

#[test]
fn a_brown_caskets_number_opens_it() {
    let mut h = host(100, Vec3::ZERO);
    let id = casket(&mut h, true);
    assert!(send(&mut h, Command::Interact));
    let chances = h
        .state
        .side_run
        .caskets
        .get(id)
        .unwrap()
        .lock
        .unwrap()
        .chances;
    assert!(pick(&mut h, "Examine the lock"));
    let lock = h.state.side_run.caskets.get(id).unwrap().lock.unwrap();
    assert_eq!(lock.chances + 1, chances);
    let n = lock.number;
    assert!(pick(&mut h, &format!("{}0 to", n / 10)));
    assert!(pick(&mut h, &n.to_string()));
    let c = h.state.side_run.caskets.get(id).unwrap().clone();
    assert!(c.lock.is_none());
    let before = h.state.fish_held(c.items[0]);
    let choice = h.state.warp_menu().unwrap().entries[0].choice;
    assert!(send(&mut h, Command::Warp(choice)));
    assert!(h.state.fish_held(c.items[0]) > before);
}

#[test]
fn an_untouched_casket_goes() {
    let mut h = host(100, Vec3::ZERO);
    let id = casket(&mut h, false);
    h.state.clock =
        crate::clock::WorldClock::decode(h.state.clock.ticks() + caskets::STAY + 1).unwrap();
    side_actions::tick(&mut h.state);
    assert!(!h.state.npc_visible(id));
    assert!(!send(&mut h, Command::Interact) || h.state.conversation.npc_id() != Some(id));
}

#[test]
fn a_side_row_crosses_the_intent_protocol() {
    for n in [0, 7, 199] {
        let r = Request {
            sequence: 7,
            command: Command::Warp(wn::Choice::Side(n)),
        };
        assert_eq!(Request::decode(&r.encode().unwrap()).unwrap(), r);
    }
}

pub(super) fn at_person(zone: u16, id: u32) -> Authority {
    host(zone, crate::lsb_npcs::row(id).unwrap().position)
}

#[test]
fn alphollon_lifts_a_curse_and_talks_as_before_without_one() {
    let (zone, id) = at::ALPHOLLON;
    let mut h = at_person(zone, id);
    let _ = send(&mut h, Command::Interact);
    assert!(h.state.warp_menu().is_none());
    h.state.conversation.close();
    let t = at::table().abjurations.iter().find(|t| t.carried());
    let t = t.unwrap();
    assert!(h.state.fish_give(t.takes[0].0, 1));
    assert!(send(&mut h, Command::Interact));
    assert_eq!(h.state.conversation.npc_id(), Some(id));
    let name = crate::side_systems::item_name(t.gives);
    assert!(row(&h, &name).blocker.is_some(), "no abjuration yet");
    assert!(h.state.fish_give(t.takes[1].0, 1));
    assert!(pick(&mut h, &name));
    assert_eq!(
        [t.takes[0].0, t.takes[1].0, t.gives].map(|i| h.state.fish_held(i)),
        [0, 0, 1]
    );
}

#[test]
fn sagheera_keeps_coins_and_makes_an_upgrade_by_midnight() {
    let (zone, id) = at::SAGHEERA;
    let mut h = at_person(zone, id);
    let _ = send(&mut h, Command::Interact);
    assert!(h.state.warp_menu().is_none(), "not before the storyline");
    h.state.conversation.close();
    h.state.cop = cop_at(crate::mission_line::GARDEN_OF_ANTIQUITY);
    let t = at::table()
        .upgrades
        .iter()
        .find(|t| t.carried() && t.coins > 0 && t.coins <= 99)
        .unwrap();
    for (item, n) in &t.takes {
        assert!(h.state.fish_give(*item, *n));
    }
    assert!(h.state.fish_give(at::COIN, t.coins as u16));
    assert!(send(&mut h, Command::Interact));
    let name = crate::side_systems::item_name(t.gives);
    assert!(
        row(&h, &name).blocker.is_some(),
        "the coins are not left yet"
    );
    assert!(pick(&mut h, "Leave"));
    assert_eq!(h.state.side.coins.stored, t.coins);
    assert!(pick(&mut h, &name));
    assert_eq!(h.state.side.coins.stored, 0);
    assert!(row(&h, "Collect").blocker.is_some());
    // Kept with the character, and ready past midnight.
    let kept = crate::side_systems::Record::decode(&h.state.side.encode()).unwrap();
    assert_eq!(kept, h.state.side);
    let day = 1440 * crate::clock::TICKS_PER_MINUTE;
    h.state.clock =
        crate::clock::WorldClock::decode((h.state.clock.ticks() / day + 1) * day).unwrap();
    assert!(pick(&mut h, "Collect"));
    assert_eq!(h.state.fish_held(t.gives), 1);
    assert_eq!(h.state.side.coins.pending, None);
}

#[test]
fn an_artifact_piece_of_a_first_job_is_upgraded_and_kept_by_the_porter() {
    let mut h = at_person(at::SAGHEERA.0, at::SAGHEERA.1);
    h.state.cop = cop_at(crate::mission_line::GARDEN_OF_ANTIQUITY);
    // The Fighter's Mask of the engine's own artifact chain.
    let mask = crate::inventory::Item::FightersMask as u16;
    let t = at::table()
        .upgrades
        .iter()
        .find(|t| t.takes[0].0 == mask)
        .unwrap();
    assert!(t.carried());
    for (i, n) in &t.takes {
        assert!(h.state.fish_give(*i, *n));
    }
    h.state.side.coins.stored = t.coins;
    assert!(send(&mut h, Command::Interact));
    assert!(pick(&mut h, &amount(t.gives, 1)));
    assert_eq!(h.state.fish_held(mask), 0);
    assert_eq!(h.state.side.coins.pending.unwrap().0, t.gives);
    // A slip takes the engine's piece and gives the same one back.
    assert!(h.state.fish_give(mask, 1));
    h.state.side.slips.held = 1 << 3;
    assert!(porter_actions::take(
        &mut h.state,
        porter_actions::Act::Store
    ));
    assert_eq!(h.state.fish_held(mask), 0);
    assert_eq!(h.state.side.slips.stored, [12511]);
    assert!(porter_actions::take(
        &mut h.state,
        porter_actions::Act::Retrieve(12511)
    ));
    assert_eq!(h.state.fish_held(mask), 1);
}

#[test]
fn a_rider_digs_with_greens() {
    let mut h = host(100, Vec3::ZERO);
    let greens = crate::amk::GYSAHL_GREENS;
    assert!(h.state.fish_give(greens, 12));
    assert!(!send(&mut h, Command::ChocoboDig), "on foot");
    let now = h.state.clock.ticks();
    h.state.ride = Some(crate::chocobo::Ride {
        until: now + 10_000_000,
    });
    h.state.side_run.digging.arrived = now;
    send(&mut h, Command::ChocoboDig);
    assert_eq!(h.state.fish_held(greens), 12, "too soon after arriving");
    let mut finds = 0;
    for n in 1..=12u64 {
        h.state.clock = crate::clock::WorldClock::decode(now + n * 3600 + n).unwrap();
        h.state.player.position.x += 6.;
        let before = h.state.battle.clone();
        assert!(send(&mut h, Command::ChocoboDig));
        assert_ne!(h.state.battle, before, "the log says what came of it");
        finds = h
            .state
            .side
            .dig
            .dug(crate::side_systems::day(h.state.clock.ticks()));
    }
    assert_eq!(h.state.fish_held(greens), 0);
    assert!(finds > 0, "something in twelve digs");
}

#[test]
fn a_clamming_kit_is_borrowed_filled_and_returned() {
    let mut h = at_person(cl::ZONE, cl::KEEPER);
    assert!(h.state.wallet.credit(1_000));
    let gil = h.state.wallet.gil();
    assert!(send(&mut h, Command::Interact));
    assert_eq!(h.state.conversation.npc_id(), Some(cl::KEEPER));
    assert!(pick(&mut h, "Borrow"));
    assert_eq!(h.state.wallet.gil(), gil - cl::PRICE);
    h.state.conversation.close();
    // Beside a point of the island.
    let p = &cl::table().points[0];
    let mut h2 = host(cl::ZONE, Vec3::new(p.spot[0], -p.spot[1], p.spot[2]));
    side_actions::carry(&mut h2.state, &h.state);
    assert!(send(&mut h2, Command::Interact));
    assert_eq!(h2.state.conversation.npc_id(), Some(p.id));
    assert!(pick(&mut h2, "Dig"));
    let kit = h2.state.side.clams.clone();
    assert!(kit.weight > 0 && kit.items.len() == 1);
    assert!(row(&h2, "Dig").blocker.is_some(), "a pause between digs");
    h2.state.conversation.close();
    side_actions::carry(&mut h.state, &h2.state);
    let before = h.state.fish_held(kit.items[0].0);
    assert!(send(&mut h, Command::Interact));
    assert!(pick(&mut h, "Return"));
    assert_eq!(h.state.side.clams, Default::default());
    assert_eq!(h.state.fish_held(kit.items[0].0), before + 1);
}

/// A Curio Vendor Moogle shows its goods by the Rhapsodies held and sells a
/// toolbag, which opens into its tools.
#[test]
fn a_curio_vendor_moogle_sells_a_toolbag() {
    use crate::side_systems::curio;
    const TOOLBAG: u16 = 5308;
    let zone = curio::ZONES[0];
    let moogle = crate::lsb_npcs::area_npcs(zone).find(|r| r.name == curio::NAME);
    let id = moogle.unwrap().id;
    let at = Vec3::new(52., 12., -114.);
    let mut h = host(zone, at);
    h.state.npcs.push(super::super::Npc {
        id,
        name: "Curio Vendor Moogle".into(),
        position: at,
        pages: vec!["Kupo!".into()],
    });
    let open = |h: &mut Authority| {
        assert!(send(h, Command::SelectTarget(Some(id))));
        assert!(send(h, Command::Interact));
    };
    open(&mut h);
    assert!(h.state.warp_menu().is_none());
    h.state.conversation.close();
    assert!(h.state.quest_log.give_key(crate::rov::RHAPSODY_IN_WHITE));
    assert!(h.state.wallet.credit(3_500));
    open(&mut h);
    assert!(pick(&mut h, "Ninjutsu tools"));
    assert!(row(&h, "Shihei").blocker.is_some());
    assert!(pick(&mut h, "Uchitake"));
    assert_eq!(h.state.fish_held(TOOLBAG), 1);
    assert_eq!(h.state.wallet.gil(), 500);
    assert!(pick(&mut h, "Other goods"));
    row(&h, "Medicine");
}

#[test]
fn a_book_sells_its_support_for_tabs_and_a_page_repeats() {
    use crate::regimes as rg;
    let book = rg::books()
        .iter()
        .find(|b| b.kind == rg::Kind::Grounds && rg::pages(b.zone).next().is_some())
        .unwrap();
    let site = wn::site_for(book.zone, book.id).unwrap();
    let mut h = host(book.zone, site.at.position);
    let first = rg::pages(book.zone).next().unwrap();
    h.state.side.tabs.repeat = false;
    let paid = valor_actions::finished(&mut h.state, first);
    assert_eq!(paid, first.reward);
    assert_eq!(h.state.side.tabs.held, first.reward / 10);
    assert!(h.state.regime.is_none(), "not set to repeat");
    h.state.side.tabs.held = 2000;
    assert!(send(&mut h, Command::Interact));
    assert_eq!(h.state.conversation.npc_id(), Some(book.id));
    // The first and the last (to the home point, to the nation) end the talk.
    let rows = &crate::side_systems::valor::SUPPORT;
    for s in &rows[1..rows.len() - 1] {
        h.state.meal = Default::default();
        let before = h.state.side.tabs.held;
        assert!(pick(&mut h, &format!("{} |", s.name)), "{}", s.name);
        assert_eq!(
            h.state.side.tabs.held + s.grounds.unwrap(),
            before,
            "{}",
            s.name
        );
    }
    // The Rhapsody in White: fewer tabs (BG-Wiki's prices).
    let mut plain = h;
    let mut h = host(book.zone, site.at.position);
    h.state.side.tabs.held = 2000;
    assert!(send(&mut h, Command::Interact));
    assert!(h.state.quest_log.give_key(crate::rov::RHAPSODY_IN_WHITE));
    for (name, tabs) in [
        ("Reraise", 5),
        ("Reraise II", 10),
        ("Reraise III", 15),
        ("Regen", 10),
        ("Protect", 5),
        ("Haste", 10),
        ("Dried Meat", 25),
    ] {
        h.state.meal = Default::default();
        let before = h.state.side.tabs.held;
        assert!(pick(&mut h, &format!("{name} |")), "{name}");
        assert_eq!(h.state.side.tabs.held + tabs, before, "{name}");
    }
    row(&h, "Return to the home point | 25 tabs");
    row(&h, "Repatriation | 10 tabs");
    std::mem::swap(&mut h, &mut plain);
    h.state.side.tabs.repeat = false;
    assert!(pick(&mut h, "Repeat the regime"));
    assert!(h.state.side.tabs.repeat);
    let more = valor_actions::finished(&mut h.state, first);
    assert_eq!(more, first.reward * 104 / 100);
    assert_eq!(h.state.regime.map(|r| r.regime), Some(first.regime));
}

#[test]
fn a_union_representative_signs_takes_and_rewards() {
    use crate::crafting::Craft;
    let id = 0x010e_a082; // Hemewmew (Bastok Mines), Alchemy
    let mut h = at_person(234, id);
    assert!(send(&mut h, Command::Interact));
    assert_eq!(h.state.conversation.npc_id(), Some(id));
    assert!(row(&h, "Sign").blocker.is_some(), "Novice first");
    h.state.crafts =
        crate::crafting::Record::default().with(Craft::Alchemy, 300, guild_points::CONTRACT);
    assert!(pick(&mut h, "Sign"));
    let day = crate::side_systems::day(h.state.clock.ticks());
    let want = guild_points::wanted(Craft::Alchemy, 3, day).unwrap();
    assert!(row(&h, "Hand in").blocker.is_some());
    assert!(h.state.fish_give(want.item, 1));
    assert!(pick(&mut h, "Hand in"));
    assert_eq!(h.state.fish_held(want.item), 0);
    let held = h.state.side.guild.held[Craft::Alchemy.index()];
    assert_eq!(held, u32::from(want.points.min(want.most)));
    h.state.side.guild.held[Craft::Alchemy.index()] = 20_200;
    // A crystal, then a key item.
    assert!(pick(&mut h, "| 200 points"));
    assert!(pick(&mut h, "| 20000 points"));
    assert_eq!(h.state.side.guild.held[Craft::Alchemy.index()], 0);
}

#[test]
fn a_porter_moogle_stores_and_returns_a_piece() {
    use crate::side_systems::porter as pt;
    let r = crate::lsb_npcs::rows()
        .iter()
        .find(|r| r.name == pt::NAME && crate::lsb_npcs::area_npcs(r.zone).any(|a| a.id == r.id))
        .unwrap();
    let mut h = at_person(r.zone, r.id);
    assert!(h.state.wallet.credit(5_000));
    let item = pt::slips()[0]
        .iter()
        .copied()
        .find(|i| crate::helm::known_item(*i))
        .unwrap();
    assert!(h.state.fish_give(item, 1));
    assert!(send(&mut h, Command::Interact));
    assert_eq!(h.state.conversation.npc_id(), Some(r.id));
    assert!(row(&h, "Store").blocker.is_some(), "no slip yet");
    assert!(pick(&mut h, "Buy Storage Slip 01"));
    assert!(pick(&mut h, "Store"));
    assert_eq!(h.state.fish_held(item), 0);
    assert!(pick(&mut h, "Storage Slip 01: 1"));
    assert!(pick(&mut h, &crate::side_systems::item_name(item)));
    assert_eq!(h.state.fish_held(item), 1);
    assert!(h.state.side.slips.stored.is_empty());
}

#[test]
fn peddlestox_trades_four_pieces_for_a_buried_casket() {
    use crate::side_systems::beastman_treasure as bt;
    let (_, hunt) = bt::hunt(123).unwrap();
    let mut h = at_person(123, hunt.keeper);
    let day = crate::clock::TICKS_PER_MINUTE * 1440;
    let to = |h: &mut Authority, weekday: u64| {
        let now = h.state.clock.ticks();
        let start = (now / day / 8 + 1) * 8 + weekday;
        h.state.clock = crate::clock::WorldClock::decode(start * day + 60).unwrap();
    };
    to(&mut h, 4);
    assert!(!h.state.npc_visible(hunt.keeper), "not her day");
    to(&mut h, 3);
    assert!(h.state.npc_visible(hunt.keeper));
    assert!(send(&mut h, Command::Interact));
    assert_eq!(h.state.conversation.npc_id(), Some(hunt.keeper));
    assert!(pick(&mut h, "Look for the pieces"));
    assert!(row(&h, "Hand over").blocker.is_some());
    for i in hunt.wants {
        assert!(h.state.fish_give(i, 1));
    }
    assert!(pick(&mut h, "Hand over"));
    assert!(hunt.wants.iter().all(|i| h.state.fish_held(*i) == 0));
    let place = h.state.side.hunts.place(0).unwrap();
    // At the place she named, on any day.
    let kept = h.state.side.clone();
    let [x, y, z] = hunt.sites[usize::from(place)];
    let mut h = host(123, Vec3::new(x, -y, z));
    h.state.side = kept;
    assert!(send(&mut h, Command::Interact));
    assert_eq!(
        h.state.conversation.npc_id(),
        Some(hunt.first_site + u32::from(place))
    );
    assert!(row(&h, "Dig").blocker.is_some(), "no pickaxe yet");
    assert!(h.state.fish_give(bt::PICKAXE, 1));
    let gil = h.state.wallet.gil();
    assert!(pick(&mut h, "Dig"));
    assert_eq!(h.state.fish_held(bt::PICKAXE), 0);
    assert_eq!(h.state.wallet.gil(), gil + bt::GIL);
    assert!(h.state.side.is_default(), "she asks anew");
}

#[test]
fn a_field_renter_starts_the_ride_in_place_and_a_city_one_sends_it_out() {
    let coumaine = 0x0106_627a;
    let mut h = at_person(102, coumaine);
    assert!(send(&mut h, Command::Interact));
    assert!(h.state.warp_menu().is_none(), "no licence");
    h.state.conversation.close();
    h.state.quest_log.buy_key(crate::chocobo::LICENCE);
    let mut career = h.state.career;
    let need = crate::campaign::progression().unwrap().threshold(20);
    career
        .award(
            need.unwrap(),
            crate::job_content::rules_for(career).unwrap(),
        )
        .unwrap();
    h.state.career = career;
    assert!(h.state.wallet.credit(1_000));
    let gil = h.state.wallet.gil();
    assert!(send(&mut h, Command::Interact));
    assert!(pick(&mut h, "Rent a chocobo"));
    assert_eq!(gil - h.state.wallet.gil(), 140);
    assert!(h.state.ride.is_some() && h.state.warp_request.is_none());
    let exit = crate::chocobo::stable(48).unwrap().exit.unwrap();
    assert_eq!(exit.zone, 51);
}
