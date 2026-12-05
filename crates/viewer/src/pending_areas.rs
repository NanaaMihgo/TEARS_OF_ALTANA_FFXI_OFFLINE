//! The areas a smaller first build has not built yet (`world.pending`, beside
//! the area catalog; `scripts/build-game.py --set starter` writes it).
//!
//! A pending area is part of the game: the rules of a pack whose requirement
//! falls in a pending area count it as present, so a new character's rules and
//! saves mean the same as in the full build. A requirement that is neither
//! built nor pending is still refused. Travel to a pending area is refused
//! with a message until the full build is finished and the game restarted.
//! Without the file nothing is pending and the catalog reads as before.
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;

pub const FILE_NAME: &str = "world.pending";
pub const HEADER: &str = "FFXI_AREAS_PENDING_V1";
const MAX_BYTES: u64 = 64 * 1024;

/// One area not built yet: its catalog name and its verified landscape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Area {
    pub name: String,
    pub ordinal: u16,
    pub scene: u64,
}

/// The pending areas by area ordinal, and the notes the catalog's checks
/// made for the requirements they counted as present because of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pending {
    areas: BTreeMap<u16, Area>,
    notes: Vec<String>,
}

impl Pending {
    /// `world.pending` in `root`; an absent file is nothing pending.
    pub fn read(root: &Path) -> Result<Self, String> {
        let path = root.join(FILE_NAME);
        let file = match std::fs::File::open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(format!("Read pending areas {}: {e}", path.display())),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Read pending areas: {e}"))?;
        Self::parse(&bytes)
    }

    /// The strict `FFXI_AREAS_PENDING_V1` text: the header, then one
    /// `name<TAB>area ordinal` row per area. Blank lines and `#` comments are
    /// skipped; anything else is refused.
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() as u64 > MAX_BYTES {
            return Err("Pending areas exceed 64 KiB".into());
        }
        let text = std::str::from_utf8(bytes).map_err(|_| "Pending areas must be UTF-8")?;
        let mut lines = text.lines();
        if lines.next() != Some(HEADER) {
            return Err(format!("Pending areas need the {HEADER} header"));
        }
        let mut areas = BTreeMap::new();
        let mut names = std::collections::BTreeSet::new();
        for (index, line) in lines.enumerate() {
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let row = index + 2;
            let [name, ordinal] = line.split('\t').collect::<Vec<_>>()[..] else {
                return Err(format!(
                    "Pending areas row {row} needs a name and an area ordinal"
                ));
            };
            if name.trim().is_empty() || name.len() > 32 || name.chars().any(char::is_control) {
                return Err(format!("Pending areas row {row}: bad area name"));
            }
            let ordinal: u16 = ordinal
                .parse()
                .ok()
                .filter(|o: &u16| o.to_string() == ordinal)
                .ok_or_else(|| format!("Pending areas row {row}: bad area ordinal"))?;
            let scene = world_core::landscapes::VERIFIED
                .iter()
                .find(|l| l.area == ordinal)
                .ok_or_else(|| {
                    format!("Pending areas row {row}: area {ordinal} has no verified landscape")
                })?
                .scene;
            if !names.insert(name.to_owned()) || areas.contains_key(&ordinal) {
                return Err(format!("Pending areas row {row}: {name} is named twice"));
            }
            areas.insert(
                ordinal,
                Area {
                    name: name.to_owned(),
                    ordinal,
                    scene,
                },
            );
        }
        Ok(Self {
            areas,
            notes: Vec::new(),
        })
    }

    /// Refuses a pending area the catalog also holds, by name, ordinal or scene.
    pub fn disjoint_from(&self, catalog: &[(String, u16, u64)]) -> Result<(), String> {
        for (name, ordinal, scene) in catalog {
            if let Some(area) = self
                .areas
                .values()
                .find(|a| a.name == *name || a.ordinal == *ordinal || a.scene == *scene)
            {
                return Err(format!(
                    "{} is both in the area catalog and pending; preserve saves",
                    area.name
                ));
            }
        }
        Ok(())
    }

    pub fn is_empty(&self) -> bool {
        self.areas.is_empty()
    }
    pub fn len(&self) -> usize {
        self.areas.len()
    }
    pub fn areas(&self) -> impl Iterator<Item = &Area> {
        self.areas.values()
    }
    pub fn ordinal(&self, ordinal: u16) -> Option<&Area> {
        self.areas.get(&ordinal)
    }
    pub fn scene(&self, scene: u64) -> Option<&Area> {
        self.areas.values().find(|a| a.scene == scene)
    }
    /// What the checks counted as present because it is pending, one note per
    /// requirement (the package checks print each as a `PENDING` line).
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// A requirement on the areas `required` (area ordinals) that the
    /// catalog's `built` areas carry or that are pending. When none of them is
    /// pending, `check` decides, as without pending areas. When some are, each
    /// must be built or pending (one neither is refused), `check` is not run
    /// (its areas are not all here) and the requirement counts as met:
    /// `present`, the value a full build gives. `what` names it in the note.
    pub fn require<T>(
        &mut self,
        what: &str,
        required: &[u16],
        built: &[u16],
        present: T,
        check: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let pending = required
            .iter()
            .filter(|o| self.areas.contains_key(o))
            .collect::<std::collections::BTreeSet<_>>();
        if pending.is_empty() {
            return check();
        }
        if let Some(missing) = required
            .iter()
            .find(|o| !built.contains(o) && !self.areas.contains_key(o))
        {
            return Err(format!(
                "{what} needs area {missing}, which is neither in the catalog nor pending; preserve saves"
            ));
        }
        self.notes.push(format!(
            "{what}: {} of its {} areas not built yet",
            pending.len(),
            required
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len()
        ));
        Ok(present)
    }

    /// A requirement whose areas the rules do not name (an acquisition any
    /// shop may hold, a chain of areas checked as a whole). Without pending
    /// areas `check` decides. With them `check` still runs and decides when it
    /// gives `present`, the full build's value; when it fails or gives another
    /// value it cannot tell a pending area from a missing one, so the
    /// requirement counts as met and is noted: the full build checks it.
    pub fn tolerate<T: PartialEq>(
        &mut self,
        what: &str,
        present: T,
        check: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        if self.is_empty() {
            return check();
        }
        match check() {
            Ok(value) if value == present => Ok(value),
            _ => {
                self.notes.push(format!(
                    "{what}: checked once every area is built ({} areas not built yet)",
                    self.len()
                ));
                Ok(present)
            }
        }
    }

    /// [`Self::require`] for an acquisition: the areas are those of the
    /// supplying actors (an owned entity id names its zone in bits 12..24).
    pub fn require_suppliers<T>(
        &mut self,
        what: &str,
        suppliers: &[u32],
        built: &[u16],
        present: T,
        check: impl FnOnce() -> Result<T, String>,
    ) -> Result<T, String> {
        let required = suppliers
            .iter()
            .map(|actor| actor_area(*actor))
            .collect::<Vec<_>>();
        self.require(what, &required, built, present, check)
    }

    /// The message travel to (or Continue into) a pending area shows.
    pub fn travel_message(area: &Area) -> String {
        format!(
            "{} is still being built. It will open after the build finishes and you restart the game.",
            area.name
        )
    }
}

