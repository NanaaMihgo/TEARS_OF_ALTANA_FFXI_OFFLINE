//! Every session actor table, in one registry (28B fix).
//!
//! A session actor ([`SessionActor`]) is an authored actor the authority adds
//! to a loaded area's NPCs when a trusted catalog capability is on, outside
//! the area's population identity. The area's presentation sidecar binds
//! only its population, so presentation needs another way to draw these:
//! [`presentation_kind`] is the one authoritative answer, a Hume figure for a
//! person and the object marker for a device, door or "???". Every table the
//! authority passes to `add_session_actors` is registered in [`REGISTRY`];
//! the other-nation actors `Authority::new_area` adds
//! (`other_nations::scene_actors`) are figures. The tests below fail when a
//! new `SessionActor` table, an `add_session_actors` call or another
//! runtime-added actor source is not covered.
use crate::aht_urhgan_zones as az;
use crate::cop_missions::{self as cm, SessionActor};
use crate::toau_chapter_five as ch5;
use crate::toau_chapter_four as ch4;
use crate::toau_chapter_six as ch6;
use crate::toau_chapter_three as ch3;
use crate::toau_chapter_two as ch2;
use crate::toau_missions as tm;

/// How presentation draws a session actor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionKind {
    /// A person, drawn with the bundled Hume figure.
    Figure,
    /// A device, door or examined spot, drawn with the object marker.
    Object,
}
use SessionKind::{Figure as F, Object as O};

/// One table of session actors the authority adds, with each actor's kind
/// in table order.
#[derive(Clone, Copy, Debug)]
pub struct Table {
    /// The table's constant name, as the authority's `add_session_actors`
    /// call names it.
    pub name: &'static str,
    pub actors: &'static [SessionActor],
    pub kinds: &'static [SessionKind],
}

macro_rules! table {
    (single $m:ident :: $n:ident, $kind:expr) => {
        Table {
            name: stringify!($n),
            actors: &[$m::$n],
            kinds: &[$kind],
        }
    };
    ($m:ident :: $n:ident, $kinds:expr) => {
        Table {
            name: stringify!($n),
            actors: &$m::$n,
            kinds: &$kinds,
        }
    };
}

/// Every session actor table the authority adds, under the capability that
/// adds it.
pub const REGISTRY: [Table; 19] = [
    // `with_cop_content`: Monberaux and Pherimociel.
    table!(cm::SESSION_ACTORS, [F, F]),
    // `with_cop_spires`: the three Memory Flux.
    table!(cm::SPIRE_ENTRANCES, [O, O, O]),
    // `with_cop_chapter_three`: Cid, Eshantarl, Prishe and the Maw "???".
    table!(cm::CHAPTER_THREE_SPEAKERS, [F, F, F]),
    table!(single cm::MAW_ENTRANCE, O),
    // Chapter 4: the Walnut Door and the Dilapidated Gate.
    table!(cm::CHAPTER_FOUR_SESSION_ACTORS, [O, O]),
    // Chapter 5: Pso'Xja's Stone Door.
    table!(cm::CHAPTER_FIVE_SESSION_ACTORS, [O]),
    // Three paths: Ulmia's speakers, then Tenzen's objects.
    table!(cm::THREE_PATHS_SESSION_ACTORS, [F, F, F, O, O, O, O]),
    // Chapters 6 and 7: Door:"Marble Bridge" and Mathilde's Son.
    table!(cm::CHAPTERS_SIX_SEVEN_SESSION_ACTORS, [O, F]),
    // `with_cop_dawn`: Ru'Hmet's Cermet Portal.
    table!(single cm::DAWN_ENTRANCE, O),
    // `with_cop_teleports`: Sueleen (a person), then the Auroral Updraft,
    // the Crystalline Field, a Particle Gate, the Gate of the Gods and a
    // Particle Gate.
    table!(cm::TELEPORT_DEVICES, [F, O, O, O, O, O]),
    // `with_toau_content`: the ferry attendants Dieh Yamilsiah and Tazhaal.
    table!(az::FERRY_DEVICES, [F, F]),
    // `with_toau_chapter_one` (28C): the two Runic Portals.
    table!(az::RUNIC_PORTALS, [O, O]),
    // `with_toau_chapter_one` (28C): Halver (a person) and the
    // Door:Audience Chamber, both already held by the 84-area Chateau and
    // Ru'Lude populations.
    table!(tm::SESSION_SPEAKERS, [F, O]),
    // `with_toau_chapter_two` (28D): the Silver Sea ferry attendants of
    // Whitegate and Nashmau (people), then the Undersea Scouting route's
    // Runic Portals of Whitegate and the Alzadaal Undersea Ruins.
    table!(ch2::DEVICES, [F, F, O, O]),
    // `with_toau_chapter_three` (28E): Guests of the Empire's Imperial
    // Whitegate and Teahouse Tumult's blank target in Aydeewa.
    table!(ch3::SESSION_SPEAKERS, [O, O]),
    // `with_toau_chapter_four` (28F): Bastion of Knowledge's Door: Walahra
    // Temple in Whitegate.
    table!(ch4::SESSION_SPEAKERS, [O]),
    // `with_toau_chapter_five` (28G): the Periqia stand-in's Runic Seal in
    // Caedarva Mire and Rune of Release in Periqia.
    table!(ch5::DEVICES, [O, O]),
    // `with_toau_chapter_six` (28H): the Nyzul Isle stand-in's Runic Portal
    // in the Alzadaal Undersea Ruins and Rune of Transfer on Nyzul Isle.
    table!(ch6::DEVICES, [O, O]),
    // `with_toau_chapter_six` (28H): Pherimociel (the Chains of Promathia
    // speaker, the same actor and kind as `cm::SESSION_ACTORS`), Rodin-Comidin
    // (people) and the Wajaom Leypoint.
    table!(ch6::SESSION_SPEAKERS, [F, F, O]),
];

/// re750: whether `id` is an actor of a [`REGISTRY`] table (those keep
/// their own scene; the town roster never adds them).
pub fn registered(id: u32) -> bool {
    REGISTRY.iter().any(|t| t.actors.iter().any(|a| a.id == id))
}

