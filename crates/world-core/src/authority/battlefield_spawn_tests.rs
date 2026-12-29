//! The monsters of battlefields are there during their fight only. The ids are
//! those the battlefields of LandSandBoat's `scripts/battlefields` name and the
//! engine's areas hold as actors of their own.
use super::*;

#[rustfmt::skip]
const MONSTERS: &[u32] = &[
    0x01006001,
    0x01008001,
    0x01008002,
    0x01008003,
    0x01008004,
    0x01008005,
    0x0100a001,
    0x0100d001,
    0x0100d002,
    0x0100d003,
    0x0100d004,
    0x0100d005,
    0x01011001,
    0x01013001,
    0x01015001,
    0x01017001,
    0x01017002,
    0x01017007,
    0x0101f001,
    0x0101f002,
    0x0101f003,
    0x0101f00a,
    0x01020001,
    0x01020002,
    0x01020003,
    0x01020004,
    0x01020005,
    0x01020006,
    0x01020007,
    0x01020016,
    0x010231b3,
    0x010231b4,
    0x010231b5,
    0x010231b6,
    0x01024001,
    0x01024009,
    0x0102400a,
    0x01039007,
    0x01039008,
    0x01039025,
    0x01039026,
    0x01039027,
    0x01039028,
    0x01040028,
    0x0104302e,
    0x0108b007,
    0x0108b008,
    0x0108b009,
    0x0108b00a,
    0x0108b00b,
    0x0108b00c,
    0x0108b019,
    0x0108b01c,
    0x0108c006,
    0x0108c007,
    0x0108c008,
    0x01090001,
    0x01090002,
    0x01090022,
    0x01090025,
    0x01092001,
    0x01092002,
    0x01092007,
    0x01092008,
    0x01092009,
    0x0109200a,
    0x01092019,
    0x0109201c,
    0x010a5001,
    0x010a5002,
    0x010a8001,
    0x010a8002,
    0x010a8003,
    0x010aa004,
    0x010aa005,
    0x010aa006,
    0x010aa007,
    0x010b3001,
    0x010b4001,
    0x010b4004,
    0x010b400d,
    0x010b4010,
    0x010b4013,
    0x010ce001,
    0x010ce002,
    0x010ce003,
    0x010ce004,
    0x010ce005,
    0x010ce006,
    0x010ce007,
    0x010ce016,
    0x010ce017,
    0x010ce018,
    0x010ce019,
    0x010ce01a,
    0x010ce01b,
    0x010ce01c,
    0x010ce01d,
    0x010ce01e,
    0x010ce01f,
    0x010ce020,
    0x010ce021,
    0x010ce022,
    0x010ce023,
];

fn area_with(zone: u16, ids: &[u32]) -> Authority {
    let scene = crate::warp_network::scene(zone).unwrap();
    let actors = ids
        .iter()
        .map(|&id| crate::area::Actor {
            id,
            source_row: id & 0xfff,
            name: format!("Monster {id:x}"),
            role: crate::area::Role::Hostile,
            home: Vec3::new((id & 0xf) as f32, 0., ((id >> 4) & 0xf) as f32),
            radius: 0.3,
            height: 1.8,
        })
        .collect();
    let definition = crate::area::Definition::new_with_spawn(
        crate::area::Binding {
            scene,
            area_ordinal: zone,
            entity_slot: 6720 + u32::from(zone),
            entity_source: 91,
            area_source: 97,
        },
        actors,
        Vec3::new(-10., 0., -10.),
    )
    .unwrap();
    let collision = CollisionWorld::new([
        [[-40., 0., -40.], [40., 0., 40.], [40., 0., -40.]],
        [[-40., 0., -40.], [-40., 0., 40.], [40., 0., 40.]],
    ]);
    let mut h = Authority::new_area(
        collision,
        Vec2::new(-10., -10.),
        scene,
        std::sync::Arc::new(definition),
    )
    .unwrap();
    h.state.as_mut().career = crate::jobs::Career::start_campaign_encounters(
        crate::jobs::Job::Warrior,
        crate::campaign::Campaign::SanDoria,
    )
    .unwrap();
    h
}

#[test]
fn battlefield_monsters_do_not_stand_in_the_open() {
    let mut seen = Vec::new();
    for group in MONSTERS.chunk_by(|a, b| a >> 12 == b >> 12) {
        let zone = (group[0] >> 12 & 0xfff) as u16;
        let h = area_with(zone, group);
        for &id in group {
            if h.state.npc_visible(id) {
                seen.push(format!("{zone}: {id:#x}"));
            }
        }
    }
    assert!(seen.is_empty(), "{seen:#?}");
}

/// Balga's Dais and Qu'Bia Arena: the zone line sets the character down at
/// the retail way in, far from the area plan's entry. The Burning Circle
/// stands there, answers there, and a fight ends there.
#[test]
fn the_burning_circle_stands_at_the_way_in() {
    for (zone, id) in crate::bcnm::BURNING_CIRCLES {
        let post = crate::lsb_npcs::area_post(id).unwrap();
        let (at, entry) = (post.position, post.position - Vec3::new(300., 0., 0.));
        let tile = |c: Vec3| {
            [
                [
                    [c.x - 40., c.y, c.z - 40.],
                    [c.x + 40., c.y, c.z + 40.],
                    [c.x + 40., c.y, c.z - 40.],
                ],
                [
                    [c.x - 40., c.y, c.z - 40.],
                    [c.x - 40., c.y, c.z + 40.],
                    [c.x + 40., c.y, c.z + 40.],
                ],
            ]
        };
        let scene = crate::warp_network::scene(zone).unwrap();
        let definition = crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6720 + u32::from(zone),
                entity_source: 91,
                area_source: 97,
            },
            vec![crate::area::Actor {
                id,
                source_row: id & 0xfff,
                name: "Burning Circle".into(),
                role: crate::area::Role::Interactable,
                home: entry + Vec3::new(3., 0., 0.),
                radius: 0.1,
                height: 0.8,
            }],
            entry,
        )
        .unwrap();
        let world = CollisionWorld::new(tile(at).into_iter().chain(tile(entry)));
        let mut h = Authority::new_area(
            world,
            Vec2::new(entry.x, entry.z),
            scene,
            std::sync::Arc::new(definition),
        )
        .unwrap();
        let state = h.state.as_mut();
        let stands = state.npcs.iter().find(|n| n.id == id).unwrap().position;
        assert!(stands.distance(at) < 0.1, "{zone}: {stands}");
        state.player = Player::new(at + Vec3::new(1.5, 0., 0.));
        // Its words come from the content the area is played with.
        if let Some(n) = state.npcs.iter_mut().find(|n| n.id == id) {
            n.pages = vec!["The circle burns.".into()];
        }
        assert_eq!(
            Conversation::talked_to(
                &state.collision,
                state.player.position,
                &state.npcs,
                Some(id)
            )
            .map(|n| n.id),
            Some(id)
        );
        let back = state.battlefield_return_pose().unwrap();
        assert!(back.distance(at) < 3., "{zone}: {back}");
    }
}
