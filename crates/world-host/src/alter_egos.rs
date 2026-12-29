//! re823: character companions (`world_core::trust`, Part B): the other
//! characters of the saves folder, read READ-ONLY (the roster and each
//! character's committed journal, through the same loaders the lobby
//! uses, which never write). A character never lists itself.
//!
//! re875: the Party window's companion equipment screen is the one writer
//! ([`equip`]): it changes one equipment slot of another character's own
//! save, from that character's own bag (so an item never moves between
//! characters), with that character's own job, level and race, through the
//! journal's ordinary commit (the same format, version rules and sidecars
//! the character's own sessions write, so every build that read the save
//! before reads it after). It refuses a character that is being played (the
//! session lock a host holds while a character plays, [`playing_lock`]), an
//! active instance and a save that changed since it was read, and keeps an
//! exact backup of the save as it was before this session's first change.
use crate::identity::Profile;
use std::path::{Path, PathBuf};
use world_core::{
    inventory::{Bag, Item},
    jobs::{Career, Job},
    loadout::Slot,
};

/// One other character as a companion.
#[derive(Clone, Debug, PartialEq)]
pub struct Companion {
    /// Its row in the roster (`TrustIntent::CallCharacter::row`).
    pub row: u8,
    pub profile: Profile,
    /// `None` when its journal could not be read (the reason).
    pub ego: Result<world_core::trust::AlterEgo, String>,
    /// Its equipped visible gear (head, body, hands, legs, feet, main,
    /// sub, ranged), for presentation.
    pub outfit: [Option<world_core::inventory::Item>; 8],
    /// re875: its own career and bag (equipment and the items it owns), as
    /// its save holds them; `None` when unreadable.
    pub gear: Option<(Career, Bag)>,
    /// Its carried Mog bags, whose wardrobes it is dressed from too.
    pub bags: world_core::mog_bags::Record,
    /// re875: why its equipment cannot be changed at all (an active
    /// instance, equipment rules not adopted), or `None`.
    pub locked: Option<&'static str>,
}

/// Every other character of `root`'s roster (`current`: the playing
/// character's name, left out).
pub fn list(root: &Path, current: &str) -> Vec<Companion> {
    let Ok(loaded) = crate::roster::Store::new(root).load() else {
        return Vec::new();
    };
    loaded
        .roster()
        .profiles()
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.name.eq_ignore_ascii_case(current))
        .map(|(row, p)| companion_of(root, row as u8, p))
        .collect()
}

fn companion_of(root: &Path, row: u8, p: &Profile) -> Companion {
    let read = read(root, p);
    Companion {
        row,
        profile: p.clone(),
        outfit: read.as_ref().map_or([None; 8], |r| r.outfit),
        gear: read.as_ref().ok().map(|r| (r.career, r.bag)),
        bags: read
            .as_ref()
            .map_or_else(|_| Default::default(), |r| r.bags.clone()),
        locked: read.as_ref().ok().and_then(|r| r.locked),
        ego: read.map(|r| r.ego),
    }
}

/// The companion of roster row `row` (never the playing character).
pub fn companion(root: &Path, current: &str, row: u8) -> Result<Companion, String> {
    list(root, current)
        .into_iter()
        .find(|c| c.row == row)
        .ok_or_else(|| "No such companion in the saves folder".into())
}

/// The companion named `name` (never the playing character).
pub fn named(root: &Path, current: &str, name: &str) -> Option<Companion> {
    list(root, current)
        .into_iter()
        .find(|c| c.profile.name.eq_ignore_ascii_case(name))
}

struct Read {
    ego: world_core::trust::AlterEgo,
    outfit: [Option<Item>; 8],
    career: Career,
    bag: Bag,
    bags: world_core::mog_bags::Record,
    locked: Option<&'static str>,
}

fn read(root: &Path, p: &Profile) -> Result<Read, String> {
    let journal = crate::journal::Store::new(root, p)?
        .load()?
        .ok_or("This character has not entered the world yet")?;
    let active = journal.active();
    let career = active.career;
    let job = career.main().ok_or("This character has no job yet")?;
    let rules = world_core::job_content::rules_for(career)?;
    let sub = career.support_level_for_selected(rules)?.map(|(j, _)| j);
    let level = world_core::melee_skills::career_level(career);
    world_core::trust::name_bytes(&p.name)?;
    let locked = if journal.active_instance().is_some() {
        Some("This character is inside an instance")
    } else if !active.inventory.loadout.enabled() {
        Some("This character has not adopted the equipment rules yet")
    } else {
        None
    };
    Ok(Read {
        ego: world_core::trust::AlterEgo {
            name: p.name.clone(),
            job,
            sub,
            level,
            preset: world_core::gambit::Preset::Auto,
        },
        outfit: outfit(&active.inventory),
        career,
        bag: active.inventory,
        bags: active.mog_room.bags.clone(),
        locked,
    })
}

