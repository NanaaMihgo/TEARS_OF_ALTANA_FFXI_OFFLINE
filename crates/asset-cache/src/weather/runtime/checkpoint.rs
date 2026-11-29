use super::*;
use crate::weather::{
    checkpoint::{resource_digest, Reader, Writer},
    Cache,
};

impl Owners {
    pub(crate) fn encode_state(&self, w: &mut Writer, cache: &Cache) -> Result<(), String> {
        if self.owners.len() > 32 || self.tick.is_none() && !self.owners.is_empty() {
            return Err("invalid weather owner clock/capacity".into());
        }
        w.bool(self.tick.is_some());
        if let Some(tick) = self.tick {
            w.u64(tick);
        }
        w.u32(self.owners.len() as u32);
        let mut previous = 0;
        for owner in &self.owners {
            let tick = self.tick.ok_or("weather owner lacks clock")?;
            if owner.start > tick
                || owner.start < previous
                || owner.remaining > owner.total
                || u64::from(owner.simulation.tick()) != tick - owner.start
                || owner.remaining
                    != owner.total.saturating_sub(
                        (u128::from(tick - owner.start) * 25).min(u128::from(u64::MAX)) as u64,
                    )
                || self
                    .owners
                    .first()
                    .is_some_and(|first| first.selection.area != owner.selection.area)
            {
                return Err("weather owner transition clock mismatch".into());
            }
            previous = owner.start;
            let expected = cache
                .effects
                .get(&owner.selection.area)
                .and_then(|a| a.get(&owner.selection.tag));
            if expected.map_or_else(
                || *owner.set != Particles::default(),
                |e| e.particles != *owner.set,
            ) {
                return Err("weather owner particles differ from cache".into());
            }
            if !owner.simulation.matches_owner(
                &owner.set,
                expected.map_or(&[][..], |e| e.direct.as_slice()),
                owner.selection.identity() ^ owner.start,
            ) {
                return Err("weather simulation owner seed/direct/resource mismatch".into());
            }
            w.selection(owner.selection);
            w.u64(resource_digest(cache, owner.selection)?);
            w.u64(owner.start);
            w.u64(owner.total);
            w.u64(owner.remaining);
            owner.simulation.encode_state(w)?;
        }
        Ok(())
    }
    pub(crate) fn decode_state(r: &mut Reader<'_>, cache: &Cache) -> Result<Self, String> {
        let tick = if r.bool()? { Some(r.u64()?) } else { None };
        let count = r.count(32)?;
        let mut owners = Vec::with_capacity(count);
        for _ in 0..count {
            let selection = r.selection()?;
            if r.u64()? != resource_digest(cache, selection)? {
                return Err("weather checkpoint cache/lighting digest differs".into());
            }
            let start = r.u64()?;
            let total = r.u64()?;
            let remaining = r.u64()?;
            let effects = cache
                .effects
                .get(&selection.area)
                .and_then(|a| a.get(&selection.tag));
            let set = Arc::new(effects.map_or_else(Particles::default, |e| e.particles.clone()));
            let simulation = WeatherSimulation::decode_state(
                r,
                set.clone(),
                effects.map_or(&[][..], |e| e.direct.as_slice()),
            )?;
            let audio = cache
                .audio
                .folders
                .get(&selection.area)
                .and_then(|a| a.get(&selection.tag))
                .cloned()
                .map(Arc::new);
            let scheduler = audio
                .as_deref()
                .map(crate::weather::audio::Scheduler::start)
                .unwrap_or_default();
            owners.push(Owner {
                selection,
                start,
                total,
                remaining,
                set,
                simulation,
                audio,
                scheduler,
            });
        }
        let out = Self {
            owners,
            tick,
            events: Vec::new(),
        };
        // Validate clocks and resource ownership without mutating an existing chain.
        let mut checked = Writer::default();
        out.encode_state(&mut checked, cache)?;
        Ok(out)
    }
}
