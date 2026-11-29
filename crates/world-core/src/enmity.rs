//! Bounded per-enemy CE/VE. Constants and range integration are explicitly
//! authored selections; no private-server reconstruction or retail completeness.
pub mod expanded;
pub const SOURCE: &str = include_str!("../content/campaign/enmity.txt");
pub const RECORD_SIZE: usize = 472;
pub const CAPACITY: usize = 11;
pub const ACTORS: usize = 7;
pub const CAP: u16 = 10000;
const DAMAGE_CE: u32 = 2;
const DAMAGE_VE: u32 = 6;
const HEAL_BASE: u32 = 1;
const HEAL_CE: u32 = 1;
const HEAL_VE: u32 = 3;
const HURT_FACTOR: u32 = 1800;
const PROVOKE_CE: u16 = 1;
const PROVOKE_VE: u16 = 1800;
const DECAY: u16 = 1;
const LINES: [&str;10] = [
    "FFXI_ENMITY 1",
    "record ENV1 revision1 fixed472 header32 targets11x40 actual-actor0-player-1through6-members scene-population-bound",
    "policy CEcap10000 VEcap10000 decay1VE-per60Hz-tick latest-action-rank-tie no-rng no-fractional-phase",
    "policy authored-damage-CE2-VE6-per-actual-clamped-HP zero-miss-immune-no-HP-contribution",
    "policy authored-heal-base1CE-including-zero-plus-CE1-VE3-per-actual-HP existing-eligible-enemy-tables-only caster-distance-less25-LOS",
    "policy authored-incoming-CE-loss-floor1800-times-actualHP-div-maxHP attacker's-enemy-table-only no-rank-refresh",
    "policy Provoke-CE1-VE1800 initial-player-pull-CE1 accepted-other-hostile-or-support-effect-base1CE-authored no-attempt-or-feed-replay-attribution",
    "policy transfer-all-current-live-ally-memberships component-floor25-or50percent remove-exact-credit-player-cap10000 overflow-lost positive-only-player-membership-and-recency empty-valid-pays-no-hate",
    "policy rank-full-permutation0through6 packed21bits highest-latest membership-independent-of-zero-score remove-last-member-removes-row no-eviction death-dismiss-remove hold-retreat-living-placed-retain travel-escape-playerKO-clear pause-freeze",
    "evidence original-Kanican2007-PartsI-II-III-IV-VI CEcap-tie-Provoke-decay-anchors generic-HP-coefficients-membership-transfer-rounding-ranges-explicit-authored-not-complete-retail",
];
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().eq(LINES) {
        Err("Unknown enmity policy".into())
    } else {
        Ok(())
    }
}
pub(crate) fn policy_bytes() -> Vec<u8> {
    let mut out = Vec::new();
    out.extend(CAP.to_le_bytes());
    for n in [
        DAMAGE_CE,
        DAMAGE_VE,
        HEAL_BASE,
        HEAL_CE,
        HEAL_VE,
        HURT_FACTOR,
    ] {
        out.extend(n.to_le_bytes());
    }
    for n in [PROVOKE_CE, PROVOKE_VE, DECAY] {
        out.extend(n.to_le_bytes());
    }
    out.extend([25, 50, ACTORS as u8, CAPACITY as u8]);
    out
}
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"ffxi-enmity-field-v1\0".as_slice(),
            &crate::party_abilities::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
