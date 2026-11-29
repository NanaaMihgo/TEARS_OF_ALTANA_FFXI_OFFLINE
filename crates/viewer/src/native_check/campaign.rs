//! Sustained earned progression after the ordinary introduction and shop route.
//! All walking, targeting, attacks, rest and storage use normal viewer input.
use super::*;
impl Check {
    pub(super) fn advance_campaign(
        &mut self,
        app: &mut App,
        route: &mut AreaRoute,
    ) -> Result<(), String> {
        let Mode::Play {
            state,
            save,
            session,
            ..
        } = app.mode.as_ref().ok_or("Missing campaign world")?
        else {
            return Err("Missing campaign play mode".into());
        };
        if state.storage_pending() || session.pending() {
            return Ok(());
        }
        let snapshot = state.snapshot(save.zone);
        let job = snapshot.career.main().ok_or("Missing campaign job")?;
        let progress = snapshot
            .career
            .progress(job, world_core::job_content::rules_for(snapshot.career)?)?;
        if snapshot.health.hp == 0 {
            return Err(format!(
                "Earned progression defeated at level{} after {} wins",
                progress.level, snapshot.progression.wins
            ));
        }
        if matches!(route.stage, 121 | 126)
            && route
                .camp_started
                .is_some_and(|t| t.elapsed() > Duration::from_secs(45))
        {
            return Err(format!(
                "Camp approach stalled at {:?}, target {:?}, stage {}",
                snapshot.position, route.camp_target, route.stage
            ));
        }
        match route.stage {
            120 => {
                if progress.level >= 5 {
                    app.press_key(Some(KeyCode::KeyP), false, None);
                    route.saved = Some(Self::entry_snapshot(app)?);
                    app.press_key(Some(KeyCode::F5), false, None);
                    route.stage = 124;
                    return Ok(());
                }
                let caps = world_core::resources::caps(snapshot.career);
                if snapshot.health.hp < caps.hp || snapshot.magic.mana < caps.mp {
                    if snapshot.health.resting.is_none() {
                        app.press_key(Some(KeyCode::KeyH), false, None);
                    }
                    return Ok(());
                }
                if snapshot.health.resting.is_some() {
                    app.press_key(Some(KeyCode::KeyH), false, None);
                    return Ok(());
                }
                let area = state.area.as_ref().ok_or("Missing campaign population")?;
                let catalog = world_core::enemies::builtin()?;
                let mut candidates = area
                    .actors()
                    .iter()
                    .filter(|a| {
                        a.role == world_core::area::Role::Hostile
                            && state.area_combat.available(a.id)
                    })
                    .map(|a| catalog.actor(a.id).map(|d| (a.id, d.level)))
                    .collect::<Result<Vec<_>, _>>()?;
                candidates.retain(|(_, level)| *level <= progress.level + 1);
                let Some(best) = candidates.iter().map(|(_, level)| *level).max() else {
                    return Ok(());
                };
                candidates.retain(|(_, level)| *level == best);
                let id = candidates[route.index % candidates.len()].0;
                route.camp_target = Some(id);
                route.saved = Some(snapshot.clone());
                self.note(format!(
                    "camp_next=actor{id:08x} enemy_level={best} player_level={} xp={} hp={}",
                    progress.level, progress.total_xp, snapshot.health.hp
                ));
                route.camp_started = Some(Instant::now());
                route.stage = 126;
            }
            126 => {
                // Authored clear approach east of the camp: a straight line from
                // the resting spot can run through a respawned enemy's body.
                let moving = state.moving;
                if Self::walk(app, Vec3::new(-130., 58.86645, 231.), 0.2)? && !moving {
                    route.camp_started = Some(Instant::now());
                    route.stage = 121;
                }
            }
            121 => {
                let id = route.camp_target.ok_or("Missing camp target")?;
                let position = Self::npc(app, id)?;
                let moving = state.moving;
                if Self::walk(app, position, 1.6)? && !moving {
                    Self::area_target(app, id)?;
                    app.press_key(Some(KeyCode::KeyC), false, None);
                    let family = match id {
                        0x01064015 | 0x01064016 => Some((1, "camp-ding-bat.png")),
                        0x0106403c | 0x0106403d => Some((2, "camp-forest-hare.png")),
                        _ => None,
                    };
                    if let Some((bit, capture)) = family {
                        if route.camp_families & bit == 0 {
                            route.camp_families |= bit;
                            self.capture = Some(capture);
                        }
                    }
                    route.stage = 122;
                }
            }
            122 => {
                let id = route.camp_target.ok_or("Missing camp target")?;
                let round = snapshot.practice.ok_or("Camp encounter did not engage")?;
                if round.opponent != world_core::practice::Opponent::Area(id) {
                    return Err("Camp engaged the wrong enemy".into());
                }
                match round.outcome {
                    Outcome::Active => (),
                    Outcome::Won => {
                        let before = route
                            .saved
                            .clone()
                            .ok_or("Missing pre-fight campaign record")?;
                        let prior = before
                            .career
                            .progress(job, world_core::job_content::rules_for(before.career)?)?;
                        if snapshot.progression.wins != before.progression.wins + 1
                            || progress.total_xp <= prior.total_xp
                        {
                            return Err(
                                "Camp victory failed to award exactly one earned win and EXP"
                                    .into(),
                            );
                        }
                        self.note(format!(
                            "camp_victory=actor{id:08x} level={} xp={} wins={} hp={}",
                            progress.level,
                            progress.total_xp,
                            snapshot.progression.wins,
                            snapshot.health.hp
                        ));
                        if progress.level > prior.level {
                            self.capture = Some(match progress.level {
                                2 => "camp-level2.png",
                                3 => "camp-level3.png",
                                4 => "camp-level4.png",
                                _ => "camp-level5.png",
                            });
                        }
                        if state.auto_attack.is_some() {
                            app.press_key(Some(KeyCode::KeyC), false, None);
                        }
                        app.press_key(Some(KeyCode::Backspace), false, None);
                        route.index += 1;
                        route.stage = 120;
                    }
                    _ => return Err("Camp encounter did not end in a victory".into()),
                }
            }
            124 => {
                if state.saved_record(save)? != route.saved.clone().unwrap() {
                    return Err("Level5 save changed progress".into());
                }
                self.retain_area_journal(state, "camp-level5.journal")?;
                app.focused = false;
                app.sync_host();
                self.reconnect_entry(app)?;
                app.focused = true;
                app.sync_host();
                app.press_key(Some(KeyCode::F9), false, None);
                app.focused = false;
                app.sync_host();
                route.stage = 125;
            }
            125 if session.playing => {
                if snapshot != route.saved.clone().unwrap() {
                    return Err("Level5 Continue changed earned progress".into());
                }
                self.unchanged_area_journal(state, "camp-level5.journal")?;
                self.capture = Some("camp-level5-continued.png");
                self.note(format!("campaign_level5=earned {}EXP and {} victories; normal walking/targeting/auto-attack/rest; exact fresh-worker Continue; no grants or fixture poses", progress.total_xp, snapshot.progression.wins));
                self.done = true;
            }
            _ => (),
        }
        Ok(())
    }
}
