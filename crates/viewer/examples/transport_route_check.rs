//! Prove worker transport, character entry and durable task restart from a private bundle.
use glam::{Vec2, Vec3, Vec3Swizzles};
use world_core::authority::{Authority, Command, Request};
use world_host::{
    save::{Camera, SaveStore},
    transport::Client,
};
fn send(server: &mut Client, command: Command) -> Result<bool, String> {
    let packet = Request {
        sequence: server.next_sequence(),
        command,
    }
    .encode()?;
    server.receive(&packet)
}
fn walk_to(server: &mut Client, target: Vec3) -> Result<(), String> {
    for _ in 0..1800 {
        let delta = (target - server.state().unwrap().player.position).xz();
        if delta.length() < 1.2 {
            return Ok(());
        }
        server.step(
            Vec2::new(delta.x, -delta.y).normalize_or_zero(),
            0.,
            1. / 60.,
        )?;
        let feet = server.state().unwrap().player.position;
        let support = server
            .state()
            .unwrap()
            .collision
            .ground(feet.xz(), feet.y + 0.01)
            .ok_or("authority lost ground support")?;
        if (support.height - feet.y).abs() > 0.02
            || !server.state().unwrap().collision.can_stand(feet, 0.3)
        {
            return Err("authority left valid walkable ground".into());
        }
    }
    Err("standalone authority route blocked".into())
}
fn main() -> Result<(), String> {
    let path = std::env::args()
        .nth(1)
        .ok_or("transport_route_check <bundle> <private profile directory>")?;
    let root = std::env::args()
        .nth(2)
        .ok_or("missing private profile directory")?;
    let root = std::path::Path::new(&root);
    let bundle = asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&path))?;
    let center = bundle.terrain.bounds().ok_or("empty terrain")?.center();
    let build = || {
        Authority::new(
            world_core::collision::CollisionWorld::new(
                bundle
                    .terrain
                    .indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| t.map(|i| bundle.terrain.vertices[i as usize].position)),
            ),
            Vec2::new(center[0], center[2]),
        )
    };
    let store = SaveStore::new(root, bundle.zone);
    let mut server = Client::fixture(build()?, root.to_path_buf(), store.clone())?;
    let camera = Camera {
        yaw: 0.,
        pitch: 0.35,
        distance: 6.,
    };
    if send(&mut server, Command::Interact).is_ok() || server.save(&store, camera).is_ok() {
        return Err("host accepted gameplay before character entry".into());
    }
    if server.chat("Before entry".into()).is_ok() {
        return Err("chat bypassed character entry".into());
    }
    server.enter("Explorer".into())?;
    server.chat("Hello from the standalone world!".into())?;
    if server.snapshot().chat.messages[0].author != "Explorer" {
        return Err("chat lost host character identity".into());
    }
    let start = server.state().unwrap().player.position;
    send(&mut server, Command::Emote(world_core::emote::Kind::Wave))?;
    for _ in 0..30 {
        server.step(Vec2::ZERO, 0., 1. / 60.)?;
    }
    if server.state().unwrap().emote.unwrap().elapsed != 30
        || server.state().unwrap().player.position != start
    {
        return Err("worker emote did not preserve fixed-tick/position rules".into());
    }
    server.save(&store, camera)?;
    server.load(&store)?;
    if server.state().unwrap().emote.is_some() {
        return Err("load retained ephemeral emote".into());
    }
    let guide = server.state().unwrap().npcs[0].position;
    let scout = server.state().unwrap().npcs[1].position;
    if send(&mut server, Command::Interact)? {
        return Err("distant dialogue accepted".into());
    }
    walk_to(&mut server, guide)?;
    if !send(&mut server, Command::Interact)? {
        return Err("Guide interaction rejected".into());
    }
    send(&mut server, Command::CloseDialogue)?;
    walk_to(&mut server, scout)?;
    if !send(&mut server, Command::Practice)? {
        return Err("practice entry failed near Scout".into());
    }
    for _ in 0..3 {
        if !send(&mut server, Command::Attack)? {
            return Err("practice attack failed".into());
        }
        for _ in 0..60 {
            server.step(Vec2::ZERO, 0., 1. / 60.)?;
        }
    }
    if server.state().unwrap().practice.as_ref().unwrap().outcome
        != world_core::practice::Outcome::Won
    {
        return Err("practice was not won through host ticks".into());
    }
    send(&mut server, Command::Practice)?;
    server.save(&store, camera)?;
    let saved_round = server.state().unwrap().practice;
    server.load(&store)?;
    if server.state().unwrap().practice != saved_round {
        return Err("load lost persisted practice".into());
    }
    if !send(&mut server, Command::Interact)? {
        return Err("Scout interaction rejected".into());
    }
    server.save(&store, camera)?;
    let partial = store.read()?;
    drop(server);
    let mut restarted = Client::fixture(build()?, root.to_path_buf(), store.clone())?;
    if restarted.load(&store).is_ok() {
        return Err("host loaded gameplay before character selection".into());
    }
    restarted.enter(String::new())?;
    if restarted.load(&store)? != camera
        || restarted.state().unwrap().journey != partial.journey
        || restarted.state().unwrap().clock != partial.clock
    {
        return Err("host durable restart lost state".into());
    }
    walk_to(&mut restarted, guide)?;
    if !send(&mut restarted, Command::Interact)? || restarted.state().unwrap().journey.tokens() != 1
    {
        return Err("restarted trail completion failed".into());
    }
    send(&mut restarted, Command::CloseDialogue)?;
    send(&mut restarted, Command::Interact)?;
    if restarted.state().unwrap().journey.tokens() != 1 {
        return Err("duplicate reward".into());
    }
    send(&mut restarted, Command::CloseDialogue)?;
    if restarted
        .state()
        .unwrap()
        .inventory
        .count(world_core::inventory::Item::TrailToken)
        != 1
    {
        return Err("task inventory reward missing".into());
    }
    if !send(&mut restarted, Command::Exchange)? || send(&mut restarted, Command::Exchange)? {
        return Err("token exchange did not consume exactly once".into());
    }
    send(&mut restarted, Command::Interact)?;
    send(&mut restarted, Command::CloseDialogue)?;
    if restarted
        .state()
        .unwrap()
        .inventory
        .count(world_core::inventory::Item::TrailToken)
        != 0
    {
        return Err("repeat dialogue duplicated token".into());
    }
    if !send(&mut restarted, Command::ToggleWeapon)?
        || restarted.state().unwrap().inventory.strike_damage() != 25
    {
        return Err("earned blade could not be equipped".into());
    }
    restarted.save(&store, camera)?;
    let completed = store.read()?;
    let walked = restarted.state().unwrap().player.distance_walked;
    let sequence = restarted.next_sequence();
    drop(restarted);
    let mut final_host = Client::fixture(build()?, root.to_path_buf(), store.clone())?;
    final_host.enter(String::new())?;
    final_host.load(&store)?;
    if final_host.state().unwrap().journey.tokens() != 1
        || final_host.state().unwrap().clock != completed.clock
        || final_host.state().unwrap().inventory != completed.inventory
        || final_host.state().unwrap().progression != completed.progression
    {
        return Err("completed host restart lost reward/time".into());
    }
    if final_host.state().unwrap().inventory.strike_damage() != 25 {
        return Err("restart lost equipped blade".into());
    }
    walk_to(&mut final_host, scout)?;
    send(&mut final_host, Command::Practice)?;
    if !send(&mut final_host, Command::Attack)? {
        return Err("armed attack rejected".into());
    }
    for _ in 0..15 {
        final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
    }
    if final_host
        .state()
        .unwrap()
        .practice
        .as_ref()
        .unwrap()
        .enemy_hp
        != 35
    {
        return Err("persisted equipment did not affect host impact damage".into());
    }
    if final_host.state().unwrap().progression.wins != 1
        || final_host.state().unwrap().progression.xp() != 25
    {
        return Err("win reward missing or duplicated through restart".into());
    }
    final_host.save(&store, camera)?;
    let active = final_host.state().unwrap().practice;
    let progression = final_host.state().unwrap().progression;
    drop(final_host);
    let mut final_host = Client::fixture(build()?, root.to_path_buf(), store.clone())?;
    final_host.enter(String::new())?;
    final_host.load(&store)?;
    if final_host.state().unwrap().practice != active
        || final_host.state().unwrap().progression != progression
    {
        return Err("restart lost mid-swing combat".into());
    }
    let mut expected = active.unwrap();
    for _ in 0..90 {
        expected.tick(true);
        final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
        if final_host.state().unwrap().practice != Some(expected) {
            return Err("resumed combat repeated/skipped an impact".into());
        }
    }
    if !send(&mut final_host, Command::CastRestore)? {
        return Err("injured player could not cast Restore".into());
    }
    for _ in 0..20 {
        final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
    }
    final_host.save(&store, camera)?;
    let magic = final_host.state().unwrap().magic;
    let round = final_host.state().unwrap().practice;
    drop(final_host);
    let mut final_host = Client::fixture(build()?, root.to_path_buf(), store.clone())?;
    final_host.enter(String::new())?;
    final_host.load(&store)?;
    if final_host.state().unwrap().magic != magic || final_host.state().unwrap().practice != round {
        return Err("fresh host lost saved cast/HP".into());
    }
    for _ in 0..25 {
        final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
    }
    if final_host.state().unwrap().practice.unwrap().player_hp != 100
        || final_host.state().unwrap().magic.mana != 30
        || final_host.state().unwrap().magic.event != world_core::magic::Event::Restored
    {
        return Err("resumed spell did not heal exactly once with paid mana".into());
    }
    send(&mut final_host, Command::Practice)?;
    walk_to(&mut final_host, guide)?;
    let before = final_host.state().unwrap().clone();
    if !send(&mut final_host, Command::ChangeRole)?
        || final_host.state().unwrap().role != world_core::roles::Role::Guard
        || final_host.state().unwrap().magic != before.magic
        || final_host.state().unwrap().inventory != before.inventory
        || final_host.state().unwrap().progression != before.progression
    {
        return Err("Guide role change failed or changed resources".into());
    }
    final_host.save(&store, camera)?;
    drop(final_host);
    let mut final_host = Client::fixture(build()?, root.to_path_buf(), store.clone())?;
    final_host.enter(String::new())?;
    final_host.load(&store)?;
    if final_host.state().unwrap().role != world_core::roles::Role::Guard {
        return Err("fresh host lost Guard role".into());
    }
    walk_to(&mut final_host, scout)?;
    if !send(&mut final_host, Command::Practice)? || !send(&mut final_host, Command::Attack)? {
        return Err("Guard could not start and strike".into());
    }
    for _ in 0..75 {
        final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
    }
    if final_host.state().unwrap().practice.unwrap().enemy_hp != 30
        || final_host.state().unwrap().practice.unwrap().player_hp != 88
    {
        return Err("Guard blade impact or Scout counter incorrect".into());
    }
    let mana = final_host.state().unwrap().magic;
    if send(&mut final_host, Command::CastRestore)? || final_host.state().unwrap().magic != mana {
        return Err("Guard cast Restore or spent mana on rejection".into());
    }
    send(&mut final_host, Command::Practice)?;
    send(&mut final_host, Command::Practice)?;
    if final_host.state().unwrap().health.hp != 88
        || final_host.state().unwrap().practice.unwrap().player_hp != 88
    {
        return Err("new practice round refilled injuries".into());
    }
    send(&mut final_host, Command::Practice)?;
    if !send(&mut final_host, Command::Rest)? {
        return Err("injured Guard could not rest".into());
    }
    for _ in 0..119 {
        final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
    }
    final_host.save(&store, camera)?;
    let health = final_host.state().unwrap().health;
    drop(final_host);
    let mut final_host = Client::fixture(build()?, root.to_path_buf(), store.clone())?;
    final_host.enter(String::new())?;
    final_host.load(&store)?;
    if final_host.state().unwrap().health != health || health.resting != Some(119) {
        return Err("fresh host lost rest phase/injuries".into());
    }
    final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
    if final_host.state().unwrap().health.hp != 93 {
        return Err("rest resumed early/late".into());
    }
    send(&mut final_host, Command::Rest)?;
    walk_to(&mut final_host, guide)?;
    if !send(&mut final_host, Command::ChangeRole)? || !send(&mut final_host, Command::CastRestore)?
    {
        return Err("Medic could not heal persistent injuries outside combat".into());
    }
    for _ in 0..20 {
        final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
    }
    final_host.save(&store, camera)?;
    let magic = final_host.state().unwrap().magic;
    drop(final_host);
    let mut final_host = Client::fixture(build()?, root.to_path_buf(), store.clone())?;
    final_host.enter(String::new())?;
    final_host.load(&store)?;
    if final_host.state().unwrap().magic != magic {
        return Err("fresh host lost outside-combat cast".into());
    }
    for _ in 0..25 {
        final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
    }
    if final_host.state().unwrap().health.hp != 100
        || final_host.state().unwrap().magic.mana != magic.mana
    {
        return Err("outside-combat heal failed or mana recovered during cast".into());
    }
    final_host.save(&store, camera)?;
    // Reach the hostile through the same ground-checked input authority as play.
    send(&mut final_host, Command::Respawn)?;
    let home = final_host
        .state()
        .unwrap()
        .rival
        .ok_or("owned zone has no Rival home")?
        .home;
    for _ in 0..1200 {
        if final_host.state().unwrap().combat_target() == Some(world_core::rival::ID) {
            break;
        }
        let d = (home - final_host.state().unwrap().player.position).xz();
        final_host.step(Vec2::new(d.x, -d.y).normalize_or_zero(), 0., 1. / 60.)?;
    }
    if final_host.state().unwrap().combat_target() != Some(world_core::rival::ID) {
        return Err("Rival never engaged on owned route".into());
    }
    for _ in 0..90 {
        final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
    }
    if !send(&mut final_host, Command::Attack)? {
        return Err("Rival pursuit did not reach strike range".into());
    }
    for _ in 0..10 {
        final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
    }
    let mid = final_host.state().unwrap().practice;
    let actor = final_host.state().unwrap().rival.unwrap().record;
    let progress = final_host.state().unwrap().progression;
    final_host.save(&store, camera)?;
    drop(final_host);
    let mut final_host = Client::fixture(build()?, root.to_path_buf(), store.clone())?;
    final_host.enter(String::new())?;
    final_host.load(&store)?;
    if final_host.state().unwrap().practice != mid
        || final_host.state().unwrap().rival.unwrap().record != actor
    {
        return Err("restart lost Rival mid-swing/pursuit".into());
    }
    for _ in 0..5 {
        final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
    }
    if final_host.state().unwrap().practice.unwrap().enemy_hp != 55 {
        return Err("restored Rival impact was skipped/repeated".into());
    }
    for _ in 0..3 {
        for _ in 0..45 {
            final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
        }
        if !send(&mut final_host, Command::Attack)? {
            return Err("Rival follow-up strike rejected".into());
        }
        for _ in 0..15 {
            final_host.step(Vec2::ZERO, 0., 1. / 60.)?;
        }
    }
    if final_host.state().unwrap().rival.unwrap().record.phase != world_core::rival::Phase::Defeated
        || final_host.state().unwrap().progression.wins != progress.wins + 1
        || final_host.state().unwrap().health.hp >= 100
    {
        return Err("Rival victory/reward/injuries incorrect".into());
    }
    final_host.save(&store, camera)?;
    println!("Owned Rival approach/pursuit/mid-swing host restart/80HP defeat/one reward/persistent injuries passed.");
    println!("Persistent HP/new-round injuries/rest tick119 restart/heal tick120/outside-combat cast restart passed.");
    println!("Guard selection/restart/blade damage 30/Restore denial passed; mana and progression preserved.");
    println!("worker transport/persistent combat/equipment damage/character entry/durable task/restarts passed: {:.2}m walked, {} token, {} ticks, {} ordered requests",
        walked, final_host.state().unwrap().journey.tokens(),
        final_host.state().unwrap().clock.ticks(), sequence);
    println!(
        "training progress persisted: level {}, XP {}, wins {}",
        progression.level(),
        progression.xp(),
        progression.wins
    );
    Ok(())
}