/// How presentation draws actor `id` of `area` when it is a session actor
/// there (registered for the area's scene and ordinal, and not one of its
/// population actors, which keep their own binding); `None` otherwise.
pub fn presentation_kind(area: Option<&crate::area::Definition>, id: u32) -> Option<SessionKind> {
    let area = area?;
    if area.actor(id).is_some() {
        return None;
    }
    let b = area.binding();
    if b.scene == crate::windurst_charge::OUTER_SCENE
        && b.area_ordinal == 194
        && crate::windurst_charge::HOMES
            .iter()
            .any(|(actor, _)| *actor == id)
    {
        return Some(SessionKind::Object);
    }
    if b.scene == crate::windurst_charge::EAST_SCENE
        && b.area_ordinal == 116
        && id == crate::windurst_charge::PORE_OHRE
    {
        return Some(SessionKind::Figure);
    }
    if b.scene == crate::windurst_experiment::INNER_SCENE
        && b.area_ordinal == 192
        && crate::windurst_experiment::HOMES
            .iter()
            .any(|(actor, _)| *actor == id)
    {
        return Some(SessionKind::Object);
    }
    // An Assault mission's escort and NPC allies (`crate::escort`): people.
    if crate::assault::companion(b.area_ordinal, id) {
        return Some(SessionKind::Figure);
    }
    REGISTRY
        .iter()
        .find_map(|t| {
            t.actors
                .iter()
                .zip(t.kinds)
                .find(|(a, _)| a.id == id && a.scene == b.scene && a.area == b.area_ordinal)
                .map(|(_, k)| *k)
        })
        // The other-nation consulates and mission givers
        // (`other_nations::scene_actors`), which `Authority::new_area` adds
        // to every area of their scene that does not already hold them: all
        // people.
        .or_else(|| {
            crate::other_nations::scene_actors(b.scene)
                .contains(&id)
                .then_some(SessionKind::Figure)
        })
        // Gate N1: the owned NPCs of the owned-event missions
        // (`nation_events::area_npcs`), which `Authority::new_area` adds to
        // their zone's areas: people, and the doors, tomes and marks among
        // them.
        .or_else(|| {
            let verified = crate::landscapes::VERIFIED
                .iter()
                .any(|l| l.area == b.area_ordinal && l.scene == b.scene);
            (verified
                && crate::nation_events::area_npcs(b.area_ordinal)
                    .iter()
                    .any(|n| n.id == id))
            .then(|| {
                if crate::nation_events::object(id) {
                    SessionKind::Object
                } else {
                    SessionKind::Figure
                }
            })
        })
        // re705: the owned town shopkeepers (`town_vendors`), which
        // `Authority::new_area` adds to their zone's areas: all people.
        .or_else(|| {
            crate::town_vendors::vendor_for(id)
                .is_some_and(|v| v.zone == b.area_ordinal)
                .then_some(SessionKind::Figure)
        })
        // re751: the teleport sites (`warp_network::area_sites`), which
        // `Authority::new_area` adds to their zone's areas: the Home Point
        // crystals and Survival Guides are objects, the outpost overseers and
        // teleporters people.
        .or_else(|| {
            crate::warp_network::site_for(b.area_ordinal, id).map(|s| match s.role {
                crate::warp_network::Role::HomePoint(_)
                | crate::warp_network::Role::SurvivalGuide(_)
                | crate::warp_network::Role::Maw(_)
                | crate::warp_network::Role::AbysseaMaw(_)
                | crate::warp_network::Role::Conflux(_)
                | crate::warp_network::Role::Waypoint(_)
                // A Field Manual or Grounds Tome.
                | crate::warp_network::Role::Regime
                // Dynamis's entry NPCs and Somnial Thresholds.
                | crate::warp_network::Role::DynamisEntry(_)
                | crate::warp_network::Role::DynamisThreshold(_)
                // Limbus's Swirling Vortexes and Radiant Aureoles, and its
                // sectors' entry vortexes.
                | crate::warp_network::Role::LimbusPassage(_)
                | crate::warp_network::Role::LimbusEntry(_) => SessionKind::Object,
                crate::warp_network::Role::Overseer(..)
                | crate::warp_network::Role::Teleporter(_)
                | crate::warp_network::Role::AbysseaService(_)
                // re839: a coalition's Task Delegator.
                | crate::warp_network::Role::Coalition(_)
                // A nation's gate or embassy guard (`conquest`).
                | crate::warp_network::Role::Guard(_)
                // A Records of Eminence person (`roe`).
                | crate::warp_network::Role::Eminence
                // A goblin of the hourglass (Dynamis).
                | crate::warp_network::Role::DynamisVendor(_)
                // Sagheera (Limbus's Cosmo-Cleanse).
                | crate::warp_network::Role::LimbusVendor => SessionKind::Figure,
            })
        })
        // re750: the towns' resident NPCs (`lsb_npcs::area_npcs`), which
        // `Authority::new_area` adds to their zone's areas: all people.
        .or_else(|| {
            (!registered(id) && crate::lsb_npcs::area_npcs(b.area_ordinal).any(|r| r.id == id))
                .then_some(SessionKind::Figure)
        })
        // re775: the Auction House counters (`lsb_shops::auction_counters`):
        // objects (the zone's own counter is drawn).
        .or_else(|| {
            crate::lsb_shops::auction_counters(b.area_ordinal)
                .any(|r| r.id == id)
                .then_some(SessionKind::Object)
        })
        // re802: the Crystal War quest markers (`crystal_war::markers`):
        // undrawn objects (a ???, a Sealed Entrance, a door).
        .or_else(|| {
            crate::crystal_war::markers(b.area_ordinal)
                .any(|(r, _)| r.id == id)
                .then_some(SessionKind::Object)
        })
        // re813: the WotG mission markers (the Lion Springs door,
        // `authority::wotg_actions::markers`; re814: La Vaule [S]'s two
        // Reinforced Gateways): undrawn objects.
        .or_else(|| {
            ((b.area_ordinal == crate::wotg::SOUTHERN_SAN_DORIA_S
                && id == crate::wotg::LION_SPRINGS)
                || (b.area_ordinal == crate::wotg::LA_VAULE_S
                    && (id == crate::wotg::REINFORCED_GATEWAY || id == crate::wotg::ARENA_GATEWAY))
                // re835: missions 9, 10 and 13's markers.
                || matches!(
                    (b.area_ordinal, id),
                    (crate::wotg::JUGNER_FOREST_S, crate::wotg::ELEGANT_FOOTPRINTS)
                        | (crate::wotg::JUGNER_FOREST_S, crate::wotg::HUMUS_PAST)
                        | (crate::wotg::JUGNER_FOREST, crate::wotg::HUMUS_PRESENT)
                        | (crate::wotg::SAUROMUGUE_CHAMPAIGN_S, crate::wotg::BULWARK_GATE)
                        // re870: missions 29 and 30's markers.
                        | (crate::wotg::BATALLIA_DOWNS, crate::wotg::WEATHERED_GRAVESTONE)
                        | (crate::wotg::XARCABARD_S, crate::wotg::RALLY_POINT_RED)
                        // re906: missions 31 and 32's markers.
                        | (crate::wotg::XARCABARD_S, crate::wotg::RALLY_POINT_GREEN)
                        | (crate::wotg::XARCABARD_S, crate::wotg::RALLY_POINT_BLUE)
                        | (crate::wotg::XARCABARD_S, crate::wotg::SPELL_WORKED_SNOW)
                        | (crate::wotg::XARCABARD_S, crate::wotg::EXCAVATED_SNOW)
                        | (crate::wotg::CASTLE_ZVAHL_BAILEYS_S, crate::wotg::PECULIAR_GLINT)
                        | (crate::wotg::CASTLE_ZVAHL_BAILEYS_S, crate::wotg::ORNATE_BLOCK)
                        // Mission 37's door.
                        | (crate::wotg::THRONE_ROOM_S, crate::wotg::THRONE_DOOR)
                )
                // re861: missions 18 and 19's Regal Pawprints.
                || (b.area_ordinal == crate::wotg::BEAUCEDINE_GLACIER_S
                    && crate::wotg::Progress::pawprint_number(id).is_some()))
            .then_some(SessionKind::Object)
        })
        // re835: Western Adoulin's undrawn Berghent and Dewalt
        // (`authority::soa_actions::markers`): objects.
        .or_else(|| {
            (b.area_ordinal == crate::soa::WESTERN_ADOULIN
                && (id == crate::soa::BERGHENT || id == crate::soa::DEWALT))
                .then_some(SessionKind::Object)
        })
        // re816: Seekers of Adoulin's markers (the Geomagnetic Founts, the
        // homeland Ergon Loci, the Yahse Wildflower and Lower Jeuno's
        // Waypoint, `authority::soa_actions::markers`): undrawn objects.
        .or_else(|| crate::soa::marker(b.area_ordinal, id).map(|_| SessionKind::Object))
        // re839: the gate passages' doors.
        .or_else(|| {
            (crate::gate_passages::passage(b.area_ordinal, id).is_some()
                || crate::soa::later_actor(b.area_ordinal, id))
            .then_some(SessionKind::Object)
        })
        // re905: Xarcabard [S]'s examinable spots (`crate::xarcabard_s`).
        .or_else(|| {
            crate::xarcabard_s::spots(b.area_ordinal)
                .any(|s| s.id == id)
                .then_some(SessionKind::Object)
        })
        // The points of the quests of several steps (`crate::quest_log`). A
        // point whose identity a scene actor already owns (the Leypoint of
        // Wajaom Woodlands is one: the mission line places it) is left to the
        // registry above, so it does not answer in another scene's area of
        // the same ordinal.
        .or_else(|| {
            (!registered(id))
                .then(|| crate::quest_log::point(b.area_ordinal, id))
                .flatten()
                .map(|_| SessionKind::Object)
        })
        // The treasure chests and coffers (`crate::treasure`): objects.
        .or_else(|| {
            (!registered(id))
                .then(|| crate::treasure::container(b.area_ordinal, id))
                .flatten()
                .map(|_| SessionKind::Object)
        })
        // The mining, logging, harvesting and excavation points
        // (`crate::helm`): objects. Without this the presentation sidecar,
        // which binds only the population, has no binding for them and the
        // area refuses to draw.
        .or_else(|| {
            (!registered(id))
                .then(|| crate::helm::area_of(b.area_ordinal, id))
                .flatten()
                .map(|_| SessionKind::Object)
        })
        // The undrawn markers of A Crystalline Prophecy, A Moogle Kupo
        // d'Etat and A Shantotto Ascension (their ???, the Shady Sconce, the
        // Trodden Snow, the protocrystals): objects. Their speakers are
        // population actors and were answered above.
        .or_else(|| {
            (!registered(id)
                && (crate::acp::actor(b.area_ordinal, id)
                    || crate::amk::placed_marker(b.area_ordinal, id)
                    || crate::asa::actor(b.area_ordinal, id)
                    // Rhapsodies of Vana'diel's door, telepoints,
                    // Confluence and ??? (`crate::rov`).
                    || crate::rov::marker(b.area_ordinal, id)
                    // The level-99 areas' ways (`crate::level99_areas`).
                    || crate::level99_areas::marker(b.area_ordinal, id)
                    // Assault's Runic Seals, armband givers and Runes of
                    // Release (`crate::assault`; Caedarva Mire's Nareema is
                    // a quest point already, an object there too).
                    || crate::assault::marker(b.area_ordinal, id)
                    // Nyzul Isle's Runes of Transfer and Runic Lamps
                    // (`crate::nyzul`).
                    || crate::nyzul::marker(b.area_ordinal, id)
                    // Nyzul Isle's Vending Box and Armoury Crates, and an
                    // Assault mission's helper, points, chests, gates,
                    // hatches, captives and switches
                    // (`crate::temporary_items`, `crate::assault`).
                    || crate::temporary_items::marker(b.area_ordinal, id)
                    || crate::assault::helper_marker(b.area_ordinal, id)
                    // The Sky's ??? (`crate::sky`).
                    || crate::sky::actor(b.area_ordinal, id)
                    // The Sea's ??? (`crate::sea`).
                    || crate::sea::actor(b.area_ordinal, id)
                    // Limbus's sectors' Armoury Crates
                    // (`crate::limbus_sectors`).
                    || crate::limbus_sectors::actor(b.area_ordinal, id)
                    // The orb battlefields' Armoury Crates (`crate::bcnm`).
                    || crate::bcnm::crate_zone(id) == Some(b.area_ordinal)
                    || crate::bcnm::is_entrance(b.area_ordinal, id)
                    // The circles inside the arenas (`crate::arenas`).
                    || crate::arenas::is_exit(b.area_ordinal, id)
                    // The Treasure Caskets (`crate::side_systems`).
                    || crate::side_systems::caskets::is_casket(b.area_ordinal, id)
                    || crate::side_systems::clamming::point(id).is_some()
                    || crate::side_systems::beastman_treasure::site(id).is_some()
                    || crate::side_systems::charts::SPOTS
                        .iter()
                        .any(|s| (s.0, s.1) == (b.area_ordinal, id))
                    || crate::side_systems::strange_apparatus::table()
                        .sites
                        .iter()
                        .any(|s| (s.zone, s.id) == (b.area_ordinal, id))
                    // Abyssea's ??? (`crate::abyssea_nms`).
                    || crate::abyssea_nms::actor(b.area_ordinal, id)
                    // The field areas' ??? (`crate::field_pops`).
                    || crate::field_pops::actor(b.area_ordinal, id)
                    // Dynamis's ??? (`crate::dynamis_spawns`).
                    || crate::dynamis_spawns::actor(b.area_ordinal, id)))
            .then_some(SessionKind::Object)
        })
        // The Zilart, Promathia and Aht Urhgan missions' doors, points and
        // circles (`crate::story_beats`).
        .or_else(|| {
            (!registered(id))
                .then(|| crate::story_beats::kind(b.area_ordinal, id))
                .flatten()
        })
}

