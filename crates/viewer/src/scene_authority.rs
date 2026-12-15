//! Shared production collision/area authority construction. No profile IO or UI.
use engine::mesh::MeshData;
use glam::Vec2;
use world_core::{authority::Authority, collision::CollisionWorld};

/// Explicit process/session opt-in. The same loader applies it again for
/// initial entry, Continue and destination authorities; it is not save data.
/// It also attaches the host's event runner for event-end placement when
/// the private event cache is available (`crate::event_placement`), and the
/// field doors when `FFXI_FIELD_DOORS` is supplied (`crate::field_doors`),
/// the zones' lifts when `FFXI_LIFTS` is (`crate::lifts`),
/// and (re754) the player's gameplay rates ([`session_rules`]), and (re775)
/// the owned Mog House entrances when `FFXI_MOG_HOUSES` is supplied.
pub fn configure_result_presentation(authority: Authority) -> Result<Authority, String> {
    let value = std::env::var_os("FFXI_STONE_REACTION_POLICY");
    configure_result_presentation_value(
        crate::mog_houses::configure(configure_roaming(crate::lifts::configure(
            crate::field_doors::configure(crate::event_placement::configure(authority)),
        )))
        .with_session_rules(session_rules()),
        value.as_deref(),
    )
}

/// re754: the gameplay rates every authority this process builds receives
/// (session configuration, never save data). The viewer sets them from
/// `settings.toml` when it loads or changes settings; verification runs never
/// load settings and keep the defaults.
static SESSION_RULES: std::sync::Mutex<world_core::session_rules::Rules> =
    std::sync::Mutex::new(world_core::session_rules::Rules::DEFAULT);
pub fn set_session_rules(rules: world_core::session_rules::Rules) {
    *SESSION_RULES.lock().unwrap_or_else(|e| e.into_inner()) = rules.validated();
}
pub fn session_rules() -> world_core::session_rules::Rules {
    *SESSION_RULES.lock().unwrap_or_else(|e| e.into_inner())
}
/// re749: whether this species' rig never walks (its Move is its idle);
/// re752: a LandSandBoat field spawn's rig by its pool model when the table
/// does not list its name.
fn stationary(id: u32, name: &str) -> bool {
    static ROWS: std::sync::OnceLock<Vec<asset_cache::monster_models::Row>> =
        std::sync::OnceLock::new();
    let rows = ROWS.get_or_init(|| asset_cache::monster_models::table().unwrap_or_default());
    asset_cache::monster_models::lookup_field(
        rows,
        name,
        asset_cache::monster_models::field_model(id),
    )
    .is_some_and(|r| r.export.stationary())
}

/// re749: `FFXI_FIELD_ROAM=1` (session configuration, never save data):
/// ready field monsters roam their leash; stationary rigs stay put. Those
/// rigs also hold their ground when engaged, roaming or not.
pub fn configure_roaming(authority: Authority) -> Authority {
    let still: Vec<u32> = authority
        .state()
        .area
        .as_ref()
        .map(|a| {
            a.actors()
                .iter()
                .filter(|actor| stationary(actor.id, &actor.name))
                .map(|actor| actor.id)
                .collect()
        })
        .unwrap_or_default();
    let authority = authority.with_rooted(still.iter().copied());
    if std::env::var_os("FFXI_FIELD_ROAM").is_none_or(|v| v != "1") {
        return authority;
    }
    authority.with_roaming(still)
}
fn result_policy(
    value: Option<&std::ffi::OsStr>,
) -> Result<world_core::battle::ResultPresentationPolicy, String> {
    use world_core::battle::ResultPresentationPolicy;
    match value {
        None => Ok(ResultPresentationPolicy::Unknown),
        Some(value) if value == "unknown" => Ok(ResultPresentationPolicy::Unknown),
        Some(value) if value == "quarter" => Ok(ResultPresentationPolicy::StoneQuarterStrength),
        Some(_) => Err(
            "FFXI_STONE_REACTION_POLICY must be quarter or unknown (unset defaults to unknown)"
                .into(),
        ),
    }
}
fn configure_result_presentation_value(
    authority: Authority,
    value: Option<&std::ffi::OsStr>,
) -> Result<Authority, String> {
    let policy = result_policy(value)?;
    if policy == world_core::battle::ResultPresentationPolicy::StoneQuarterStrength {
        log::info!("Explicit authored Stone quarter-strength presentation enabled; stationary supported creatures only; gameplay unchanged");
    }
    Ok(authority.with_result_presentation_policy(policy))
}

