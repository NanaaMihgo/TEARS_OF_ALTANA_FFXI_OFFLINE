//! Norg (zone 252) offline admission: a small authored resident population
//! and a typed stand-in passage from the already-admitted Kazham.
//!
//! Retail Norg is reached through Sea Serpent Grotto, which this engine does
//! not contain. The passage below is an authored offline stand-in: a pair of
//! walking exits between the end of Kazham's southern pier and the eastern
//! tunnel of Norg. Exit planes and arrival poses were chosen from
//! collision-supported samples of the two baked landscapes; they are not
//! decoded retail zone lines. Resident placements are authored as well; only
//! the actor identities, names and rows come from the owned NPC name table.
use glam::Vec3;

pub const AREA: u16 = crate::landscapes::NORG;
pub const SCENE: u64 = crate::landscapes::NORG_SCENE;
pub const ENTITY_SLOT: u32 = 6720 + AREA as u32;
/// FNV-1a fingerprint of the owned Norg entity-name table (ROM2/14/11.DAT).
pub const ENTITY_SOURCE: u64 = 0xc7bcb9e7ae84880b;
/// Kazham (zone 250) verified landscape; the stand-in passage's other end.
pub const KAZHAM_AREA: u16 = 250;
pub const KAZHAM_SCENE: u64 = 0x801b308e3376f92b;
/// Authored player entry on the main dock (collision-supported sample).
pub const SPAWN: Vec3 = Vec3::new(22.666666, 5.78222, 3.6681268);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Resident {
    pub id: u32,
    pub row: u32,
    pub name: &'static str,
    /// Authored dock placement; conversion re-grounds Y without moving X/Z.
    pub home: Vec3,
}
/// Owned identities from the Norg name table; placements are authored.
pub const RESIDENTS: [Resident; 4] = [
    Resident {
        id: 0x010fc003,
        row: 3,
        name: "Gilgamesh",
        home: Vec3::new(16.666666, 5.78222, -6.331873),
    },
    Resident {
        id: 0x010fc010,
        row: 16,
        name: "Jaucribaix",
        home: Vec3::new(16.666666, 5.78222, -2.3318732),
    },
    Resident {
        id: 0x010fc011,
        row: 17,
        name: "Comitiolus",
        home: Vec3::new(28.666666, 5.78222, -6.331873),
    },
    Resident {
        id: 0x010fc018,
        row: 24,
        name: "Muzaffar",
        home: Vec3::new(28.666666, 5.78222, 3.6681268),
    },
];

