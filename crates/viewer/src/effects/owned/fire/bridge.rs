//! Bounded production candidate for one witnessed Fire cast, release, or tail.
//! The caller must separately stage the capsule and both actual controllers.
//! Live audio phases and unrelated running actions remain unsupported.
use super::super::{actor_context, Accepted, ActorId, ActorPose, Life, Owned};
use super::*;
use world_core::battle::{ResultPresentation, ResultTarget};
const MAGIC: &[u8; 8] = b"FOWN0003";
const MAX_BYTES: usize = 16 * 1024 * 1024;

/// Detached presentation. Its fields cannot be changed by the caller after
/// validation; publishing it performs no simulation, gameplay or audio work.
pub(crate) struct PendingFire {
    pub(super) owned: Owned,
}
fn map_life(
    value: &mut Option<holds::ActorHandle>,
    mapping: &BTreeMap<holds::ActorHandle, holds::ActorHandle>,
) -> Result<(), String> {
    if let Some(old) = *value {
        *value = Some(
            *mapping
                .get(&old)
                .ok_or("Fire remap has an unknown actor life")?,
        );
    }
    Ok(())
}
fn map_endpoint(
    endpoint: &mut vm::Endpoint,
    mapping: &BTreeMap<holds::ActorHandle, holds::ActorHandle>,
) -> Result<(), String> {
    match endpoint {
        vm::Endpoint::Actor(life) => map_life(life, mapping),
        vm::Endpoint::Proxy { actual, .. } => map_life(actual, mapping),
    }
}
fn remap_running(
    r: &mut super::super::Running,
    mapping: &BTreeMap<holds::ActorHandle, holds::ActorHandle>,
) -> Result<(), String> {
    map_life(&mut r.source_life, mapping)?;
    for hold in &mut r.holds {
        match &mut hold.kind {
            holds::Kind::Begin { actor, .. } | holds::Kind::BeginControl { actor, .. } => {
                *actor = *mapping.get(actor).ok_or("Fire hold actor is not bound")?;
            }
            _ => {}
        }
    }
    for reaction in &mut r.reactions {
        map_life(&mut reaction.recipient_life, mapping)?;
        map_life(&mut reaction.other_life, mapping)?;
    }
    for visibility in &mut r.visibility {
        map_life(&mut visibility.source_life, mapping)?;
    }
    for track in &mut r.tracks {
        map_life(&mut track.life, mapping)?;
    }
    let Some(action) = r.fire.as_mut() else {
        return if r.cast.is_some() {
            Ok(())
        } else {
            Err("Fire remap action missing".into())
        };
    };
    for op in &mut action.operations {
        map_endpoint(&mut op.source, mapping)?;
        map_endpoint(&mut op.target, mapping)?;
        if let vm::OperationKind::PrimaryResult(result) = &mut op.kind {
            map_life(&mut result.source.state, mapping)?;
            if let Some(actor) = &mut result.recipient {
                map_life(&mut actor.state, mapping)?;
            }
        }
    }
    for captured in action.captures.values_mut() {
        let actor = &mut captured.frame.snapshot.actor;
        *actor = *mapping.get(actor).ok_or("Fire proxy actor is not bound")?;
    }
    for clone in &mut action.clones {
        map_endpoint(&mut clone.source, mapping)?;
        map_endpoint(&mut clone.target, mapping)?;
    }
    Ok(())
}
fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend(v.to_le_bytes());
}
fn put_u64(out: &mut Vec<u8>, v: u64) {
    out.extend(v.to_le_bytes());
}
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
fn voice_owners(owned: &Owned) -> Result<BTreeMap<(u64, usize), usize>, String> {
    let mut allowed = BTreeMap::new();
    for r in &owned.running {
        let mut insert = |track| {
            if allowed.insert((r.instance, track), r.entry).is_some() {
                Err("duplicate Fire audio track")
            } else {
                Ok(())
            }
        };
        insert(usize::MAX)?;
        for track in &r.tracks {
            insert(track.audio_id)?;
        }
        if let Some(fire) = &r.fire {
            for clone in &fire.clones {
                insert(
                    super::AUDIO_BASE
                        .checked_add(clone.id)
                        .ok_or("Fire audio track overflow")?,
                )?;
            }
        }
    }
    Ok(allowed)
}
fn validate_callbacks(
    callbacks: &[crate::effects::voices::Key],
    owners: &BTreeMap<(u64, usize), usize>,
) -> Result<(), String> {
    if callbacks.len() > 256
        || callbacks
            .iter()
            .any(|&(instance, track, _)| !owners.contains_key(&(instance, track)))
    {
        return Err("Fire callback owner is not bound to the staged action".into());
    }
    Ok(())
}
pub(super) fn retained_audio_matches(
    voices: Option<&crate::effects::voices::CapturedFireVoices>,
    callbacks: &[crate::effects::voices::Key],
    key: crate::effects::voices::Key,
    entry: usize,
    wave: u32,
) -> bool {
    callbacks.contains(&key) || voices.is_some_and(|v| v.has_retained(key, entry, wave))
}
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self.at.checked_add(n).ok_or("Fire owner extent overflow")?;
        let v = self.bytes.get(self.at..end).ok_or("truncated Fire owner")?;
        self.at = end;
        Ok(v)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
}
pub(in crate::effects::owned) fn accepted(
    receipt: world_core::fire_witness::Receipt,
) -> Result<Accepted, String> {
    let world_core::fire_witness::Phase::Result {
        tick,
        amount,
        effect_b,
        ..
    } = receipt.phase
    else {
        return Err("Fire casting is not yet checkpointable".into());
    };
    let mut values = BTreeMap::new();
    if let Some(field) = effect_b {
        values.insert(0x2c, vm::Value::Unsigned(u32::from(field.value())));
    }
    values.insert(0x2d, vm::Value::Unsigned(u32::from(amount)));
    if amount > 0 {
        values.insert(0x28, vm::Value::Unsigned(0));
    }
    Ok(Accepted {
        category: 4,
        action: world_core::spellbook::Spell::Fire as u16,
        source: ActorId::Player,
        targets: vec![ActorId::Npc(receipt.target.actor)],
        variables: vec![values],
        presentations: vec![Some(ResultPresentation {
            target: ResultTarget::Npc(receipt.target.actor),
            effect_b,
        })],
        tick,
    })
}
fn frame_hash(frame: &Frame) -> Result<[u8; 32], String> {
    if frame.attachment.bones.len() > 256 || frame.attachment.points.len() > 128 {
        return Err("Fire frame exceeds pose bounds".into());
    }
    let mut data = b"FFRM0001".to_vec();
    put_u32(&mut data, frame.attachment.bones.len() as u32);
    put_u32(&mut data, frame.attachment.points.len() as u32);
    put_u32(&mut data, frame.capture.snapshot.actor.entity);
    put_u64(&mut data, frame.capture.snapshot.actor.generation);
    let mut floats = |values: &[f32]| -> Result<(), String> {
        for value in values {
            if !value.is_finite() {
                return Err("nonfinite Fire frame".into());
            }
            data.extend(value.to_bits().to_le_bytes());
        }
        Ok(())
    };
    floats(&frame.attachment.world.to_cols_array())?;
    floats(&[frame.attachment.size])?;
    for bone in frame.attachment.bones.iter() {
        floats(&bone.to_cols_array())?;
    }
    for point in frame.attachment.points.iter() {
        floats(&point.frame(Mat4::IDENTITY).to_cols_array())?;
    }
    let snapshot = &frame.capture.snapshot;
    floats(&snapshot.root.to_array())?;
    floats(&snapshot.orientation.to_array())?;
    floats(&snapshot.scale.to_array())?;
    for point in snapshot.points {
        floats(&point.to_array())?;
    }
    data.extend(frame.capture.pose_revision.to_le_bytes());
    match frame.capture.rig_identity {
        semantic::RigIdentity::Pc(identity) => {
            data.push(0);
            data.extend(identity);
        }
        semantic::RigIdentity::Creature(identity) => {
            data.push(1);
            data.extend(identity.to_le_bytes());
        }
    }
    Ok(asset_cache::external_decode::sha256(&data))
}
fn valid_cursors(r: &super::super::Running, age: u64) -> bool {
    r.next_sound <= r.sounds.len() && r.next_reaction <= r.reactions.len() && r.next_visibility <= r.visibility.len()
        && r.sounds[..r.next_sound].iter().all(|s| u64::from(s.at) <= age)
        && r.reactions[..r.next_reaction].iter().all(|s| u64::from(s.at) <= age)
        // The current weapon-visibility consumer only admits White casts;
        // Fire requests remain unconsumed for its entire live owner. Preserve
        // that unsupported policy and never manufacture visibility writes.
        && r.next_visibility == 0
}
pub(in crate::effects::owned) fn host_receipt(
    state: &world_core::authority::State,
) -> Result<Option<world_core::fire_witness::Receipt>, String> {
    let mut population = state.area_combat;
    let mut witness = state.fire_witness.clone();
    witness.observe_population(&mut population);
    if witness != state.fire_witness {
        return Err("Fire host life has pending mutation provenance".into());
    }
    let area = state.area.as_ref().map_or(0, |a| a.identity());
    witness.validate_bound(area, &population, state.clock.ticks())?;
    witness.validate_cast(state.real_magic)?;
    Ok(witness.receipt())
}
impl Owned {
    /// Capture only the witnessed Black casting/release owners at one serviced
    /// host boundary. Unsupported owners or retained backend audio refuse.
    pub(crate) fn capture_fire(
        &self,
        state: &world_core::authority::State,
        poses: &[ActorPose],
    ) -> Result<Option<Vec<u8>>, String> {
        self.capture_fire_fenced(state, poses, None)
    }
    pub(crate) fn capture_fire_fenced(
        &self,
        state: &world_core::authority::State,
        poses: &[ActorPose],
        voices: Option<&crate::effects::voices::CapturedFireVoices>,
    ) -> Result<Option<Vec<u8>>, String> {
        let Some(receipt) = host_receipt(state)? else {
            return Ok(None);
        };
        if !self.fire_normal_visible
            || voices.is_some_and(|snapshot| !snapshot.matches_live(&self.voices))
            || (self.voices.has_live()
                && voices.is_none_or(|snapshot| !snapshot.matches_live(&self.voices)))
            || !self.reaction_requests.is_empty()
            || !self.haptic_requests.is_empty()
        {
            return Err("Fire owner has active audio or pending callbacks".into());
        }
        let now = state.clock.ticks();
        if self.fire_tick != Some(now) || self.last_tick != Some(now) {
            return Err("Fire has unserviced host ticks".into());
        }
        if let Some(voices) = voices {
            voices.validate_owners(&voice_owners(self)?)?;
        }
        let callbacks = self.voices.pending_callbacks();
        validate_callbacks(callbacks, &voice_owners(self)?)?;
        if voices.is_some_and(|v| callbacks.iter().any(|key| v.contains_key(*key))) {
            return Err("Fire callback still owns a live voice".into());
        }
        let src = self
            .lives
            .iter()
            .find(|life| life.id == ActorId::Player)
            .ok_or("Fire source life unavailable")?;
        let dst = self
            .lives
            .iter()
            .find(|life| life.id == ActorId::Npc(receipt.target.actor))
            .ok_or("Fire target life unavailable")?;
        if src.handle == dst.handle
            || src.handle.entity != 0
            || dst.handle.entity != receipt.target.actor
            || src.handle.generation == 0
            || dst.handle.generation == 0
            || poses.iter().filter(|p| p.id == src.id).count() != 1
            || poses.iter().filter(|p| p.id == dst.id).count() != 1
            || !poses
                .iter()
                .any(|p| p.id == src.id && p.generation == src.base)
            || !poses
                .iter()
                .any(|p| p.id == dst.id && p.generation == dst.base)
        {
            return Err("Fire live actor binding unavailable".into());
        }
        let mut result_owner = None;
        let mut cast_owner = None;
        for running in &self.running {
            if running.host_fire_action != Some(receipt.action)
                || running.source_life != Some(src.handle)
            {
                return Err("Fire owner has unrelated running actions".into());
            }
            if running.fire.is_some()
                && running.cast.is_none()
                && result_owner.replace(running).is_none()
            {
                continue;
            }
            if running.cast.is_some()
                && running.fire.is_none()
                && cast_owner.replace(running).is_none()
            {
                continue;
            }
            return Err("duplicate or unsupported Fire owner".into());
        }
        let result_expected = matches!(
            receipt.phase,
            world_core::fire_witness::Phase::Result { .. }
        );
        if result_owner.is_some() != result_expected || (!result_expected && cast_owner.is_none()) {
            return Err("Fire owner does not match witnessed phase".into());
        }
        if result_owner
            .zip(cast_owner)
            .is_some_and(|(result, cast)| result.instance == cast.instance)
        {
            return Err("duplicate Fire owner instance".into());
        }
        validate_live_holds(self, now, src.handle, dst.handle)?;
        let fresh = publish(poses, &self.lives, now);
        let src_hash = frame_hash(
            self.fire_published
                .get(&src.handle)
                .ok_or("Fire source frame unavailable")?,
        )?;
        let dst_hash = frame_hash(
            self.fire_published
                .get(&dst.handle)
                .ok_or("Fire target frame unavailable")?,
        )?;
        if src_hash
            != frame_hash(
                fresh
                    .get(&src.handle)
                    .ok_or("Fire source pose unsupported")?,
            )?
            || dst_hash
                != frame_hash(
                    fresh
                        .get(&dst.handle)
                        .ok_or("Fire target pose unsupported")?,
                )?
        {
            return Err("Fire published frames differ from staged controllers".into());
        }
        let result = result_owner
            .map(|owner| encode_result_owner(self, owner, receipt, now, voices, callbacks))
            .transpose()?
            .unwrap_or_default();
        let cast = cast_owner
            .map(|owner| encode_cast_owner(self, owner, receipt, now, voices, callbacks))
            .transpose()?
            .unwrap_or_default();
        let mut out = Vec::new();
        out.extend(MAGIC);
        out.extend(asset_cache::external_decode::sha256(&self.cache.encode()?));
        for value in [
            receipt.action,
            receipt.source.serial,
            receipt.target.serial,
            now,
            src.handle.generation,
            dst.handle.generation,
        ] {
            put_u64(&mut out, value);
        }
        out.extend(src_hash);
        out.extend(dst_hash);
        put_u32(&mut out, callbacks.len() as u32);
        for &(instance, track, particle) in callbacks {
            put_u64(&mut out, instance);
            put_u64(
                &mut out,
                u64::try_from(track).map_err(|_| "Fire callback track overflow")?,
            );
            put_u32(&mut out, particle);
        }
        put_u32(
            &mut out,
            u32::try_from(result.len()).map_err(|_| "Fire result body too large")?,
        );
        out.extend(result);
        put_u32(
            &mut out,
            u32::try_from(cast.len()).map_err(|_| "Black cast body too large")?,
        );
        out.extend(cast);
        if out.len() > MAX_BYTES - 32 {
            return Err("Fire owner exceeds bound".into());
        }
        let hash = asset_cache::external_decode::sha256(&out);
        out.extend(hash);
        Ok(Some(out))
    }
}
fn validate_live_holds(
    owned: &Owned,
    now: u64,
    source: holds::ActorHandle,
    target: holds::ActorHandle,
) -> Result<(), String> {
    let mut rebuilt = holds::Book::default();
    rebuilt.reconcile_actors(owned.lives.iter().map(|life| life.handle));
    let mut events = Vec::new();
    for running in &owned.running {
        rebuilt.register_instance(running.instance);
        for (order, event) in running.holds.iter().enumerate() {
            if matches!(event.kind, holds::Kind::Begin { actor, .. } | holds::Kind::BeginControl { actor, .. } if actor != source && actor != target)
            {
                return Err("Fire hold references an unsupported actor life".into());
            }
            let at = running.accepted.tick.saturating_add(u64::from(event.at));
            if at <= now {
                events.push((at, running.instance, order, *event));
            }
        }
    }
    events.sort_by_key(|(at, instance, order, _)| (*at, *instance, *order));
    let mut clock = events.first().map_or(now, |event| event.0);
    for (at, instance, _, event) in events {
        if at > clock {
            rebuilt.advance((at - clock) as f32)?;
            clock = at;
        }
        rebuilt.apply(instance, event);
    }
    if now > clock {
        rebuilt.advance((now - clock) as f32)?;
    }
    if owned
        .lives
        .iter()
        .any(|life| rebuilt.state(life.handle) != owned.hold_book.state(life.handle))
    {
        return Err("Fire hold state differs from retained schedules".into());
    }
    Ok(())
}
fn encode_result_owner(
    owned: &Owned,
    running: &super::super::Running,
    receipt: world_core::fire_witness::Receipt,
    now: u64,
    voices: Option<&crate::effects::voices::CapturedFireVoices>,
    callbacks: &[crate::effects::voices::Key],
) -> Result<Vec<u8>, String> {
    let expected = accepted(receipt)?;
    let action = running.fire.as_ref().ok_or("Fire release missing")?;
    let age = now
        .checked_sub(expected.tick)
        .ok_or("Fire result is in future")?;
    if running.accepted != expected
        || running.cast.is_some()
        || !running.tracks.is_empty()
        || running.mute_initial_audio
        || running.instance == 0
        || running.instance == u64::MAX
        || !valid_cursors(running, age)
        || age
            >= u64::from(
                owned
                    .cache
                    .entries
                    .get(running.entry)
                    .ok_or("Fire cache entry missing")?
                    .window,
            )
        || u16::try_from(age).ok() != action.last_age
    {
        return Err("Fire result owner or cursor mismatch".into());
    }
    let body = action.checkpoint_with_audio(
        &owned.cache,
        running.entry,
        running.instance,
        &owned.fire_published,
        &owned.fire_colors,
        voices,
        callbacks,
    )?;
    let mut out = b"FRES0001".to_vec();
    out.extend(schedule_hash(running)?);
    put_u64(&mut out, running.instance);
    for cursor in [
        running.next_sound,
        running.next_reaction,
        running.next_visibility,
    ] {
        put_u32(
            &mut out,
            u32::try_from(cursor).map_err(|_| "Fire cursor overflow")?,
        );
    }
    out.push(u8::from(running.visibility_live));
    out.extend([0; 3]);
    put_u32(
        &mut out,
        u32::try_from(body.len()).map_err(|_| "Fire result body overflow")?,
    );
    out.extend(body);
    Ok(out)
}

