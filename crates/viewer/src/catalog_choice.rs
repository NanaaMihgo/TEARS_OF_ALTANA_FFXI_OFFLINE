//! Shared explicit cached-world choice; no UI or profile IO.
#[derive(Clone, Debug)]
pub struct Choice {
    pub name: String,
    pub path: String,
    pub area: Option<crate::area_scene::Paths>,
}
impl Choice {
    pub fn area_paths(&self) -> Option<crate::area_scene::Paths> {
        self.area.clone().map(|mut paths| {
            paths.bundle = self.path.clone();
            paths
        })
    }
}