fn outfit(bag: &world_core::inventory::Bag) -> [Option<world_core::inventory::Item>; 8] {
    // The order the viewer dresses the player in (main.rs, Gate S4a).
    [
        bag.equipped(Slot::Head),
        bag.equipped(Slot::Body),
        bag.equipped(Slot::Hands),
        bag.equipped(Slot::Legs),
        bag.equipped(Slot::Feet),
        bag.weapon,
        bag.equipped(Slot::Sub),
        bag.equipped(Slot::Range),
    ]
}

/// re875: the owned item records' race bit of a body (the client's item
/// table: 0x0002 Hume male ... 0x0100 Galka; 0x01FE every race).
pub fn race_bit(appearance: world_core::appearance::Appearance) -> u16 {
    use world_core::appearance::Appearance as A;
    match appearance {
        A::Default | A::Alternate => 0x0002,
        A::HumeFemale => 0x0004,
        A::ElvaanMale => 0x0008,
        A::ElvaanFemale => 0x0010,
        A::TarutaruMale => 0x0020,
        A::TarutaruFemale => 0x0040,
        A::Mithra => 0x0080,
        A::Galka => 0x0100,
    }
}

/// re875: whether an item whose owned record admits `races` fits this body
/// (a record without race bits admits every body).
pub fn race_allows(appearance: world_core::appearance::Appearance, races: u16) -> bool {
    races & 0x01fe == 0 || races & race_bit(appearance) != 0
}

/// re875: the candidates of `slot` from the companion's own bag (the empty
/// choice first, then every distinct item it owns that the slot takes).
pub fn candidates(bag: &Bag, slot: Slot) -> Vec<Option<Item>> {
    let mut out = vec![None];
    for s in bag.stacks.iter() {
        if let Some(i) = s.item.filter(|i| s.count > 0 && !out.contains(&Some(*i))) {
            if world_core::loadout::supports_slot(slot, i) {
                out.push(Some(i));
            }
        }
    }
    if let Some(e) = bag.equipped(slot).filter(|e| !out.contains(&Some(*e))) {
        out.push(Some(e));
    }
    out
}

/// re875: why `item` cannot go into `slot` of this companion (retail
/// equipment rules from its own save: the slot, an unequipped copy it owns,
/// its main job and level, a two-handed main weapon), or `None`. Race and
/// sex come from the owned item records, which the viewer checks
/// ([`race_allows`]); the engine's catalog registers no race-only variant.
pub fn equip_blocker(c: &Companion, slot: Slot, item: Option<Item>) -> Option<&'static str> {
    let Some((career, bag)) = c.gear else {
        return Some("This character's save cannot be read");
    };
    if let Some(reason) = c.locked {
        return Some(reason);
    }
    if bag.equipped(slot) == item {
        return None;
    }
    let i = item?;
    if !world_core::loadout::supports_slot(slot, i) {
        return Some("Item does not fit this slot");
    }
    let mut trial = bag;
    let mut bags = c.bags.clone();
    if from_wardrobe(&bag, &bags, i) {
        bags.fetch(&mut trial, slot, i).ok()?;
    }
    let bag = trial;
    let owned = bag.count(i);
    let free = if slot == Slot::Main {
        owned > 0 && bag.stacked(i) <= world_core::inventory::stack_limit(i)
    } else {
        owned > bag.equipped_count(i)
    };
    if !free {
        return Some("No unequipped copy in this character's bag");
    }
    if !world_core::loadout::allowed(career, slot, i) {
        return Some("Not allowed for this character's job or level");
    }
    if slot == Slot::Sub && world_core::loadout::two_handed(bag.weapon) {
        return Some("Sub equipment conflicts with a two-handed main weapon");
    }
    if !trial.equip_slot(slot, item, career) {
        return Some("Cannot equip that");
    }
    None
}
/// Whether `item` would be worn from a wardrobe: the bag has no copy of it
/// left to wear.
fn from_wardrobe(bag: &Bag, bags: &world_core::mog_bags::Record, item: Item) -> bool {
    bag.count(item) <= bag.equipped_count(item) && bags.wardrobe_count(item) > 0
}

