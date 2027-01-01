//! Fights the monsters of a built area as the game's host does, without a
//! window: a new character of a job and level stands beside each monster,
//! engages it and fights, and whatever would stop the host (a panic or an
//! error of a tick) is reported with the monster's name.
//!
//! `fight_check CATALOG ZONE [--name TEXT] [--job N] [--level N]
//!   [--trusts ID,ID] [--seconds N] [--bastok RANK,STEP] [--all] [--log]`
//!
//! One monster of each name is fought, those whose name holds TEXT with
//! `--name`, every one with `--all`. `--bastok` puts the fighter on a step of
//! that rank's Bastok mission. `--log` prints the battle log. Saves go
//! to a new folder in the temporary folder. Development only.
use glam::{Vec2, Vec3};
use std::collections::BTreeSet;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use world_core::authority::{Command, Request, State};
use world_host::{save::SaveStore, Host};

const USAGE: &str = "fight_check CATALOG ZONE [--name TEXT] [--job N] [--level N] [--trusts ID,ID] [--seconds N] [--bastok RANK,STEP] [--all] [--log]";

struct Options {
    job: world_core::jobs::Job,
    level: u8,
    trusts: Vec<u16>,
    seconds: u32,
    log: bool,
    /// The Bastok rank and the steps of it done.
    bastok: Option<(u8, u8)>,
}

struct Area {
    content: viewer::area_scene::Content,
    terrain: engine::mesh::MeshData,
    scene: u64,
}

struct Folder(PathBuf);
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn open(catalog: &Path, zone: u16) -> Result<Area, String> {
    let choices = viewer::area_catalog::read_unchecked(catalog)?;
    for choice in &choices {
        let Some(paths) = choice.area_paths() else {
            continue;
        };
        let area = asset_cache::area::read(Path::new(&paths.population))?;
        if area.binding().area_ordinal != zone {
            continue;
        }
        let bundle = asset_cache::bundle::ExplorationBundle::read(Path::new(&paths.bundle))?;
        let content = viewer::area_scene::Content::read(
            &paths,
            bundle.creature.as_ref(),
            Some(&bundle.character),
        )?;
        return Ok(Area {
            content,
            terrain: bundle.terrain,
            scene: bundle.zone,
        });
    }
    Err(format!("zone {zone} is not in the catalog"))
}

fn send(host: &mut Host, command: Command) -> Result<bool, String> {
    let request = Request {
        sequence: host.next_sequence(),
        command,
    };
    host.receive(&request.encode()?)
}

/// Floor beside `at` in its sight.
fn beside(s: &State, at: Vec3) -> Vec<Vec3> {
    let mut out = Vec::new();
    for d in [1.5, 2.5, 4., 8.] {
        for k in 0..12 {
            let dir = glam::Quat::from_rotation_y(k as f32 * std::f32::consts::TAU / 12.) * Vec3::X;
            let p = at + dir * d;
            if let Some(hit) = s.collision.ground(Vec2::new(p.x, p.z), at.y + 1.) {
                if (hit.height - at.y).abs() < 1.
                    && s.collision.segment_hit(at + Vec3::Y, p + Vec3::Y).is_none()
                {
                    out.push(Vec3::new(p.x, hit.height, p.z));
                }
            }
        }
    }
    out
}

