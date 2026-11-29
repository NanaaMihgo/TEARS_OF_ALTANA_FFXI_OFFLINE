//! Target-owned generic native TP. Numeric ownership transfers once from the
//! prior query-selected cache; zero never falls through to another mirror.
//! This domain does not admit encounters or replace dedicated/PET TP owners.
use crate::{
    dark_magic,
    enemies::Reference,
    jobs::Career,
    practice::{Opponent, Round},
    samurai,
};
use std::sync::Arc;

pub const CAPACITY: usize = 128;
pub const RECORD_SIZE: usize = 3_136;
pub const MAX_TP: u16 = 3_000;
const HEADER: usize = 64;
const ROW_SIZE: usize = 24;
const MAGIC: &[u8; 8] = b"FFXINTP1";
pub const SOURCE: &str = "FFXI_NATIVE_TP 1\nrecord FFXINTP1 revision1 header64 rows128x24 extent3136 reservedzero never-used-allzero used-bound-or-explicitly-departed-unbound\npolicy generic-native-all-jobs-after-one-adoption exact-SAM-query-selection-else-Dark including-zero no-sum-max-fallback-or-reimport\npolicy actual-world-reference-complete-unique-native-owner-union128 dedicated-PUP-mentor-SAM-Maat-and-typed-PET-excluded\npolicy new-body-zero cap3000 conserved-credit-drain-spend no-clock-RNG-decay-or-new-epoch explicit-retirement-before-rearm\npolicy ordinary-empty-retains-world explicit-depart-clears-rows-unbinds-preserves-adoption no-world-switch-from-merely-empty\nscope record-does-not-itself-authorize-runtime-save-admission-Horde-Charm-or-source-grants\n";
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    if HEADER + CAPACITY * ROW_SIZE != RECORD_SIZE || MAX_TP != crate::tactical::MAX_TP {
        return Err("Native TP dimensions/cap differ from policy".into());
    }
    Ok(())
}
#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub world: (u64, u64),
    /// Complete authoritative native owner union, including terminal bodies that
    /// await settlement. An empty list is explicit, not a truncated projection.
    pub owners: &'a [Option<Round>],
}
#[derive(Clone, Copy)]
pub struct Legacy<'a> {
    pub career: Career,
    pub samurai: &'a samurai::State,
    pub dark_magic: &'a dark_magic::State,
}
/// These identities always retain their separately authored action TP. The
/// Authority also authenticates the actual trial/duel before special dispatch.
pub fn separately_owned(actor: u32) -> bool {
    actor == crate::puppetmaster_trial::MENTOR_ACTOR
        || actor == crate::limit_break::stars::SAMURAI_MAAT
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Row {
    actor: u32,
    amount: u16,
    reference: Option<Reference>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Data {
    used: bool,
    world: Option<(u64, u64)>,
    rows: [Row; CAPACITY],
}
impl Default for Data {
    fn default() -> Self {
        Self {
            used: false,
            world: None,
            rows: [Row::default(); CAPACITY],
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Book {
    data: Arc<Data>,
}

fn actual(context: Context<'_>) -> Result<Vec<Round>, String> {
    if context.world.0 == 0 || context.world.1 == 0 {
        return Err("Native TP requires actual scene and population".into());
    }
    let rows: Vec<_> = context.owners.iter().flatten().copied().collect();
    if rows.len() > CAPACITY {
        return Err("Native TP owner union exceeds128 bodies".into());
    }
    let mut ids = std::collections::BTreeSet::new();
    for row in &rows {
        if !matches!(row.opponent, Opponent::Area(_)) || !ids.insert(row.opponent.npc_id()) {
            return Err("Native TP requires unique actual native owners".into());
        }
        row.validate_for_cap(crate::resources::MAX_RESOURCE)?;
        crate::enemies::builtin()?.resolve(
            row.enemy_reference()
                .ok_or("Native TP owner lacks bound definition")?,
        )?;
    }
    Ok(rows)
}
fn generic_live(row: Round) -> bool {
    row.active() && row.enemy_hp > 0 && !separately_owned(row.opponent.npc_id())
}
impl Legacy<'_> {
    fn validate(&self, context: Context<'_>, owners: &[Round]) -> Result<(), String> {
        self.career
            .validate(crate::job_content::rules_for(self.career)?)?;
        // Preserve full record grammar. Career/merit/paid action permission for
        // these immutable input carriers remains the caller's existing check.
        if samurai::State::decode(&self.samurai.encode())? != *self.samurai
            || dark_magic::State::decode(&self.dark_magic.encode())? != *self.dark_magic
        {
            return Err("Native TP import has noncanonical legacy carriers".into());
        }
        for source in [
            self.samurai.bound_target(),
            self.dark_magic.enemy_tp_source(),
        ]
        .into_iter()
        .flatten()
        {
            if source.0 != context.world.0
                || !owners
                    .iter()
                    .any(|r| r.active() && r.enemy_hp > 0 && r.opponent.npc_id() == source.1)
            {
                return Err("Native TP import cache lacks its actual current native source".into());
            }
        }
        Ok(())
    }
    fn amount(&self, scene: u64, actor: u32) -> u16 {
        if samurai::tracks_enemy_tp(self.career) {
            self.samurai.enemy_tp(scene, actor)
        } else {
            self.dark_magic.enemy_tp(scene, actor)
        }
    }
}
impl Book {
    pub fn used(&self) -> bool {
        self.data.used
    }
    pub fn world(&self) -> Option<(u64, u64)> {
        self.data.world
    }
    pub fn len(&self) -> usize {
        self.data.rows.iter().filter(|r| r.actor != 0).count()
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    pub fn amount(&self, actor: u32) -> Option<u16> {
        self.data
            .rows
            .iter()
            .find(|r| r.actor == actor && actor != 0)
            .map(|r| r.amount)
    }
    fn structural(&self) -> Result<(), String> {
        validate_definition()?;
        if !self.used() {
            return if *self.data == Data::default() {
                Ok(())
            } else {
                Err("Unused native TP record has state".into())
            };
        }
        if self
            .world()
            .is_some_and(|(scene, population)| scene == 0 || population == 0)
            || self.world().is_none() && !self.is_empty()
        {
            return Err("Native TP record lacks its world binding".into());
        }
        let mut prior = 0;
        let mut empty = false;
        for row in self.data.rows {
            if row.actor == 0 {
                empty = true;
                if row != Row::default() {
                    return Err("Empty native TP row contains state".into());
                }
            } else {
                if empty || row.actor <= prior || row.amount > MAX_TP || separately_owned(row.actor)
                {
                    return Err("Noncanonical native TP target/order/cap".into());
                }
                crate::enemies::builtin()?.resolve(
                    row.reference
                        .ok_or("Native TP row lacks actual reference")?,
                )?;
                prior = row.actor;
            }
        }
        Ok(())
    }
    /// One atomic import; the carriers remain unchanged and must subsequently
    /// be treated as inert history by every new-policy runtime consumer.
    pub fn adopt_checked(
        &mut self,
        context: Context<'_>,
        legacy: Legacy<'_>,
    ) -> Result<bool, String> {
        self.structural()?;
        if self.used() {
            self.validate(context)?;
            return Ok(false);
        }
        let owners = actual(context)?;
        legacy.validate(context, &owners)?;
        let mut next = Self::default();
        let data = Arc::make_mut(&mut next.data);
        data.used = true;
        data.world = Some(context.world);
        let mut rows: Vec<_> = owners
            .into_iter()
            .filter(|r| generic_live(*r))
            .map(|r| Row {
                actor: r.opponent.npc_id(),
                amount: legacy.amount(context.world.0, r.opponent.npc_id()),
                reference: r.enemy_reference(),
            })
            .collect();
        rows.sort_by_key(|r| r.actor);
        data.rows[..rows.len()].copy_from_slice(&rows);
        next.validate(context)?;
        *self = next;
        Ok(true)
    }
    /// New native lives start at zero. Same actor/reference rearm requires the
    /// caller's explicit retire hook; no absent universal epoch is fabricated.
    pub fn prepare_checked(&mut self, context: Context<'_>) -> Result<(), String> {
        self.structural()?;
        if !self.used() {
            return Err("Adopt native TP authority before preparing owners".into());
        }
        let owners = actual(context)?;
        if self.world().is_some_and(|world| world != context.world) {
            return Err("Native TP cannot switch bound worlds without explicit departure".into());
        }
        let mut rows = Vec::new();
        for owner in owners.into_iter().filter(|r| generic_live(*r)) {
            let actor = owner.opponent.npc_id();
            let reference = owner.enemy_reference();
            let old = self.data.rows.iter().find(|r| r.actor == actor);
            if old.is_some_and(|r| r.reference != reference) {
                return Err("Retire native TP before replacing an actual native reference".into());
            }
            rows.push(Row {
                actor,
                amount: old.map_or(0, |r| r.amount),
                reference,
            });
        }
        rows.sort_by_key(|r| r.actor);
        let mut next = self.clone();
        let data = Arc::make_mut(&mut next.data);
        data.world = Some(context.world);
        data.rows = [Row::default(); CAPACITY];
        data.rows[..rows.len()].copy_from_slice(&rows);
        next.validate(context)?;
        *self = next;
        Ok(())
    }
    pub fn credit(&mut self, context: Context<'_>, actor: u32, amount: u16) -> Result<u16, String> {
        self.validate(context)?;
        let index = self
            .data
            .rows
            .iter()
            .position(|r| r.actor == actor && actor != 0)
            .ok_or("Native TP credit lacks its generic actual owner")?;
        let gain = amount.min(MAX_TP - self.data.rows[index].amount);
        if gain > 0 {
            Arc::make_mut(&mut self.data).rows[index].amount += gain;
        }
        Ok(gain)
    }
    pub fn drain(
        &mut self,
        context: Context<'_>,
        actor: u32,
        requested: u16,
    ) -> Result<u16, String> {
        self.validate(context)?;
        let index = self
            .data
            .rows
            .iter()
            .position(|r| r.actor == actor && actor != 0)
            .ok_or("Native TP drain lacks its generic actual owner")?;
        let taken = requested.min(self.data.rows[index].amount);
        if taken > 0 {
            Arc::make_mut(&mut self.data).rows[index].amount -= taken;
        }
        Ok(taken)
    }
    pub fn spend_all(&mut self, context: Context<'_>, actor: u32) -> Result<u16, String> {
        self.drain(context, actor, MAX_TP)
    }
    /// Explicit actual-life retirement. Zero is otherwise retained as an
    /// authoritative value; ordinary last-row removal does not permit zoning.
    pub fn retire(&mut self, actor: u32) -> bool {
        let Some(index) = self
            .data
            .rows
            .iter()
            .position(|r| r.actor == actor && actor != 0)
        else {
            return false;
        };
        let data = Arc::make_mut(&mut self.data);
        for at in index..CAPACITY - 1 {
            data.rows[at] = data.rows[at + 1];
        }
        data.rows[CAPACITY - 1] = Row::default();
        true
    }
    /// Retirement authenticates retained rows against the full actual owner
    /// union, including simultaneous terminal bodies awaiting settlement. It
    /// neither allocates missing rows nor requires already retired peers back.
    pub fn retire_checked(&mut self, context: Context<'_>, actor: u32) -> Result<bool, String> {
        self.structural()?;
        if !self.used() {
            return Ok(false);
        }
        let owners = actual(context)?;
        if self.world() != Some(context.world) {
            return Err("Native TP retirement differs from its actual world".into());
        }
        for row in self.data.rows.iter().filter(|row| row.actor != 0) {
            if !owners.iter().any(|owner| {
                owner.opponent.npc_id() == row.actor && owner.enemy_reference() == row.reference
            }) {
                return Err("Native TP retirement has an orphaned or replaced native row".into());
            }
        }
        Ok(self.retire(actor))
    }
    /// Explicit departure retains adoption but is the sole operation that
    /// permits the next preparation to bind a different actual world.
    pub fn depart(&mut self) {
        if !self.used() {
            return;
        }
        let data = Arc::make_mut(&mut self.data);
        data.world = None;
        data.rows = [Row::default(); CAPACITY];
    }
    pub fn validate(&self, context: Context<'_>) -> Result<(), String> {
        self.structural()?;
        if !self.used() {
            return Ok(());
        }
        // Explicit departure is durable adoption history even in the worldless
        // Character projection. It never authorizes live bodies or preparation.
        if self.world().is_none() {
            if context.owners.iter().any(Option::is_some)
                || (context.world.0 == 0) != (context.world.1 == 0)
            {
                return Err("Departed native TP requires an empty complete owner union and whole world pair".into());
            }
            return Ok(());
        }
        let owners = actual(context)?;
        if self.world().is_some_and(|world| world != context.world) {
            return Err("Native TP belongs to another actual world".into());
        }
        let expected: Vec<_> = owners.into_iter().filter(|r| generic_live(*r)).collect();
        if expected.len() != self.len() {
            return Err("Native TP does not cover the complete living generic owner set".into());
        }
        for row in self.data.rows.iter().filter(|r| r.actor != 0) {
            if !expected
                .iter()
                .any(|r| r.opponent.npc_id() == row.actor && r.enemy_reference() == row.reference)
            {
                return Err("Native TP row is orphaned or has a different actual reference".into());
            }
        }
        Ok(())
    }
    pub fn encode(&self, context: Context<'_>) -> Result<Vec<u8>, String> {
        self.validate(context)?;
        let mut bytes = vec![0; RECORD_SIZE];
        if !self.used() {
            return Ok(bytes);
        }
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..14].copy_from_slice(&(self.len() as u16).to_le_bytes());
        let flags = if self.world().is_some() { 3u16 } else { 1 };
        bytes[14..16].copy_from_slice(&flags.to_le_bytes());
        bytes[16..24].copy_from_slice(&identity().to_le_bytes());
        if let Some((scene, population)) = self.world() {
            bytes[24..32].copy_from_slice(&scene.to_le_bytes());
            bytes[32..40].copy_from_slice(&population.to_le_bytes());
        }
        for (row, b) in self
            .data
            .rows
            .iter()
            .zip(bytes[HEADER..].as_chunks_mut::<ROW_SIZE>().0)
        {
            b[..4].copy_from_slice(&row.actor.to_le_bytes());
            b[4..6].copy_from_slice(&row.amount.to_le_bytes());
            if let Some(reference) = row.reference {
                b[8..24].copy_from_slice(&reference.encode());
            }
        }
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8], context: Context<'_>) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid native TP record extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        let count = usize::from(u16::from_le_bytes(bytes[12..14].try_into().unwrap()));
        let flags = u16::from_le_bytes(bytes[14..16].try_into().unwrap());
        let scene = u64::from_le_bytes(bytes[24..32].try_into().unwrap());
        let population = u64::from_le_bytes(bytes[32..40].try_into().unwrap());
        if &bytes[..8] != MAGIC
            || bytes[8..12] != 1u32.to_le_bytes()
            || count > CAPACITY
            || !matches!(flags, 1 | 3)
            || bytes[16..24] != identity().to_le_bytes()
            || bytes[40..HEADER].iter().any(|b| *b != 0)
            || flags == 1 && (scene != 0 || population != 0 || count != 0)
            || flags == 3 && (scene == 0 || population == 0)
            || bytes[HEADER + count * ROW_SIZE..].iter().any(|b| *b != 0)
        {
            return Err("Unknown or noncanonical native TP header/tail".into());
        }
        let mut book = Self::default();
        let data = Arc::make_mut(&mut book.data);
        data.used = true;
        data.world = if flags == 3 {
            Some((scene, population))
        } else {
            None
        };
        for (row, b) in data.rows.iter_mut().zip(
            bytes[HEADER..HEADER + count * ROW_SIZE]
                .as_chunks::<ROW_SIZE>()
                .0,
        ) {
            if b[6..8] != [0; 2] {
                return Err("Nonzero native TP row reserved bytes".into());
            }
            *row = Row {
                actor: u32::from_le_bytes(b[..4].try_into().unwrap()),
                amount: u16::from_le_bytes(b[4..6].try_into().unwrap()),
                reference: Reference::decode(&b[8..24])?,
            };
            if row.actor == 0 {
                return Err("Empty counted native TP owner".into());
            }
        }
        book.validate(context)?;
        if book.encode(context)?.as_slice() != bytes {
            return Err("Noncanonical native TP encoding".into());
        }
        Ok(book)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jobs::{ChangeContext, Job};
    const WORLD: (u64, u64) = (77, 88);
    fn career(job: Job) -> Career {
        Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).unwrap()
    }
    fn with_support(main: Job, sub: Job) -> Career {
        let mut c = career(main);
        let rules = crate::job_content::rules_for(c).unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(30)
                .unwrap(),
            rules,
        )
        .unwrap();
        assert!(c.accept_elder_memories().unwrap());
        let mut bag = crate::inventory::Bag::default();
        for item in crate::support_job::ITEMS {
            assert!(bag.add(item, 1));
            assert_eq!(c.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(c.observe_support_zone());
        assert!(c
            .select_support(
                Some(sub),
                ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                }
            )
            .unwrap());
        c
    }
    /// Actual catalog identities/references, not a co-location, encounter entry,
    /// acquisition or loaded128-body claim. World tuples are analytical inputs.
    fn actual_owners(count: usize) -> Vec<Option<Round>> {
        let ids: std::collections::BTreeSet<_> = include_str!("../content/campaign/enemies.txt")
            .lines()
            .filter_map(|line| {
                let mut p = line.split_whitespace();
                if p.next()? != "spawn" {
                    return None;
                }
                p.next()?;
                u32::from_str_radix(p.next()?.trim_start_matches("0x"), 16).ok()
            })
            .collect();
        let rows: Vec<_> = ids
            .into_iter()
            .filter(|id| !separately_owned(*id))
            .filter_map(|id| {
                Round::for_career(Opponent::Area(id), 100, career(Job::Warrior))
                    .ok()
                    .map(Some)
            })
            .take(count)
            .collect();
        assert_eq!(rows.len(), count);
        rows
    }
    fn context(owners: &[Option<Round>]) -> Context<'_> {
        Context {
            world: WORLD,
            owners,
        }
    }
    fn actor(owners: &[Option<Round>], index: usize) -> u32 {
        owners[index].unwrap().opponent.npc_id()
    }
    fn zero_book(owners: &[Option<Round>]) -> Book {
        let samurai = samurai::State::default();
        let dark_magic = dark_magic::State::default();
        let mut book = Book::default();
        assert!(book
            .adopt_checked(
                context(owners),
                Legacy {
                    career: career(Job::Warrior),
                    samurai: &samurai,
                    dark_magic: &dark_magic
                }
            )
            .unwrap());
        book
    }
    #[test]
    fn native_tp_adoption_selects_actual_sam_cache_without_max_sum_or_hidden_fallback() {
        let owners = actual_owners(2);
        let id = actor(&owners, 0);
        let other = actor(&owners, 1);
        let c = with_support(Job::Samurai, Job::DarkKnight);
        let mut sam = samurai::State::default();
        sam.record_enemy_tp(c, WORLD.0, id, 900);
        let mut dark = dark_magic::State::default();
        dark.record_enemy_tp(WORLD.0, id, 1600);
        sam.validate(c, true, samurai::Merits::default()).unwrap();
        dark.validate(c).unwrap();
        let old_sam = sam.encode();
        let old_dark = dark.encode();
        let mut book = Book::default();
        assert!(book
            .adopt_checked(
                context(&owners),
                Legacy {
                    career: c,
                    samurai: &sam,
                    dark_magic: &dark
                }
            )
            .unwrap());
        assert_eq!(book.amount(id), Some(900));
        assert_eq!(book.amount(other), Some(0));
        assert_eq!(sam.encode(), old_sam);
        assert_eq!(dark.encode(), old_dark);
        assert_eq!(book.drain(context(&owners), id, 3000).unwrap(), 900);
        assert_eq!(book.amount(id), Some(0));
        sam.record_enemy_tp(c, WORLD.0, id, 3000);
        dark.record_enemy_tp(WORLD.0, id, 3000);
        let bytes = book.encode(context(&owners)).unwrap();
        assert!(!book
            .adopt_checked(
                context(&owners),
                Legacy {
                    career: c,
                    samurai: &sam,
                    dark_magic: &dark
                }
            )
            .unwrap());
        assert_eq!(book.encode(context(&owners)).unwrap(), bytes);
        assert_eq!(book.spend_all(context(&owners), id).unwrap(), 0);
        // SAM's selected zero is authoritative even when Dark holds real TP.
        let empty_sam = samurai::State::default();
        let mut zero = Book::default();
        zero.adopt_checked(
            context(&owners),
            Legacy {
                career: c,
                samurai: &empty_sam,
                dark_magic: &dark,
            },
        )
        .unwrap();
        assert_eq!(zero.amount(id), Some(0));
    }
    #[test]
    fn native_tp_main_dragoon_support_sam_and_dark_selection_are_exact() {
        let owners = actual_owners(1);
        let id = actor(&owners, 0);
        for c in [
            with_support(Job::Dragoon, Job::DarkKnight),
            with_support(Job::Warrior, Job::Samurai),
        ] {
            assert!(samurai::tracks_enemy_tp(c));
            let mut sam = samurai::State::default();
            sam.record_enemy_tp(c, WORLD.0, id, 321);
            let mut dark = dark_magic::State::default();
            if c.main() == Some(Job::Dragoon) {
                dark.record_enemy_tp(WORLD.0, id, 777);
            }
            sam.validate(c, true, samurai::Merits::default()).unwrap();
            dark.validate(c).unwrap();
            let mut book = Book::default();
            book.adopt_checked(
                context(&owners),
                Legacy {
                    career: c,
                    samurai: &sam,
                    dark_magic: &dark,
                },
            )
            .unwrap();
            assert_eq!(book.amount(id), Some(321));
        }
        let c = career(Job::DarkKnight);
        assert!(!samurai::tracks_enemy_tp(c));
        let sam = samurai::State::default();
        let mut dark = dark_magic::State::default();
        dark.record_enemy_tp(WORLD.0, id, 456);
        dark.validate(c).unwrap();
        let mut book = Book::default();
        book.adopt_checked(
            context(&owners),
            Legacy {
                career: c,
                samurai: &sam,
                dark_magic: &dark,
            },
        )
        .unwrap();
        assert_eq!(book.amount(id), Some(456));
        let mut wrong_scene = dark_magic::State::default();
        wrong_scene.record_enemy_tp(WORLD.0 + 1, id, 999);
        let mut rejected = Book::default();
        assert!(rejected
            .adopt_checked(
                context(&owners),
                Legacy {
                    career: c,
                    samurai: &sam,
                    dark_magic: &wrong_scene
                }
            )
            .is_err());
        assert!(!rejected.used());
    }
    #[test]
    fn native_tp_128_actual_owners_all_job_credits_conservation_and_129_rollback() {
        let owners = actual_owners(128);
        let mut book = zero_book(&owners);
        assert_eq!(book.len(), 128);
        for owner in &owners {
            assert_eq!(book.amount(owner.unwrap().opponent.npc_id()), Some(0));
        }
        let id = actor(&owners, 0);
        let other = actor(&owners, 1);
        assert_eq!(book.credit(context(&owners), id, u16::MAX).unwrap(), 3000);
        assert_eq!(book.credit(context(&owners), id, 60).unwrap(), 0);
        assert_eq!(book.credit(context(&owners), other, 100).unwrap(), 100);
        assert_eq!(book.drain(context(&owners), id, 37).unwrap(), 37);
        assert_eq!(book.spend_all(context(&owners), id).unwrap(), 2963);
        assert_eq!(book.amount(id), Some(0));
        assert_eq!(book.amount(other), Some(100));
        let before = book.encode(context(&owners)).unwrap();
        let more = actual_owners(129);
        assert!(book.prepare_checked(context(&more)).is_err());
        assert_eq!(book.encode(context(&owners)).unwrap(), before);
        let unknown = actor(&more, 128);
        assert!(book.credit(context(&owners), unknown, 100).is_err());
        assert!(book.drain(context(&owners), unknown, 100).is_err());
        assert_eq!(book.encode(context(&owners)).unwrap(), before);
        let mut duplicate = owners.clone();
        duplicate[127] = duplicate[0];
        assert!(book.prepare_checked(context(&duplicate)).is_err());
        assert_eq!(book.encode(context(&owners)).unwrap(), before);
        let sam = samurai::State::default();
        let dark = dark_magic::State::default();
        let mut absent = Book::default();
        assert!(absent
            .adopt_checked(
                context(&more),
                Legacy {
                    career: career(Job::Warrior),
                    samurai: &sam,
                    dark_magic: &dark
                }
            )
            .is_err());
        assert!(!absent.used());
    }
    #[test]
    fn native_tp_cold_cow_wrong_world_and_reference_are_strict() {
        let owners = actual_owners(2);
        let mut book = zero_book(&owners);
        let id = actor(&owners, 0);
        book.credit(context(&owners), id, 601).unwrap();
        let sibling = book.clone();
        assert!(Arc::ptr_eq(&book.data, &sibling.data));
        let bytes = book.encode(context(&owners)).unwrap();
        let mut cold = Book::decode(&bytes, context(&owners)).unwrap();
        assert_eq!(cold, book);
        assert_eq!(cold.drain(context(&owners), id, 201).unwrap(), 201);
        assert_eq!(cold.amount(id), Some(400));
        assert_eq!(book.amount(id), Some(601));
        book.drain(context(&owners), id, 1).unwrap();
        assert!(!Arc::ptr_eq(&book.data, &sibling.data));
        assert_eq!(sibling.amount(id), Some(601));
        let wrong = Context {
            world: (WORLD.0, WORLD.1 + 1),
            owners: &owners,
        };
        let saved = book.encode(context(&owners)).unwrap();
        assert!(book.credit(wrong, id, 100).is_err());
        assert_eq!(book.encode(context(&owners)).unwrap(), saved);
        let mut foreign = bytes.clone();
        let reference = actual_owners(128)
            .iter()
            .flatten()
            .filter_map(|row| row.enemy_reference())
            .find(|reference| Some(*reference) != owners[0].unwrap().enemy_reference())
            .expect("actual alternative native reference");
        foreign[HEADER + 8..HEADER + 24].copy_from_slice(&reference.encode());
        assert!(Book::decode(&foreign, context(&owners)).is_err());
        let mut orphan = owners.clone();
        orphan[0] = None;
        assert!(Book::decode(&bytes, context(&orphan)).is_err());
    }
    #[test]
    fn native_tp_retirement_rearm_and_explicit_departure_never_reimport_or_switch_silently() {
        let owners = actual_owners(1);
        let id = actor(&owners, 0);
        let mut book = zero_book(&owners);
        book.credit(context(&owners), id, 999).unwrap();
        assert!(book.retire(id));
        assert!(!book.retire(id));
        assert!(book.is_empty() && book.used());
        assert_eq!(book.world(), Some(WORLD));
        assert!(book.validate(context(&owners)).is_err());
        book.validate(context(&[])).unwrap();
        let next = Context {
            world: (WORLD.0 + 1, WORLD.1 + 1),
            owners: &[],
        };
        let before = book.encode(context(&[])).unwrap();
        assert!(book.prepare_checked(next).is_err());
        assert_eq!(book.encode(context(&[])).unwrap(), before);
        book.prepare_checked(context(&owners)).unwrap();
        assert_eq!(
            book.amount(id),
            Some(0),
            "real new-body hook retired the prior same-reference life"
        );
        book.credit(context(&owners), id, 100).unwrap();
        book.depart();
        assert!(book.used() && book.is_empty());
        assert_eq!(book.world(), None);
        let inert = book.encode(next).unwrap();
        assert_eq!(&inert[14..16], &1u16.to_le_bytes());
        assert_eq!(Book::decode(&inert, next).unwrap(), book);
        let worldless = Context {
            world: (0, 0),
            owners: &[],
        };
        assert_eq!(book.encode(worldless).unwrap(), inert);
        assert_eq!(Book::decode(&inert, worldless).unwrap(), book);
        for partial in [(0, WORLD.1), (WORLD.0, 0)] {
            let invalid = Context {
                world: partial,
                owners: &[],
            };
            assert!(book.encode(invalid).is_err());
            assert!(Book::decode(&inert, invalid).is_err());
        }
        assert!(book.encode(context(&owners)).is_err());
        assert!(Book::decode(&inert, context(&owners)).is_err());
        assert!(book.prepare_checked(worldless).is_err());
        assert_eq!(book.encode(worldless).unwrap(), inert);
        let arrival = Context {
            world: next.world,
            owners: &owners,
        };
        book.prepare_checked(arrival).unwrap();
        assert_eq!(book.world(), Some(next.world));
        assert_eq!(book.amount(id), Some(0));
        let empty_sam = samurai::State::default();
        let mut stale_dark = dark_magic::State::default();
        stale_dark.record_enemy_tp(next.world.0, id, 3000);
        assert!(!book
            .adopt_checked(
                arrival,
                Legacy {
                    career: career(Job::DarkKnight),
                    samurai: &empty_sam,
                    dark_magic: &stale_dark
                }
            )
            .unwrap());
        assert_eq!(book.amount(id), Some(0));
    }
    #[test]
    fn native_tp_special_owners_and_terminal_generic_bodies_do_not_alias() {
        assert!(separately_owned(crate::puppetmaster_trial::MENTOR_ACTOR));
        assert!(separately_owned(crate::limit_break::stars::SAMURAI_MAAT));
        let mut owners = actual_owners(1);
        let id = actor(&owners, 0);
        let special = Round::for_career(
            Opponent::Area(crate::limit_break::stars::SAMURAI_MAAT),
            100,
            career(Job::Warrior),
        )
        .unwrap();
        owners.push(Some(special));
        let mut book = zero_book(&owners);
        assert_eq!(book.len(), 1);
        assert_eq!(book.amount(special.opponent.npc_id()), None);
        let before = book.encode(context(&owners)).unwrap();
        assert!(book
            .credit(context(&owners), special.opponent.npc_id(), 100)
            .is_err());
        assert_eq!(book.encode(context(&owners)).unwrap(), before);
        book.credit(context(&owners), id, 500).unwrap();
        owners[0]
            .as_mut()
            .unwrap()
            .finish(crate::practice::Outcome::Stopped);
        book.prepare_checked(context(&owners)).unwrap();
        assert_eq!(book.amount(id), None);
        assert!(book.is_empty());
    }
    #[test]
    fn native_tp_codec_zero_history_reserved_and_bound_flags_are_canonical() {
        let owners = actual_owners(2);
        let book = zero_book(&owners);
        let bytes = book.encode(context(&owners)).unwrap();
        assert_eq!(bytes.len(), RECORD_SIZE);
        assert_eq!(&bytes[14..16], &3u16.to_le_bytes());
        assert_eq!(
            Book::default()
                .encode(Context {
                    world: (0, 0),
                    owners: &[]
                })
                .unwrap(),
            vec![0; RECORD_SIZE]
        );
        for at in [
            0,
            8,
            12,
            14,
            16,
            24,
            32,
            40,
            63,
            HEADER + 6,
            HEADER + 7,
            HEADER + 2 * ROW_SIZE,
            RECORD_SIZE - 1,
        ] {
            let mut bad = bytes.clone();
            bad[at] ^= 128;
            assert!(
                Book::decode(&bad, context(&owners)).is_err(),
                "accepted corruption at{at}"
            );
        }
        let mut over = bytes.clone();
        over[HEADER + 4..HEADER + 6].copy_from_slice(&(MAX_TP + 1).to_le_bytes());
        assert!(Book::decode(&over, context(&owners)).is_err());
        let mut duplicate = bytes.clone();
        duplicate[HEADER + ROW_SIZE..HEADER + 2 * ROW_SIZE]
            .copy_from_slice(&bytes[HEADER..HEADER + ROW_SIZE]);
        assert!(Book::decode(&duplicate, context(&owners)).is_err());
        assert!(Book::decode(&bytes[..RECORD_SIZE - 1], context(&owners)).is_err());
        let mut long = bytes.clone();
        long.push(0);
        assert!(Book::decode(&long, context(&owners)).is_err());
        let mut unbound = bytes.clone();
        unbound[14..16].copy_from_slice(&1u16.to_le_bytes());
        assert!(Book::decode(&unbound, context(&owners)).is_err());
    }
}