#[cfg(test)]
mod tests {

    /// An area of `zone` that holds no population.
    fn empty(zone: u16) -> crate::area::Definition {
        let scene = crate::landscapes::VERIFIED
            .iter()
            .find(|l| l.area == zone)
            .unwrap_or_else(|| panic!("zone {zone} is built"))
            .scene;
        crate::area::Definition::new_with_spawn(
            crate::area::Binding {
                scene,
                area_ordinal: zone,
                entity_slot: 6964,
                entity_source: 91,
                area_source: 92,
            },
            Vec::new(),
            glam::Vec3::ZERO,
        )
        .unwrap()
    }

    /// The doors, points and circles the expansion missions put in an area
    /// (`story_beats`): without a kind for one the area refuses to open.
    #[test]
    fn the_expansion_missions_points_can_be_drawn() {
        let mut missing = Vec::new();
        for l in crate::landscapes::VERIFIED.iter() {
            let area = empty(l.area);
            for (id, name, _) in crate::story_beats::actors(l.area) {
                if super::presentation_kind(Some(&area), id).is_none() {
                    missing.push((l.area, id, name));
                }
            }
        }
        assert!(missing.is_empty(), "{}: {missing:x?}", missing.len());
        // Guilloud is a person; a door is drawn by its area, a "???" is not.
        let guilloud = crate::story_beats::GUILLOUD;
        assert_eq!(
            super::presentation_kind(Some(&empty(2)), guilloud),
            Some(super::SessionKind::Figure)
        );
        assert!(!crate::lsb_npcs::invisible_marker(guilloud));
        assert!(crate::lsb_npcs::invisible_marker(0x0101_a01c), "a door");
        assert!(!crate::lsb_npcs::invisible_marker(0x0106_920b), "a ???");
    }