fn schedule_hash(r: &super::super::Running) -> Result<[u8; 32], String> {
    if r.holds.len() > 4096
        || r.sounds.len() > 4096
        || r.reactions.len() > 4096
        || r.visibility.len() > 4096
    {
        return Err("Fire schedule exceeds bounds".into());
    }
    fn life(out: &mut Vec<u8>, value: Option<holds::ActorHandle>) {
        if let Some(v) = value {
            out.push(1);
            put_u32(out, v.entity);
            put_u64(out, v.generation);
        } else {
            out.push(0);
        }
    }
    let mut out = b"FSCH0001".to_vec();
    if r.tracks.len() > 256 {
        return Err("Fire track count exceeds bounds".into());
    }
    match &r.cast {
        None => out.push(0),
        Some(cast) => {
            out.push(1);
            out.extend(cast.view.spell.to_le_bytes());
            put_u64(&mut out, cast.view.start);
            out.push(u8::from(cast.ended));
        }
    }
    put_u32(&mut out, r.tracks.len() as u32);
    for track in &r.tracks {
        put_u32(
            &mut out,
            u32::try_from(track.audio_id).map_err(|_| "Fire track ID overflow")?,
        );
        out.push(track.flags);
        match track.target {
            ActorId::Player => out.push(0),
            ActorId::Npc(id) => {
                out.push(1);
                put_u32(&mut out, id);
            }
            ActorId::Companion(member) => {
                out.push(2);
                out.push(member as u8);
            }
        }
        life(&mut out, track.life);
        let launches = track.schedule.launches();
        let stops = track.schedule.stops();
        let handoffs = track.schedule.handoffs();
        if launches.len() > 4096 || stops.len() > 4096 || handoffs.len() > 4096 {
            return Err("Fire track schedule exceeds bounds".into());
        }
        put_u32(&mut out, launches.len() as u32);
        for launch in launches {
            out.extend(launch.at().to_le_bytes());
            out.extend(launch.duration().to_le_bytes());
            put_u32(&mut out, launch.generator() as u32);
        }
        put_u32(&mut out, stops.len() as u32);
        for (at, generator) in stops {
            out.extend(at.to_le_bytes());
            out.extend(generator.to_le_bytes());
        }
        put_u32(&mut out, handoffs.len() as u32);
        for handoff in handoffs {
            out.extend(handoff.at().to_le_bytes());
            put_u32(&mut out, handoff.from() as u32);
            put_u32(&mut out, handoff.to() as u32);
        }
        match &track.commands {
            None => out.push(0),
            Some(commands) => {
                if commands.len() > 4096 {
                    return Err("Fire track commands exceed bounds".into());
                }
                out.push(1);
                put_u32(&mut out, commands.len() as u32);
                for command in commands {
                    out.extend(command.at.to_le_bytes());
                    match command.op {
                        px::ActionOp::Launch {
                            generator,
                            duration,
                        } => {
                            out.push(0);
                            out.extend(generator.to_le_bytes());
                            out.extend(duration.to_le_bytes());
                        }
                        px::ActionOp::SoftStop(generator) => {
                            out.push(1);
                            out.extend(generator.to_le_bytes());
                        }
                        px::ActionOp::HardStop(generator) => {
                            out.push(2);
                            out.extend(generator.to_le_bytes());
                        }
                    }
                }
            }
        }
    }
    match r.release_hook {
        Some(name) => {
            out.push(1);
            out.extend(name);
        }
        None => out.push(0),
    }
    put_u32(&mut out, r.holds.len() as u32);
    for e in &r.holds {
        put_u32(&mut out, e.at);
        out.extend(e.owner.to_le_bytes());
        match e.kind {
            holds::Kind::Begin { actor, remaining }
            | holds::Kind::BeginControl { actor, remaining } => {
                if !remaining.is_finite() {
                    return Err("nonfinite Fire hold".into());
                }
                out.push(if matches!(e.kind, holds::Kind::Begin { .. }) {
                    0
                } else {
                    1
                });
                life(&mut out, Some(actor));
                put_u32(&mut out, remaining.to_bits());
            }
            holds::Kind::Suspend => out.push(2),
            holds::Kind::Resume => out.push(3),
            holds::Kind::Destroy => out.push(4),
        }
    }
    put_u32(&mut out, r.sounds.len() as u32);
    for s in &r.sounds {
        out.extend(s.at.to_le_bytes());
        put_u32(&mut out, s.wave);
        out.push(u8::from(s.swapped));
        put_u32(
            &mut out,
            u32::try_from(s.target).map_err(|_| "Fire sound target overflow")?,
        );
        out.push(match s.anchor {
            vm::SoundAnchor::SchedulerSource => 0,
            vm::SoundAnchor::SchedulerTarget => 1,
            vm::SoundAnchor::NearestRetainedTarget => 2,
            vm::SoundAnchor::NonSpatial => 3,
        });
    }
    put_u32(&mut out, r.reactions.len() as u32);
    for x in &r.reactions {
        out.extend(x.at.to_le_bytes());
        put_u32(&mut out, x.recipient);
        put_u32(&mut out, x.other);
        life(&mut out, x.recipient_life);
        life(&mut out, x.other_life);
        match x.actor {
            None => out.push(0),
            Some(a) => {
                out.push(1);
                out.extend([
                    u8::from(a.state_backed),
                    u8::from(a.suppressed),
                    u8::from(a.excluded),
                    u8::from(a.alternate),
                ]);
            }
        }
        match x.category {
            None => out.push(0),
            Some(value) => {
                out.push(1);
                out.push(value);
            }
        }
        out.push(x.slot);
        out.extend(x.authored_duration.to_le_bytes());
        if x.fields.len() > 64 {
            return Err("Fire reaction fields exceed bound".into());
        }
        put_u32(&mut out, x.fields.len() as u32);
        for field in &x.fields {
            put_u32(&mut out, *field);
        }
    }
    put_u32(&mut out, r.visibility.len() as u32);
    for x in &r.visibility {
        out.extend(x.at.to_le_bytes());
        put_u32(&mut out, x.source);
        life(&mut out, x.source_life);
        out.push(x.tag);
        out.push(u8::from(x.hide));
        out.extend(x.status_filter.to_le_bytes());
    }
    Ok(asset_cache::external_decode::sha256(&out))
}

