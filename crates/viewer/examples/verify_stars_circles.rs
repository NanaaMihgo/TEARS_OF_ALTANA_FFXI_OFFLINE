//! Private owned-geometry normal circle/return and save72 checks. No ordinary
//! profiles, earned leveling, complete walks, or human trial acceptance claims.
#[path = "support/stars_fixture.rs"]
mod fixture;
use std::path::Path;
use world_core::{
    authority::{Command, Request},
    jobs::Job,
    limit_break::stars::{self, world},
};
use world_host::{
    save::{Camera, SaveStore},
    Host,
};
fn require(v: bool, s: &str) -> Result<(), String> {
    if v {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn send(h: &mut Host, c: Command) -> Result<bool, String> {
    h.receive(
        &Request {
            sequence: h.next_sequence(),
            command: c,
        }
        .encode()?,
    )
}
fn main() -> Result<(), String> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 4 {
        return Err("verify_stars_circles SPECIAL_PACKAGE ARENA_STAGE HORLAIS_RAW_BUNDLE NEW_PRIVATE_OUTPUT".into());
    }
    let (base, stage, horlais, out) = (
        Path::new(&args[0]),
        Path::new(&args[1]),
        Path::new(&args[2]),
        Path::new(&args[3]),
    );
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if out
        .parent()
        .ok_or("Output parent")?
        .canonicalize()
        .map_err(|e| e.to_string())?
        .starts_with(repo)
    {
        return Err("Private fixture output must remain outside repository".into());
    }
    std::fs::create_dir(out).map_err(|e| e.to_string())?;
    for job in Job::ALL {
        let (a, _) = fixture::load(base, stage, horlais, job)?;
        let mut a = a;
        fixture::prepare(&mut a, job)?;
        let mut h = Host::diagnostic(a);

        require(
            !send(&mut h, Command::UseStarsCircle)?,
            "Circle worked without dialogue",
        )?;
        require(
            send(
                &mut h,
                Command::UseSpecial(world_core::special_abilities::Ability::ALL[job as usize - 1]),
            )?,
            "Normal paid special fixture failed",
        )?;
        let before = h.checkpoint();
        require(
            send(&mut h, Command::Interact)?,
            "Native circle talk failed",
        )?;
        require(
            h.state().stars_circle_blocker().is_none(),
            h.state().stars_circle_blocker().unwrap_or(""),
        )?;
        require(
            send(&mut h, Command::UseStarsCircle)?,
            "Normal native circle admission failed",
        )?;
        let entered = h.checkpoint();
        require(
            entered.stars.inside() && entered.maat.job() == Some(job),
            "Wrong solo opponent/context",
        )?;
        require(
            entered.position.distance(world::for_job(job).arrival) < 0.03,
            "Wrong authored native trial arrival",
        )?;
        require(
            entered.inventory.count(stars::trial(job).testimony) == 0,
            "Testimony not consumed",
        )?;
        require(
            (
                entered.health,
                entered.magic.mana,
                entered.wallet,
                entered.progression,
                entered.special,
            ) == (
                before.health,
                before.magic.mana,
                before.wallet,
                before.progression,
                before.special,
            ),
            "Admission granted/reset player resources",
        )?;
        require(
            entered.career.saved_party() == before.career.saved_party()
                && entered.career.party().members().next().is_none(),
            "Roster lost or active in solo trial",
        )?;
        for other in Job::ALL
            .into_iter()
            .filter(|j| *j != job && stars::trial(*j).ordinal == stars::trial(job).ordinal)
        {
            require(
                !h.state().npc_visible(stars::maat_actor(other)),
                "Other job Maat visible",
            )?;
        }
        let root = out.join(format!("job-{}", job as u8));
        let save = SaveStore::new(&root, world::for_job(job).scene);
        h.save(
            &save,
            Camera {
                yaw: 0.,
                pitch: 0.35,
                distance: 6.,
            },
        )?;
        let (a, _) = fixture::load(base, stage, horlais, job)?;
        let mut resumed = Host::diagnostic(a);
        resumed.load(&save)?;
        require(
            resumed.checkpoint() == entered,
            "Native paid entry changed on save72 restart",
        )?;
        if matches!(job, Job::Monk | Job::RedMage) {
            let (a, _) = fixture::load(base, stage, horlais, job)?;
            let mut near = resumed.checkpoint();
            near.position = fixture::approach(&a, world::opponent(job).home)?;
            resumed.restore(near.clone())?;
            require(
                send(
                    &mut resumed,
                    Command::SelectTarget(Some(stars::maat_actor(job))),
                )?,
                "Maat target unavailable at checked close approach",
            )?;
            require(
                send(&mut resumed, Command::Engage)?,
                "Normal Maat engagement failed",
            )?;
            require(
                resumed.state().practice.is_some_and(|r| r.active()),
                "Native active round missing",
            )?;
            let active = resumed.checkpoint();
            let active_save = SaveStore::new(&root.join("active"), world::for_job(job).scene);
            resumed.save(
                &active_save,
                Camera {
                    yaw: 0.,
                    pitch: 0.35,
                    distance: 6.,
                },
            )?;
            let (a, _) = fixture::load(base, stage, horlais, job)?;
            let mut copy = Host::diagnostic(a);
            copy.load(&active_save)?;
            require(
                copy.checkpoint() == active,
                "Active solo combat changed on save72 restart",
            )?;
            resumed = copy;
        }
        // Explicit pose fixture, not a full walk acceptance: approach the real return.
        let mut return_cp = resumed.checkpoint();
        let (a, _) = fixture::load(base, stage, horlais, job)?;
        return_cp.position = fixture::approach(&a, world::for_job(job).exit_home)?;
        resumed.restore(return_cp.clone())?;
        require(
            send(&mut resumed, Command::Interact)?,
            "Native return talk failed",
        )?;
        require(
            send(&mut resumed, Command::UseStarsCircle)?,
            "Normal preparation withdrawal/return failed",
        )?;
        let left = resumed.checkpoint();
        if matches!(job, Job::Monk | Job::RedMage) {
            require(
                left.area_combat
                    .remaining(stars::maat_actor(job))
                    .is_some_and(|n| n > 0),
                "Withdrawing active combat lost enemy recovery",
            )?;
        }

        require(
            !left.stars.inside() && left.stars.reason() == stars::Reason::Withdraw,
            "Return lost withdrawal or solo context",
        )?;
        require(
            left.position.distance(world::for_job(job).lobby) < 0.03,
            "Wrong checked lobby return",
        )?;
        require(
            (
                left.inventory,
                left.health,
                left.magic.mana,
                left.special,
                left.wallet,
                left.progression,
                left.career,
            ) == (
                entered.inventory,
                entered.health,
                entered.magic.mana,
                entered.special,
                entered.wallet,
                entered.progression,
                before.career,
            ),
            "Return refunded/reset progress or paid resources",
        )?;
        require(left.maat.job().is_none(), "Opponent was not retired")?;
        require(
            !send(&mut resumed, Command::UseStarsCircle)?,
            "Return duplicated without another dialogue/invitation",
        )?;
        if matches!(job, Job::Monk | Job::RedMage) {
            let other = left
                .area_combat
                .ids()
                .filter(|id| *id != stars::maat_actor(job))
                .map(|id| (id, left.area_combat.remaining(id)))
                .collect::<Vec<_>>();
            let mut retry = left.clone();
            require(
                retry.inventory.add(stars::trial(job).testimony, 1),
                "Private retry testimony fixture",
            )?;
            require(
                {
                    let retry = retry.data_mut();
                    retry.stars.invite(retry.career, retry.inventory)
                },
                "Private renewed invitation fixture",
            )?;
            let (a, _) = fixture::load(base, stage, horlais, job)?;
            retry.position = fixture::approach(&a, world::for_job(job).circle_home)?;
            resumed.restore(retry.clone())?;
            require(
                send(&mut resumed, Command::Interact)?,
                "Retry circle talk failed",
            )?;
            require(
                send(&mut resumed, Command::UseStarsCircle)?,
                "Paid retry admission failed",
            )?;
            let again = resumed.checkpoint();
            require(
                again.stars.attempts() == 2
                    && again.inventory.count(stars::trial(job).testimony) == 0,
                "Retry did not pay exactly one new testimony",
            )?;
            require(
                again.area_combat.remaining(stars::maat_actor(job)) == Some(0),
                "New paid instance retained old Maat recovery",
            )?;
            require(
                again
                    .area_motion
                    .pose(stars::maat_actor(job))
                    .is_some_and(|p| p.position.distance(world::opponent(job).home) < 0.015),
                "New Maat instance retained old pursuit pose",
            )?;
            require(
                again.special == left.special
                    && again.health == left.health
                    && again.magic.mana == left.magic.mana,
                "Retry reset paid player resources",
            )?;
            for (id, remaining) in other {
                require(
                    again.area_combat.remaining(id) == remaining,
                    "Retry reset an unrelated enemy",
                )?;
                require(
                    again.area_motion.pose(id) == left.area_motion.pose(id),
                    "Retry reset an unrelated enemy pose",
                )?;
            }
        }
        println!("PASS {} native circle: owned arrival/return, one testimony, suspended/retained roster, paid special retained, save72 restart, withdrawal cost/no refill. Private poses; full walks/trial victories remain manual.",job.label());
    }
    {
        use std::sync::Arc;
        use world_core::area::{Actor, Definition, Role};
        let job = Job::RedMage;
        let (a, _) = fixture::load(base, stage, horlais, job)?;
        let mut actors = a.state().area.as_ref().unwrap().actors().to_vec();
        let layout = world::for_job(job);
        actors.push(Actor {
            id: 0x010900ff,
            source_row: 999,
            name: "Private obstruction".into(),
            role: Role::Interactable,
            home: layout.arrival,
            radius: 0.3,
            height: 1.8,
        });
        let area = Arc::new(Definition::new_with_spawn(
            a.state().area.as_ref().unwrap().binding(),
            actors,
            layout.lobby,
        )?);
        let bundle =
            asset_cache::bundle::ExplorationBundle::read(&base.join("waughroon-play.bin"))?;
        let collision = world_core::collision::CollisionWorld::new(
            bundle
                .terrain
                .indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
        );
        let mut blocked = world_core::authority::Authority::new_area(
            collision,
            glam::Vec2::ZERO,
            layout.scene,
            area,
        )?
        .with_character_storage()?
        .with_clouds_content(true)?
        .with_control_content(true)?
        .with_royal_content(true)?
        .with_stars_content(true)?
        .with_steal_content(true)?
        .with_special_content(true)?;
        fixture::prepare(&mut blocked, job)?;
        let mut blocked = Host::diagnostic(blocked);
        require(
            send(&mut blocked, Command::Interact)?,
            "Blocked fixture talk failed",
        )?;
        let before = blocked.checkpoint();
        require(
            !send(&mut blocked, Command::UseStarsCircle)?,
            "Obstructed admission succeeded",
        )?;
        require(
            blocked.checkpoint() == before,
            "Obstructed admission spent testimony, attempt, roster or resources",
        )?;
        println!("PASS native blocked arrival is atomic; paid MNK/RDM retries resets only Maat while preserving player costs and other encounters. Private fixtures; no full walks or earned trial acceptance.");
    }
    Ok(())
}
