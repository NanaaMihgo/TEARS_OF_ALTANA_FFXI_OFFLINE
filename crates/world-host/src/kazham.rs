//! The airship permit pays only with a committed, source-checked dock arrival.
use crate::{checkpoint, save, saved_camera, snapshot, snapshot_checkpoint, Host, ServicePermit};
use glam::{Vec3, Vec3Swizzles};
use world_core::{
    authority::{Authority, State},
    kazham::Route,
};

fn checked_dock(state: &State, route: Route) -> Result<(Vec3, f32, f32), String> {
    let area = state
        .area
        .as_deref()
        .ok_or("Missing airship destination population")?;
    world_core::kazham::validate_stop(area)?;
    if area.binding().scene != route.destination_scene() {
        return Err("Airship destination is not this route's dock".into());
    }
    let clerk = area
        .actor(route.reverse().actor())
        .ok_or("Missing destination clerk")?;
    // Never accept a client-provided pose or restore a stale field position as
    // an airship arrival. Bounded search around the checked authored dock actor.
    let bodies = state.area_motion.bodies(area);
    for offset in [
        Vec3::X * 2.,
        Vec3::NEG_X * 2.,
        Vec3::Z * 2.,
        Vec3::NEG_Z * 2.,
    ] {
        let candidate = clerk.home + offset;
        let Some(ground) = state.collision.ground(candidate.xz(), candidate.y + 0.6) else {
            continue;
        };
        let p = candidate.with_y(ground.height);
        if (p.y - candidate.y).abs() <= 0.6
            && state.collision.can_stand(p, 0.3)
            && !bodies.iter().any(|b| b.blocks(p))
            && state
                .collision
                .segment_hit(p + Vec3::Y, clerk.home + Vec3::Y)
                .is_none()
        {
            let heading = (clerk.home.x - p.x).atan2(clerk.home.z - p.z);
            let yaw = (heading + std::f32::consts::TAU).rem_euclid(std::f32::consts::TAU)
                - std::f32::consts::PI;
            return Ok((p, heading, yaw));
        }
    }
    Err("The airship dock arrival is obstructed; no fare was charged".into())
}
impl Host {
    /// Read-only authoring/validation hint. This does not issue a travel permit
    /// or choose a destination for a client. Arrival still requires the saved
    /// completed voyage, fare and durable character transaction below.
    pub fn airship_arrival_hint(
        destination: &Authority,
        route: Route,
    ) -> Result<(Vec3, f32, f32), String> {
        checked_dock(destination.state(), route)
    }
    pub(crate) fn airship_arrive(
        &mut self,
        mut destination: Authority,
        store: save::SaveStore,
        camera: save::Camera,
        route: Route,
        nonce: u32,
    ) -> Result<save::Camera, String> {
        self.require_entry()?;
        self.configure_experiment_destination(&mut destination)?;
        if self.pending_service != Some(ServicePermit::Airship(route, nonce))
            || self.state().kazham.ready() != Some((route, nonce))
            || !self.state().kazham_available
            || !destination.state().kazham_available
            || self
                .state()
                .area
                .as_deref()
                .is_none_or(|a| world_core::kazham::validate_stop(a).is_err())
            || store.zone != route.destination_scene()
        {
            return Err(
                "Airship arrival requires the host's completed voyage and checked route".into(),
            );
        }
        destination.state().validate_area_scene(store.zone)?;
        let current = self
            .storage
            .as_ref()
            .ok_or("Airship requires pinned character storage")?;
        if current.zone != route.source_scene()
            || current.path.parent() != store.path.parent()
            || store
                .path
                .parent()
                .is_none_or(|p| save::SaveStore::new(p, store.zone).path != store.path)
        {
            return Err("Airship destination must belong to this character and route".into());
        }
        let (position, heading, yaw) = checked_dock(destination.state(), route)?;
        // Monsters an event, a ??? or a master called up stay behind: the
        // saved visit holds the area without them.
        self.authority.abandon_quest_spawns()?;
        let mut outgoing = snapshot_checkpoint(
            &(self.authority.paid_kazham_checkpoint(route, nonce)?),
            current.zone,
            camera,
        );
        if let Some(def) = destination.state().area_shop_def.as_ref() {
            outgoing.wallet = outgoing.wallet.prepare();
            outgoing.loot = def.prepare_pool(outgoing.loot, outgoing.progression.wins)?;
        }
        if let Some(def) = destination.state().area_loot_def.as_ref() {
            outgoing.loot = def.prepare_pool(outgoing.loot, outgoing.progression.wins)?;
        }
        let base = snapshot(destination.state(), store.zone, camera);
        let character = self
            .character
            .as_mut()
            .ok_or("No shared character for airship travel")?;
        let (candidate, incoming) = character.arrival_at(
            outgoing.clone(),
            base.clone(),
            Some((position.to_array(), heading, yaw)),
            destination.state().area_objective_def.as_deref(),
            destination.state().area_loot_def.as_deref(),
            destination.state().area_shop_def.as_deref(),
        )?;
        // Full destination restoration is checked before the sole durable write.
        destination.restore(checkpoint(&(incoming)))?;
        character.commit(candidate)?;
        self.authority = destination.with_session(self.authority.state());
        self.storage = Some(store);
        self.pending_service = None;
        self.pending_exit = None;
        self.pending_home = false;
        Ok(saved_camera(&(incoming)))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::identity::{Appearance, CharacterEntry};
    use glam::Vec2;
    use std::{fs, sync::Arc};
    use world_core::{
        area::{Actor, Binding, Definition, Role},
        authority::{Command, Request},
        campaign::Campaign,
        collision::CollisionWorld,
        inventory::Item,
        jobs::Job,
    };
    fn camera() -> save::Camera {
        save::Camera {
            yaw: 0.,
            pitch: 0.35,
            distance: 6.,
        }
    }
    fn authority(route: Route, blocked: bool) -> Authority {
        let scene = route.source_scene();
        let mut faces = vec![
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ];
        let home = Vec3::new(2., 0., 0.);
        if blocked {
            for (at, axis) in [(2., true), (-2., true), (2., false), (-2., false)] {
                let a = if axis {
                    home + Vec3::new(at, 0., -0.6)
                } else {
                    home + Vec3::new(-0.6, 0., at)
                };
                let b = if axis {
                    home + Vec3::new(at, 0., 0.6)
                } else {
                    home + Vec3::new(0.6, 0., at)
                };
                faces.push([
                    a.to_array(),
                    (a + Vec3::Y * 3.).to_array(),
                    (b + Vec3::Y * 3.).to_array(),
                ]);
                faces.push([a.to_array(), (b + Vec3::Y * 3.).to_array(), b.to_array()]);
            }
        }
        let (row, name, fingerprint) = match route {
            Route::ToKazham => (120, "Guddal", 0x13f329e4a26de670),
            Route::ToJeuno => (83, "Dheo Nbolo", 0x26584cf985918678),
        };
        let area = Arc::new(
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: route.source_area(),
                    entity_slot: 6720 + u32::from(route.source_area()),
                    entity_source: fingerprint,
                    area_source: 97,
                },
                vec![Actor {
                    id: route.actor(),
                    source_row: row,
                    name: name.into(),
                    home,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
                if blocked {
                    Vec3::new(8., 0., 8.)
                } else {
                    Vec3::ZERO
                },
            )
            .unwrap(),
        );
        Authority::new_area(CollisionWorld::new(faces), Vec2::ZERO, scene, area)
            .unwrap()
            .with_kazham_content(true)
            .unwrap()
    }
    pub(crate) fn pack() -> (Vec<Definition>, crate::connections::Graph) {
        let mut areas = Route::ALL
            .into_iter()
            .map(|r| authority(r, false).state().area.as_deref().unwrap().clone())
            .collect::<Vec<_>>();
        for (ordinal, actor, row, name, source) in [
            (141, 0x0108d071, 113, "Orcish Fighter", 0x0fcd04a827e39ff6),
            (143, 0x0108f134, 308, "Copper Quadav", 0x9ea3aacddf6b4693),
            (145, 0x01091191, 401, "Yagudo Votary", 0x694248c40645f80a),
        ] {
            let scene = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == ordinal)
                .unwrap()
                .scene;
            areas.push(
                Definition::new_with_spawn(
                    Binding {
                        scene,
                        area_ordinal: ordinal,
                        entity_slot: 6720 + u32::from(ordinal),
                        entity_source: source,
                        area_source: 97,
                    },
                    vec![Actor {
                        id: actor,
                        source_row: row,
                        name: name.into(),
                        home: Vec3::X * 2.,
                        radius: 0.3,
                        height: 1.8,
                        role: Role::Hostile,
                    }],
                    Vec3::ZERO,
                )
                .unwrap(),
            );
        }
        areas.push(
            Definition::new_with_spawn(
                Binding {
                    scene: crate::connections::SANDORIA_CITY,
                    area_ordinal: 230,
                    entity_slot: 6950,
                    entity_source: 91,
                    area_source: 97,
                },
                vec![],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut text = String::from("FFXI_CONNECTIONS_V1\n");
        for (i, area) in areas
            .iter()
            .filter(|a| a.binding().area_ordinal != 250 && a.binding().area_ordinal != 230)
            .enumerate()
        {
            let city = crate::connections::SANDORIA_CITY;
            let scene = area.binding().scene;
            text.push_str(&format!(
                "{city:016x}\t{scene:016x}\tX\t{}\t1\t-1\t1\t-1\t1\t0\t0\t0\t0\t0\n",
                i * 10 + 1
            ));
            text.push_str(&format!(
                "{scene:016x}\t{city:016x}\tX\t1\t1\t-1\t1\t-1\t1\t0\t0\t0\t0\t0\n"
            ));
        }
        let graph = crate::connections::Graph::parse(text.as_bytes()).unwrap();
        (areas, graph)
    }
    #[test]
    fn kazham_graph_counts_only_bound_earned_services_and_rejects_fake_ocean_walks() {
        let (areas, walking) = pack();
        let scenes = areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>();
        assert_eq!(
            walking
                .inaccessible_from(crate::connections::SANDORIA_CITY, &scenes)
                .unwrap(),
            vec![Route::ToJeuno.source_scene()]
        );
        let graph = walking.clone().with_kazham_services(&areas).unwrap();
        assert_eq!(graph.edges().len(), walking.edges().len());
        assert_eq!(graph.services(), Route::ALL);
        assert!(graph
            .inaccessible_from(crate::connections::SANDORIA_CITY, &scenes)
            .unwrap()
            .is_empty());
        assert!(graph
            .crossing(
                Route::ToKazham.source_scene(),
                Vec3::splat(100.),
                Vec3::splat(101.)
            )
            .is_none());
        assert!(walking.with_kazham_services(&areas[..4]).is_err());
        let fake = format!(
            "FFXI_CONNECTIONS_V1\n{:016x}\t{:016x}\tX\t1\t1\t-1\t1\t-1\t1\t0\t0\t0\t0\t0\n",
            Route::ToKazham.source_scene(),
            Route::ToKazham.destination_scene()
        );
        assert!(crate::connections::Graph::parse(fake.as_bytes())
            .unwrap()
            .validate_catalog(&scenes)
            .is_err());
    }
    fn send(host: &mut Host, command: Command) -> bool {
        host.receive(
            &Request {
                sequence: host.next_sequence(),
                command,
            }
            .encode()
            .unwrap(),
        )
        .unwrap()
    }
    fn ready_fixture(host: &mut Host) {
        let mut cp = host.checkpoint();
        let mut b = cp.kazham.encode().unwrap();
        b[19] = 2; // private already-in-flight state; never a product shortcut
        b[24..28].copy_from_slice(&1u32.to_le_bytes());
        cp.kazham = world_core::kazham::Book::decode(&b).unwrap();
        host.restore(cp.clone()).unwrap();
        host.advance(1. / 60.).unwrap();
        assert_eq!(
            host.pending_service(),
            Some(Route::ToKazham.destination_scene())
        );
    }
    #[test]
    fn kazham_host_paid_pass_wait_continue_failed_arrivals_and_atomic_fare() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-kazham-host-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let route = Route::ToKazham;
        let source = save::SaveStore::new(&root, route.source_scene());
        let target = save::SaveStore::new(&root, route.destination_scene());
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(authority(route, false), entry.gate(), source.clone());
        entry
            .enter_with_starting_job(
                "KazhamVoyager".into(),
                Appearance::Default,
                Some(Job::WhiteMage),
            )
            .unwrap();
        host.begin_campaign_character(&entry, Some(Campaign::SanDoria))
            .unwrap();
        let mut cp = host.checkpoint();
        cp.wallet = cp.wallet.prepare();
        let mut money = cp.wallet.encode();
        money[16..20].copy_from_slice(&(world_core::kazham::PURCHASE + 600).to_le_bytes());
        cp.wallet = world_core::currency::Wallet::decode(&money).unwrap();
        cp.health.hp = 11;
        cp.magic.mana = 0;
        cp.clock = world_core::clock::WorldClock::decode(u64::from(route.departure()) - 3).unwrap();
        host.restore(cp.clone()).unwrap();
        assert!(!send(&mut host, Command::PurchaseKazhamPass)); // no remote service request
        assert!(send(&mut host, Command::Interact));
        assert!(send(&mut host, Command::AcceptKazhamPass));
        assert!(!send(&mut host, Command::TradeKazhamKeys));
        assert!(send(&mut host, Command::PurchaseKazhamPass));
        assert_eq!(host.state().wallet.gil(), 600);
        assert!(!send(&mut host, Command::PurchaseKazhamPass));
        assert!(send(&mut host, Command::BoardKazhamAirship));
        assert_eq!(host.state().kazham.remaining(), 3);
        assert!(!send(
            &mut host,
            Command::Input {
                movement: Vec2::X,
                yaw: 0.
            }
        ));
        assert!(!send(&mut host, Command::Rest));
        assert!(send(&mut host, Command::TogglePause));
        host.advance(1.).unwrap();
        assert_eq!(host.state().kazham.remaining(), 3);
        assert!(send(&mut host, Command::TogglePause));
        host.advance(1. / 60.).unwrap();
        assert_eq!(host.state().kazham.remaining(), 2);
        host.save(&source, camera()).unwrap();
        let saved = host.checkpoint();
        let path = host.character_save_path().unwrap().to_owned();
        let bytes = fs::read(&path).unwrap();
        assert_eq!(bytes[8..12], 66u32.to_le_bytes());
        drop(host);
        drop(entry);
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(authority(route, false), entry.gate(), source.clone());
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), saved.clone());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        assert!(host
            .travel(authority(route.reverse(), false), target.clone(), camera())
            .is_err());
        assert_eq!(host.checkpoint(), saved.clone());
        ready_fixture(&mut host);
        let before = host.checkpoint();
        assert!(host
            .service_travel(authority(route.reverse(), true), target.clone(), camera())
            .is_err());
        assert_eq!(host.checkpoint(), before.clone());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        // A wrong-world or foreign-directory destination has no partial fare.
        assert!(host
            .service_travel(authority(route, false), source.clone(), camera())
            .is_err());
        assert!(host
            .service_travel(
                authority(route.reverse(), false),
                save::SaveStore::new(&root.join("foreign"), target.zone),
                camera()
            )
            .is_err());
        assert_eq!(host.checkpoint(), before.clone());
        // Fail the durable publication itself after a valid destination restore.
        let held = path.with_extension("held");
        fs::rename(&path, &held).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(host
            .service_travel(authority(route.reverse(), false), target.clone(), camera())
            .is_err());
        assert_eq!(host.checkpoint(), before.clone());
        fs::remove_dir(&path).unwrap();
        fs::rename(&held, &path).unwrap();
        host.service_travel(authority(route.reverse(), false), target.clone(), camera())
            .unwrap();
        assert_eq!(host.state().wallet.gil(), 400);
        assert!(!host.state().kazham.busy());
        assert!(host.state().kazham.has_pass());
        assert_eq!(host.state().health.hp, 11);
        assert_eq!(host.state().magic.mana, 0);
        assert_eq!(host.state().career, before.career);
        assert_eq!(host.state().inventory, before.inventory);
        assert_eq!(host.state().clock, before.clock);
        assert_eq!(host.state().inventory.count(Item::GhelsbaChestKey), 0);
        let paid = host.checkpoint();
        assert!(host
            .service_travel(authority(route.reverse(), false), target.clone(), camera())
            .is_err());
        assert_eq!(host.checkpoint(), paid.clone());
        let paid_bytes = fs::read(&path).unwrap();
        drop(host);
        drop(entry);
        let mut entry = CharacterEntry::load(&root);
        let mut host = Host::new(
            authority(route.reverse(), false),
            entry.gate(),
            target.clone(),
        );
        host.continue_character(&mut entry).unwrap();
        assert_eq!(host.checkpoint(), paid.clone());
        assert_eq!(fs::read(&path).unwrap(), paid_bytes);
        // Return journey uses the same pass and a fresh fare, with no resource grant.
        assert!(send(&mut host, Command::Interact));
        assert!(send(&mut host, Command::BoardKazhamAirship));
        assert_eq!(host.state().kazham.route(), Some(route.reverse()));
        assert!(send(&mut host, Command::CancelKazhamVoyage));
        assert_eq!(host.state().wallet.gil(), 400);
        assert_eq!(host.state().health.hp, 11);
        fs::remove_dir_all(root).unwrap();
    }
}