#[allow(clippy::too_many_arguments)] // Restore staging carries every independent owner.
fn decode_result_owner(
    detached: &mut Owned,
    body: &[u8],
    receipt: world_core::fire_witness::Receipt,
    now: u64,
    poses: &[ActorPose],
    frames: &BTreeMap<holds::ActorHandle, Frame>,
    voices: Option<&crate::effects::voices::CapturedFireVoices>,
    callbacks: &[crate::effects::voices::Key],
) -> Result<(), String> {
    let mut rd = Reader { bytes: body, at: 0 };
    if rd.take(8)? != b"FRES0001" {
        return Err("invalid Fire result owner version".into());
    }
    let schedule = rd.take(32)?.to_vec();
    let instance = rd.u64()?;
    let next_sound = rd.u32()? as usize;
    let next_reaction = rd.u32()? as usize;
    let next_visibility = rd.u32()? as usize;
    let flags = rd.take(4)?;
    if flags[0] > 1 || flags[1..] != [0; 3] || instance == 0 || instance == u64::MAX {
        return Err("invalid Fire result flags".into());
    }
    let n = rd.u32()? as usize;
    if n == 0 || n > MAX_BYTES || rd.at.checked_add(n) != Some(body.len()) {
        return Err("invalid Fire result extent".into());
    }
    let bytes = rd.take(n)?;
    let expected = accepted(receipt)?;
    detached.next_instance = instance;
    detached.add_mode(expected.clone(), poses, false);
    if detached.running.len() != 1 {
        return Err("Fire result program unavailable".into());
    }
    let running = &mut detached.running[0];
    if running.accepted != expected
        || running.instance != instance
        || running.cast.is_some()
        || !running.tracks.is_empty()
        || schedule_hash(running)? != schedule.as_slice()
    {
        return Err("Fire result schedule mismatch".into());
    }
    let operations = running
        .fire
        .as_ref()
        .ok_or("Fire result program missing")?
        .operations
        .clone();
    let decoded = checkpoint::decode_candidate_with_audio(
        bytes,
        &detached.cache,
        running.entry,
        instance,
        operations,
        frames,
        voices,
        callbacks,
    )?;
    let age = now
        .checked_sub(expected.tick)
        .ok_or("Fire result age underflow")?;
    let expected_seed = expected.tick
        ^ (u64::from(expected.action) << 16)
        ^ u64::from(actor_context(expected.source).entity);
    if decoded.action.seed != expected_seed
        || age >= u64::from(detached.cache.entries[running.entry].window)
        || u16::try_from(age).ok() != decoded.action.last_age
    {
        return Err("Fire result service age mismatch".into());
    }
    running.fire = Some(decoded.action);
    running.host_fire_action = Some(receipt.action);
    running.next_sound = next_sound;
    running.next_reaction = next_reaction;
    running.next_visibility = next_visibility;
    running.visibility_live = flags[0] != 0;
    if !valid_cursors(running, age) {
        return Err("Fire result cue cursor mismatch".into());
    }
    detached.fire_colors = decoded.colors;
    Ok(())
}
impl Owned {
    /// Validate and construct into a new detached namespace. The caller stages
    /// both real controllers and verifies the host/capsule before publication.
    pub(crate) fn stage_fire_restore(
        &self,
        bytes: &[u8],
        state: &world_core::authority::State,
        poses: &[ActorPose],
    ) -> Result<PendingFire, String> {
        self.stage_fire_restore_fenced(bytes, state, poses, None)
    }
    pub(crate) fn stage_fire_restore_fenced(
        &self,
        bytes: &[u8],
        state: &world_core::authority::State,
        poses: &[ActorPose],
        voices: Option<&crate::effects::voices::CapturedFireVoices>,
    ) -> Result<PendingFire, String> {
        if !self.running.is_empty()
            || !self.lives.is_empty()
            || self.seen.is_some()
            || self.last_tick.is_some()
            || self.scene.is_some()
            || self.fire_tick.is_some()
            || !self.fire_published.is_empty()
            || self.voices.has_uncheckpointed_state()
            || !self.reaction_requests.is_empty()
            || !self.haptic_requests.is_empty()
        {
            return Err("Fire restore requires a fresh detached Owned destination".into());
        }
        if !self.fire_normal_visible {
            return Err("Fire normal-visible capability unavailable".into());
        }
        if bytes.len() < 192 || bytes.len() > MAX_BYTES {
            return Err("invalid Fire owner extent".into());
        }
        let end = bytes.len() - 32;
        if asset_cache::external_decode::sha256(&bytes[..end]) != bytes[end..] {
            return Err("Fire owner checksum mismatch".into());
        }
        let mut rd = Reader {
            bytes: &bytes[..end],
            at: 0,
        };
        if rd.take(8)? != MAGIC
            || rd.take(32)? != asset_cache::external_decode::sha256(&self.cache.encode()?)
        {
            return Err("Fire owner cache mismatch".into());
        }
        let action_id = rd.u64()?;
        let player_serial = rd.u64()?;
        let target_serial = rd.u64()?;
        let saved_tick = rd.u64()?;
        let source_generation = rd.u64()?;
        let target_generation = rd.u64()?;
        let source_hash = rd.take(32)?.to_vec();
        let target_hash = rd.take(32)?.to_vec();
        let callback_count = rd.u32()? as usize;
        if callback_count > 256 {
            return Err("Fire callback count exceeds bound".into());
        }
        let mut callbacks = Vec::with_capacity(callback_count);
        for _ in 0..callback_count {
            callbacks.push((
                rd.u64()?,
                usize::try_from(rd.u64()?).map_err(|_| "Fire callback track overflow")?,
                rd.u32()?,
            ));
        }
        let result_len = rd.u32()? as usize;
        if result_len > MAX_BYTES {
            return Err("Fire result extent exceeds bound".into());
        }
        let result = rd.take(result_len)?;
        let cast_len = rd.u32()? as usize;
        if cast_len > MAX_BYTES {
            return Err("Black cast extent exceeds bound".into());
        }
        let cast = rd.take(cast_len)?;
        if rd.at != end {
            return Err("trailing Fire owner bytes".into());
        }
        let receipt = host_receipt(state)?.ok_or("saved Fire host receipt unavailable")?;
        if receipt.action != action_id
            || receipt.source.serial != player_serial
            || receipt.target.serial != target_serial
            || state.clock.ticks() != saved_tick
            || source_generation == 0
            || target_generation == 0
            || source_generation == target_generation
            || matches!(
                receipt.phase,
                world_core::fire_witness::Phase::Result { .. }
            ) == result.is_empty()
            || (result.is_empty() && cast.is_empty())
        {
            return Err("Fire host receipt, phase, life or clock mismatch".into());
        }
        let source_id = ActorId::Player;
        let target_id = ActorId::Npc(receipt.target.actor);
        let one = |id| -> Result<&ActorPose, String> {
            let mut matches = poses.iter().filter(|p| p.id == id);
            let pose = matches.next().ok_or("Fire staged pose unavailable")?;
            if matches.next().is_some() || pose.generation == 0 {
                return Err("ambiguous Fire staged pose".into());
            }
            Ok(pose)
        };
        let source = one(source_id)?;
        let target = one(target_id)?;
        let mut detached = Self {
            cache: self.cache.clone(),
            fire_normal_visible: self.fire_normal_visible,
            root_points: self.root_points.clone(),
            running: Vec::new(),
            seen: None,
            last_tick: None,
            scene: None,
            lives: Vec::new(),
            hold_book: Default::default(),
            next_instance: 1,
            voices: Default::default(),
            reaction_requests: Vec::new(),
            haptic_requests: Vec::new(),
            fire_tick: None,
            fire_published: BTreeMap::new(),
            fire_colors: Default::default(),
            transfers: Default::default(),
            abilities: Vec::new(),
            held: Vec::new(),
            other: None,
        };
        for (id, pose, entity, generation) in [
            (source_id, source, 0, source_generation),
            (target_id, target, receipt.target.actor, target_generation),
        ] {
            detached.lives.push(Life {
                id,
                race: pose.race,
                base: pose.generation,
                handle: holds::ActorHandle { entity, generation },
                authored_stone_ordinary: pose.authored_stone_ordinary,
                reaction_state: pose.reaction_state,
                external_control_holds: pose.reaction_control_holds,
            });
        }
        let frames = publish(poses, &detached.lives, saved_tick);
        let source_handle = detached.lives[0].handle;
        let target_handle = detached.lives[1].handle;
        if frame_hash(
            frames
                .get(&source_handle)
                .ok_or("Fire staged source unsupported")?,
        )? != source_hash.as_slice()
            || frame_hash(
                frames
                    .get(&target_handle)
                    .ok_or("Fire staged target unsupported")?,
            )? != target_hash.as_slice()
        {
            return Err("Fire staged frame/rig mismatch".into());
        }
        if !result.is_empty() {
            decode_result_owner(
                &mut detached,
                result,
                receipt,
                saved_tick,
                poses,
                &frames,
                voices,
                &callbacks,
            )?;
        }
        if !cast.is_empty() {
            decode_cast_owner(
                &mut detached,
                cast,
                receipt,
                saved_tick,
                poses,
                voices,
                &callbacks,
            )?;
        }
        detached.running.sort_by_key(|running| running.instance);
        if detached
            .running
            .windows(2)
            .any(|rows| rows[0].instance == rows[1].instance)
        {
            return Err("duplicate Fire instance".into());
        }
        if let Some(voices) = voices {
            voices.validate_owners(&voice_owners(&detached)?)?;
        }
        validate_callbacks(&callbacks, &voice_owners(&detached)?)?;
        if voices.is_some_and(|v| callbacks.iter().any(|key| v.contains_key(*key))) {
            return Err("Fire callback conflicts with staged voice".into());
        }
        detached.voices.set_pending_callbacks(callbacks)?;
        // Authenticate every old local reference before obtaining new local IDs.
        let mut excluded: Vec<_> = poses.iter().map(|pose| pose.generation).collect();
        excluded.extend([source_generation, target_generation]);
        let new_source = crate::effects::allocate_actor_generation(&excluded)?;
        excluded.push(new_source);
        let new_target = crate::effects::allocate_actor_generation(&excluded)?;
        let map = BTreeMap::from([
            (
                source_handle,
                holds::ActorHandle {
                    entity: source_handle.entity,
                    generation: new_source,
                },
            ),
            (
                target_handle,
                holds::ActorHandle {
                    entity: target_handle.entity,
                    generation: new_target,
                },
            ),
        ]);
        for running in &mut detached.running {
            remap_running(running, &map)?;
        }
        let colors: BTreeMap<_, _> = detached
            .fire_colors
            .actor_handles()
            .map(|old| {
                map.get(&old)
                    .copied()
                    .map(|new| (old, new))
                    .ok_or("Fire color actor is not bound")
            })
            .collect::<Result<_, _>>()?;
        detached.fire_colors.rebind_actors(&colors)?;
        for life in &mut detached.lives {
            life.handle = *map
                .get(&life.handle)
                .ok_or("Fire live actor is not bound")?;
        }
        detached.fire_published = publish(poses, &detached.lives, saved_tick);
        detached.fire_tick = Some(saved_tick);
        detached.scene = Some(state.area.as_ref().map_or(0, |area| area.binding().scene));
        detached.seen = state.battle.entries().back().map(|entry| entry.sequence);
        detached.last_tick = Some(saved_tick);
        detached.next_instance = detached
            .running
            .iter()
            .map(|r| r.instance)
            .max()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("Fire instance exhausted")?;
        detached.rebuild_holds(saved_tick);
        Ok(PendingFire { owned: detached })
    }
}