/// Norg is a town: interactable residents only, no hostile actors.
pub fn validate_population(area: &crate::area::Definition) -> Result<(), String> {
    let binding = area.binding();
    if binding.area_ordinal != AREA || binding.scene != SCENE {
        return Err("Norg population is bound to another area or landscape".into());
    }
    crate::landscapes::validate(area)?;
    if area.actors().len() != RESIDENTS.len() {
        return Err("Norg population must contain exactly its authored residents".into());
    }
    for r in RESIDENTS {
        let a = area.actor(r.id).ok_or("Norg resident is absent")?;
        let b = area.actor_binding(r.id);
        if a.source_row != r.row
            || a.name != r.name
            || a.role != crate::area::Role::Interactable
            || a.home.x != r.home.x
            || a.home.z != r.home.z
            || b.scene != SCENE
            || b.entity_slot != ENTITY_SLOT
            || b.entity_source != ENTITY_SOURCE
        {
            return Err(format!(
                "Norg resident {:#010x} has an unknown owned identity/source/role/placement",
                r.id
            ));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Z,
}
/// One directed authored exit in `FFXI_CONNECTIONS` terms.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Exit {
    pub axis: Axis,
    pub plane: f32,
    pub outward: f32,
    pub lateral: [f32; 2],
    pub height: [f32; 2],
    /// Destination arrival on collision-supported ground.
    pub arrival: Vec3,
    pub heading: f32,
    pub yaw: f32,
}
/// Offline stand-in for the retail Sea Serpent Grotto approach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Passage {
    ToNorg,
    ToKazham,
}
impl Passage {
    pub const ALL: [Self; 2] = [Self::ToNorg, Self::ToKazham];
    pub fn source_area(self) -> u16 {
        match self {
            Self::ToNorg => KAZHAM_AREA,
            Self::ToKazham => AREA,
        }
    }
    pub fn destination_area(self) -> u16 {
        self.reverse().source_area()
    }
    pub fn source_scene(self) -> u64 {
        match self {
            Self::ToNorg => KAZHAM_SCENE,
            Self::ToKazham => SCENE,
        }
    }
    pub fn destination_scene(self) -> u64 {
        self.reverse().source_scene()
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::ToNorg => Self::ToKazham,
            Self::ToKazham => Self::ToNorg,
        }
    }
    pub fn exit(self) -> Exit {
        match self {
            // End of Kazham's southern pier (floor y=2.5); walking +Z.
            // Arrival is in Norg's eastern tunnel (floor y≈7.1), facing -X.
            Self::ToNorg => Exit {
                axis: Axis::Z,
                plane: 28.,
                outward: 1.,
                lateral: [-6.5, -1.5],
                height: [1.5, 3.5],
                arrival: Vec3::new(108., 7.1, -12.),
                heading: -std::f32::consts::FRAC_PI_2,
                yaw: std::f32::consts::FRAC_PI_2,
            },
            // East end of Norg's tunnel (floor y=8.0); walking +X.
            // Arrival is back on the Kazham pier, facing the town (-Z).
            Self::ToKazham => Exit {
                axis: Axis::X,
                plane: 120.,
                outward: 1.,
                lateral: [-17., -7.],
                height: [7., 9.],
                arrival: Vec3::new(-4., 2.5, 22.),
                heading: std::f32::consts::PI,
                yaw: 0.,
            },
        }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this direction.
    pub fn row(self) -> String {
        self.exit()
            .row(self.source_scene(), self.destination_scene())
    }
    /// The arrival must not sit on the source side of the reverse exit, so an
    /// arriving player cannot be bounced straight back.
    pub fn arrival_clear_of_return(self) -> bool {
        self.exit().arrival_clear_of(self.reverse().exit())
    }
}
impl Exit {
    /// The same exit with the arrival's play-camera yaw set (re730: the
    /// camera starts behind the player, at the heading turned half a circle,
    /// so the forward key walks on along the heading). Presentation only.
    pub const fn camera_yaw(self, yaw: f32) -> Self {
        Self { yaw, ..self }
    }
    /// The exact `FFXI_CONNECTIONS_V1/V2` walking row for this exit.
    pub fn row(self, source: u64, destination: u64) -> String {
        let e = self;
        format!(
            "{:016x}\t{:016x}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            source,
            destination,
            match e.axis {
                Axis::X => "X",
                Axis::Z => "Z",
            },
            e.plane,
            e.outward,
            e.lateral[0],
            e.lateral[1],
            e.height[0],
            e.height[1],
            e.arrival.x,
            e.arrival.y,
            e.arrival.z,
            e.heading,
            e.yaw
        )
    }
    /// True when this exit's arrival lies more than a metre inside the source
    /// side of `back` (the reverse exit at the destination).
    pub fn arrival_clear_of(self, back: Exit) -> bool {
        let a = self.arrival;
        let coordinate = match back.axis {
            Axis::X => a.x,
            Axis::Z => a.z,
        };
        (coordinate - back.plane) * back.outward < -1.
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::area::{Actor, Binding, Definition, Role};

    fn population() -> Definition {
        let binding = Binding {
            scene: SCENE,
            area_ordinal: AREA,
            entity_slot: ENTITY_SLOT,
            entity_source: ENTITY_SOURCE,
            area_source: 1,
        };
        let actors = RESIDENTS
            .iter()
            .map(|r| Actor {
                id: r.id,
                source_row: r.row,
                name: r.name.into(),
                home: r.home,
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            })
            .collect();
        Definition::new_with_spawn(binding, actors, SPAWN).unwrap()
    }

    #[test]
    fn residents_are_owned_norg_identities_and_unique() {
        let mut ids = std::collections::BTreeSet::new();
        for r in RESIDENTS {
            assert_eq!(r.id >> 12, 0x010fc, "{} is not a Norg (0xfc) row", r.name);
            assert_eq!(r.id & 0xfff, r.row);
            assert!(ids.insert(r.id));
            assert!(r.home.is_finite());
        }
        assert!(RESIDENTS.iter().any(|r| r.name == "Gilgamesh"));
        validate_population(&population()).unwrap();
    }

    #[test]
    fn population_rejects_foreign_landscape_hostiles_or_moved_residents() {
        let good = population();
        let rebuild = |f: &dyn Fn(&mut Binding, &mut Vec<Actor>)| {
            let mut b = good.binding();
            let mut actors = good.actors().to_vec();
            f(&mut b, &mut actors);
            Definition::new_with_spawn(b, actors, SPAWN).unwrap()
        };
        assert!(validate_population(&rebuild(&|b, _| b.scene = KAZHAM_SCENE)).is_err());
        assert!(validate_population(&rebuild(&|_, a| a[0].role = Role::Hostile)).is_err());
        assert!(validate_population(&rebuild(&|_, a| a[1].home.x += 1.)).is_err());
        assert!(validate_population(&rebuild(&|_, a| {
            a.pop();
        }))
        .is_err());
        assert!(validate_population(&rebuild(&|b, _| b.entity_source ^= 1)).is_err());
    }

    #[test]
    fn passage_links_kazham_and_norg_in_both_directions() {
        assert_eq!(Passage::ALL.len(), 2);
        for p in Passage::ALL {
            assert_eq!(p.reverse().reverse(), p);
            assert_eq!(p.source_scene(), p.reverse().destination_scene());
            assert_ne!(p.source_scene(), p.destination_scene());
            assert!(p.arrival_clear_of_return(), "{p:?}");
            let e = p.exit();
            assert!(e.lateral[0] < e.lateral[1] && e.height[0] < e.height[1]);
            assert!(e.heading.abs() <= std::f32::consts::PI);
            assert!(e.arrival.is_finite());
            let fields = p.row().split('\t').map(str::to_owned).collect::<Vec<_>>();
            assert_eq!(fields.len(), 14);
            assert_eq!(fields[0], format!("{:016x}", p.source_scene()));
        }
        assert_eq!(Passage::ToNorg.source_area(), KAZHAM_AREA);
        assert_eq!(Passage::ToNorg.destination_area(), AREA);
        assert_eq!(
            KAZHAM_SCENE,
            crate::landscapes::VERIFIED
                .iter()
                .find(|d| d.area == KAZHAM_AREA)
                .unwrap()
                .scene
        );
        assert_eq!(
            KAZHAM_SCENE,
            crate::kazham::Route::ToJeuno.source_scene(),
            "the stand-in leaves from the already-admitted Kazham"
        );
    }
}
