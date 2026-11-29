//! Actual packaged CLI against copied private admitted-world fixtures only.
use std::{path::Path, process::Command};
use world_host::{identity::Profile, journal::Store};
fn require(ok: bool, why: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(why.into())
    }
}
fn main() -> Result<(), String> {
    let a = std::env::args().skip(1).collect::<Vec<_>>();
    if !matches!(a.len(), 3 | 4) {
        return Err(
            "verify_fountain_upgrade NEW_PACKAGE OLD_PRIVATE_FIXTURE NEW_PRIVATE_OUTPUT".into(),
        );
    }
    let package = Path::new(&a[0]).canonicalize().map_err(|e| e.to_string())?;
    let source = Path::new(&a[1]).canonicalize().map_err(|e| e.to_string())?;
    let out = Path::new(&a[2]);
    require(
        source.starts_with("/tmp"),
        "Only /tmp private fixture sources accepted",
    )?;
    let parent = out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    require(
        parent.starts_with("/tmp"),
        "Only new /tmp private outputs accepted",
    )?;
    require(!out.exists(), "Output must be new")?;
    let name = a.get(3).map_or("FountainTraveler", String::as_str);
    let profile = Profile::new(name.into())?;
    let original_store = Store::new(&source, &profile)?;
    let old = original_store.load()?.ok_or("Missing private fixture")?;
    let original = std::fs::read(original_store.path()).map_err(|e| e.to_string())?;
    require(
        matches!(
            u32::from_le_bytes(original[8..12].try_into().unwrap()),
            61 | 63
        ),
        "Require a pre-recovery journal61/63 native fixture",
    )?;
    require(
        !old.active().medicine.enabled() && !old.active().real_magic.additional_enabled(),
        "Private fixture is already upgraded",
    )?;
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    let store = Store::new(out, &profile)?;
    std::fs::copy(original_store.path(), store.path()).map_err(|e| e.to_string())?;
    let run = |connections: &str| -> Result<std::process::Output, String> {
        Command::new(package.join("ffxi-upgrade-fountain"))
            .arg(out)
            .arg(name)
            .arg(package.join("world-rank8.areas"))
            .arg(package.join("world-fountain.areas"))
            .arg(package.join(connections))
            .output()
            .map_err(|e| e.to_string())
    };
    require(
        !run("rank8.connections")?.status.success(),
        "Incomplete walking graph accepted",
    )?;
    require(
        std::fs::read(store.path()).map_err(|e| e.to_string())? == original,
        "Rejected graph changed save",
    )?;
    let result = run("fountain.connections")?;
    require(
        result.status.success(),
        &format!(
            "Packaged upgrade failed: {}",
            String::from_utf8_lossy(&result.stderr)
        ),
    )?;
    let next = store.load()?.ok_or("No upgraded journal")?;
    require(
        next.revision() == old.revision() + 1,
        "Upgrade did not commit one revision",
    )?;
    for prior in old.visited_worlds() {
        let mut after = next
            .visited_worlds()
            .find(|r| r.zone == prior.zone)
            .ok_or("Lost visited area")?;
        require(
            after.real_magic.additional_enabled()
                && after.party_battle.additional_enabled()
                && after.medicine.enabled(),
            "Missing recovery policies",
        )?;
        require(
            after.real_magic.cast() == prior.real_magic.cast()
                && after.real_magic.event() == prior.real_magic.event()
                && after.real_magic.spell() == prior.real_magic.spell(),
            "Paid/history cast changed",
        )?;
        for s in world_core::spellbook::Spell::CONTROL_COMPLETE {
            require(
                after.real_magic.remaining(s) == prior.real_magic.remaining(s)
                    && after.real_magic.knows(after.career, s)
                        == prior.real_magic.knows(prior.career, s),
                "Knowledge/recast changed",
            )?;
        }
        for m in world_core::party::Member::ALL {
            require(
                after.party_battle.actor(m) == prior.party_battle.actor(m),
                "Companion pose/resources/cast changed",
            )?;
            require(
                after.medicine.stock(m) == 0,
                "Upgrade granted companion medicine",
            )?;
        }
        require(
            after.party_battle.encode_toolkit() == prior.party_battle.encode_toolkit(),
            "NPC paid recasts changed",
        )?;
        require(
            after.real_magic.effects == prior.real_magic.effects,
            "Support effects changed",
        )?;
        for actor in 0..=6 {
            for effect in [
                world_core::friendly_afflictions::Effect::Silence,
                world_core::friendly_afflictions::Effect::Paralyze,
            ] {
                require(
                    after.afflictions.remaining(actor, effect)
                        == prior.afflictions.remaining(actor, effect),
                    "Status timer changed",
                )?;
            }
        }
        require(
            after.finale.active() == prior.finale.active()
                && after.finale.stage() == prior.finale.stage()
                && after.finale.ceremony_after() == prior.finale.ceremony_after(),
            "Mission/calendar changed",
        )?;
        after.finale = prior.finale;
        after.afflictions = prior.afflictions;
        if prior.zone == world_core::campaign::SOUTHERN_SAN_DORIA {
            let area = asset_cache::area::read(&package.join("southern-sandoria-clouds.area"))?;
            let shop =
                asset_cache::area_shop::read(&package.join("southern-recovery.shop"), &area)?;
            require(
                after.area_shop == world_core::area_shop::Binding::new(&shop),
                "Southern supply binding missing",
            )?;
            after.area_shop = prior.area_shop;
        }
        after.real_magic = prior.real_magic;
        after.party_battle = prior.party_battle;
        after.medicine = prior.medicine;
        require(
            after == prior,
            "Upgrade changed earned, cost, quest, calendar or world-local state",
        )?;
    }
    let bytes = std::fs::read(store.path()).map_err(|e| e.to_string())?;
    require(
        bytes[8..12] == 65u32.to_le_bytes(),
        "Upgrade did not save journal65",
    )?;
    let backup = store.path().with_extension(format!(
        "journeys.before-migration-r{}-{:016x}.bak",
        old.revision(),
        world_host::save::fingerprint(&original)
    ));
    require(
        std::fs::read(backup).map_err(|e| e.to_string())? == original,
        "Backup differs from exact predecessor",
    )?;
    require(
        run("fountain.connections")?.status.success(),
        "Repeated packaged upgrade failed",
    )?;
    require(
        std::fs::read(store.path()).map_err(|e| e.to_string())? == bytes,
        "Repeated upgrade rewrote save",
    )?;
    require(
        std::fs::read(original_store.path()).map_err(|e| e.to_string())? == original,
        "Original private source changed",
    )?;
    println!("PASS packaged CLI predecessor->journal65: reject missing walking graph without writes; preserve all visited actual-world progress/resources/knowledge/recasts/casts/calendar; one exact backup; no grants; idempotent repeat; only copied private fixtures");
    Ok(())
}