impl PendingFire {
    /// Attach the separately validated, detached worker-owner mapping before
    /// either candidate is published. A staged Owned starts with no voices.
    pub(crate) fn attach_voices(
        &mut self,
        mut voices: crate::effects::voices::Voices,
    ) -> Result<(), String> {
        if self.owned.voices.has_live() {
            return Err("Fire destination already owns voices".into());
        }
        voices.set_pending_callbacks(self.owned.voices.take_pending_callbacks())?;
        self.owned.voices = voices;
        Ok(())
    }
    /// Consume a fully staged candidate; no service or audio is submitted.
    pub(in crate::effects) fn publish(self) -> Owned {
        self.owned
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pending_audio_callbacks_require_a_known_action_track_and_are_ordered() {
        let owners = BTreeMap::from([((7, 2), 4)]);
        let callbacks = vec![(7, 2, 9), (7, 2, 4)];
        assert!(validate_callbacks(&callbacks, &owners).is_ok());
        assert!(!retained_audio_matches(None, &callbacks, (7, 2, 3), 4, 55));
        assert!(retained_audio_matches(None, &callbacks, (7, 2, 9), 4, 55));
        assert!(validate_callbacks(&[(7, 3, 9)], &owners).is_err());
        assert!(validate_callbacks(&vec![(7, 2, 9); 257], &owners).is_err());
    }
    #[test]
    fn fire_endpoint_remap_rejects_unknown_lives_and_preserves_proxy_identity() {
        let old = holds::ActorHandle {
            entity: 7,
            generation: 2,
        };
        let new = holds::ActorHandle {
            entity: 7,
            generation: 20,
        };
        let map = BTreeMap::from([(old, new)]);
        let mut endpoint = vm::Endpoint::Proxy {
            serial: 9,
            actual: Some(old),
        };
        map_endpoint(&mut endpoint, &map).unwrap();
        assert_eq!(
            endpoint,
            vm::Endpoint::Proxy {
                serial: 9,
                actual: Some(new)
            }
        );
        let mut unknown = vm::Endpoint::Actor(Some(holds::ActorHandle {
            entity: 7,
            generation: 3,
        }));
        assert!(map_endpoint(&mut unknown, &map).is_err());
    }
}

fn cast_accepted(receipt: world_core::fire_witness::Receipt) -> Accepted {
    Accepted {
        category: super::super::CAST_CATEGORY,
        action: super::super::CastFamily::Black as u16,
        source: ActorId::Player,
        targets: vec![ActorId::Player],
        variables: vec![BTreeMap::new()],
        presentations: vec![None],
        tick: receipt.paid_tick,
    }
}
pub(in crate::effects::owned) fn track_roots(
    track: &super::super::Track,
) -> Result<Vec<u16>, String> {
    if let Some(roots) = &track.cancelled_roots {
        return roots.clone();
    }
    let mut roots = Vec::new();
    for launch in track.schedule.launches() {
        roots.push(u16::try_from(launch.generator()).map_err(|_| "Black generator overflow")?);
    }
    if let Some(commands) = &track.commands {
        for command in commands {
            if let px::ActionOp::Launch { generator, .. } = command.op {
                roots.push(generator);
            }
        }
    }
    roots.sort_unstable();
    roots.dedup();
    if roots.len() > 256 {
        return Err("Black generator roots exceed bounds".into());
    }
    Ok(roots)
}
fn encode_cast_owner(
    owned: &Owned,
    r: &super::super::Running,
    receipt: world_core::fire_witness::Receipt,
    now: u64,
    voices: Option<&crate::effects::voices::CapturedFireVoices>,
    callbacks: &[crate::effects::voices::Key],
) -> Result<Vec<u8>, String> {
    let owner = r.cast.as_ref().ok_or("Black cast owner missing")?;
    let should_end = !matches!(receipt.phase, world_core::fire_witness::Phase::Casting);
    if r.accepted != cast_accepted(receipt)
        || owner.view.source != ActorId::Player
        || owner.view.spell != world_core::spellbook::Spell::Fire as u16
        || owner.view.start != receipt.paid_tick
        || owner.ended != should_end
        || r.host_fire_action != Some(receipt.action)
        || r.fire.is_some()
        || r.instance == 0
        || r.instance == u64::MAX
        || r.tracks.len() > 256
    {
        return Err("Black cast owner/receipt mismatch".into());
    }
    let age = now
        .checked_sub(receipt.paid_tick)
        .ok_or("Black cast starts in future")?;
    if age
        >= u64::from(
            owned
                .cache
                .entries
                .get(r.entry)
                .ok_or("Black cast cache missing")?
                .window,
        )
        || !valid_cursors(r, age)
    {
        return Err("Black cast age or cue cursors unsupported".into());
    }
    let source = r.source_life.ok_or("Black cast source life missing")?;
    let entry = &owned.cache.entries[r.entry];
    let desired = u32::try_from(age + 1).map_err(|_| "Black cast age overflow")?;
    let mut out = b"BCOWN001".to_vec();
    put_u64(&mut out, r.instance);
    out.push(u8::from(owner.ended));
    out.extend([0; 3]);
    out.extend(schedule_hash(r)?);
    for cursor in [r.next_sound, r.next_reaction, r.next_visibility] {
        put_u32(
            &mut out,
            u32::try_from(cursor).map_err(|_| "Black cast cursor overflow")?,
        );
    }
    out.push(u8::from(r.visibility_live));
    out.push(u8::from(r.mute_initial_audio));
    out.extend([0; 2]);
    put_u32(&mut out, r.tracks.len() as u32);
    for track in &r.tracks {
        if track.target != ActorId::Player || track.life != Some(source) || track.flags & !1 != 0 {
            return Err("Black cast track actor mismatch".into());
        }
        let tick = track.simulation.tick();
        if tick > desired || desired - tick > 1 {
            return Err("Black cast track has unretained pose history".into());
        }
        for sound in track.simulation.retained_sounds(&entry.particles)? {
            if !retained_audio_matches(
                voices,
                callbacks,
                (r.instance, track.audio_id, sound.particle),
                r.entry,
                sound.wave,
            ) {
                return Err("Black cast retained sound lacks fenced audio owner".into());
            }
        }
        put_u32(
            &mut out,
            u32::try_from(track.audio_id).map_err(|_| "Black track ID overflow")?,
        );
        out.push(u8::from(track.mute_initial_audio));
        out.extend([0; 3]);
        put_u32(&mut out, tick);
        let body = if tick == 0 {
            if track.last_source.is_some() {
                return Err("unstarted Black track has source history".into());
            }
            Vec::new()
        } else {
            let last = track
                .last_source
                .as_ref()
                .ok_or("Black track last source missing")?;
            let pose = px::Pose {
                world: last.world,
                bones: &last.bones,
                size: last.size,
                light: last.light,
                ground: None,
            };
            let roots = track_roots(track)?;
            px::cast_checkpoint::encode_black_cast(
                &track.simulation,
                &owned.cache,
                r.entry,
                &pose,
                &roots,
            )?
        };
        put_u32(
            &mut out,
            u32::try_from(body.len()).map_err(|_| "Black track body overflow")?,
        );
        out.extend(body);
        if out.len() > MAX_BYTES {
            return Err("Black cast owner exceeds bound".into());
        }
    }
    Ok(out)
}

fn decode_cast_owner(
    detached: &mut Owned,
    bytes: &[u8],
    receipt: world_core::fire_witness::Receipt,
    now: u64,
    poses: &[ActorPose],
    voices: Option<&crate::effects::voices::CapturedFireVoices>,
    callbacks: &[crate::effects::voices::Key],
) -> Result<(), String> {
    let mut rd = Reader { bytes, at: 0 };
    if rd.take(8)? != b"BCOWN001" {
        return Err("invalid Black cast owner version".into());
    }
    let instance = rd.u64()?;
    let flags = rd.take(4)?;
    if flags[0] > 1 || flags[1..] != [0; 3] || instance == 0 || instance == u64::MAX {
        return Err("invalid Black cast owner flags".into());
    }
    let ended = flags[0] != 0;
    if ended != !matches!(receipt.phase, world_core::fire_witness::Phase::Casting) {
        return Err("Black cast phase mismatch".into());
    }
    let expected_schedule = rd.take(32)?.to_vec();
    let next_sound = rd.u32()? as usize;
    let next_reaction = rd.u32()? as usize;
    let next_visibility = rd.u32()? as usize;
    let flags = rd.take(4)?;
    if flags[0] > 1 || flags[1] > 1 || flags[2..] != [0; 2] {
        return Err("invalid Black cast cue flags".into());
    }
    let visibility_live = flags[0] != 0;
    let mute_initial_audio = flags[1] != 0;
    let count = rd.u32()? as usize;
    if count > 256 {
        return Err("Black cast track count exceeds bound".into());
    }
    if detached
        .running
        .iter()
        .any(|running| running.instance == instance)
    {
        return Err("duplicate Black cast owner".into());
    }
    let accepted = cast_accepted(receipt);
    detached.next_instance = instance;
    detached.add_mode(accepted.clone(), poses, false);
    let index = detached
        .running
        .iter()
        .position(|running| running.instance == instance && running.accepted == accepted)
        .ok_or("Black cast program unavailable")?;
    detached.running[index].cast = Some(super::super::CastOwner {
        view: super::super::Casting {
            source: ActorId::Player,
            spell: world_core::spellbook::Spell::Fire as u16,
            start: receipt.paid_tick,
        },
        ended: false,
    });
    detached.running[index].host_fire_action = Some(receipt.action);
    if let world_core::fire_witness::Phase::Result { tick, .. } = receipt.phase {
        let at = u16::try_from(
            tick.checked_sub(receipt.paid_tick)
                .ok_or("Black completion predates cast")?
                .min(3599),
        )
        .map_err(|_| "Black stop age overflow")?;
        let release = detached
            .running
            .iter()
            .find(|r| r.fire.is_some())
            .is_none_or(|r| r.release_hook != Some(super::super::CastFamily::Black.routines()[2]));
        detached.finish_cast(index, at, release, poses);
    } else if matches!(
        receipt.phase,
        world_core::fire_witness::Phase::Interrupted { .. }
    ) {
        detached.cancel_cast(index);
    }
    let running = &mut detached.running[index];
    if running.tracks.len() != count || schedule_hash(running)? != expected_schedule.as_slice() {
        return Err("Black cast schedule mismatch".into());
    }
    let age = now
        .checked_sub(receipt.paid_tick)
        .ok_or("Black cast age underflow")?;
    if age >= u64::from(detached.cache.entries[running.entry].window) {
        return Err("Black cast age exceeds window".into());
    }
    let desired = u32::try_from(age + 1).map_err(|_| "Black cast age overflow")?;
    running.next_sound = next_sound;
    running.next_reaction = next_reaction;
    running.next_visibility = next_visibility;
    running.visibility_live = visibility_live;
    running.mute_initial_audio = mute_initial_audio;
    if !valid_cursors(running, age) {
        return Err("Black cast cue cursor mismatch".into());
    }
    let entry = running.entry;
    for track in &mut running.tracks {
        let id = rd.u32()? as usize;
        let flags = rd.take(4)?;
        if flags[0] > 1 || flags[1..] != [0; 3] || id != track.audio_id {
            return Err("Black cast track identity mismatch".into());
        }
        let tick = rd.u32()?;
        let n = rd.u32()? as usize;
        if tick > desired || desired - tick > 1 || n > MAX_BYTES {
            return Err("Black cast track phase invalid".into());
        }
        let body = rd.take(n)?;
        if tick == 0 {
            if n != 0 || track.simulation.tick() != 0 {
                return Err("invalid unstarted Black track".into());
            }
        } else {
            if n == 0 {
                return Err("missing Black track state".into());
            }
            let roots = track_roots(track)?;
            let decoded =
                px::cast_checkpoint::decode_black_cast(body, &detached.cache, entry, &roots)?;
            if decoded.simulation.tick() != tick {
                return Err("Black track tick mismatch".into());
            }
            for sound in decoded
                .simulation
                .retained_sounds(&detached.cache.entries[entry].particles)?
            {
                if !retained_audio_matches(
                    voices,
                    callbacks,
                    (instance, track.audio_id, sound.particle),
                    entry,
                    sound.wave,
                ) {
                    return Err("Black cast retained sound lacks staged audio owner".into());
                }
            }
            track.simulation = decoded.simulation;
            track.last_source = Some(decoded.source);
        }
        track.mute_initial_audio = flags[0] != 0;
    }
    if rd.at != bytes.len() {
        return Err("trailing Black cast owner bytes".into());
    }
    Ok(())
}

#[cfg(test)]
mod owned_tests {
    use super::*;
    use crate::effects::SemanticBinding;
    use asset_cache::{
        action_effects::{self, Cache, CastFamily, CAST_CATEGORY},
        character::Locomotion,
        creature::{Creature, Motion},
        creature_semantics, pc_semantics,
    };
    use std::{path::Path, sync::Arc};
    use world_core::{
        area::{Actor, Binding, Definition, Role},
        authority::{Authority, Command, Request},
        campaign::Campaign,
        collision::CollisionWorld,
        jobs::{Career, Job},
        spellbook::{Scroll, Spell},
    };
    fn fresh(cache: Cache) -> Owned {
        Owned {
            cache: std::sync::Arc::new(cache),
            fire_normal_visible: true,
            root_points: px::Point::root_table(),
            running: Vec::new(),
            seen: None,
            last_tick: None,
            scene: None,
            lives: Vec::new(),
            hold_book: Default::default(),
            next_instance: 1,
            voices: Default::default(),
            reaction_requests: Vec::new(),
            haptic_requests: Vec::new(),
            fire_tick: None,
            fire_published: BTreeMap::new(),
            fire_colors: Default::default(),
            transfers: Default::default(),
            abilities: Vec::new(),
            held: Vec::new(),
            other: None,
        }
    }
    fn send(host: &mut Authority, command: Command) -> bool {
        host.request(Request {
            sequence: host.next_sequence(),
            command,
        })
        .unwrap()
    }
    #[test]
    fn owned_paid_fire_first_cast_frame_stages_without_replay() {
        if std::env::var_os("FFXI_FIRE_PAID_TEST").is_none() {
            return;
        }
        let root = std::env::var_os("FFXI_DATA_DIR").expect("owned root");
        let root = Path::new(&root);
        let registry = asset_cache::avatar::Registry::read(Path::new(
            &std::env::var_os("FFXI_ARMORY_TEST_REGISTRY").expect("avatar registry"),
        ))
        .unwrap();
        let body = registry
            .presentation(world_core::appearance::BodyKey::HumeMale)
            .unwrap_or_else(|| {
                registry
                    .character(world_core::appearance::Appearance::Default)
                    .unwrap()
            });
        let source_bank =
            pc_semantics::Sidecar::bake(&body, &std::fs::read(root.join("ROM/27/82.DAT")).unwrap())
                .unwrap();
        let creature = Creature::load_owned_candidate(root, Path::new("ROM/6/87.DAT")).unwrap();
        let target_bank = creature_semantics::Sidecar::bake(
            &creature,
            &std::fs::read(root.join("ROM/6/87.DAT")).unwrap(),
        )
        .unwrap();
        let (cast, _) = action_effects::bake(
            root,
            formats::pc_tables::LookRace::HumeMale,
            CAST_CATEGORY,
            CastFamily::Black as u16,
            CastFamily::Black as u16,
        )
        .unwrap();
        let (impact, _) = action_effects::bake(
            root,
            formats::pc_tables::LookRace::HumeMale,
            4,
            Spell::Fire as u16,
            Spell::Fire as u16,
        )
        .unwrap();
        let mut cache = Cache {
            entries: vec![cast, impact],
        };
        cache.entries.sort_by_key(|entry| entry.key);
        let id = 0x01064006;
        let area = Arc::new(
            Definition::new(
                Binding {
                    scene: 42,
                    area_ordinal: 100,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![Actor {
                    id,
                    source_row: 6,
                    name: "Target".into(),
                    home: Vec3::new(4., 0., 0.),
                    radius: 0.3,
                    height: 1.8,
                    role: Role::Hostile,
                }],
            )
            .unwrap(),
        );
        let floor = CollisionWorld::new([
            [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
            [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
        ]);
        let mut host = Authority::new_area(floor, glam::Vec2::ZERO, 42, area).unwrap();
        let mut cp = host.checkpoint();
        cp.career = Career::start_campaign(Job::BlackMage, Campaign::SanDoria).unwrap();
        let xp = world_core::campaign::progression()
            .unwrap()
            .threshold(13)
            .unwrap();
        {
            let data = cp.data_mut();
            let rules = world_core::job_content::rules_for(data.career).unwrap();
            data.career.award(xp, rules).unwrap();
            data.real_magic.adopt(data.career).unwrap();
            assert!(data.inventory.add(Scroll::Fire.item(), 1));
            assert!(data
                .real_magic
                .learn_scroll(
                    &mut data.career,
                    &mut data.inventory,
                    Scroll::Fire,
                    data.journey
                )
                .unwrap());
        }
        let caps = world_core::authority::checkpoint_resource_caps(&cp);
        cp.magic.mana = caps.mp;
        cp.health.hp = caps.hp;
        cp.position = Vec3::new(4., 0., 9.);
        host.restore(cp).unwrap();
        let source_points = Arc::new(source_bank.points_for(&body).unwrap().to_vec());
        let target_points = Arc::new(target_bank.points_for(&creature).unwrap().to_vec());
        let poses = |state: &world_core::authority::State| {
            let source_pose = body.sample_locomotion(Locomotion::Idle, 0.).unwrap();
            let target = state.npcs.iter().find(|npc| npc.id == id).unwrap();
            vec![
                ActorPose {
                    semantics: Some(SemanticBinding {
                        rig: semantic::RigIdentity::Pc(body.semantic_rig_identity()),
                        points: source_points.clone(),
                    }),
                    body_points: None,
                    authored_stone_ordinary: false,
                    reaction_state: None,
                    reaction_control_holds: None,
                    head_model: Some(13),
                    ranged: Default::default(),
                    id: ActorId::Player,
                    generation: 1u64 << 40,
                    race: 1,
                    world: Mat4::from_translation(state.player.position),
                    bones: body.original_bone_frames(&source_pose, None, None).unwrap(),
                    size: body.original_parameters().unwrap().0,
                },
                ActorPose {
                    semantics: Some(SemanticBinding {
                        rig: semantic::RigIdentity::Creature(creature.identity().unwrap()),
                        points: target_points.clone(),
                    }),
                    body_points: None,
                    authored_stone_ordinary: false,
                    reaction_state: None,
                    reaction_control_holds: None,
                    head_model: None,
                    ranged: Default::default(),
                    id: ActorId::Npc(id),
                    generation: (1u64 << 40) + 1,
                    race: 0,
                    world: Mat4::from_translation(target.position),
                    bones: creature.bone_frames(Motion::Idle, 0.).unwrap(),
                    size: 1.,
                },
            ]
        };
        let mut warm = fresh(cache.clone());
        warm.prepare_fire(host.state(), true, &poses(host.state()));
        assert!(send(&mut host, Command::SelectTarget(Some(id))));
        let before = host.state().magic.mana;
        assert!(send(&mut host, Command::CastReal(Spell::Fire)));
        assert!(host.state().magic.mana < before);
        warm.prepare_fire(host.state(), true, &poses(host.state()));
        let saved = warm
            .capture_fire(host.state(), &poses(host.state()))
            .unwrap()
            .expect("witnessed casting frame");
        let destination = fresh(cache);
        let pending = destination
            .stage_fire_restore(&saved, host.state(), &poses(host.state()))
            .unwrap();
        let mut cold = pending.publish();
        assert_eq!(warm.running.len(), cold.running.len());
        assert_eq!(warm.running[0].accepted, cold.running[0].accepted);
        assert_ne!(warm.lives[0].handle, cold.lives[0].handle);
        let before_tick = cold.running[0]
            .tracks
            .iter()
            .map(|t| t.simulation.tick())
            .collect::<Vec<_>>();
        cold.prepare_fire(host.state(), true, &poses(host.state()));
        assert_eq!(
            before_tick,
            cold.running[0]
                .tracks
                .iter()
                .map(|t| t.simulation.tick())
                .collect::<Vec<_>>()
        );
        let mut changed = host.checkpoint();
        changed.fire_witness.recreate(id).unwrap();
        host.restore(changed).unwrap();
        assert!(destination
            .stage_fire_restore(&saved, host.state(), &poses(host.state()))
            .is_err());
    }
}
