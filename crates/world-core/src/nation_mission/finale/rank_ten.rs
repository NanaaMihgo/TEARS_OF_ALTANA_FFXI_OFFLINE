//! Pack 2 content gate. Rank-ten progress rules stay unavailable until the
//! source-bound story areas and required authored encounter actors are loaded.
use crate::area::{Definition, Role};

pub const PACK_MARKER: &str = "RANK_TEN_PACK_V1\nsource-bound Breaking Barriers and Heir world, live encounters, persistent Trion ally, and return routes\n";
pub const BATALLIA: u64 = 0xa091a9722cc49366;

pub fn available_in(areas: &[Definition]) -> Result<bool, String> {
    use super::{
        BIRDS, CIRCLE, COMMANDERS, FIRST_ORCS, GARUDA_TRIGGER, ISLAND_TRIGGER, TITAN_TRIGGER, TRION,
    };
    let required = [174, 113, 128, 112, 195, 105, 204, 206, 190, 231, 233];
    let temples = areas
        .iter()
        .filter(|a| a.binding().area_ordinal == 159)
        .collect::<Vec<_>>();
    let Some(temple) = temples.first() else {
        return Ok(false);
    };
    if temples.len() != 1 || temple.binding().scene != super::lightbringer::TEMPLE {
        return Err("Rank-ten predecessor Temple identity differs".into());
    }
    for ordinal in required {
        let Some(expected) = crate::landscapes::VERIFIED
            .iter()
            .find(|landscape| landscape.area == ordinal)
            .map(|landscape| landscape.scene)
        else {
            return Err(format!(
                "No verified rank-ten landscape binding for area {ordinal}"
            ));
        };
        let matches = areas
            .iter()
            .filter(|area| area.binding().area_ordinal == ordinal)
            .collect::<Vec<_>>();
        if matches.is_empty() {
            return Ok(false);
        }
        if matches.len() != 1 || matches[0].binding().scene != expected {
            return Err(format!(
                "Rank-ten area {ordinal} is duplicate or source-mismatched"
            ));
        }
    }
    let mut actors = vec![
        (128, TITAN_TRIGGER, Role::Interactable),
        (112, GARUDA_TRIGGER, Role::Interactable),
        (105, ISLAND_TRIGGER, Role::Interactable),
        (206, CIRCLE, Role::Interactable),
        (206, TRION, Role::Interactable),
        (
            190,
            crate::nation_mission::royal::STONE_DOOR,
            Role::Interactable,
        ),
    ];
    actors.extend(BIRDS.map(|id| (105, id, Role::Hostile)));
    actors.extend(FIRST_ORCS.map(|id| (206, id, Role::Hostile)));
    actors.extend(COMMANDERS.map(|id| (206, id, Role::Hostile)));
    for (ordinal, id, role) in actors {
        let Some(area) = areas
            .iter()
            .find(|area| area.binding().area_ordinal == ordinal)
        else {
            return Ok(false);
        };
        if area.actor(id).is_none_or(|actor| actor.role != role) {
            return Err(format!(
                "Rank-ten actor {id:#010x} has the wrong role in area {ordinal}"
            ));
        }
    }
    let formations = crate::battle_group::builtin()?;
    for (id, scene, trigger, expected_members) in [
        (
            13,
            crate::nation_mission::feiyin::QUBIA,
            CIRCLE,
            FIRST_ORCS.as_slice(),
        ),
        (
            14,
            crate::nation_mission::feiyin::QUBIA,
            CIRCLE,
            COMMANDERS.as_slice(),
        ),
        (15, BATALLIA, ISLAND_TRIGGER, BIRDS.as_slice()),
    ] {
        let formation = formations.current(id)?;
        if !formation.optional_rank_ten
            || formation.scene != scene
            || formation.trigger != trigger
            || formation.members.as_slice() != expected_members
        {
            return Err(format!(
                "Rank-ten encounter formation {id} is incomplete or mismatched"
            ));
        }
    }
    Ok(true)
}

/// What a place of the two last missions says while its mission is under
/// way. A thing without words answers nobody
/// (`crate::interaction::Conversation::talked_to`), so each of them needs
/// some; the scene, when the step has one, plays in their place.
pub fn pages(progress: super::Progress, ordinal: u16, actor: u32) -> Option<Vec<String>> {
    use super::{Mission, CIRCLE, GARUDA_TRIGGER, ISLAND_TRIGGER, TITAN_TRIGGER};
    let mission = progress.active()?;
    let here: &[(u16, u32)] = match mission {
        Mission::BreakingBarriers => &[
            (128, TITAN_TRIGGER),
            (112, GARUDA_TRIGGER),
            (105, ISLAND_TRIGGER),
        ],
        Mission::HeirToTheLight => &[
            (206, CIRCLE),
            (190, crate::nation_mission::royal::STONE_DOOR),
        ],
        _ => &[],
    };
    here.contains(&(ordinal, actor))
        .then(|| vec![mission.label().into(), progress.objective().into()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_ten_pack_stays_unavailable_without_story_areas() {
        assert!(!available_in(&[]).unwrap());
    }
}
