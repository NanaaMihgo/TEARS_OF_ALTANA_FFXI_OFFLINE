//! Every conquest guard's menus, walked as a player would: no row of a shop
//! and no question may lack its item's name.
//!
//! A contract test on the owned install (`FFXI_DATA_DIR`): the events are
//! baked as the game builds them, and each guard of the three nations, of
//! Jeuno and of the outposts is asked for every row it can show.
use engine::event::{Actor, CameraView, Player, Setup, UpdateServer, ZoneData};
use formats::event::PLAYER_ACTOR;
use glam::Vec3;
use std::collections::{BTreeMap, BTreeSet};
use world_core::{conquest, warp_network};

/// What the walk of one guard's event showed.
#[derive(Default)]
struct Seen {
    /// Every row that names an item: its id and text.
    rows: BTreeMap<u16, String>,
    /// Every row and page without the name it should have.
    nameless: BTreeSet<String>,
    /// The stock options it asked the engine about.
    asked: BTreeSet<i32>,
    menus: usize,
}

fn start(data: &ZoneData, event: u16, params: [i32; 8]) -> Player {
    let actors = data
        .participants(event)
        .into_iter()
        .filter(|id| *id != PLAYER_ACTOR)
        .map(|id| Actor {
            id,
            name: "Guard".into(),
            position: Vec3::ZERO,
            heading: 0.,
            spawned: true,
        })
        .collect();
    let setup = Setup {
        player: Actor {
            id: PLAYER_ACTOR,
            name: "Traveler".into(),
            position: Vec3::ZERO,
            heading: 0.,
            spawned: false,
        },
        female: false,
        actors,
        camera: CameraView {
            eye: Vec3::new(0., 2., -6.),
            target: Vec3::ZERO,
            fov: 0.9,
            roll: 0.,
        },
        params,
    };
    let mut player = Player::start(data.clone(), event, setup).unwrap();
    player.set_update_server(UpdateServer(Box::new(move |option| {
        conquest::event_reply(params, option)
    })));
    player
}

/// Pick the open menu's shown row `row`.
fn choose(player: &mut Player, row: usize) {
    let at = player.choice().unwrap().selected;
    player.choice_move(row as i32 - at as i32);
    player.choose(true);
}

/// Run the event with `picks`; the options of the first menu after them.
/// Every page and row on the way is checked.
fn run(
    data: &ZoneData,
    event: u16,
    params: [i32; 8],
    picks: &[usize],
    seen: &mut Seen,
) -> Option<Vec<String>> {
    let mut player = start(data, event, params);
    let mut picks = picks.iter();
    for _ in 0..60 * 60 {
        if player.finished() {
            break;
        }
        player.step(1. / 60., &|_| None);
        if let Some(d) = player.dialogue() {
            // "purchase the X?", "equip the X.": an empty name leaves its
            // article against the mark.
            let text = d.text.replace('\n', " ");
            if ["the ?", "the .", "the  ", " ,", "a ?"]
                .iter()
                .any(|gap| text.contains(gap))
            {
                seen.nameless.insert(text);
            }
            player.confirm();
        }
        if let Some(c) = player.choice() {
            for (row, item) in c.options.iter().zip(c.items) {
                if row.starts_with("...") || row.trim_matches(['.', ' ']).is_empty() {
                    seen.nameless
                        .insert(format!("{row} ({item:?}) in {picks:?} {:?}", c.options));
                }
                if let Some(item) = item {
                    seen.rows.insert(*item, row.clone());
                }
            }
            let options = c.options.to_vec();
            match picks.next() {
                Some(row) => choose(&mut player, *row),
                None => {
                    seen.asked.extend(player.updates_sent());
                    return Some(options);
                }
            }
        }
    }
    seen.asked.extend(player.updates_sent());
    None
}

/// The action visuals of the file every guard's Signet names, run by the
/// event when its first answer (Signet) is taken: who casts on whom.
fn signets(data: &ZoneData, event: u16, params: [i32; 8]) -> Vec<(u32, u32)> {
    const SIGNET: u32 = 3297;
    let mut player = start(data, event, params);
    for _ in 0..60 * 60 {
        if player.finished() {
            break;
        }
        player.step(1. / 60., &|_| None);
        if player.dialogue().is_some() {
            player.confirm();
        }
        if player.choice().is_some() {
            choose(&mut player, 0);
        }
    }
    player
        .action_visual_starts()
        .iter()
        .filter(|v| v.file == SIGNET)
        .map(|v| (v.source, v.target))
        .collect()
}