pub fn build_area_authority(
    mesh: &MeshData,
    scene: u64,
    area: std::sync::Arc<world_core::area::Definition>,
    objective: Option<std::sync::Arc<world_core::area_objective::Definition>>,
) -> Result<Authority, String> {
    let (collision, center) = world(mesh)?;
    let authority = match objective {
        Some(objective) => {
            Authority::new_area_with_objective(collision, center, scene, area, objective)?
                .with_qubia_challenge_content(true)
        }
        None => {
            Authority::new_area(collision, center, scene, area)?.with_qubia_challenge_content(true)
        }
    }?;
    let authority = configure_result_presentation(authority)?;
    if scene == world_core::nation_mission::rank_seven::HORLAIS {
        authority
            .with_clouds_content(true)?
            .with_control_content(true)?
            .with_royal_content(true)?
            .with_stars_content(true)?
            .with_steal_content(true)?
            .with_special_content(true)?
            .with_item_use_content(true)?
            .with_rank_seven_content(true)?
            .with_horlais_challenge_content(true)
            .and_then(|authority| authority.with_castle_zvahl_challenge_content(true))
    } else {
        authority
            .with_horlais_challenge_content(true)
            .and_then(|authority| authority.with_castle_zvahl_challenge_content(true))
    }
}

pub fn world(mesh: &MeshData) -> Result<(CollisionWorld, Vec2), String> {
    let collision = CollisionWorld::new(
        mesh.indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|i| mesh.vertices[i as usize].position)),
    );
    let bounds = mesh.bounds().ok_or("zone has no bounds")?;
    let center = bounds.center();
    Ok((collision, Vec2::new(center[0], center[2])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;
    use world_core::battle::ResultPresentationPolicy;

    #[test]
    fn authored_stone_result_policy_launch_configuration_is_explicit_default_off_and_strict() {
        assert_eq!(
            result_policy(None).unwrap(),
            ResultPresentationPolicy::Unknown
        );
        assert_eq!(
            result_policy(Some(OsStr::new("unknown"))).unwrap(),
            ResultPresentationPolicy::Unknown
        );
        assert_eq!(
            result_policy(Some(OsStr::new("quarter"))).unwrap(),
            ResultPresentationPolicy::StoneQuarterStrength
        );
        for wrong in ["", "1", "true", "Quarter", "quarter ", "full", "native"] {
            assert!(result_policy(Some(OsStr::new(wrong)))
                .unwrap_err()
                .contains("FFXI_STONE_REACTION_POLICY"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            assert!(result_policy(Some(OsStr::from_bytes(&[255]))).is_err());
        }
        let fresh = || {
            Authority::new(
                CollisionWorld::new([
                    [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                    [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
                ]),
                Vec2::ZERO,
            )
            .unwrap()
        };
        let ordinary = configure_result_presentation_value(fresh(), None).unwrap();
        let enabled =
            configure_result_presentation_value(fresh(), Some(OsStr::new("quarter"))).unwrap();
        assert_eq!(ordinary.checkpoint(), enabled.checkpoint());
        assert_eq!(
            ordinary.state().result_presentation_policy,
            ResultPresentationPolicy::Unknown
        );
        assert_eq!(
            enabled.state().result_presentation_policy,
            ResultPresentationPolicy::StoneQuarterStrength
        );
        let mut destination =
            configure_result_presentation_value(fresh(), Some(OsStr::new("quarter"))).unwrap();
        destination.restore(enabled.checkpoint()).unwrap();
        assert_eq!(
            destination.state().result_presentation_policy,
            ResultPresentationPolicy::StoneQuarterStrength,
            "fresh destination/Continue host re-adopts process config, not a save field"
        );
        let disabled =
            configure_result_presentation_value(enabled, Some(OsStr::new("unknown"))).unwrap();
        assert_eq!(
            disabled.state().result_presentation_policy,
            ResultPresentationPolicy::Unknown
        );
    }
}