/// Actual living/placed recipients; orders do not erase earned hate.
pub fn actor_mask(c: crate::jobs::Career, player_hp: u16, party: crate::party_battle::State) -> u8 {
    let mut mask = u8::from(player_hp > 0);
    for m in crate::party::Member::ALL {
        let a = party.actor(m);
        if c.party().is_active(m) && a.placed && a.hp > 0 {
            mask |= 1 << (m as u8);
        }
    }
    mask
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Entry {
    target: u32,
    mask: u8,
    ranks: [u8; ACTORS],
    values: [(u16, u16); ACTORS],
}
impl Entry {
    fn fresh(target: u32) -> Self {
        Self {
            target,
            ranks: std::array::from_fn(|i| i as u8),
            ..Self::default()
        }
    }
    fn newest(&mut self, actor: usize) {
        let previous = self.ranks[actor];
        for r in &mut self.ranks {
            if *r > previous {
                *r -= 1;
            }
        }
        self.ranks[actor] = 6;
    }
    fn add(&mut self, actor: usize, ce: u32, ve: u32) {
        self.mask |= 1 << actor;
        let pair = &mut self.values[actor];
        pair.0 = (u32::from(pair.0) + ce).min(u32::from(CAP)) as u16;
        pair.1 = (u32::from(pair.1) + ve).min(u32::from(CAP)) as u16;
        self.newest(actor);
    }
    fn valid(self) -> bool {
        if self.target == 0 {
            return self == Self::default();
        }
        let mut ranks = 0u8;
        for r in self.ranks {
            if r >= 7 || ranks & (1 << r) != 0 {
                return false;
            }
            ranks |= 1 << r;
        }
        self.mask != 0
            && self.mask & 0x80 == 0
            && self.values.iter().enumerate().all(|(i, (ce, ve))| {
                *ce <= CAP && *ve <= CAP && (self.mask & (1 << i) != 0 || (*ce == 0 && *ve == 0))
            })
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    scene: u64,
    population: u64,
    entries: [Entry; CAPACITY],
}
impl Field {
    pub fn is_empty(self) -> bool {
        self.entries.iter().all(|e| e.target == 0)
    }
    /// re770: relabel a held table from population `before` to `after` of
    /// the same scene, for an in-place additive growth (the caller proves
    /// `after` keeps every actor of `before` with its id, so every target
    /// still names the same body). Empty stays empty; another world refuses.
    pub fn rebind_population(&mut self, scene: u64, before: u64, after: u64) -> Result<(), String> {
        if self.is_empty() {
            return Ok(());
        }
        if after == 0 || self.scene != scene || self.population != before {
            return Err("Enmity rebinding needs its own predecessor population".into());
        }
        self.population = after;
        Ok(())
    }
    fn binding(self, scene: u64, population: u64) -> Result<(), String> {
        if !self.is_empty() && (self.scene != scene || self.population != population) {
            Err("Enmity belongs to another scene/population".into())
        } else {
            Ok(())
        }
    }
    fn valid(self) -> Result<(), String> {
        if self.is_empty() {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Noncanonical empty enmity".into())
            };
        }
        let mut previous = 0;
        let mut ended = false;
        for e in self.entries {
            if !e.valid() {
                return Err("Invalid enmity membership/components/ranks".into());
            }
            if e.target == 0 {
                ended = true;
            } else {
                if ended || e.target <= previous {
                    return Err("Unsorted or duplicate enmity target".into());
                }
                previous = e.target;
            }
        }
        Ok(())
    }
    pub fn validate(
        self,
        enabled: bool,
        scene: u64,
        population: u64,
        targets: &[u32],
        actors: u8,
    ) -> Result<(), String> {
        self.valid()?;
        if self.is_empty() {
            return Ok(());
        }
        validate_definition()?;
        if !enabled {
            return Err("Enmity requires adopted party abilities".into());
        }
        self.binding(scene, population)?;
        if self
            .entries
            .iter()
            .any(|e| e.target != 0 && (!targets.contains(&e.target) || e.mask & !actors != 0))
        {
            return Err("Enmity names a retired enemy or unavailable actor".into());
        }
        Ok(())
    }
    pub fn claim(
        &mut self,
        target: u32,
        actor: u8,
        ce: u16,
        ve: u16,
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        self.add(
            target,
            actor,
            u32::from(ce),
            u32::from(ve),
            scene,
            population,
        )
    }
    /// Exact enemy-specific replacement for an earned Ventriloquy exchange.
    pub fn set_entry(
        &mut self,
        target: u32,
        actor: u8,
        ce: u16,
        ve: u16,
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        let mut next = *self;
        next.claim(target, actor, 0, 0, scene, population)?;
        let entry = next
            .entries
            .iter_mut()
            .find(|e| e.target == target)
            .ok_or("Missing enmity target")?;
        entry.values[usize::from(actor)] = (ce.min(CAP), ve.min(CAP));
        next.valid()?;
        *self = next;
        Ok(())
    }
    fn add(
        &mut self,
        target: u32,
        actor: u8,
        ce: u32,
        ve: u32,
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        if target == 0 || actor as usize >= ACTORS {
            return Err("Invalid enmity target or actor".into());
        }
        self.binding(scene, population)?;
        let index = self
            .entries
            .iter()
            .position(|e| e.target == target)
            .or_else(|| self.entries.iter().position(|e| e.target == 0))
            .ok_or("Enmity capacity exhausted")?;
        let mut next = *self;
        next.scene = scene;
        next.population = population;
        if next.entries[index].target == 0 {
            next.entries[index] = Entry::fresh(target);
        }
        next.entries[index].add(actor as usize, ce, ve);
        next.canonicalize();
        *self = next;
        Ok(())
    }
    pub fn damage(
        &mut self,
        target: u32,
        actor: u8,
        hp: u16,
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        if hp == 0 {
            return Ok(());
        }
        self.add(
            target,
            actor,
            u32::from(hp) * DAMAGE_CE,
            u32::from(hp) * DAMAGE_VE,
            scene,
            population,
        )
    }
    pub fn provoke(
        &mut self,
        target: u32,
        actor: u8,
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        self.claim(target, actor, PROVOKE_CE, PROVOKE_VE, scene, population)
    }
    pub fn heal(
        &mut self,
        actor: u8,
        hp: u16,
        eligible: &[u32],
        scene: u64,
        population: u64,
    ) -> Result<(), String> {
        if actor as usize >= ACTORS {
            return Err("Invalid healing actor".into());
        }
        self.binding(scene, population)?;
        let mut next = *self;
        // Iterate existing rows once: duplicate caller target IDs cannot mint threat.
        for e in &mut next.entries {
            if e.target != 0 && eligible.contains(&e.target) {
                e.add(
                    actor as usize,
                    HEAL_BASE + u32::from(hp) * HEAL_CE,
                    u32::from(hp) * HEAL_VE,
                );
            }
        }
        *self = next;
        Ok(())
    }
    pub fn hurt(&mut self, target: u32, actor: u8, hp: u16, max_hp: u16) {
        if actor as usize >= ACTORS || hp == 0 || max_hp == 0 {
            return;
        }
        if let Some(e) = self
            .entries
            .iter_mut()
            .find(|e| e.target == target && target != 0 && e.mask & (1 << actor) != 0)
        {
            let loss =
                (HURT_FACTOR * u32::from(hp) / u32::from(max_hp)).min(u32::from(u16::MAX)) as u16;
            e.values[actor as usize].0 = e.values[actor as usize].0.saturating_sub(loss);
        }
    }
    /// Exact bounded withdrawal used by a staged cross-domain pet transfer.
    /// No membership, tie rank, identity or unrelated target is rewritten.
    pub fn withdraw(
        &mut self,
        target: u32,
        actor: u8,
        ce: u16,
        ve: u16,
    ) -> Result<(u16, u16), String> {
        if target == 0 || usize::from(actor) >= ACTORS {
            return Err("Invalid exact enmity withdrawal".into());
        }
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.target == target && e.mask & (1 << actor) != 0)
            .ok_or("Exact enmity withdrawal has no source")?;
        let value = &mut entry.values[usize::from(actor)];
        if ce > value.0 || ve > value.1 {
            return Err("Exact enmity withdrawal exceeds its source".into());
        }
        value.0 -= ce;
        value.1 -= ve;
        Ok((ce, ve))
    }
    /// Returns components actually removed from the ally; cap overflow is lost.
    pub fn transfer(&mut self, from: u8, percent: u8) -> Result<(u32, u32), String> {
        if !(1..=6).contains(&from) || ![25, 50].contains(&percent) {
            return Err("Invalid enmity transfer source or percent".into());
        }
        let mut next = *self;
        let mut total = (0, 0);
        for e in &mut next.entries {
            if e.target == 0 || e.mask & (1 << from) == 0 {
                continue;
            }
            let source = &mut e.values[from as usize];
            let ce = (u32::from(source.0) * u32::from(percent) / 100) as u16;
            let ve = (u32::from(source.1) * u32::from(percent) / 100) as u16;
            source.0 -= ce;
            source.1 -= ve;
            total.0 += u32::from(ce);
            total.1 += u32::from(ve);
            if ce != 0 || ve != 0 {
                e.add(0, u32::from(ce), u32::from(ve));
            }
        }
        *self = next;
        Ok(total)
    }
    pub fn victim(self, target: u32, eligible: u8) -> Option<u8> {
        let e = self
            .entries
            .iter()
            .find(|e| e.target == target && target != 0)?;
        (0..ACTORS)
            .filter(|i| e.mask & eligible & (1 << i) != 0)
            .max_by_key(|i| {
                (
                    u32::from(e.values[*i].0) + u32::from(e.values[*i].1),
                    e.ranks[*i],
                )
            })
            .map(|i| i as u8)
    }
    pub fn entry(self, target: u32, actor: u8) -> Option<(u16, u16)> {
        if actor as usize >= ACTORS {
            return None;
        }
        self.entries
            .iter()
            .find(|e| e.target == target && target != 0 && e.mask & (1 << actor) != 0)
            .map(|e| e.values[actor as usize])
    }
    pub fn membership(self, target: u32) -> u8 {
        self.entries
            .iter()
            .find(|e| e.target == target && target != 0)
            .map_or(0, |e| e.mask)
    }
    pub fn tick(&mut self) {
        for e in &mut self.entries {
            for v in &mut e.values {
                v.1 = v.1.saturating_sub(DECAY);
            }
        }
    }
    pub fn retain_targets(&mut self, targets: &[u32]) {
        for e in &mut self.entries {
            if !targets.contains(&e.target) {
                *e = Entry::default();
            }
        }
        self.canonicalize();
    }
    pub fn retain_actors(&mut self, actors: u8) {
        for e in &mut self.entries {
            e.mask &= actors & 0x7f;
            for i in 0..ACTORS {
                if e.mask & (1 << i) == 0 {
                    e.values[i] = (0, 0);
                }
            }
            if e.mask == 0 {
                *e = Entry::default();
            }
        }
        self.canonicalize();
    }
    pub fn clear(&mut self) {
        *self = Self::default();
    }
    fn canonicalize(&mut self) {
        self.entries.sort_by_key(|e| {
            if e.target == 0 {
                u64::MAX
            } else {
                u64::from(e.target)
            }
        });
        if self.is_empty() {
            self.clear();
        }
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.is_empty() {
            return b;
        }
        b[..4].copy_from_slice(b"ENV1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16..24].copy_from_slice(&self.scene.to_le_bytes());
        b[24..32].copy_from_slice(&self.population.to_le_bytes());
        for (i, e) in self.entries.into_iter().enumerate() {
            if e.target == 0 {
                continue;
            }
            let at = 32 + i * 40;
            b[at..at + 4].copy_from_slice(&e.target.to_le_bytes());
            b[at + 4] = e.mask;
            let ranks = e
                .ranks
                .iter()
                .enumerate()
                .fold(0u32, |n, (i, r)| n | (u32::from(*r) << (3 * i)));
            b[at + 8..at + 12].copy_from_slice(&ranks.to_le_bytes());
            for (i, (ce, ve)) in e.values.into_iter().enumerate() {
                b[at + 12 + i * 4..at + 14 + i * 4].copy_from_slice(&ce.to_le_bytes());
                b[at + 14 + i * 4..at + 16 + i * 4].copy_from_slice(&ve.to_le_bytes());
            }
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown enmity extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return Ok(Self::default());
        }
        validate_definition()?;
        crate::party_abilities::validate_definition()?;
        if &b[..4] != b"ENV1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
        {
            return Err("Unknown enmity revision/source".into());
        }
        let mut next = Self {
            scene: u64::from_le_bytes(b[16..24].try_into().unwrap()),
            population: u64::from_le_bytes(b[24..32].try_into().unwrap()),
            ..Self::default()
        };
        for (i, e) in next.entries.iter_mut().enumerate() {
            let at = 32 + i * 40;
            if b[at..at + 40].iter().all(|v| *v == 0) {
                continue;
            }
            e.target = u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
            e.mask = b[at + 4];
            let ranks = u32::from_le_bytes(b[at + 8..at + 12].try_into().unwrap());
            if b[at + 5..at + 8] != [0; 3] || ranks >> 21 != 0 {
                return Err("Unknown enmity reserved bits".into());
            }
            for i in 0..ACTORS {
                e.ranks[i] = ((ranks >> (3 * i)) & 7) as u8;
                e.values[i] = (
                    u16::from_le_bytes(b[at + 12 + i * 4..at + 14 + i * 4].try_into().unwrap()),
                    u16::from_le_bytes(b[at + 14 + i * 4..at + 16 + i * 4].try_into().unwrap()),
                );
            }
        }
        if next.is_empty() {
            return Err("Noncanonical empty enmity header".into());
        }
        next.valid()?;
        Ok(next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// re770: an additive population growth relabels a held table exactly.
    #[test]
    fn enmity_rebinds_only_its_own_population_and_keeps_every_entry() {
        let mut empty = Field::default();
        empty.rebind_population(7, 8, 9).unwrap();
        assert_eq!(empty, Field::default());
        let mut f = Field::default();
        f.provoke(20, 0, 7, 8).unwrap();
        let held = f;
        assert!(f.rebind_population(6, 8, 9).is_err());
        assert!(f.rebind_population(7, 5, 9).is_err());
        assert!(f.rebind_population(7, 8, 0).is_err());
        assert_eq!(f, held);
        f.rebind_population(7, 8, 9).unwrap();
        assert_eq!(f.entry(20, 0), held.entry(20, 0));
        f.validate(true, 7, 9, &[20], 7).unwrap();
        assert!(f.validate(true, 7, 8, &[20], 7).is_err());
    }
    #[test]
    fn eab1_enmity_independent_enemies_actual_damage_and_provoke() {
        validate_definition().unwrap();
        let mut f = Field::default();
        f.claim(20, 0, 1, 0, 7, 8).unwrap();
        f.damage(20, 1, 100, 7, 8).unwrap();
        f.damage(10, 2, 200, 7, 8).unwrap();
        assert_eq!(f.entry(20, 1), Some((200, 600)));
        assert_eq!(f.entry(10, 2), Some((400, 1200)));
        assert_eq!(f.victim(20, 127), Some(1));
        assert_eq!(f.victim(10, 127), Some(2));
        f.provoke(20, 0, 7, 8).unwrap();
        assert_eq!(f.entry(20, 0), Some((2, 1800)));
        assert_eq!(f.victim(20, 127), Some(0));
        assert_eq!(f.victim(10, 127), Some(2));
        assert_eq!(f.victim(20, 2), Some(1));
        let before = f;
        f.damage(10, 0, 0, 7, 8).unwrap();
        assert_eq!(f, before);
        assert_eq!(f.entry(10, 0), None);
        f.validate(true, 7, 8, &[10, 20], 7).unwrap();
        assert!(f.validate(false, 7, 8, &[10, 20], 7).is_err());
        assert!(f.validate(true, 7, 9, &[10, 20], 7).is_err());
        assert!(f.validate(true, 7, 8, &[10], 7).is_err());
        assert!(f.validate(true, 7, 8, &[10, 20], 3).is_err());
    }
    #[test]
    fn eab1_enmity_recency_survives_decay_ties_and_continue() {
        let mut f = Field::default();
        f.claim(10, 0, 10, 0, 1, 2).unwrap();
        f.claim(10, 1, 10, 1, 1, 2).unwrap();
        f.claim(10, 2, 9, 4, 1, 2).unwrap();
        assert_eq!(f.victim(10, 127), Some(2));
        // Actor2's original total13 wins. Later allVE expires: actors0/1
        // tie10, and actor1's newer action wins, not the former victim2.
        let saved = f.encode();
        let mut continued = Field::decode(&saved).unwrap();
        for _ in 0..4 {
            f.tick();
            continued.tick();
        }
        assert_eq!(f, continued);
        assert_eq!(f.victim(10, 127), Some(1));
        f.claim(10, 0, 0, 0, 1, 2).unwrap();
        assert_eq!(f.victim(10, 127), Some(0));
        let ranks = f.entries[0].ranks;
        f.tick();
        f.hurt(10, 2, 1, 100);
        assert_eq!(f.entries[0].ranks, ranks);
        f.retain_actors(3);
        assert_eq!(f.entries[0].ranks, ranks);
        assert_eq!(f.victim(10, 127), Some(0));
    }
    #[test]
    fn eab1_enmity_healing_base_is_distinct_from_actual_hp_and_never_opens_tables() {
        let mut f = Field::default();
        f.claim(10, 0, 0, 0, 1, 2).unwrap();
        f.claim(20, 1, 1, 0, 1, 2).unwrap();
        f.heal(2, 0, &[10, 10, 999], 1, 2).unwrap();
        assert_eq!(f.entry(10, 2), Some((1, 0)));
        assert_eq!(f.entry(20, 2), None);
        assert_eq!(f.membership(999), 0);
        f.heal(2, 10, &[10, 20], 1, 2).unwrap();
        assert_eq!(f.entry(10, 2), Some((12, 30)));
        assert_eq!(f.entry(20, 2), Some((11, 30)));
        let before = f;
        assert!(f.heal(7, 10, &[10, 20], 1, 2).is_err());
        assert_eq!(f, before);
        assert!(f.heal(0, 10, &[10, 20], 9, 2).is_err());
        assert_eq!(f, before);
        let mut empty = Field::default();
        empty.heal(0, 50, &[10], 1, 2).unwrap();
        assert_eq!(empty.encode(), [0; 472]);
    }
    #[test]
    fn eab1_enmity_incoming_loss_is_actual_actor_target_and_no_new_action() {
        let mut f = Field::default();
        for target in [10, 20] {
            for actor in [0, 1] {
                f.claim(target, actor, 1000, 50, 1, 2).unwrap();
            }
        }
        let ranks = f.entries[0].ranks;
        f.hurt(10, 1, 50, 500);
        assert_eq!(f.entry(10, 1), Some((820, 50)));
        assert_eq!(f.entry(10, 0), Some((1000, 50)));
        assert_eq!(f.entry(20, 1), Some((1000, 50)));
        assert_eq!(f.entries[0].ranks, ranks);
        let before = f;
        f.hurt(10, 1, 0, 500);
        f.hurt(999, 1, 500, 500);
        f.hurt(10, 6, 500, 500);
        f.hurt(10, 0, 500, 0);
        assert_eq!(f, before);
        f.hurt(10, 1, 500, 500);
        assert_eq!(f.entry(10, 1), Some((0, 50)));
        assert_ne!(f.membership(10) & 2, 0);
    }
    #[test]
    fn eab1_enmity_component_transfer_all_enemies_rounds_and_clips_without_minting() {
        let mut f = Field::default();
        f.claim(10, 1, 103, 51, 1, 2).unwrap();
        f.claim(20, 1, 200, 80, 1, 2).unwrap();
        f.claim(10, 0, 9990, 9999, 1, 2).unwrap();
        f.claim(30, 2, 333, 444, 1, 2).unwrap();
        assert_eq!(f.transfer(1, 25).unwrap(), (75, 32));
        assert_eq!(f.entry(10, 1), Some((78, 39)));
        assert_eq!(f.entry(10, 0), Some((10000, 10000)));
        assert_eq!(f.entry(20, 1), Some((150, 60)));
        assert_eq!(f.entry(20, 0), Some((50, 20)));
        assert_eq!(f.entry(30, 0), None);
        assert_eq!(f.transfer(1, 50).unwrap(), (114, 49));
        assert_eq!(f.entry(10, 1), Some((39, 20)));
        assert_eq!(f.entry(20, 1), Some((75, 30)));
        let before = f;
        for (actor, pct) in [(0, 25), (7, 25), (1, 100), (1, 0)] {
            assert!(f.transfer(actor, pct).is_err());
            assert_eq!(f, before);
        }
        assert_eq!(f.transfer(6, 50).unwrap(), (0, 0));
        assert_eq!(f, before);
        let mut tiny = Field::default();
        tiny.claim(10, 1, 1, 1, 1, 2).unwrap();
        let before = tiny;
        assert_eq!(tiny.transfer(1, 50).unwrap(), (0, 0));
        assert_eq!(tiny, before);
        assert_eq!(tiny.entry(10, 0), None);
    }
    #[test]
    fn eab1_enmity_capacity_binding_retirement_and_membership_zero_are_strict() {
        let mut f = Field::default();
        for target in 1..=11 {
            f.damage(target, 0, u16::MAX, 1, 2).unwrap();
            assert_eq!(f.entry(target, 0), Some((10000, 10000)));
        }
        let before = f;
        assert!(f.claim(12, 0, 1, 1, 1, 2).is_err());
        assert_eq!(f, before);
        assert!(f.claim(1, 1, 1, 1, 2, 2).is_err());
        assert_eq!(f, before);
        assert!(f.claim(0, 0, 1, 1, 1, 2).is_err());
        assert!(f.claim(1, 7, 1, 1, 1, 2).is_err());
        assert_eq!(f, before);
        f.retain_targets(&[11, 1]);
        assert_eq!(f.entries[0].target, 1);
        assert_eq!(f.entries[1].target, 11);
        f.retain_actors(0);
        assert_eq!(f, Field::default());
        assert_eq!(f.encode(), [0; 472]);
        f.claim(11, 3, 0, 0, 9, 10).unwrap();
        assert_eq!(f.victim(11, 127), Some(3));
        assert_eq!(f.entry(11, 3), Some((0, 0)));
        assert_eq!(Field::decode(&f.encode()).unwrap(), f);
        f.retain_targets(&[]);
        assert_eq!(f.encode(), [0; 472]);
    }
    #[test]
    fn eab1_enmity_strict_codec_source_ranks_components_and_padding() {
        assert_eq!(Field::decode(&[0; 472]).unwrap(), Field::default());
        assert!(Field::decode(&[0; 471]).is_err());
        let mut f = Field::default();
        f.claim(10, 0, 12, 34, 1, 2).unwrap();
        f.claim(20, 2, 56, 78, 1, 2).unwrap();
        let b = f.encode();
        assert_eq!(Field::decode(&b).unwrap(), f);
        for at in [0, 4, 8, 37, 38, 39, 71, 113] {
            let mut bad = b;
            bad[at] ^= 1;
            assert!(Field::decode(&bad).is_err(), "byte {at}");
        }
        let mut bad = b;
        bad[36] = 0;
        assert!(Field::decode(&bad).is_err());
        let mut bad = b;
        bad[36] |= 128;
        assert!(Field::decode(&bad).is_err());
        let mut bad = b;
        bad[40..44].fill(0);
        assert!(Field::decode(&bad).is_err());
        let mut bad = b;
        bad[42] |= 32;
        assert!(Field::decode(&bad).is_err()); // high bit21
        let mut bad = b;
        bad[44..46].copy_from_slice(&10001u16.to_le_bytes());
        assert!(Field::decode(&bad).is_err());
        let mut bad = b;
        bad[48..50].copy_from_slice(&1u16.to_le_bytes());
        assert!(Field::decode(&bad).is_err()); // offmask actor1
        let mut bad = b;
        bad[72..76].copy_from_slice(&10u32.to_le_bytes());
        assert!(Field::decode(&bad).is_err());
        let mut bad = b;
        bad[32..72].fill(0);
        assert!(Field::decode(&bad).is_err());
        let mut bad = b;
        bad[32..].fill(0);
        assert!(Field::decode(&bad).is_err());
    }
}
