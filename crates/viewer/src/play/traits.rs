//! The Job Traits page: the traits that count now, from the main and the
//! support job. The list and the figures are the rules' own
//! (`world_core::trait_book`); a trait is passive, so there is nothing to do
//! here but read.
use super::*;

impl PlayState {
    /// Each trait's name and tier, a tab, the job and level that gives it, a
    /// new line and what it does (`ui::game::Modal::Skills`).
    pub(super) fn trait_rows(&self) -> Vec<String> {
        let mut rows: Vec<String> = self
            .trait_lines()
            .into_iter()
            .map(|t| format!("{}\t{}\n{}", t.name, t.from, t.effect))
            .collect();
        if self.career.main() == Some(world_core::jobs::Job::Ranger) {
            let near = self
                .ranger_scan_targets()
                .into_iter()
                .take(6)
                .filter_map(|(id, distance)| {
                    self.npcs
                        .iter()
                        .find(|npc| npc.id == id)
                        .map(|npc| format!("{} {distance}m", npc.name))
                })
                .collect::<Vec<_>>()
                .join(", ");
            rows.push(format!(
                "Wide Scan\tRNG 1\nFinds monsters within {}m{}",
                world_core::ranger::wide_scan_radius(self.career),
                if near.is_empty() {
                    ".".into()
                } else {
                    format!(": {near}.")
                }
            ));
        }
        rows
    }
    pub(super) fn trait_summary(&self) -> String {
        "No job traits yet. They come by themselves as your main and support job gain levels."
            .into()
    }
}
