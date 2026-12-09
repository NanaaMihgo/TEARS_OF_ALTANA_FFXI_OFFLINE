//! Explicit catalog opt-in: exactly these two calibrated doorway edges enable
//! the real experiment policy. There were no East↔Inner links in the193
//! checked historical private catalogs. No client zone-line volume is claimed.
use super::*;
use world_core::windurst_experiment::{Capability, EAST_SCENE, INNER_SCENE};

pub const ROWS: [&str; 2] = [
    "280b6c8f44184ac5\t54276002b3a228ab\tX\t381\t1\t98.5\t101.5\t12.5\t14\t402.5\t16\t180\t-1.5707964\t-1.5707964",
    "54276002b3a228ab\t280b6c8f44184ac5\tX\t401\t-1\t178.5\t181.5\t15.5\t16.5\t379\t13.25\t100\t1.5707964\t1.5707964",
];
fn expected() -> [Exit; 2] {
    let east = Boundary {
        source: EAST_SCENE,
        destination: INNER_SCENE,
        axis: Axis::X,
        plane: 381.,
        outward: 1.,
        lateral: [98.5, 101.5],
        height: [12.5, 14.],
        position: Vec3::new(402.5, 16., 180.),
        heading: -std::f32::consts::FRAC_PI_2,
        yaw: -std::f32::consts::FRAC_PI_2,
    };
    let inner = Boundary {
        source: INNER_SCENE,
        destination: EAST_SCENE,
        axis: Axis::X,
        plane: 401.,
        outward: -1.,
        lateral: [178.5, 181.5],
        height: [15.5, 16.5],
        position: Vec3::new(379., 13.25, 100.),
        heading: std::f32::consts::FRAC_PI_2,
        yaw: std::f32::consts::FRAC_PI_2,
    };
    [Exit::Authored(east), Exit::Authored(inner)]
}
impl Graph {
    pub(super) fn windurst_experiment_pair(&self) -> Result<bool, String> {
        let related = self
            .edges
            .iter()
            .filter(|e| {
                let b = e.boundary();
                (b.source == EAST_SCENE && b.destination == INNER_SCENE)
                    || (b.source == INNER_SCENE && b.destination == EAST_SCENE)
            })
            .collect::<Vec<_>>();
        // A catalog that holds neither calibrated doorway opts in by its
        // owned East Sarutabaruta <-> Inner Horutoto Ruins zone lines, when
        // it links the two areas both ways (the tower the experiment is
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
            return Ok(way(EAST_SCENE, INNER_SCENE) && way(INNER_SCENE, EAST_SCENE));
        }
        if related.len() != 2 || expected().iter().any(|e| !related.contains(&e)) {
            return Err("Horutoto experiment requires its exact complete bidirectional authored doorway pair".into());
        }
        Ok(true)
    }
    pub fn windurst_experiment_capability(&self) -> Result<Option<Capability>, String> {
        if !self.windurst_experiment_pair()? {
            return Ok(None);
        }
        // The owned zone lines opt in only with both areas' populations: a
        // smaller first build's graph can carry none (its airship services
        // wait for areas not built yet), and that is not an error. The
        // calibrated doorway pair stays a strict opt-in.
        let calibrated = self.edges.iter().any(|e| expected().contains(e));
        let holds = |scene| self.populations.iter().any(|a| a.binding().scene == scene);
        if !calibrated && !(holds(EAST_SCENE) && holds(INNER_SCENE)) {
            return Ok(None);
        }
        Capability::from_populations(&self.populations).map(Some)
    }
    /// A narrow trusted catalog binder for custom exploration catalogs. The
    /// complete campaign binder also performs this check. Partial opt-in is
    /// rejected; unrelated graphs retain their historical behavior.
    pub fn with_windurst_experiment_catalog(
        mut self,
        areas: &[world_core::area::Definition],
    ) -> Result<Self, String> {
        if areas.is_empty() || areas.len() > crate::journal::MAX_WORLDS {
            return Err("Horutoto catalog exceeds the bounded campaign extent".into());
        }
        self.validate_catalog(&areas.iter().map(|a| a.binding().scene).collect::<Vec<_>>())?;
        self.populations = areas.to_vec();
        self.windurst_experiment_capability()?;
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn text(rows: &[&str]) -> String {
        format!("FFXI_CONNECTIONS_V1\n{}\n", rows.join("\n"))
    }
    #[test]
    fn windurst_experiment_connection_opt_in_is_exact_complete_and_unrelated_edges_are_unchanged() {
        assert_eq!(
            Graph::default().windurst_experiment_capability().unwrap(),
            None
        );
        assert!(Graph::parse(text(&ROWS).as_bytes())
            .unwrap()
            .windurst_experiment_pair()
            .unwrap());
        // The exact pair alone cannot manufacture a population capability.
        assert!(Graph::parse(text(&ROWS).as_bytes())
            .unwrap()
            .windurst_experiment_capability()
            .is_err());
        for rows in [&ROWS[..1], &ROWS[1..]] {
            assert!(
                Graph::parse(text(rows).as_bytes()).is_err(),
                "one-sided opt-in"
            );
        }
        let changed = text(&ROWS).replace("\t381\t", "\t382\t");
        assert!(Graph::parse(changed.as_bytes()).is_err());
        let unrelated = "280b6c8f44184ac5\tb282724e22d97505\tZ\t-520.53\t-1\t-128\t-123\t3\t5\t121.62\t5\t-41.28\t0\t0";
        let ordinary = Graph::parse(text(&[unrelated]).as_bytes()).unwrap();
        assert!(!ordinary.windurst_experiment_pair().unwrap());
        let extra = Graph::parse(text(&[ROWS[0], ROWS[1], unrelated]).as_bytes()).unwrap();
        assert!(extra.windurst_experiment_pair().unwrap());
        assert_eq!(extra.edges()[2], ordinary.edges()[0]);
        // The owned zone lines between the two areas (neither calibrated
        // doorway) opt in when they link the areas both ways.
        let lines = [
            ROWS[0].replace("\t381\t", "\t390\t"),
            ROWS[1].replace("\t401\t", "\t410\t"),
        ];
        let owned = Graph::parse(text(&[&lines[0], &lines[1]]).as_bytes()).unwrap();
        assert!(owned.windurst_experiment_pair().unwrap());
        // Without the two areas' populations the owned lines select
        // nothing, and the host starts.
        assert_eq!(owned.windurst_experiment_capability().unwrap(), None);
        let one_way = Graph::parse(text(&[&lines[0]]).as_bytes()).unwrap();
        assert!(!one_way.windurst_experiment_pair().unwrap());
    }
}