/// re875: the lock a host holds for the whole time a character is played
/// (a byte-range lock inside the journal's own `.journeys.lock`, which
/// never meets that file's commit `flock`; no new file). A companion
/// write takes it too, so it never writes a character that is being
/// played; a build before re875 holds no such lock (that session's own
/// save then refuses to overwrite the change: its journal revision moved).
pub(crate) fn playing_lock(journal: &Path, create: bool) -> Result<crate::journal::Lock, String> {
    crate::journal::session_lock(&journal.with_extension("journeys.lock"), create)
}

/// re875: change companion row `row`'s `slot` to `item` in its own save
/// (see the module comment). `backed_up` lists the journals this session
/// already backed up (one exact backup per character per session). Returns
/// the companion as its save now reads.
pub fn equip(
    root: &Path,
    current: &str,
    row: u8,
    slot: Slot,
    item: Option<Item>,
    backed_up: &mut Vec<PathBuf>,
) -> Result<Companion, &'static str> {
    rewrite(
        root,
        current,
        row,
        backed_up,
        |c| equip_blocker(c, slot, item),
        |d| {
            if let Some(i) = item.filter(|i| from_wardrobe(&d.inventory, &d.mog_room.bags, *i)) {
                d.mog_room.bags.fetch(&mut d.inventory, slot, i)?;
            }
            if !d.inventory.equip_slot(slot, item, d.career) {
                return Err("Cannot equip that");
            }
            d.mog_room.bags.settle(&mut d.inventory);
            Ok(())
        },
    )
}

/// The jobs the companion may take: its main job, or (`support`) its support
/// job, each with the level it has in it.
pub fn jobs(c: &Companion, support: bool) -> Vec<(Job, u8)> {
    let Some((career, _)) = c.gear else {
        return Vec::new();
    };
    let level = |j| world_core::expansion_runtime::job_level(career, j).map_or(1, |l| l.0);
    Job::ROSTER
        .into_iter()
        .filter(|j| job_blocker(c, support, Some(*j)).is_none())
        .map(|j| (j, level(j)))
        .collect()
}
/// The companion's main or support job as its save has it.
pub fn current_job(c: &Companion, support: bool) -> Option<Job> {
    let ego = c.ego.as_ref().ok()?;
    if support {
        ego.sub
    } else {
        Some(ego.job)
    }
}
/// Why the companion cannot take `job` as its main (or support) job.
pub fn job_blocker(c: &Companion, support: bool, job: Option<Job>) -> Option<&'static str> {
    let Some((career, _)) = c.gear else {
        return Some("This character's save cannot be read");
    };
    if let Some(reason) = c.locked {
        return Some(reason);
    }
    if support && !career.support().unlocked() {
        return Some("This character has not unlocked support jobs yet");
    }
    if support && career.support().pending_zone() {
        return Some("This character must leave the area before it picks a support job");
    }
    let Some(job) = job else {
        return (!support).then_some("A main job is needed");
    };
    if let Some(reason) = world_core::job_access::blocker(job) {
        return Some(reason);
    }
    if !career.job_unlocked(job) {
        return Some("This character has not unlocked that job");
    }
    if support && career.main() == Some(job) {
        return Some("Main and support jobs must differ");
    }
    None
}