fn fight(area: &Area, folder: &Path, id: u32, o: &Options) -> Result<String, String> {
    let _ = std::fs::remove_dir_all(folder);
    std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
    let authority = area.content.authority(&area.terrain, area.scene)?;
    let mut entry = world_host::identity::CharacterEntry::load(folder);
    let mut host = Host::with_connections(
        authority,
        entry.gate(),
        SaveStore::new(folder, area.scene),
        Arc::new(world_host::connections::Graph::default()),
    );
    entry.enter_with_starting_job(
        "Fighter".into(),
        world_core::appearance::Appearance::Default,
        Some(o.job),
    )?;
    host.begin_campaign_character(&entry, Some(world_core::campaign::Campaign::SanDoria))?;
    let mut cp = host.checkpoint();
    {
        let d = cp.data_mut();
        if o.level > world_core::job_content::rules_for(d.career)?.level_cap() {
            let cap = [55, 60, 65, 70]
                .into_iter()
                .find(|c| *c >= o.level)
                .ok_or("no cap for that level")?;
            world_core::limit_break::trusted_earned_cap(&mut d.career, &mut d.limit_break, cap)?;
        }
        let rules = world_core::job_content::rules_for(d.career)?;
        let xp = world_core::campaign::progression()?
            .threshold(o.level)
            .ok_or("no such level")?;
        d.career
            .award(xp.saturating_sub(d.career.xp_of(o.job)), rules)?;
        d.inventory.reconcile_loadout(d.career);
        d.trust.quests = [world_core::trust::Status::Completed; 3];
        for t in &o.trusts {
            d.trust.learn(*t);
        }
        if let Some((rank, step)) = o.bastok {
            use world_core::other_nations::{Nation::Bastok, State};
            let mut nations = State::default();
            nations.adopt(Bastok)?;
            while (
                nations.progress(Bastok).rank(),
                nations.progress(Bastok).stage(),
            ) < (rank - 1, step)
            {
                nations.perform_step(Bastok).ok_or("no such mission step")?;
            }
            d.other_nations = nations;
        }
    }
    let monster = host
        .state()
        .npcs
        .iter()
        .find(|n| n.id == id)
        .ok_or("it does not stand in the area")?
        .position;
    let stand = beside(host.state(), monster)
        .into_iter()
        .find(|p| {
            let mut c = cp.clone();
            c.position = *p;
            host.restore_checkpoint(c).is_ok()
        })
        .ok_or("no floor beside it")?;
    let rest = |host: &mut Host| -> Result<(), String> {
        let mut cp = host.checkpoint();
        cp.health.hp = host.state().resource_caps().hp;
        host.restore_checkpoint(cp)
    };
    rest(&mut host)?;
    for t in &o.trusts {
        send(
            &mut host,
            Command::Trust(world_core::authority::TrustIntent::Call(*t)),
        )?;
        for _ in 0..140 {
            host.advance(1. / 60.)?;
        }
    }
    let to = monster - stand;
    send(
        &mut host,
        Command::Input {
            movement: Vec2::ZERO,
            yaw: to.x.atan2(to.z),
        },
    )?;
    if !send(&mut host, Command::SelectTarget(Some(id)))? {
        return Ok("cannot be targeted".into());
    }
    if !send(&mut host, Command::Engage)? {
        return Ok(format!("not engaged: {:?}", host.state().engage_blocker()));
    }
    let _ = send(&mut host, Command::SetAutoAttack(true));
    let mut seconds = 0;
    for tick in 0..o.seconds * 60 {
        host.advance(1. / 60.)?;
        if host.state().health.hp == 0 {
            break;
        }
        seconds = tick / 60;
    }
    let lines: Vec<_> = host
        .state()
        .battle
        .entries()
        .iter()
        .map(|e| e.kind.line())
        .collect();
    if o.log {
        println!("    {}", lines.join("\n    "));
    }
    Ok(format!(
        "fought for {seconds} s, {} log lines, {} HP left{}",
        lines.len(),
        host.state().health.hp,
        o.bastok.map_or(String::new(), |_| {
            let p = host
                .state()
                .other_nations
                .progress(world_core::other_nations::Nation::Bastok);
            format!(", mission {}-{}", p.rank() + 1, p.stage())
        })
    ))
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let option = |name: &str| {
        args.iter()
            .position(|a| a == name)
            .and_then(|i| args.get(i + 1))
    };
    let number = |name: &str, default: u32| -> Result<u32, String> {
        option(name).map_or(Ok(default), |v| {
            v.parse().map_err(|_| format!("{name} needs a number"))
        })
    };
    let catalog = args.first().ok_or(USAGE)?;
    let zone = args
        .get(1)
        .and_then(|z| z.parse().ok())
        .ok_or(USAGE.to_string())?;
    let options = Options {
        job: world_core::jobs::Job::ALL
            .into_iter()
            .nth(number("--job", 0)? as usize)
            .ok_or("no such job")?,
        level: number("--level", 50)? as u8,
        trusts: option("--trusts")
            .map(|t| t.split(',').map(str::parse).collect())
            .transpose()
            .map_err(|e| format!("--trusts: {e}"))?
            .unwrap_or_default(),
        seconds: number("--seconds", 30)?,
        log: args.iter().any(|a| a == "--log"),
        bastok: option("--bastok")
            .map(|v| {
                let (rank, step) = v.split_once(',').ok_or("--bastok needs RANK,STEP")?;
                match (rank.parse(), step.parse()) {
                    (Ok(rank @ 1..), Ok(step)) => Ok((rank, step)),
                    _ => Err("--bastok needs RANK,STEP"),
                }
            })
            .transpose()?,
    };
    let every = args.iter().any(|a| a == "--all");
    let area = open(Path::new(catalog), zone)?;
    let folder =
        Folder(std::env::temp_dir().join(format!("toa-fight-check-{}", std::process::id())));
    let (mut names, mut fought, mut stopped) = (BTreeSet::new(), 0, 0);
    for actor in area.content.area.actors() {
        if actor.role != world_core::area::Role::Hostile
            || option("--name").is_some_and(|n| !actor.name.contains(n.as_str()))
            || !names.insert(actor.name.clone()) && !every
        {
            continue;
        }
        let result = catch_unwind(AssertUnwindSafe(|| {
            fight(&area, &folder.0, actor.id, &options)
        }));
        let told = match result {
            Ok(Ok(told)) => told,
            Ok(Err(e)) => {
                stopped += 1;
                format!("ERROR: {e}")
            }
            Err(_) => {
                stopped += 1;
                "PANIC (above)".into()
            }
        };
        fought += 1;
        println!("zone {zone} {:#010x} {}: {told}", actor.id, actor.name);
    }
    println!("zone {zone}: {fought} monsters, {stopped} stopped the host");
    if stopped > 0 {
        return Err("some fights stopped the host".into());
    }
    Ok(())
}
