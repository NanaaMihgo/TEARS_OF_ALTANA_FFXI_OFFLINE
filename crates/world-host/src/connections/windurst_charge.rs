//! Explicit Windurst1-2 doorway capability. These two volumes
//! and arrivals are engine-authored from controlled host/motor evidence, not
//! recovered client zone lines. Existing graphs are not automatically opted in.
use super::*;
use world_core::windurst_charge::{Capability, EAST_SCENE, OUTER_SCENE};

pub const ROWS: [&str; 2] = [
    "280b6c8f44184ac5\t0fa0e35e544b8a03\tZ\t-438\t1\t258\t262\t16\t18.5\t597.5\t32\t-579.5\t-1.5707964\t-1.5707964",
    "0fa0e35e544b8a03\t280b6c8f44184ac5\tX\t599\t1\t-581\t-578\t31\t33\t260\t17.25\t-440\t3.1415927\t3.1415927",
];

fn expected() -> [Exit; 2] {
    [
        Exit::Authored(Boundary {
            source: EAST_SCENE,
            destination: OUTER_SCENE,
            axis: Axis::Z,
            plane: -438.,
            outward: 1.,
            lateral: [258., 262.],
            height: [16., 18.5],
            position: Vec3::new(597.5, 32., -579.5),
            heading: -std::f32::consts::FRAC_PI_2,
            yaw: -std::f32::consts::FRAC_PI_2,
        }),
        Exit::Authored(Boundary {
            source: OUTER_SCENE,
            destination: EAST_SCENE,
            axis: Axis::X,
            plane: 599.,
            outward: 1.,
            lateral: [-581., -578.],
            height: [31., 33.],
            position: Vec3::new(260., 17.25, -440.),
            heading: std::f32::consts::PI,
            yaw: std::f32::consts::PI,
        }),
    ]
}