/// Change companion row `row`'s main job, or (`support`) its support job, in
/// its own save, by the rules of its own job change: what the new job cannot
/// wear comes off into its bag, and HP and MP are held at the new most.
pub fn change_job(
    root: &Path,
    current: &str,
    row: u8,
    support: bool,
    job: Option<Job>,
    backed_up: &mut Vec<PathBuf>,
) -> Result<Companion, &'static str> {
    let context = world_core::jobs::ChangeContext {
        at_job_change_location: true,
        alive: true,
        ..Default::default()
    };
    const RULES: &str = "This character's rules do not allow that job yet";
    rewrite(
        root,
        current,
        row,
        backed_up,
        |c| job_blocker(c, support, job),
        |d| {
            if d.health.hp == 0 {
                return Err("This character is defeated; raise it first");
            }
            if support {
                d.career.select_support(job, context).map_err(|_| RULES)?;
            } else if let Some(job) = job.filter(|j| d.career.main() != Some(*j)) {
                let rules = world_core::job_content::rules_for(d.career).map_err(|_| RULES)?;
                let changed = d.career.change_main(job, context, rules);
                if !changed.map_err(|_| RULES)? {
                    return Err(RULES);
                }
                d.career
                    .adopt_combat_rules(context, rules)
                    .map_err(|_| RULES)?;
            }
            let (career, bag) = (d.career, &mut d.inventory);
            if bag
                .weapon
                .is_some_and(|w| !world_core::equipment::allowed(career, w))
            {
                bag.weapon = None;
            }
            bag.reconcile_loadout(career);
            d.mog_room.bags.settle(bag);
            // Without its gear's and merits' share: never above the real most.
            let caps = world_core::resources::active_caps(
                career,
                d.party_battle.race_attributes.race(),
                d.group1_merits,
                false,
                false,
                d.dark_knight,
                d.dark_magic,
                d.dragoon,
            );
            d.health.hp = d.health.hp.min(caps.hp);
            d.magic.clamp_to_cap(caps.mp);
            d.party_battle.reconcile_level(career);
            Ok(())
        },
    )
}

/// One checked change of companion row `row`'s own save.
fn rewrite(
    root: &Path,
    current: &str,
    row: u8,
    backed_up: &mut Vec<PathBuf>,
    blocker: impl Fn(&Companion) -> Option<&'static str>,
    change: impl FnOnce(&mut crate::save::SnapshotData) -> Result<(), &'static str>,
) -> Result<Companion, &'static str> {
    let loaded = crate::roster::Store::new(root)
        .load()
        .map_err(|_| "The saves folder's roster cannot be read")?;
    let profile = loaded
        .roster()
        .profiles()
        .get(usize::from(row))
        .cloned()
        .ok_or("No such companion in the saves folder")?;
    if profile.name.eq_ignore_ascii_case(current) {
        return Err("That is the character being played");
    }
    let before = companion_of(root, row, &profile);
    if let Some(reason) = blocker(&before) {
        return Err(reason);
    }
    let store = crate::journal::Store::new(root, &profile)
        .map_err(|_| "This character's save cannot be read")?;
    // Held until the write is published: a session of this character that
    // starts meanwhile plays without its lock and refuses no write of ours,
    // but its own journal commit compares revisions.
    let _playing = playing_lock(store.path(), true)
        .map_err(|_| "That character is being played; change it there")?;
    let journal = store
        .load()
        .ok()
        .flatten()
        .ok_or("This character's save cannot be read")?;
    if journal.active_instance().is_some() {
        return Err("This character is inside an instance");
    }
    let mut snapshot = journal.active();
    if before.gear != Some((snapshot.career, snapshot.inventory)) {
        return Err("This character's save changed; reopen the Party window");
    }
    change(snapshot.data_mut())?;
    let revision = journal.revision();
    let presentation = journal.active_presentation().map(|c| c.payload().to_vec());
    let candidate = journal
        .checkpoint(snapshot)
        .map_err(|_| "This character's rules do not allow that yet")?;
    let candidate = match presentation {
        Some(payload) => candidate
            .with_presentation(payload)
            .map_err(|_| "This character's save cannot be written")?,
        None => candidate,
    };
    if !backed_up.iter().any(|p| p == store.path()) {
        store
            .backup_before_companion_change(revision)
            .map_err(|_| "The companion save's backup could not be written")?;
        backed_up.push(store.path().to_path_buf());
    }
    store
        .commit(Some(revision), &candidate)
        .map_err(|_| "This character's save changed or is busy; try again")?;
    Ok(companion_of(root, row, &profile))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn race_bits_follow_the_owned_item_table() {
        use world_core::appearance::Appearance as A;
        assert!(race_allows(A::Galka, 0x01fe));
        assert!(race_allows(A::Mithra, 0));
        assert!(race_allows(A::HumeFemale, 0x0004 | 0x0010));
        assert!(!race_allows(A::Default, 0x0004 | 0x0010));
        assert!(!race_allows(A::Galka, 0x00fe));
        assert!(race_allows(A::Alternate, 0x0002));
        let all: u16 = [
            A::Default,
            A::HumeFemale,
            A::ElvaanMale,
            A::ElvaanFemale,
            A::TarutaruMale,
            A::TarutaruFemale,
            A::Mithra,
            A::Galka,
        ]
        .into_iter()
        .map(race_bit)
        .fold(0, |a, b| a | b);
        assert_eq!(all, 0x01fe);
    }
}
