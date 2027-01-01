//! Fights with the field's own monsters, in the steal fixture's flat field:
//! whatever a monster's rows hold, meeting it never stops the host.
use super::*;
use crate::area::{Actor, Binding, Definition, Role};

/// A level-`level` Thief three yalms from field spawn `id`, alone with it.
fn meet(id: u32, level: u8) -> Authority {
    let spawn = crate::field_spawns::spawn(id).unwrap_or_else(|| panic!("{id:#010x}"));
    let zone = spawn.zone;
    let area = Definition::new(
        Binding {
            scene: 0xfed0_0000_0000_0000 | u64::from(zone),
            area_ordinal: zone,
            entity_slot: 6720 + u32::from(zone),
            entity_source: 1,
            area_source: 1,
        },
        vec![Actor {
            id,
            source_row: id & 0xfff,
            name: spawn.name.to_string(),
            role: Role::Hostile,
            home: glam::Vec3::new(3., 0., 0.),
            radius: spawn.radius,
            height: spawn.height,
        }],
    )
    .unwrap();
    let mut h = crate::steal::tests::fixture_in(area, id, glam::Vec3::ZERO, None);
    let mut cp = h.checkpoint();
    {
        let d = cp.data_mut();
        let rules = crate::job_content::rules_for(d.career).unwrap();
        let job = d.career.main().unwrap();
        let xp = crate::campaign::progression()
            .unwrap()
            .threshold(level)
            .unwrap()
            .saturating_sub(d.career.xp_of(job));
        d.career.award(xp, rules).unwrap();
        d.inventory.reconcile_loadout(d.career);
    }
    h.restore(cp).unwrap();
    let full = h.state().resource_caps().hp;
    let mut cp = h.checkpoint();
    cp.health.hp = full;
    h.restore(cp).unwrap();
    // A mission's monster is about only while it is called.
    if let Some(l) = crate::nation_events::lured(id) {
        let home = glam::Vec3::new(3., 0., 0.);
        h.state.as_mut().field_pops.call(id, l.mark.id, home);
        h.state.as_mut().area_combat.wake(id);
    }
    h
}

fn send(h: &mut Authority, command: Command) -> bool {
    let request = Request {
        sequence: h.next_sequence(),
        command,
    };
    h.receive(&request.encode().unwrap()).unwrap()
}

/// Engages it and fights for `seconds`, the fighter kept on their feet.
fn fight(id: u32, level: u8, seconds: u32) -> Vec<String> {
    let mut h = meet(id, level);
    assert!(send(&mut h, Command::SelectTarget(Some(id))), "{id:#010x}");
    let engaged = send(&mut h, Command::Engage);
    assert!(engaged, "{id:#010x}: {:?}", h.state().engage_blocker());
    send(&mut h, Command::SetAutoAttack(true));
    for _ in 0..seconds * 60 {
        h.state.as_mut().health.hp = h.state().resource_caps().hp;
        h.advance(1. / 60.).unwrap();
    }
    h.state()
        .battle
        .entries()
        .iter()
        .map(|e| e.kind.line())
        .collect()
}

/// Testers met Blind Moby in the Gusgen Mines and the host stopped as the
/// fight began.
#[test]
fn blind_moby_is_fought() {
    let lines = fight(0x010c_4006, 30, 60);
    let him = |what: &str| {
        lines
            .iter()
            .any(|l| l.contains("010c4006") && l.contains(what))
    };
    assert!(him("encounter started") && him("uses "), "{lines:#?}");
}