/// The zone an owned entity id names (`0x01ZZZnnn`).
pub fn actor_area(actor: u32) -> u16 {
    ((actor >> 12) & 0xfff) as u16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_actor_names_its_zone() {
        assert_eq!(actor_area(17719424), 230);
        assert_eq!(actor_area(0x010f900c), 249);
    }

    fn landscape(i: usize) -> (u16, u64) {
        let l = world_core::landscapes::VERIFIED[i];
        (l.area, l.scene)
    }

    #[test]
    fn absent_file_is_nothing_pending() {
        let root = std::env::temp_dir().join(format!("ffxi-pending-none-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let pending = Pending::read(&root).unwrap();
        std::fs::remove_dir(&root).unwrap();
        assert!(pending.is_empty());
        assert_eq!(pending, Pending::default());
    }

    #[test]
    fn rows_map_ordinals_to_verified_scenes() {
        let (a, sa) = landscape(0);
        let (b, sb) = landscape(1);
        let text = format!("{HEADER}\n# comment\n\nFirst\t{a}\nSecond\t{b}\n");
        let p = Pending::parse(text.as_bytes()).unwrap();
        assert_eq!(p.len(), 2);
        assert_eq!(p.ordinal(a).unwrap().name, "First");
        assert_eq!(p.scene(sb).unwrap().name, "Second");
        assert_eq!(p.scene(sa).unwrap().ordinal, a);
        assert!(Pending::parse(HEADER.as_bytes()).unwrap().is_empty());
    }

    #[test]
    fn parser_refuses_what_it_does_not_understand() {
        let (a, _) = landscape(0);
        for text in [
            String::new(),
            format!("FFXI_AREAS_PENDING_V2\nFirst\t{a}\n"),
            format!("{HEADER}\nFirst {a}\n"),
            format!("{HEADER}\nFirst\t{a}\textra\n"),
            format!("{HEADER}\nFirst\t+{a}\n"),
            format!("{HEADER}\nFirst\t0{a}\n"),
            format!("{HEADER}\n\t{a}\n"),
            format!("{HEADER}\nFirst\t65535\n"),
            format!("{HEADER}\nFirst\tx\n"),
            format!("{HEADER}\nFirst\t{a}\nFirst\t{}\n", landscape(1).0),
            format!("{HEADER}\nFirst\t{a}\nOther\t{a}\n"),
        ] {
            assert!(Pending::parse(text.as_bytes()).is_err(), "{text:?}");
        }
        assert!(Pending::parse(&[0xff]).is_err());
    }

    #[test]
    fn a_row_both_pending_and_in_the_catalog_is_refused() {
        let (a, sa) = landscape(0);
        let (b, sb) = landscape(1);
        let p = Pending::parse(format!("{HEADER}\nFirst\t{a}\n").as_bytes()).unwrap();
        assert!(p.disjoint_from(&[("Second".into(), b, sb)]).is_ok());
        assert!(p.disjoint_from(&[("First".into(), b, sb)]).is_err());
        assert!(p.disjoint_from(&[("Other".into(), a, sb)]).is_err());
        assert!(p.disjoint_from(&[("Other".into(), b, sa)]).is_err());
    }

    #[test]
    fn a_pending_requirement_counts_as_present_and_a_missing_one_is_refused() {
        let (a, _) = landscape(0);
        let (b, _) = landscape(1);
        let (c, _) = landscape(2);
        let mut p = Pending::parse(format!("{HEADER}\nFirst\t{a}\n").as_bytes()).unwrap();
        // Pending counts as present: the check (which would fail) is not run.
        assert_eq!(
            p.require("Pack", &[a, b], &[b], true, || Err("missing".into())),
            Ok(true)
        );
        assert_eq!(p.notes(), ["Pack: 1 of its 2 areas not built yet"]);
        // Neither built nor pending: refused.
        assert!(p.require("Pack", &[a, c], &[b], true, || Ok(true)).is_err());
        // Nothing pending among the requirements: the check decides.
        assert_eq!(
            p.require("Pack", &[b, c], &[b], true, || Ok(false)),
            Ok(false)
        );
        assert!(p
            .require("Pack", &[b, c], &[b], true, || Err::<bool, _>("x".into()))
            .is_err());
        assert_eq!(p.notes().len(), 1);
        // Empty pending: unchanged behaviour.
        let mut none = Pending::default();
        assert_eq!(
            none.require("Pack", &[a], &[], true, || Ok(false)),
            Ok(false)
        );
        assert!(none.notes().is_empty());
    }

    #[test]
    fn a_requirement_without_named_areas_is_tolerated_only_with_pending_areas() {
        let (a, _) = landscape(0);
        // Empty pending: unchanged behaviour, a failure is refused.
        let mut none = Pending::default();
        assert_eq!(none.tolerate("Pack", true, || Ok(false)), Ok(false));
        assert!(none.tolerate("Pack", (), || Err("missing".into())).is_err());
        assert!(none.notes().is_empty());
        // Pending: a passing check decides; a failing one counts as present
        // and is noted.
        let mut p = Pending::parse(format!("{HEADER}\nFirst\t{a}\n").as_bytes()).unwrap();
        assert_eq!(p.tolerate("Pack", true, || Ok(true)), Ok(true));
        assert!(p.notes().is_empty());
        assert_eq!(p.tolerate("Pack", true, || Ok(false)), Ok(true));
        assert_eq!(p.tolerate("Pack", (), || Err("missing".into())), Ok(()));
        assert_eq!(p.notes().len(), 2);
        assert!(p.notes()[0].starts_with("Pack: checked once every area is built"));
    }

    #[test]
    fn travel_message_names_the_area() {
        let (a, _) = landscape(0);
        let p = Pending::parse(format!("{HEADER}\nValley\t{a}\n").as_bytes()).unwrap();
        assert_eq!(
            Pending::travel_message(p.ordinal(a).unwrap()),
            "Valley is still being built. It will open after the build finishes and you restart the game."
        );
    }
}