    /// The add-on lines' undrawn markers resolve as session objects on an
    /// area of their zone that holds no population, as the scene loader
    /// needs (it refuses an actor the presentation sidecar does not bind).
    #[test]
    fn the_add_on_lines_markers_are_session_objects() {
        let mut markers: Vec<(u16, u32)> = vec![(crate::acp::QUFIM_ISLAND, crate::acp::QUFIM_QM)];
        markers.extend(crate::acp::FIELDS.iter().map(|f| (f.zone, f.qm)));
        markers.extend(
            crate::acp::AFTERGLOWS
                .iter()
                .map(|(id, _)| (crate::acp::FEIYIN, *id)),
        );
        markers.extend([
            (crate::amk::OUTER_HORUTOTO_RUINS, crate::amk::PLANAR_QM),
            (crate::amk::SEA_SERPENT_GROTTO, crate::amk::SHADY_SCONCE),
            (crate::amk::SEA_SERPENT_GROTTO, crate::amk::WATERFALL_BASIN),
            (crate::amk::QUICKSAND_CAVES, crate::amk::GOBLIN_GEOLOGIST),
            (
                crate::amk::CHAMBER_OF_ORACLES,
                crate::amk::SHIMMERING_CIRCLES[1],
            ),
        ]);
        markers.extend(
            crate::amk::MARKERS
                .iter()
                .map(|(id, _)| (crate::amk::QUICKSAND_CAVES, *id)),
        );
        markers.push((crate::asa::QUFIM_ISLAND, crate::asa::TRODDEN_SNOW));
        // Rhapsodies of Vana'diel's (`crate::rov`).
        for zone in crate::rov::zones() {
            markers.extend(
                crate::rov::markers(zone)
                    .iter()
                    .map(|(id, _, _)| (zone, *id)),
            );
        }
        markers.extend(
            crate::asa::CLOISTERS
                .iter()
                .map(|c| (c.zone, c.protocrystal)),
        );
        // The Sky's ??? (Ru'Aun Gardens, Ve'Lugannon Palace, The Shrine of
        // Ru'Avitau).
        for zone in [
            crate::sky::RUAUN_GARDENS,
            crate::sky::VELUGANNON_PALACE,
            crate::sky::SHRINE_OF_RUAVITAU,
        ] {
            markers.extend(crate::sky::markers(zone).map(|(id, _)| (zone, id)));
        }
        assert_eq!(markers.iter().filter(|(z, _)| *z == 130).count(), 4);
        // The Sea's ??? (Al'Taieu, the Grand Palace of Hu'Xzoi, The Garden
        // of Ru'Hmet).
        for zone in [
            crate::sea::AL_TAIEU,
            crate::sea::GRAND_PALACE,
            crate::sea::GARDEN,
        ] {
            markers.extend(crate::sea::markers(zone).map(|(id, _)| (zone, id)));
        }
        // Abyssea's ??? (`crate::abyssea_nms`), in the six areas.
        for zone in crate::abyssea_nms::AREAS {
            markers.extend(crate::abyssea_nms::markers(zone).map(|(id, _)| (zone, id)));
        }
        // The field areas' ??? (`crate::field_pops`).
        for p in crate::field_pops::pops() {
            if crate::field_pops::actor(p.zone, p.id) {
                markers.push((p.zone, p.id));
            }
        }
        for f in crate::field_pops::finds() {
            markers.push((f.zone, f.id));
        }
        // Dynamis's ??? (`crate::dynamis_spawns`), in the ten areas.
        for zone in [185, 186, 187, 188, 134, 135, 39, 40, 41, 42] {
            markers.extend(crate::dynamis_spawns::markers(zone).map(|(id, _)| (zone, id)));
        }
        // The side systems' (`crate::side_systems`).
        {
            use crate::side_systems::{
                beastman_treasure, caskets, charts, clamming, strange_apparatus,
            };
            for zone in 0..300 {
                if let Some(z) = caskets::zone(zone) {
                    markers.extend((0..caskets::PLACES).map(|n| (zone, z.first + n)));
                }
                if let Some((_, h)) = beastman_treasure::hunt(zone) {
                    markers.extend((h.first_site..).take(h.sites.len()).map(|id| (zone, id)));
                }
            }
            let points = &clamming::table().points;
            markers.extend(points.iter().map(|p| (clamming::ZONE, p.id)));
            markers.extend(charts::SPOTS.iter().map(|s| (s.0, s.1)));
            let sites = &strange_apparatus::table().sites;
            markers.extend(sites.iter().map(|s| (s.zone, s.id)));
        }
        for (zone, id) in markers {
            let area = empty(zone);
            assert_eq!(
                presentation_kind(Some(&area), id),
                Some(SessionKind::Object),
                "zone {zone} marker {id:#010x}"
            );
        }
    }
    use super::*;
    use std::path::Path;