/// Every menu reachable by picks up to `depth`, each path once per menu.
fn walk(data: &ZoneData, event: u16, params: [i32; 8]) -> Seen {
    let mut seen = Seen::default();
    let mut menus = BTreeSet::new();
    let mut todo = vec![Vec::new()];
    while let Some(path) = todo.pop() {
        let Some(options) = run(data, event, params, &path, &mut seen) else {
            continue;
        };
        // A list met again by another path has nothing new behind it; a
        // question's few answers belong to the row it asks about.
        let asked = (options.len() <= 3).then(|| path.clone());
        if path.len() > 6 || !menus.insert((options.clone(), asked)) {
            continue;
        }
        seen.menus += 1;
        for n in 0..options.len() {
            let mut next = path.clone();
            next.push(n);
            todo.push(next);
        }
    }
    seen
}

#[test]
fn no_guards_row_or_question_lacks_its_items_name() {
    let Some(root) = owned_tests::install() else {
        eprintln!("FFXI_DATA_DIR not set; skipped");
        return;
    };
    let guards = world_core::field_drops::guards();
    let overseers = warp_network::sites()
        .iter()
        .filter(|s| matches!(s.role, warp_network::Role::Overseer(..)))
        .map(|s| s.at.zone);
    let zones: BTreeSet<u32> = guards
        .iter()
        .map(|g| g.zone)
        .chain(overseers)
        .map(u32::from)
        .collect();
    let zones: Vec<u32> = zones.into_iter().collect();
    let cache = asset_cache::events::bake(std::path::Path::new(&root), &zones).unwrap();
    // Every item of the stock has its owned name in the cache.
    for id in conquest::message_items() {
        assert!(cache.items.contains_key(&id), "item {id} is not named");
    }
    let path = std::env::temp_dir().join(format!("conquest-guards-{}.cache", std::process::id()));
    asset_cache::events::write(&path, &cache).unwrap();
    let events = asset_cache::events::read(&path);
    std::fs::remove_file(&path).unwrap();
    let events = events.unwrap();
    let mut walked = 0;
    for guard in guards {
        let zone = events.zone(guard.zone.into()).unwrap();
        for nation in 0..3 {
            if ![nation, conquest::EVERY_NATION].contains(&guard.nation) {
                continue;
            }
            let params = conquest::event_params(guard.nation, nation, 10, conquest::MAX_POINTS);
            let seen = walk(&zone.data, guard.event, params);
            let who = format!("{} for nation {nation}", guard.name);
            println!("{who}: {} menus, {} rows", seen.menus, seen.rows.len());
            assert!(seen.nameless.is_empty(), "{who}: {:?}", seen.nameless);
            assert_eq!(
                signets(&zone.data, guard.event, params),
                [(guard.id, PLAYER_ACTOR)],
                "{who}"
            );
            for o in conquest::offers(nation) {
                assert!(
                    seen.rows.contains_key(&o.item),
                    "{who}: item {} has no row",
                    o.item
                );
                assert!(
                    seen.asked.contains(&i32::from(o.option)),
                    "{who}: {}",
                    o.option
                );
            }
            // Rows the engine does not sell yet are still named.
            let extra: Vec<_> = seen
                .rows
                .iter()
                .filter(|(id, _)| conquest::offers(nation).iter().all(|o| o.item != **id))
                .collect();
            println!("  not in the engine's stock: {extra:?}");
            walked += 1;
        }
    }
    // The outposts' overseers: Signet and a home point, their own event.
    let mut outposts = 0;
    for site in warp_network::sites() {
        let warp_network::Role::Overseer(_, nation) = site.role else {
            continue;
        };
        let nation = nation as u8;
        let event = conquest::outpost_event(nation);
        let data = &events.zone(site.at.zone.into()).unwrap().data;
        assert!(data.joining(event).contains(&site.id), "{}", site.name);
        let params = conquest::outpost_params(nation, 10, conquest::MAX_POINTS);
        let mut seen = Seen::default();
        let menu = run(data, event, params, &[], &mut seen).unwrap();
        assert_eq!(menu.len(), 3, "{}: {menu:?}", site.name);
        // The guard's Signet: its action visual, on the player.
        assert_eq!(
            signets(data, event, params),
            [(site.id, PLAYER_ACTOR)],
            "{}",
            site.name
        );
        assert!(
            seen.nameless.is_empty(),
            "{}: {:?}",
            site.name,
            seen.nameless
        );
        outposts += 1;
    }
    assert!(outposts >= 48, "{outposts} outposts");
    assert_eq!(
        walked,
        guards
            .iter()
            .map(|g| if g.nation == conquest::EVERY_NATION {
                3
            } else {
                1
            })
            .sum::<usize>()
    );
}