impl Graph {
    /// Unlike the legacy experiment binder, this is called only by an explicit
    /// catalog opt-in. Unrelated or partial legacy graphs keep their behavior.
    pub fn windurst_charge_pair(&self) -> Result<bool, String> {
        let related = self
            .edges
            .iter()
            .filter(|e| {
                let b = e.boundary();
                (b.source == EAST_SCENE && b.destination == OUTER_SCENE)
                    || (b.source == OUTER_SCENE && b.destination == EAST_SCENE)
            })
            .collect::<Vec<_>>();
        // A catalog that holds neither calibrated doorway opts in by its
        // owned East Sarutabaruta <-> Outer Horutoto Ruins zone lines, when
        // it links the two areas both ways (the tower the receptacles are
        // in); linked one way only, or not at all, it does not. One
        // calibrated doorway, or one with a changed twin, is still a
        // partial opt-in and is refused.
        if !related.iter().any(|e| expected().contains(e)) {
            let way = |from, to| {
                related.iter().any(|e| {
                    let b = e.boundary();
                    b.source == from && b.destination == to
                })
            };
            return Ok(way(EAST_SCENE, OUTER_SCENE) && way(OUTER_SCENE, EAST_SCENE));
        }
        if related.len() != 2 || expected().iter().any(|e| !related.contains(&e)) {
            return Err("Windurst orb capability requires its exact authored doorway pair".into());
        }
        Ok(true)
    }
    pub fn selected_windurst_charge_capability(&self) -> Result<Option<Capability>, String> {
        if self.windurst_charge_selected {
            self.windurst_charge_capability()
        } else {
            Ok(None)
        }
    }
    pub fn windurst_charge_capability(&self) -> Result<Option<Capability>, String> {
        if !self.windurst_charge_pair()? {
            return Ok(None);
        }
        Capability::from_populations(&self.populations).map(Some)
    }
    pub fn with_windurst_charge_catalog(
        self,
        areas: &[world_core::area::Definition],
    ) -> Result<Self, String> {
        if areas.is_empty() || areas.len() > crate::journal::MAX_WORLDS {
            return Err("Windurst orb catalog exceeds bounded extent".into());
        }
        self.validate_catalog(&areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>())?;
        self.select_windurst_charge(areas)
    }
    /// Binds the orb route to `areas` without checking the rest of the
    /// graph against them: the automatic path's callers check the catalog
    /// themselves, counting a smaller first build's pending areas as present.
    fn select_windurst_charge(
        mut self,
        areas: &[world_core::area::Definition],
    ) -> Result<Self, String> {
        self.populations = areas.to_vec();
        if self.windurst_charge_capability()?.is_none() {
            return Err(
                "Explicit Windurst orb selection requires its authored doorway pair".into(),
            );
        }
        self.windurst_charge_selected = true;
        Ok(self)
    }
    /// The orb route when this catalog can carry it: its zone lines link
    /// East Sarutabaruta and the Outer Horutoto Ruins both ways and it holds
    /// the three areas with their populations. Otherwise the graph is
    /// returned unchanged (Windurst 1-2 keeps its stand-in arrival). A
    /// changed or partial calibrated doorway is still an error.
    pub fn with_windurst_charge_if_available(
        self,
        areas: &[world_core::area::Definition],
    ) -> Result<Self, String> {
        if !self.windurst_charge_pair()? {
            return Ok(self);
        }
        let held = |scene| areas.iter().any(|a| a.binding().scene == scene);
        if !held(EAST_SCENE)
            || !held(OUTER_SCENE)
            || !held(world_core::windurst_charge::WOODS_SCENE)
        {
            return Ok(self);
        }
        if areas.len() > crate::journal::MAX_WORLDS {
            return Err("Windurst orb catalog exceeds bounded extent".into());
        }
        // Not the whole-graph check: a starter build's links to its pending
        // areas stay in the graph.
        self.select_windurst_charge(areas)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::area::{Binding, Definition};
    fn text(rows: &[&str]) -> String {
        format!("FFXI_CONNECTIONS_V1\n{}\n", rows.join("\n"))
    }
    fn area(scene: u64, ordinal: u16) -> Definition {
        Definition::new_with_spawn(
            Binding {
                scene,
                area_ordinal: ordinal,
                entity_slot: 1,
                entity_source: 2,
                area_source: 3,
            },
            vec![],
            Vec3::ZERO,
        )
        .unwrap()
    }
    #[test]
    fn charge_pair_is_explicit_exact_and_requires_bound_populations() {
        let empty = Graph::default();
        assert_eq!(empty.windurst_charge_capability().unwrap(), None);
        let graph = Graph::parse(text(&ROWS).as_bytes()).unwrap();
        assert!(graph.windurst_charge_pair().unwrap());
        assert!(graph
            .selected_windurst_charge_capability()
            .unwrap()
            .is_none());
        assert!(graph.windurst_charge_capability().is_err());
        let areas = [
            area(EAST_SCENE, 116),
            area(OUTER_SCENE, 194),
            area(world_core::windurst_charge::WOODS_SCENE, 241),
        ];
        let bound = graph.with_windurst_charge_catalog(&areas).unwrap();
        assert!(bound.windurst_charge_capability().unwrap().is_some());
        assert!(bound
            .selected_windurst_charge_capability()
            .unwrap()
            .is_some());
        let empty = Graph::parse(b"FFXI_CONNECTIONS_V1\n").unwrap();
        assert!(empty.with_windurst_charge_catalog(&areas).is_err());
        for rows in [&ROWS[..1], &ROWS[1..]] {
            let partial = Graph::parse(text(rows).as_bytes()).unwrap();
            assert!(partial.windurst_charge_pair().is_err());
        }
        let changed = Graph::parse(text(&ROWS).replace("\t-438\t", "\t-437\t").as_bytes()).unwrap();
        assert!(changed.windurst_charge_pair().is_err());
        assert!(Graph::parse(text(&ROWS).as_bytes())
            .unwrap()
            .with_windurst_charge_catalog(&[area(EAST_SCENE, 116), area(OUTER_SCENE, 193)])
            .is_err());
    }
    #[test]
    fn owned_zone_lines_both_ways_select_the_orb_route_when_its_areas_are_held() {
        // The owned East Sarutabaruta <-> Outer Horutoto Ruins lines (not
        // the calibrated doorways).
        let lines = [
            ROWS[0].replace("\t-438\t", "\t-479\t"),
            ROWS[1].replace("\t599\t", "\t709\t"),
        ];
        let owned = Graph::parse(text(&[&lines[0], &lines[1]]).as_bytes()).unwrap();
        assert!(owned.windurst_charge_pair().unwrap());
        let one_way = Graph::parse(text(&[&lines[0]]).as_bytes()).unwrap();
        assert!(!one_way.windurst_charge_pair().unwrap());
        let areas = [
            area(EAST_SCENE, 116),
            area(OUTER_SCENE, 194),
            area(world_core::windurst_charge::WOODS_SCENE, 241),
        ];
        let chosen = owned
            .clone()
            .with_windurst_charge_if_available(&areas)
            .unwrap();
        assert!(chosen
            .selected_windurst_charge_capability()
            .unwrap()
            .is_some());
        // Without the Woods (a catalog still building it), or linked one way
        // only, the graph is unchanged and the stand-in arrival stays.
        let kept = owned
            .with_windurst_charge_if_available(&areas[..2])
            .unwrap();
        assert!(kept
            .selected_windurst_charge_capability()
            .unwrap()
            .is_none());
        let kept = one_way.with_windurst_charge_if_available(&areas).unwrap();
        assert!(kept
            .selected_windurst_charge_capability()
            .unwrap()
            .is_none());
        // A changed calibrated doorway is still refused.
        let changed = Graph::parse(text(&ROWS).replace("\t-438\t", "\t-437\t").as_bytes()).unwrap();
        assert!(changed.with_windurst_charge_if_available(&areas).is_err());
    }
    #[test]
    fn a_link_to_an_area_not_built_yet_does_not_stop_the_orb_route() {
        // A starter build keeps its links to pending areas (here Woods to an
        // unbuilt scene); the explicit opt-in refuses them, the automatic
        // path selects the route.
        let lines = [
            ROWS[0].replace("\t-438\t", "\t-479\t"),
            ROWS[1].replace("\t599\t", "\t709\t"),
            format!(
                "{:016x}\t0123456789abcdef\tX\t0\t1\t-1\t1\t-1\t1\t0\t0\t0\t0\t0",
                world_core::windurst_charge::WOODS_SCENE
            ),
        ];
        let graph = Graph::parse(text(&[&lines[0], &lines[1], &lines[2]]).as_bytes()).unwrap();
        let areas = [
            area(EAST_SCENE, 116),
            area(OUTER_SCENE, 194),
            area(world_core::windurst_charge::WOODS_SCENE, 241),
        ];
        assert!(graph.clone().with_windurst_charge_catalog(&areas).is_err());
        let chosen = graph.with_windurst_charge_if_available(&areas).unwrap();
        assert!(chosen
            .selected_windurst_charge_capability()
            .unwrap()
            .is_some());
    }
}
