//! Shared Steal cost/roll and current-area item claims. The general stolen item is
//! the target's authored area-loot material; no mob name or ordinary death drop
//! implies Steal.
use crate::{
    area::Definition,
    area_combat::Population,
    jobs::{Career, Job},
    practice::{Outcome, Round},
};
pub const BOOK_SIZE: usize = 128;
/// The frozen inline extent (the first [`crate::area::LEGACY_ACTORS`] rows).
pub const CLAIMS_SIZE: usize = 32 + crate::area::LEGACY_ACTORS * 8;
/// re772: the claim rows beyond the inline ones, carried by the actor
/// extension record (`crate::actor_extension`) of save155.
pub const CLAIMS_OVERFLOW_SIZE: usize =
    (crate::area::EXTENSION_ACTORS - crate::area::LEGACY_ACTORS) * 8;
/// Field spawn revision 28: the claim rows beyond
/// [`crate::area::EXTENSION_ACTORS`] (the second actor extension record,
/// AXT2, of save167).
pub const CLAIMS_OVERFLOW2_SIZE: usize =
    (crate::area::MAX_ACTORS - crate::area::EXTENSION_ACTORS) * 8;
pub const RECAST: u32 = 300 * 60;
pub const RANGE: f32 = 4.4;
pub const MENU_ID: u8 = 128;
pub const SOURCE: &str = include_str!("../content/campaign/steal.txt");
/// The revision [`Book::encode`] writes.
const REVISION: u32 = 2;
/// The record identity of revision 1, i.e. the hash of `steal.txt` with only the
/// testimony/instant-warp policy, as shipped at commit `1b61f8f`. It is frozen:
/// recomputing it from the current source would yield revision 2's identity and
/// orphan every earlier save, so it must never be recomputed.
pub const REVISION1_IDENTITY: u64 = 0xeb0d94737053c30d;
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn eligible(c: Career, support_allowed: bool) -> bool {
    c.main() == Some(Job::Thief) && crate::melee_skills::career_level(c) >= 5
        || support_allowed
            && c.support_level_for_selected(
                crate::job_content::rules_for(c).expect("validated career"),
            )
            .ok()
            .flatten()
            .is_some_and(|(j, l)| j == Job::Thief && l >= 5)
}
/// Whether a Steal lands on its roll: one in five, and `more` percent of the
/// rest (worn gear) by the roll's higher bits.
pub fn lands(roll: u64, more: u8) -> bool {
    roll.is_multiple_of(5) || more > 0 && (roll >> 24) % 80 < u64::from(more)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    enabled: bool,
    recasts: [u32; 7],
    nonces: [u32; 7],
}
impl Book {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn recast(self, actor: u8) -> u32 {
        self.recasts
            .get(actor as usize)
            .copied()
            .unwrap_or(u32::MAX)
    }
    pub fn exhausted(self, actor: u8) -> bool {
        self.nonces
            .get(actor as usize)
            .is_none_or(|n| *n == u32::MAX)
    }
    pub fn adopt(&mut self, c: Career, royal: bool) -> Result<bool, String> {
        if !royal || !crate::campaign::nation_play(c.campaign()) {
            return Err("Steal requires the Royal campaign checkpoint".into());
        }
        if self.enabled {
            return Ok(false);
        }
        self.enabled = true;
        Ok(true)
    }
    /// The host checks target, geometry and item capacity before calling. A
    /// legal failed roll still spends recast; a rejected command spends nothing.
    pub fn begin(&mut self, actor: u8, eligible: bool, target: u32, tick: u64) -> Option<bool> {
        self.begin_roll(actor, eligible, target, tick)
            .map(|x| lands(x, 0))
    }
    /// re765: [`Self::begin`]'s mixed roll itself (Steal succeeds on one in
    /// five; Mug reads its own share of the same roll).
    pub fn begin_roll(&mut self, actor: u8, eligible: bool, target: u32, tick: u64) -> Option<u64> {
        if !self.enabled || !eligible || self.recast(actor) > 0 || self.exhausted(actor) {
            return None;
        }
        let index = actor as usize;
        self.nonces[index] += 1;
        self.recasts[index] = RECAST;
        let mut x = tick
            ^ u64::from(target).rotate_left(17)
            ^ u64::from(self.nonces[index]).wrapping_mul(0x9e3779b97f4a7c15)
            ^ u64::from(actor);
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        Some(x ^ (x >> 31))
    }
    pub fn tick(&mut self) {
        for n in &mut self.recasts {
            *n = n.saturating_sub(1);
        }
    }
    /// The session's ability wait: take `extra` more off the recasts of
    /// abilities whose effect is over. The last tick is the clock's own.
    pub fn hasten(&mut self, extra: u32) {
        crate::ability_wait::cut(&mut self.recasts[0], extra);
    }
    /// A shorter wait, taken once as it begins (`crate::ability_wait::begin`).
    pub(crate) fn shorten(&mut self, less: u32) {
        crate::ability_wait::begin(&mut self.recasts[0], RECAST, less);
    }
    pub fn validate(self, c: Career, royal: bool) -> Result<(), String> {
        if !self.enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Disabled Steal retains timers".into())
            };
        }
        if !royal
            || !crate::campaign::nation_play(c.campaign())
            || self.recasts.iter().any(|n| *n > RECAST)
            || self
                .recasts
                .iter()
                .zip(self.nonces)
                .any(|(r, n)| *r > 0 && n == 0)
        {
            return Err("Invalid Steal checkpoint/timers".into());
        }
        Ok(())
    }
    pub fn encode(self) -> [u8; BOOK_SIZE] {
        let mut b = [0; BOOK_SIZE];
        if !self.enabled {
            return b;
        }
        b[..4].copy_from_slice(b"STL1");
        b[4..8].copy_from_slice(&REVISION.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        for i in 0..7 {
            let at = 24 + i * 8;
            b[at..at + 4].copy_from_slice(&self.recasts[i].to_le_bytes());
            b[at + 4..at + 8].copy_from_slice(&self.nonces[i].to_le_bytes());
        }
        b
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != BOOK_SIZE {
            return Err("Invalid Steal record extent".into());
        }
        if b.iter().all(|n| *n == 0) {
            return Ok(Self::default());
        }
        if &b[..4] != b"STL1" {
            return Err("Unknown Steal definition/revision; preserve save".into());
        }
        let source = match u32::from_le_bytes(b[4..8].try_into().unwrap()) {
            1 => REVISION1_IDENTITY,
            REVISION => identity(),
            _ => return Err("Unknown Steal definition/revision; preserve save".into()),
        };
        if b[8..16] != source.to_le_bytes() {
            return Err("Unknown Steal definition/revision; preserve save".into());
        }
        let mut s = Self {
            enabled: true,
            ..Self::default()
        };
        for i in 0..7 {
            let at = 24 + i * 8;
            s.recasts[i] = u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
            s.nonces[i] = u32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap());
        }
        // The timer payload is shared by both revisions, so the recorded
        // header is re-attached to compare those bytes exactly.
        let mut canonical = s.encode();
        canonical[4..16].copy_from_slice(&b[4..16]);
        if canonical != b
            || s.recasts.iter().any(|n| *n > RECAST)
            || s.recasts
                .iter()
                .zip(s.nonces)
                .any(|(r, n)| *r > 0 && n == 0)
        {
            return Err("Malformed Steal timers/reserved bytes".into());
        }
        Ok(s)
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Claim {
    id: u32,
    flags: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Claims {
    population: u64,
    count: usize,
    rows: [Claim; crate::area::MAX_ACTORS],
}
impl Default for Claims {
    fn default() -> Self {
        Self {
            population: 0,
            count: 0,
            rows: [Claim::default(); crate::area::MAX_ACTORS],
        }
    }
}
impl Claims {
    pub fn new(area: &Definition) -> Self {
        Self::for_population(area.identity(), Population::new(area))
    }
    pub fn for_population(identity: u64, combat: Population) -> Self {
        let ids = combat.ids().collect::<Vec<_>>();
        let mut s = Self {
            population: identity,
            count: ids.len(),
            ..Self::default()
        };
        for (row, id) in s.rows.iter_mut().zip(ids) {
            row.id = id;
        }
        s
    }
    pub fn spent(self, id: u32) -> bool {
        self.rows[..self.count]
            .iter()
            .any(|r| r.id == id && r.flags & 1 != 0)
    }
    pub fn mark(&mut self, id: u32) -> bool {
        let Some(row) = self.rows[..self.count]
            .iter_mut()
            .find(|r| r.id == id && r.flags == 0)
        else {
            return false;
        };
        row.flags = 1;
        true
    }
    pub fn observe(&mut self, rounds: &[Round], population: Population) {
        for row in &mut self.rows[..self.count] {
            if row.flags == 1
                && rounds
                    .iter()
                    .any(|r| r.opponent.npc_id() == row.id && r.outcome == Outcome::Won)
            {
                row.flags = 3;
            }
            if row.flags == 3 && population.remaining(row.id) == Some(0) {
                row.flags = 0;
            }
        }
    }
    pub fn validate(
        self,
        enabled: bool,
        population: u64,
        combat: Population,
    ) -> Result<(), String> {
        if !enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Steal claims lack the action checkpoint".into())
            };
        }
        let ids = combat.ids().collect::<Vec<_>>();
        if population == 0
            || self.population != population
            || self.count != ids.len()
            || self.rows[..self.count]
                .iter()
                .zip(ids)
                .any(|(r, id)| r.id != id || ![0, 1, 3].contains(&r.flags))
            || self.rows[self.count..]
                .iter()
                .any(|r| *r != Claim::default())
        {
            return Err("Steal claims differ from the current population".into());
        }
        Ok(())
    }
    pub fn extend(self, before: &Definition, after: &Definition) -> Result<Self, String> {
        before.validate_extension(after)?;
        self.validate(true, before.identity(), Population::new(before))?;
        let mut next = Self::new(after);
        for r in &mut next.rows[..next.count] {
            if let Some(old) = self.rows[..self.count].iter().find(|o| o.id == r.id) {
                r.flags = old.flags;
            }
        }
        Ok(next)
    }
    /// A rebuild of the same population from a patched install
    /// (`world_host::source_rebase`): kept actors keep their flags, a
    /// left-out actor's claim is dropped.
    pub fn rebase(self, before: &Definition, after: &Definition) -> Result<Self, String> {
        self.validate(true, before.identity(), Population::new(before))?;
        let mut next = Self::new(after);
        for r in &mut next.rows[..next.count] {
            if let Some(old) = self.rows[..self.count].iter().find(|o| o.id == r.id) {
                r.flags = old.flags;
            }
        }
        Ok(next)
    }
    /// re807: the inverse of [`Self::extend`] for a quest monster an event
    /// called up: `before`'s claims keep their flags.
    pub fn retract(self, after: &Definition, before: &Definition) -> Result<Self, String> {
        before.validate_extension(after)?;
        self.validate(true, after.identity(), Population::new(after))?;
        let mut next = Self::new(before);
        for r in &mut next.rows[..next.count] {
            if let Some(old) = self.rows[..self.count].iter().find(|o| o.id == r.id) {
                r.flags = old.flags;
            }
        }
        Ok(next)
    }
    pub fn encode(self) -> [u8; CLAIMS_SIZE] {
        let mut b = [0; CLAIMS_SIZE];
        if self.population == 0 {
            return b;
        }
        b[..4].copy_from_slice(b"SCL1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&self.population.to_le_bytes());
        b[16..20].copy_from_slice(&(self.count as u32).to_le_bytes());
        let inline = self.count.min(crate::area::LEGACY_ACTORS);
        for (i, r) in self.rows[..inline].iter().enumerate() {
            let at = 32 + i * 8;
            b[at..at + 4].copy_from_slice(&r.id.to_le_bytes());
            b[at + 4] = r.flags;
        }
        b
    }
    /// re772: whether these claims need the actor extension record.
    pub fn extended(&self) -> bool {
        self.count > crate::area::LEGACY_ACTORS
    }
    /// re772: the claim rows beyond the inline record (all zero unless
    /// [`Self::extended`]).
    pub fn encode_overflow(&self) -> [u8; CLAIMS_OVERFLOW_SIZE] {
        let mut b = [0; CLAIMS_OVERFLOW_SIZE];
        self.encode_rows(crate::area::LEGACY_ACTORS, &mut b);
        b
    }
    /// Revision 28: whether these claims need the second actor extension
    /// record (more rows than AXT1 reaches).
    pub fn extended2(&self) -> bool {
        self.count > crate::area::EXTENSION_ACTORS
    }
    /// Revision 28: the claim rows beyond AXT1 (all zero unless
    /// [`Self::extended2`]).
    pub fn encode_overflow2(&self) -> [u8; CLAIMS_OVERFLOW2_SIZE] {
        let mut b = [0; CLAIMS_OVERFLOW2_SIZE];
        self.encode_rows(crate::area::EXTENSION_ACTORS, &mut b);
        b
    }
    fn encode_rows(&self, from: usize, b: &mut [u8]) {
        if self.population != 0 {
            for (i, r) in self.rows[..self.count].iter().skip(from).enumerate() {
                if i * 8 >= b.len() {
                    break;
                }
                b[i * 8..i * 8 + 4].copy_from_slice(&r.id.to_le_bytes());
                b[i * 8 + 4] = r.flags;
            }
        }
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        Self::decode_extended(b, None)
    }
    /// re772: the inline record and, above the inline bound, its overflow
    /// rows (from the actor extension record); an overflow given for a
    /// smaller record must be all zero.
    /// Revision 28: the overflow is AXT1's rows, or AXT1's and then AXT2's.
    pub fn decode_extended(b: &[u8], overflow: Option<&[u8]>) -> Result<Self, String> {
        let wide = CLAIMS_OVERFLOW_SIZE + CLAIMS_OVERFLOW2_SIZE;
        if b.len() != CLAIMS_SIZE
            || overflow.is_some_and(|o| o.len() != CLAIMS_OVERFLOW_SIZE && o.len() != wide)
        {
            return Err("Invalid Steal claims extent".into());
        }
        let overflow_used = overflow.is_some_and(|o| o.iter().any(|n| *n != 0));
        if b.iter().all(|n| *n == 0) {
            if overflow_used {
                return Err("Steal claims overflow without claims".into());
            }
            return Ok(Self::default());
        }
        if &b[..4] != b"SCL1" || b[4..8] != 1u32.to_le_bytes() {
            return Err("Unknown Steal claims schema".into());
        }
        let count = u32::from_le_bytes(b[16..20].try_into().unwrap()) as usize;
        if count > crate::area::MAX_ACTORS
            || count > crate::area::LEGACY_ACTORS && overflow.is_none()
            || count <= crate::area::LEGACY_ACTORS && overflow_used
            || count > crate::area::EXTENSION_ACTORS && overflow.is_none_or(|o| o.len() != wide)
        {
            return Err("Unbounded Steal claims".into());
        }
        let mut s = Self {
            population: u64::from_le_bytes(b[8..16].try_into().unwrap()),
            count,
            ..Self::default()
        };
        for (i, r) in s.rows[..count].iter_mut().enumerate() {
            let (source, at) = if i < crate::area::LEGACY_ACTORS {
                (b, 32 + i * 8)
            } else {
                (
                    overflow.unwrap_or_default(),
                    (i - crate::area::LEGACY_ACTORS) * 8,
                )
            };
            r.id = u32::from_le_bytes(source[at..at + 4].try_into().unwrap());
            r.flags = source[at + 4];
        }
        if s.population == 0
            || s.rows[..count]
                .iter()
                .any(|r| r.id == 0 || ![0, 1, 3].contains(&r.flags))
            || s.rows[..count].windows(2).any(|r| r[0].id >= r[1].id)
            || s.encode() != b
            || overflow.is_some_and(|o| {
                s.encode_overflow() != o[..CLAIMS_OVERFLOW_SIZE]
                    || o.len() == wide && s.encode_overflow2() != o[CLAIMS_OVERFLOW_SIZE..]
            })
        {
            return Err("Malformed Steal claims/order/reserved bytes".into());
        }
        Ok(s)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attempt {
    Failed,
    Stolen(crate::inventory::Item),
    NoItem,
    Unavailable,
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn area(extra: bool) -> Definition {
        use crate::area::{Actor, Binding, Role};
        let mut actors = vec![Actor {
            id: 0x01093199,
            source_row: 409,
            name: "Platinum Quadav".into(),
            role: Role::Hostile,
            home: glam::Vec3::new(3., 0., 0.),
            radius: 0.3,
            height: 1.8,
        }];
        if extra {
            actors.push(Actor {
                id: 0x01093189,
                source_row: 393,
                name: "Ancient Quadav".into(),
                role: Role::Hostile,
                home: glam::Vec3::new(7., 0., 0.),
                radius: 0.3,
                height: 1.8,
            });
        }
        Definition::new(
            Binding {
                scene: crate::nation_mission::magicite::BEADEAUX,
                area_ordinal: 147,
                entity_slot: 6867,
                entity_source: 1,
                area_source: 1,
            },
            actors,
        )
        .unwrap()
    }
    fn career() -> Career {
        let mut c =
            Career::start_campaign_encounters(Job::Thief, crate::campaign::Campaign::SanDoria)
                .unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(5)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        c
    }
    /// The hostile Steal victim of the fixture: the testimony actor in the
    /// one-actor area, and the extra Ancient Quadav once it exists.
    pub(crate) fn victim(extra: bool) -> u32 {
        if extra {
            0x01093189
        } else {
            0x01093199
        }
    }
    pub(crate) fn authority_fixture() -> crate::authority::Authority {
        fixture(false, None)
    }
    /// `loot` is the authored area-loot material the fixture's victim offers;
    /// `None` is the same area without any loot definition.
    pub(crate) fn fixture(
        extra: bool,
        loot: Option<crate::area_loot::Material>,
    ) -> crate::authority::Authority {
        fixture_in(
            area(extra),
            victim(extra),
            if extra {
                glam::Vec3::new(5., 0., 0.)
            } else {
                glam::Vec3::ZERO
            },
            loot,
        )
    }
    /// The same Thief at `position` in any `area`, `victim` among its actors.
    pub(crate) fn fixture_in(
        area: Definition,
        victim: u32,
        position: glam::Vec3,
        loot: Option<crate::area_loot::Material>,
    ) -> crate::authority::Authority {
        use crate::authority::Authority;
        let area = std::sync::Arc::new(area);
        let scene = area.binding().scene;
        let mut h = Authority::new_area(
            crate::collision::CollisionWorld::new([
                [[-20., 0., -20.], [20., 0., 20.], [20., 0., -20.]],
                [[-20., 0., -20.], [-20., 0., 20.], [20., 0., 20.]],
            ]),
            glam::Vec2::ZERO,
            scene,
            area.clone(),
        )
        .unwrap()
        .with_character_storage()
        .unwrap()
        .with_control_content(true)
        .unwrap()
        .with_royal_content(true)
        .unwrap()
        .with_stars_content(true)
        .unwrap()
        .with_steal_content(true)
        .unwrap();
        if let Some(material) = loot {
            let loot = crate::area_loot::Definition::new(
                &area,
                vec![crate::area_loot::Drop {
                    actor: victim,
                    material,
                    count: 1,
                }],
            )
            .unwrap();
            h = h.with_area_loot(std::sync::Arc::new(loot)).unwrap();
        }
        let mut cp = h.checkpoint();
        cp.career = career();
        {
            let cp = cp.data_mut();
            cp.wallet = cp.wallet.prepare();
        }
        {
            let cp = cp.data_mut();
            cp.inventory.enable_loadout(cp.career, cp.journey).unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.real_magic.adopt(cp.career).unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.real_magic.adopt_party(cp.career).unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.real_magic.adopt_support(cp.career).unwrap();
        }
        cp.party_battle.adopt_tiered_magic().unwrap();
        {
            let cp = cp.data_mut();
            cp.tactical = crate::tactical::Tactical::start(cp.career).unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.tactical.adopt_melee(cp.career, [0; 4]).unwrap();
        }
        crate::melee_skills::project_studies(&mut cp);
        {
            let cp = cp.data_mut();
            cp.tactical.abilities.adopt(cp.career, true).unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.real_magic.adopt_control(cp.career, true).unwrap();
        }
        cp.royal_mission.adopt(true, true).unwrap();
        {
            let cp = cp.data_mut();
            cp.stars.adopt(cp.career, true, true).unwrap();
        }
        {
            let cp = cp.data_mut();
            cp.steal.adopt(cp.career, true).unwrap();
        }
        cp.steal_claims = Claims::new(&area);
        cp.magic.mana = 0;
        cp.health.hp = 17;
        // Stand inside Steal range of the victim: 3 m from the testimony actor,
        // 2 m from the extra actor the loot fixture offers its material to.
        cp.position = position;
        // Probe copies, not the saved book: direct advanced RNG fixture only.
        let tick = (0..1000)
            .find(|tick| {
                let mut book = cp.steal;
                book.begin(0, true, victim, *tick) == Some(true)
            })
            .unwrap();
        cp.clock = crate::clock::WorldClock::decode(tick).unwrap();
        h.restore(cp.clone()).unwrap();
        h
    }
    #[test]
    fn host_steal_is_a_targeted_hostile_item_transaction_with_paid_restart_and_no_damage() {
        use crate::authority::{Command, Request};
        let mut h = authority_fixture();
        let send = |h: &mut crate::authority::Authority, c| {
            h.receive(
                &Request {
                    sequence: h.next_sequence(),
                    command: c,
                }
                .encode()
                .unwrap(),
            )
            .unwrap()
        };
        assert!(!send(&mut h, Command::Steal));
        assert!(send(&mut h, Command::SelectTarget(Some(0x01093199))));
        let before = h.checkpoint();
        assert!(send(&mut h, Command::Steal));
        assert_eq!(
            h.state()
                .inventory
                .count(crate::inventory::Item::ThiefTestimony),
            1
        );
        assert_eq!(h.state().steal.recast(0), RECAST);
        assert!(h.state().steal_claims.spent(0x01093199));
        assert_eq!(
            (
                h.state().career,
                h.state().health,
                h.state().magic.mana,
                h.state().tactical.amount()
            ),
            (
                before.career,
                before.health,
                before.magic.mana,
                before.tactical.amount()
            )
        );
        assert_eq!(h.state().practice.unwrap().enemy_hp, 3600);
        assert!(h.state().auto_attack.is_none());
        assert!(!send(&mut h, Command::Steal));
        let saved = h.checkpoint();
        let mut resumed = authority_fixture();
        resumed.restore(saved.clone()).unwrap();
        assert_eq!(resumed.checkpoint(), saved);
        assert!(send(&mut resumed, Command::TogglePause));
        let timer = resumed.state().steal.recast(0);
        resumed.advance(1.).unwrap();
        assert_eq!(resumed.state().steal.recast(0), timer);
        for command in [Command::Steal] {
            let bytes = Request {
                sequence: 1,
                command,
            }
            .encode()
            .unwrap();
            assert_eq!(Request::decode(&bytes).unwrap().command, command);
            for at in 20..32 {
                let mut bad = bytes;
                bad[at] = 1;
                assert!(Request::decode(&bad).is_err(), "payload{at}");
            }
        }
    }
    pub(crate) fn send(h: &mut crate::authority::Authority, c: crate::authority::Command) -> bool {
        use crate::authority::Request;
        h.receive(
            &Request {
                sequence: h.next_sequence(),
                command: c,
            }
            .encode()
            .unwrap(),
        )
        .unwrap()
    }
    #[test]
    fn general_steal_takes_the_targets_authored_loot_material_once_per_life() {
        use crate::authority::Command;
        use crate::inventory::Item;
        let mut h = fixture(true, Some(crate::area_loot::Material::RockSalt));
        assert_eq!(h.state().steal_item(victim(true)), Some(Item::RockSalt));
        assert!(send(&mut h, Command::SelectTarget(Some(victim(true)))));
        let before = h.checkpoint();
        assert!(send(&mut h, Command::Steal));
        assert_eq!(h.state().inventory.count(Item::RockSalt), 1);
        assert_eq!(h.state().inventory.count(Item::ThiefTestimony), 0);
        assert_eq!(h.state().steal.recast(0), RECAST);
        assert!(h.state().steal_claims.spent(victim(true)));
        assert_eq!(
            (
                h.state().career,
                h.state().health,
                h.state().magic.mana,
                h.state().tactical.amount()
            ),
            (
                before.career,
                before.health,
                before.magic.mana,
                before.tactical.amount()
            )
        );
        // One item per enemy life and the paid recast are unchanged.
        assert_eq!(h.state().steal_blocker(), Some("Steal cooldown"));
        let mut cp = h.checkpoint();
        for _ in 0..RECAST {
            cp.steal.tick();
        }
        h.restore(cp.clone()).unwrap();
        assert_eq!(
            h.state().steal_blocker(),
            Some("Already stolen from this enemy; wait for defeat and respawn")
        );
        let mut cp = h.checkpoint();
        assert!(cp.inventory.remove(Item::RockSalt, 1));
        h.restore(cp.clone()).unwrap();
        // Removing the item does not refund the claim.
        assert_eq!(
            h.state().steal_blocker(),
            Some("Already stolen from this enemy; wait for defeat and respawn")
        );
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::Steal));
        assert_eq!(h.checkpoint(), before);
    }
    #[test]
    fn a_target_without_a_loot_offer_reports_no_item_and_keeps_the_roll_paid() {
        use crate::authority::Command;
        let mut h = fixture(true, None);
        assert_eq!(h.state().steal_item(victim(true)), None);
        assert!(send(&mut h, Command::SelectTarget(Some(victim(true)))));
        assert!(send(&mut h, Command::Steal));
        assert_eq!(h.state().steal.recast(0), RECAST);
        assert!(!h.state().steal_claims.spent(victim(true)));
        assert!(h.state().battle.entries().iter().any(|e| matches!(
            e.kind,
            crate::battle::Kind::Steal {
                target,
                result: Attempt::NoItem
            } if target == victim(true)
        )));
    }
    #[test]
    fn testimony_and_instant_warp_keep_precedence_over_the_authored_loot_material() {
        use crate::authority::Command;
        use crate::inventory::Item;
        let mut h = fixture(false, Some(crate::area_loot::Material::RockSalt));
        assert_eq!(h.state().steal_item(0x01093199), Some(Item::ThiefTestimony));
        assert!(send(&mut h, Command::SelectTarget(Some(0x01093199))));
        assert!(send(&mut h, Command::Steal));
        assert_eq!(h.state().inventory.count(Item::ThiefTestimony), 1);
        assert_eq!(h.state().inventory.count(Item::RockSalt), 0);
    }
    #[test]
    fn steal_book_writes_revision2_and_the_frozen_revision1_record_still_loads() {
        let mut book = Book::default();
        book.adopt(career(), true).unwrap();
        assert!(book.begin(0, true, victim(false), 100).is_some());
        let bytes = book.encode();
        assert_eq!(&bytes[..4], b"STL1");
        assert_eq!(bytes[4..8], 2u32.to_le_bytes());
        assert_eq!(bytes[8..16], identity().to_le_bytes());
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        assert_ne!(REVISION1_IDENTITY, identity());
        // The shipped revision 1 record loads and re-encodes as revision 2 in
        // place at the same extent.
        let mut revision1 = bytes;
        revision1[4..8].copy_from_slice(&1u32.to_le_bytes());
        revision1[8..16].copy_from_slice(&REVISION1_IDENTITY.to_le_bytes());
        let loaded = Book::decode(&revision1).unwrap();
        assert_eq!(loaded, book);
        assert_eq!(loaded.encode(), bytes);
        // Every other revision, and either identity under the other revision,
        // is refused rather than aliased.
        for revision in [0u32, 3, 4, u32::MAX] {
            let mut bad = bytes;
            bad[4..8].copy_from_slice(&revision.to_le_bytes());
            assert!(Book::decode(&bad).is_err(), "revision {revision}");
        }
        let mut bad = bytes;
        bad[4..8].copy_from_slice(&1u32.to_le_bytes());
        assert!(Book::decode(&bad).is_err());
        let mut bad = revision1;
        bad[4..8].copy_from_slice(&2u32.to_le_bytes());
        assert!(Book::decode(&bad).is_err());
    }
    #[test]
    fn host_rejects_out_of_range_rare_owned_and_full_inventory_without_spending() {
        use crate::authority::{Command, Request};
        let send = |h: &mut crate::authority::Authority, c| {
            h.receive(
                &Request {
                    sequence: h.next_sequence(),
                    command: c,
                }
                .encode()
                .unwrap(),
            )
            .unwrap()
        };
        let mut h = authority_fixture();
        let mut cp = h.checkpoint();
        cp.position = glam::Vec3::new(-3., 0., 0.);
        h.restore(cp.clone()).unwrap();
        send(&mut h, Command::SelectTarget(Some(0x01093199)));
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::Steal));
        assert_eq!(h.checkpoint(), before);
        let mut cp = h.checkpoint();
        cp.position = glam::Vec3::ZERO;
        cp.inventory.add(crate::inventory::Item::ThiefTestimony, 1);
        h.restore(cp.clone()).unwrap();
        send(&mut h, Command::SelectTarget(Some(0x01093199)));
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::Steal));
        assert_eq!(h.checkpoint(), before);
        let mut cp = h.checkpoint();
        cp.inventory
            .remove(crate::inventory::Item::ThiefTestimony, 1);
        for spell in crate::spellbook::Spell::PARTY_SUPPORTED {
            cp.inventory.add(spell.definition().scroll.item(), 1);
        }
        assert!(cp.inventory.full());
        h.restore(cp.clone()).unwrap();
        send(&mut h, Command::SelectTarget(Some(0x01093199)));
        let before = h.checkpoint();
        assert!(!send(&mut h, Command::Steal));
        assert_eq!(h.checkpoint(), before);
    }
    #[test]
    fn costs_nonces_and_actor_timers_are_saved_and_cannot_replay_attempts() {
        let c = career();
        let mut book = Book::default();
        assert!(eligible(c, true));
        assert!(book.adopt(c, false).is_err());
        assert_eq!(book, Book::default());
        book.adopt(c, true).unwrap();
        let original = book;
        assert_eq!(book.begin(0, false, 1, 100), None);
        assert_eq!(book, original);
        let first = book.begin(0, true, 0x01093199, 100).unwrap();
        assert_eq!(book.recast(0), RECAST);
        let mut paid = book;
        assert_eq!(book.begin(0, true, 0x01093199, 100), None);
        assert_eq!(book, paid);
        book = Book::decode(&book.encode()).unwrap();
        assert_eq!(book, paid);
        assert!(book.begin(1, true, 0x01093199, 100).is_some());
        assert_eq!(book.recast(0), RECAST);
        assert_eq!(book.recast(1), RECAST);
        for _ in 0..RECAST {
            book.tick();
        }
        assert_eq!(book.recast(0), 0);
        book.begin(0, true, 0x01093199, 100).unwrap();
        assert_eq!(book.nonces[0], 2);
        assert_eq!(paid.begin(0, true, 1, 100), None); // paid recast is authoritative
        let mut clone = original;
        assert_eq!(clone.begin(0, true, 0x01093199, 100), Some(first));
        book.validate(c, true).unwrap();
        assert!(book.validate(c, false).is_err());
        for at in [0, 4, 8, 16, 23, 100, 127] {
            let mut bad = book.encode();
            bad[at] ^= 1;
            assert!(Book::decode(&bad).is_err(), "offset{at}");
        }
    }
    #[test]
    fn claims_persist_through_leash_restart_and_extension_then_reset_after_real_respawn() {
        let area = self::area(false);
        let after = self::area(true);
        let mut claims = Claims::new(&area);
        let mut pop = Population::new(&area);
        assert!(claims.mark(0x01093199));
        assert!(!claims.mark(0x01093199));
        claims.validate(true, area.identity(), pop).unwrap();
        let mut round =
            Round::for_career(crate::practice::Opponent::Area(0x01093199), 20, career()).unwrap();
        round.finish(Outcome::Stopped);
        pop.resolve(Some(round));
        claims.observe(&[round], pop);
        assert!(claims.spent(0x01093199));
        let saved = Claims::decode(&claims.encode()).unwrap();
        assert_eq!(saved, claims);
        let expanded = claims.extend(&area, &after).unwrap();
        assert!(expanded.spent(0x01093199));
        assert!(!expanded.spent(0x01093189));
        expanded
            .validate(true, after.identity(), Population::new(&after))
            .unwrap();
        // Private terminal fixture, not an earned fight or leveling simulation.
        let mut timer = pop.encode();
        timer[20..24].fill(0);
        pop = Population::decode(&timer).unwrap();
        round.enemy_hp = 0;
        round.outcome = Outcome::Won;
        pop.resolve(Some(round));
        claims.observe(&[round], pop);
        assert_eq!(claims.rows[0].flags, 3);
        let mut timer = pop.encode();
        timer[20..24].copy_from_slice(&1u32.to_le_bytes());
        pop = Population::decode(&timer).unwrap();
        let mut empty = None;
        pop.tick_with_motion(&mut empty, None, glam::Vec3::ZERO, None);
        claims.observe(&[], pop);
        assert!(!claims.spent(0x01093199));
        assert!(claims.mark(0x01093199));
        for at in [0, 4, 20, 31, 36, 39, CLAIMS_SIZE - 1] {
            let mut b = claims.encode();
            b[at] ^= 0x80;
            assert!(Claims::decode(&b).is_err(), "offset{at}");
        }
        assert!(claims.validate(true, 42, pop).is_err());
    }
}
