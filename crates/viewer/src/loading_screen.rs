//! re896: what the title's busy screen shows while Continue (or a new
//! character's first area) enters the world: the destination and the
//! load's stage, for both interface styles' loading screens
//! (`ui::title::TitleHud::set_loading`). Zone changes fill
//! `ui::game::Modal::AreaLoading` in `App::travel_modal`.
use super::*;

/// The stages of entering the world from the title: reading the area,
/// preparing it, choosing the character, entering.
pub(crate) const FRONT_STAGES: u8 = 4;

impl App {
    /// The destination and stage of stages (`None`s when the front end is
    /// not entering the world).
    pub(crate) fn front_loading(
        &self,
        pending: Option<&str>,
    ) -> (Option<String>, Option<(u8, u8)>) {
        let Some(front) = &self.front else {
            return (None, None);
        };
        let busy = matches!(front.phase, frontend::Phase::Busy(_));
        if !busy && pending.is_none() {
            return (None, None);
        }
        let continuing = |name: &str| {
            front
                .entries()
                .iter()
                .find(|e| e.row.name == name && e.journey)
                .map(|e| e.row.area.clone())
        };
        let menu_area = || {
            self.worlds
                .as_ref()
                .and_then(|m| m.choices.get(m.current))
                .map(|c| c.name.clone())
        };
        let launch = self
            .front_job
            .as_ref()
            .map(|(_, launch)| launch)
            .or(self.front_launch.as_ref());
        let area = match launch {
            Some(FrontLaunch::Continue { name, .. }) => {
                continuing(name).or_else(|| self.front_job.as_ref().and_then(|_| menu_area()))
            }
            Some(FrontLaunch::New | FrontLaunch::CreateIn(_)) => None,
            None => matches!(
                &self.front_auto,
                Some(FrontAuto::Select { .. }) | Some(FrontAuto::Submit { .. })
            )
            .then(menu_area)
            .flatten(),
        };
        let step = if let Some((job, launch)) = &self.front_job {
            matches!(launch, FrontLaunch::Continue { .. }).then(|| 1 + job.stage().min(1))
        } else if matches!(self.front_launch, Some(FrontLaunch::Continue { .. })) {
            Some(1)
        } else if let Some(label) = pending.filter(|l| !l.starts_with("Creating")) {
            // The world is up: choosing the character, then entering.
            Some(if label.starts_with("Selecting") { 3 } else { 4 })
        } else if matches!(&self.front_auto, Some(FrontAuto::Select { .. })) {
            Some(3)
        } else {
            None
        };
        (area, step.map(|s| (s, FRONT_STAGES)))
    }
}
