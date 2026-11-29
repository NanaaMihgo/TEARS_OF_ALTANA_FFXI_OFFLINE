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
        if related.is_empty() {
            return Ok(false);
        }
        if related.len() != 2 || expected().iter().any(|e| !related.contains(&e)) {
            return Err("Windurst orb capability requires its exact authored doorway pair".into());
        }
        Ok(true)
    }
    pub(crate) fn selected_windurst_charge_capability(&self) -> Result<Option<Capability>, String> {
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
        mut self,
        areas: &[world_core::area::Definition],
    ) -> Result<Self, String> {
        if areas.is_empty() || areas.len() > crate::journal::MAX_WORLDS {
            return Err("Windurst orb catalog exceeds bounded extent".into());
        }
        self.validate_catalog(&areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>())?;
        self.populations = areas.to_vec();
        if self.windurst_charge_capability()?.is_none() {
            return Err(
                "Explicit Windurst orb selection requires its authored doorway pair".into(),
            );
        }
        self.windurst_charge_selected = true;
        Ok(self)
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
}