    fn sources(dir: &Path, out: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push((
                    path.display().to_string(),
                    std::fs::read_to_string(&path).unwrap(),
                ));
            }
        }
    }
    fn world_core_sources() -> Vec<(String, String)> {
        let mut out = Vec::new();
        sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut out);
        assert!(out.len() > 50);
        out
    }
    fn is_constant(word: &str) -> bool {
        !word.is_empty()
            && word
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    }
    /// The names of every `SessionActor` constant and table declared in
    /// world-core's source.
    fn declared() -> Vec<String> {
        let mut names = Vec::new();
        for (_, text) in world_core_sources() {
            for line in text.lines() {
                let line = line.trim();
                let Some(rest) = line
                    .strip_prefix("pub const ")
                    .or(line.strip_prefix("const "))
                else {
                    continue;
                };
                let Some((name, ty)) = rest.split_once(':') else {
                    continue;
                };
                let ty = ty.trim_start();
                if ty.starts_with("SessionActor =")
                    || ty.starts_with("[SessionActor;")
                    || ty.starts_with("crate::cop_missions::SessionActor =")
                    || ty.starts_with("[crate::cop_missions::SessionActor;")
                {
                    names.push(name.trim().to_owned());
                }
            }
        }
        names
    }

    /// Every declared `SessionActor` constant and table by value. A new one
    /// fails `every_declared_session_actor_is_registered` until it is listed
    /// here, and then until every actor it holds is in [`REGISTRY`].
    fn known() -> Vec<(&'static str, Vec<SessionActor>)> {
        use crate::aht_urhgan_zones::FERRY_DEVICES;
        use crate::cop_missions::*;
        vec![
            ("MONBERAUX", vec![MONBERAUX]),
            ("PHERIMOCIEL", vec![PHERIMOCIEL]),
            ("SESSION_ACTORS", SESSION_ACTORS.to_vec()),
            ("SPIRE_ENTRANCES", SPIRE_ENTRANCES.to_vec()),
            ("CID", vec![CID]),
            ("ESHANTARL", vec![ESHANTARL]),
            ("PRISHE", vec![PRISHE]),
            ("CHAPTER_THREE_SPEAKERS", CHAPTER_THREE_SPEAKERS.to_vec()),
            ("MAW_ENTRANCE", vec![MAW_ENTRANCE]),
            ("DAWN_ENTRANCE", vec![DAWN_ENTRANCE]),
            ("TELEPORT_DEVICES", TELEPORT_DEVICES.to_vec()),
            ("MARBLE_BRIDGE_DOOR", vec![MARBLE_BRIDGE_DOOR]),
            ("MATHILDES_SON", vec![MATHILDES_SON]),
            (
                "CHAPTERS_SIX_SEVEN_SESSION_ACTORS",
                CHAPTERS_SIX_SEVEN_SESSION_ACTORS.to_vec(),
            ),
            ("WALNUT_DOOR", vec![WALNUT_DOOR]),
            ("SAVAGE_ENTRANCE", vec![SAVAGE_ENTRANCE]),
            (
                "CHAPTER_FOUR_SESSION_ACTORS",
                CHAPTER_FOUR_SESSION_ACTORS.to_vec(),
            ),
            ("STONE_DOOR", vec![STONE_DOOR]),
            (
                "CHAPTER_FIVE_SESSION_ACTORS",
                CHAPTER_FIVE_SESSION_ACTORS.to_vec(),
            ),
            ("HINAREE", vec![HINAREE]),
            ("CHASALVIGE", vec![CHASALVIGE]),
            ("YORAN_ORAN", vec![YORAN_ORAN]),
            ("ULMIA_SPEAKERS", ULMIA_SPEAKERS.to_vec()),
            ("CARBUNCLE_ROCK", vec![CARBUNCLE_ROCK]),
            ("AVATAR_GATE", vec![AVATAR_GATE]),
            ("ACACIA_ROCK", vec![ACACIA_ROCK]),
            ("CERMET_DOOR", vec![CERMET_DOOR]),
            ("TENZEN_OBJECTS", TENZEN_OBJECTS.to_vec()),
            (
                "THREE_PATHS_SESSION_ACTORS",
                THREE_PATHS_SESSION_ACTORS.to_vec(),
            ),
            ("FERRY_DEVICES", FERRY_DEVICES.to_vec()),
            (
                "RUNIC_PORTALS",
                crate::aht_urhgan_zones::RUNIC_PORTALS.to_vec(),
            ),
            ("HALVER", vec![crate::toau_missions::HALVER]),
            (
                "AUDIENCE_CHAMBER_DOOR",
                vec![crate::toau_missions::AUDIENCE_CHAMBER_DOOR],
            ),
            (
                "SESSION_SPEAKERS",
                crate::toau_missions::SESSION_SPEAKERS.to_vec(),
            ),
            ("DEVICES", crate::toau_chapter_two::DEVICES.to_vec()),
            (
                "SESSION_SPEAKERS",
                crate::toau_chapter_three::SESSION_SPEAKERS.to_vec(),
            ),
            (
                "IMPERIAL_WHITEGATE",
                vec![crate::toau_chapter_three::IMPERIAL_WHITEGATE],
            ),
            (
                "BLANK_TARGET",
                vec![crate::toau_chapter_three::BLANK_TARGET],
            ),
            (
                "SESSION_SPEAKERS",
                crate::toau_chapter_four::SESSION_SPEAKERS.to_vec(),
            ),
            ("WALAHRA_DOOR", vec![crate::toau_chapter_four::WALAHRA_DOOR]),
            ("DEVICES", crate::toau_chapter_five::DEVICES.to_vec()),
            ("DEVICES", crate::toau_chapter_six::DEVICES.to_vec()),
            (
                "SESSION_SPEAKERS",
                crate::toau_chapter_six::SESSION_SPEAKERS.to_vec(),
            ),
            (
                "RODIN_COMIDIN",
                vec![crate::toau_chapter_six::RODIN_COMIDIN],
            ),
            (
                "WAJAOM_LEYPOINT",
                vec![crate::toau_chapter_six::WAJAOM_LEYPOINT],
            ),
        ]
    }
    fn registered(a: &SessionActor) -> bool {
        REGISTRY.iter().any(|t| t.actors.contains(a))
    }

    #[test]
    fn every_declared_session_actor_is_registered() {
        let mut declared = declared();
        declared.sort();
        let known = known();
        let mut names = known.iter().map(|(n, _)| n.to_string()).collect::<Vec<_>>();
        names.sort();
        assert_eq!(
            declared, names,
            "a SessionActor constant or table was added or removed: list it in known() and register its actors in REGISTRY"
        );
        for (name, actors) in known {
            for a in actors {
                assert!(registered(&a), "{name}: {} is not in REGISTRY", a.name);
            }
        }
    }

    #[test]
    fn every_add_session_actors_call_names_a_registered_table() {
        let names = REGISTRY.iter().map(|t| t.name).collect::<Vec<_>>();
        let mut calls = 0;
        for (path, text) in world_core_sources() {
            if path.ends_with("session_actors.rs") {
                continue;
            }
            let mut rest = text.as_str();
            while let Some(i) = rest.find("add_session_actors(") {
                let before = &rest[..i];
                rest = &rest[i + "add_session_actors(".len()..];
                if before.ends_with("fn ") {
                    continue;
                }
                let args = &rest[..rest.find(')').unwrap()];
                let list = args.split_once(',').expect("two arguments").1;
                let table = list
                    .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .rfind(|w| is_constant(w))
                    .unwrap_or_else(|| panic!("{path}: unnamed session list {list:?}"));
                assert!(
                    names.contains(&table),
                    "{path}: add_session_actors adds {table}, which REGISTRY does not hold"
                );
                calls += 1;
            }
        }
        assert!(calls >= REGISTRY.len(), "{calls}");
    }

    #[test]
    fn every_registered_actor_has_one_kind_and_identity() {
        for t in REGISTRY {
            assert_eq!(t.actors.len(), t.kinds.len(), "{}", t.name);
        }
        let all = REGISTRY
            .iter()
            .flat_map(|t| t.actors.iter().zip(t.kinds))
            .collect::<Vec<_>>();
        for (i, (a, k)) in all.iter().enumerate() {
            for (b, l) in &all[i + 1..] {
                if (a.scene, a.area, a.id) == (b.scene, b.area, b.id) {
                    assert_eq!(a, b, "{} and {} share an identity", a.name, b.name);
                    assert_eq!(k, l, "{} has two kinds", a.name);
                }
            }
        }
    }

    #[test]
    fn every_registered_actor_resolves_only_in_its_own_area_outside_its_population() {
        use crate::area::{Actor, Binding, Definition, Role};
        let area = |scene, area_ordinal, actors| {
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal,
                    entity_slot: 6720 + u32::from(area_ordinal),
                    entity_source: 91,
                    area_source: 92,
                },
                actors,
                glam::Vec3::ZERO,
            )
            .unwrap()
        };
        for t in REGISTRY {
            for (a, k) in t.actors.iter().zip(t.kinds) {
                let host = area(a.scene, a.area, vec![]);
                assert_eq!(presentation_kind(Some(&host), a.id), Some(*k), "{}", a.name);
                assert_eq!(presentation_kind(None, a.id), None);
                let other = area(a.scene ^ 1, a.area, vec![]);
                assert_eq!(presentation_kind(Some(&other), a.id), None, "{}", a.name);
                // A population that holds the identity keeps its own actor.
                let held = area(
                    a.scene,
                    a.area,
                    vec![Actor {
                        id: a.id,
                        source_row: a.row,
                        name: a.name.into(),
                        home: a.home,
                        radius: 0.3,
                        height: 1.8,
                        role: Role::Interactable,
                    }],
                );
                assert_eq!(presentation_kind(Some(&held), a.id), None, "{}", a.name);
            }
        }
    }

    #[test]
    fn town_vendors_are_figures_in_their_zone_outside_the_population() {
        use crate::area::{Actor, Binding, Definition, Role};
        let area = |zone, actors| {
            Definition::new_with_spawn(
                Binding {
                    scene: 77,
                    area_ordinal: zone,
                    entity_slot: 6950,
                    entity_source: 91,
                    area_source: 92,
                },
                actors,
                glam::Vec3::ZERO,
            )
            .unwrap()
        };
        for v in crate::town_vendors::vendors() {
            assert_eq!(
                presentation_kind(Some(&area(v.zone, vec![])), v.id),
                Some(F)
            );
            assert_eq!(
                presentation_kind(Some(&area(v.zone + 1, vec![])), v.id),
                None
            );
            let held = area(
                v.zone,
                vec![Actor {
                    id: v.id,
                    source_row: 1,
                    name: v.name.into(),
                    home: glam::Vec3::ZERO,
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Interactable,
                }],
            );
            assert_eq!(presentation_kind(Some(&held), v.id), None, "{}", v.name);
        }
    }

    #[test]
    fn other_nation_authored_actors_are_figures_outside_the_population() {
        use crate::area::{Actor, Binding, Definition, Role};
        use crate::other_nations as on;
        let area = |scene, actors| {
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal: 237,
                    entity_slot: 6957,
                    entity_source: 91,
                    area_source: 92,
                },
                actors,
                glam::Vec3::ZERO,
            )
            .unwrap()
        };
        let scenes = on::ENLIST
            .iter()
            .map(|(_, s, _)| *s)
            // Gate N5: a scene whose every rank is served by the owned events
            // places no placeholder giver.
            .chain(
                on::missions()
                    .iter()
                    .filter(|m| crate::nation_events::line(m.nation, m.rank).is_none())
                    .map(|m| m.scene),
            )
            .collect::<Vec<_>>();
        assert!(!scenes.is_empty());
        for scene in scenes {
            let host = area(scene, vec![]);
            let ids = on::scene_actors(scene);
            assert!(!ids.is_empty());
            for id in ids {
                assert_eq!(presentation_kind(Some(&host), id), Some(F), "{id:#x}");
                assert_eq!(presentation_kind(Some(&area(scene ^ 1, vec![])), id), None);
                let held = area(
                    scene,
                    vec![Actor {
                        id,
                        source_row: 1,
                        name: on::actor_name(id).into(),
                        home: glam::Vec3::ZERO,
                        radius: 0.3,
                        height: 1.8,
                        role: Role::Interactable,
                    }],
                );
                assert_eq!(presentation_kind(Some(&held), id), None, "{id:#x}");
            }
        }
    }

    /// Every place the authority pushes an actor that is not one of the
    /// area's population into `state.npcs` outside tests. A new one fails
    /// here until [`presentation_kind`] covers it and it is listed.
    #[test]
    fn every_runtime_actor_source_is_covered() {
        let mut found = Vec::new();
        for (path, text) in world_core_sources() {
            if path.ends_with("tests.rs") || path.ends_with("session_actors.rs") {
                continue;
            }
            // Library code only: stop at the file's inline test module.
            let text = text.split("mod tests {").next().unwrap();
            let file = Path::new(&path).file_name().unwrap().to_string_lossy();
            for (i, _) in text.match_indices("npcs.push(") {
                // The enclosing function's name.
                let function = text[..i]
                    .rsplit("fn ")
                    .next()
                    .unwrap()
                    .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .next()
                    .unwrap();
                // Skip `#[test]` functions themselves.
                let head = &text[..i];
                let start = head.rfind("fn ").unwrap();
                if head[..start].trim_end().ends_with("#[test]") {
                    continue;
                }
                found.push(format!("{file}:{function}"));
            }
        }
        found.sort();
        assert_eq!(
            found,
            [
                // An Assault mission's Rune of Release at its place on
                // arrival (an Assault marker, covered as one).
                "assault_actions.rs:arrive",
                // An Assault mission's helper and points
                // (`assault::helper_marker`).
                "assault_actions.rs:arrive",
                // The bundled Rival of the legacy (non-area) world, which has
                // no presentation sidecar.
                "authority.rs:new",
                // `new_area`: other_nations::scene_actors.
                "authority.rs:new_area",
                // `new_area` (Gate N1): nation_events::area_npcs.
                "authority.rs:new_area",
                // `new_area` (re705): town_vendors::area_vendors.
                "authority.rs:new_area",
                // `new_area` (re751): warp_network::area_sites.
                "authority.rs:new_area",
                // `new_area` (re775): lsb_shops::auction_counters.
                "authority.rs:new_area",
                // `new_area` (re802): crystal_war::markers.
                "authority.rs:new_area",
                // `new_area` (re750): lsb_npcs::area_npcs.
                "authority.rs:new_area",
                // The story records of the bundled content, not scene actors.
                "content.rs:compile",
                // `add_session_actors`: the REGISTRY tables.
                "cop_actions.rs:add_session_actors",
                // re807: a quest monster an event calls up joins the live
                // population with its actor row (`quest_spawns`), so it is
                // never a session actor (`presentation_kind` is `None`);
                // the viewer streams its entity row's rig.
                "crystal_war_actions.rs:summon_quest_spawns",
                // An Assault mission's escort and allies
                // (`assault::companion`, figures).
                "escort_actions.rs:stand",
                // A Limbus mimic's disguise, put back at a sector's entry:
                // an object (`limbus_sectors::actor`) until it wakes.
                "limbus_actions.rs:place_disguise",
                "nyzul_actions.rs:place",
                // Pore is a figure in East; the Outer Gate and six gizmos
                // are objects. Exact area and population precedence below.
                "windurst_charge_actions.rs:configure_windurst_charge",
                // Exact grounded Horutoto Gate + six gizmos (HOMES). These
                // bypass the generic spawn-ring table and resolve as objects
                // only in their canonical scene/ordinal; covered below.
                "windurst_experiment_actions.rs:configure_windurst_experiment",
            ],
            "a new runtime actor source: cover it in presentation_kind and list it here"
        );
    }

    #[test]
    fn horutoto_runtime_homes_keep_exact_kinds_and_population_bindings() {
        use crate::area::{Actor, Binding, Definition, Role};
        use crate::windurst_charge as charge;
        use crate::windurst_experiment::{ANCIENT_BASE, GATE, HOMES, INNER_SCENE};
        let area = |scene, area_ordinal, actors| {
            Definition::new_with_spawn(
                Binding {
                    scene,
                    area_ordinal,
                    entity_slot: 6912,
                    entity_source: 91,
                    area_source: 92,
                },
                actors,
                glam::Vec3::ZERO,
            )
            .unwrap()
        };
        let mut ids = HOMES.map(|(id, _)| id);
        ids.sort();
        assert_eq!(
            ids,
            [
                ANCIENT_BASE,
                ANCIENT_BASE + 1,
                ANCIENT_BASE + 2,
                ANCIENT_BASE + 3,
                ANCIENT_BASE + 4,
                ANCIENT_BASE + 5,
                GATE
            ]
        );
        let pore = [(charge::PORE_OHRE, charge::PORE_HOME)];
        for (scene, ordinal, kind, homes) in [
            (INNER_SCENE, 192, O, HOMES.as_slice()),
            (charge::OUTER_SCENE, 194, O, charge::HOMES.as_slice()),
            (charge::EAST_SCENE, 116, F, pore.as_slice()),
        ] {
            let canonical = area(scene, ordinal, vec![]);
            let wrong_scene = area(scene ^ 1, ordinal, vec![]);
            let wrong_ordinal = area(scene, ordinal + 1, vec![]);
            for &(id, home) in homes {
                assert_eq!(presentation_kind(Some(&canonical), id), Some(kind));
                assert_eq!(presentation_kind(Some(&wrong_scene), id), None);
                assert_eq!(presentation_kind(Some(&wrong_ordinal), id), None);
                assert_eq!(presentation_kind(None, id), None);
                let population = area(
                    scene,
                    ordinal,
                    vec![Actor {
                        id,
                        source_row: id & 0xfff,
                        name: "Population-owned actor".into(),
                        home: glam::Vec3::from_array(home),
                        radius: 0.3,
                        height: 1.8,
                        role: Role::Interactable,
                    }],
                );
                assert_eq!(
                    presentation_kind(Some(&population), id),
                    None,
                    "population actor keeps its own appearance"
                );
            }
            assert_eq!(presentation_kind(Some(&canonical), 0xdeadbeef), None);
        }
    }

    #[test]
    fn earlier_session_actors_keep_their_presentation() {
        use crate::cop_missions::*;
        let kind = |a: &SessionActor| {
            REGISTRY
                .iter()
                .find_map(|t| t.actors.iter().position(|b| b == a).map(|i| t.kinds[i]))
                .unwrap()
        };
        // Drawn as figures before 28B's registry.
        for a in SESSION_ACTORS
            .iter()
            .chain(&CHAPTER_THREE_SPEAKERS)
            .chain(&ULMIA_SPEAKERS)
            .chain([&MATHILDES_SON])
        {
            assert_eq!(kind(a), F, "{}", a.name);
        }
        // Drawn as object markers before it.
        for a in SPIRE_ENTRANCES
            .iter()
            .chain([&MARBLE_BRIDGE_DOOR, &MAW_ENTRANCE, &DAWN_ENTRANCE])
            .chain(&CHAPTER_FOUR_SESSION_ACTORS)
            .chain(&CHAPTER_FIVE_SESSION_ACTORS)
            .chain(&TENZEN_OBJECTS)
        {
            assert_eq!(kind(a), O, "{}", a.name);
        }
        // Unresolved before it (the viewer refused the area): Sueleen and the
        // ferry attendants are people, the rest of the chapter 8 devices are
        // objects.
        assert_eq!(kind(&TELEPORT_DEVICES[0]), F);
        for a in &TELEPORT_DEVICES[1..] {
            assert_eq!(kind(a), O, "{}", a.name);
        }
        for a in &crate::aht_urhgan_zones::FERRY_DEVICES {
            assert_eq!(kind(a), F, "{}", a.name);
        }
        // 28C: the Runic Portals and the Audience Chamber door are objects,
        // Halver a person.
        for a in &crate::aht_urhgan_zones::RUNIC_PORTALS {
            assert_eq!(kind(a), O, "{}", a.name);
        }
        assert_eq!(kind(&crate::toau_missions::HALVER), F);
        assert_eq!(kind(&crate::toau_missions::AUDIENCE_CHAMBER_DOOR), O);
        // 28D: the Silver Sea attendants are people, the route portals
        // objects.
        let d = crate::toau_chapter_two::DEVICES;
        assert_eq!(d.map(|a| kind(&a)), [F, F, O, O]);
        // 28E: the Imperial Whitegate and the blank target are objects.
        assert_eq!(
            crate::toau_chapter_three::SESSION_SPEAKERS.map(|a| kind(&a)),
            [O, O]
        );
        // 28F: the Walahra Temple door is an object.
        assert_eq!(
            crate::toau_chapter_four::SESSION_SPEAKERS.map(|a| kind(&a)),
            [O]
        );
        // 28G: the Runic Seal and the Rune of Release are objects.
        assert_eq!(crate::toau_chapter_five::DEVICES.map(|a| kind(&a)), [O, O]);
        // 28H: the Runic Portal and the Rune of Transfer are objects;
        // Pherimociel keeps his Promathia kind, Rodin-Comidin is a person and
        // the Leypoint an object.
        assert_eq!(crate::toau_chapter_six::DEVICES.map(|a| kind(&a)), [O, O]);
        assert_eq!(
            crate::toau_chapter_six::SESSION_SPEAKERS.map(|a| kind(&a)),
            [F, F, O]
        );
    }
}
