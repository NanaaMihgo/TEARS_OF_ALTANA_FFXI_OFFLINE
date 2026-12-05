//! Earned Kazham passage and saved, reference-timed airship intent.
//! The host owns actors, proximity, action exclusion and the actual arrival
//! transaction. This book grants neither levels nor resources and cannot travel.
use crate::{
    currency::Wallet,
    inventory::{Bag, Item},
    jobs::Career,
    storage::Storage,
};

pub const SOURCE: &str = include_str!("../content/campaign/kazham.txt");
pub const RECORD_SIZE: usize = 96;
pub const GUDDAL: u32 = 0x010f6079;
pub const KEYS: [Item; 3] = [
    Item::GhelsbaChestKey,
    Item::PalboroughChestKey,
    Item::GiddeusChestKey,
];
pub const PURCHASE: u32 = 148_000;
pub const FARE: u32 = 200;
/// 144 fixed ticks per Vana'diel minute, six hours between departures.
pub const PERIOD: u32 = 360 * 144;
pub const FLIGHT: u32 = 120 * 144;

pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).eq([
        "FFXI_KAZHAM 1",
        "quest 1 kazham.airship-pass actor17784953 keys1024,1025,1026 or-gil148000 permanent",
        "drop 1 kazham.ghelsba-key actor17354865 item1024 chance25 authored",
        "drop 1 kazham.palborough-key actor17363252 item1025 chance25 authored",
        "drop 1 kazham.giddeus-key actor17371537 item1026 chance25 authored",
        "service 1 kazham.airship fare200 period51840 jeuno48960 kazham23040 flight17280",
        "policy host60 pause-freeze saved-world-clock no-offline-elapse reserve-fare pay-on-committed-arrival",
        "policy three-key-atomic-trade no-rank-level-gate unique-key-bag-storage-pending",
        "policy queue-cancel-refunds flight-cancel-refunds no-resource-refill no-client-destination",
        "record KAZ1 revision1 global-pass-voyage pending3 bounded96",
    ]) {
        return Err("Unknown Kazham passage revision; preserve save".into());
    }
    Ok(())
}
/// Joins owned identities, not inferred retail positions or scripts. Actor
/// placements, the selected drop subset and the return service are authored.
pub fn validate_stop(area: &crate::area::Definition) -> Result<(), String> {
    let ordinal = area.binding().area_ordinal;
    let (route, row, name, source) = match ordinal {
        246 => (Route::ToKazham, 120, "Guddal", 0x13f329e4a26de670),
        250 => (Route::ToJeuno, 83, "Dheo Nbolo", 0x26584cf985918678),
        _ => return Err("Unsupported Kazham airship stop".into()),
    };
    let a = area
        .actor(route.actor())
        .ok_or("Kazham passage clerk is absent")?;
    let binding = area.actor_binding(a.id);
    if area.binding().scene != route.source_scene()
        || a.source_row != row
        || a.name != name
        || a.role != crate::area::Role::Interactable
        || binding.entity_source != source
        || binding.entity_slot != 6720 + u32::from(ordinal)
    {
        return Err("Kazham passage clerk has an unknown owned identity/source/role".into());
    }
    Ok(())
}
/// The areas [`validate_acquisition`] requires: the two airship stops and the
/// key encounters' areas.
pub fn acquisition_areas() -> Vec<u16> {
    Route::ALL
        .iter()
        .map(|r| r.source_area())
        .chain(KEY_ENCOUNTERS.iter().map(|k| k.0))
        .collect()
}
/// The pass's key encounters: (area ordinal, actor, source row, name, source).
const KEY_ENCOUNTERS: [(u16, u32, u32, &str, u64); 3] = [
    (141, 0x0108d071, 113, "Orcish Fighter", 0x0fcd04a827e39ff6),
    (143, 0x0108f134, 308, "Copper Quadav", 0x9ea3aacddf6b4693),
    (145, 0x01091191, 401, "Yagudo Votary", 0x694248c40645f80a),
];
pub fn validate_acquisition(areas: &[crate::area::Definition]) -> Result<(), String> {
    validate_definition()?;
    for route in Route::ALL {
        validate_stop(
            areas
                .iter()
                .find(|a| a.binding().area_ordinal == route.source_area())
                .ok_or("Kazham access pack lacks a required airship stop")?,
        )?;
    }
    for (ordinal, actor, row, name, source) in KEY_ENCOUNTERS {
        let area = areas
            .iter()
            .find(|a| a.binding().area_ordinal == ordinal)
            .ok_or("Kazham pass lacks a required acquisition area")?;
        crate::enemies::builtin()?.validate_area(area)?;
        let a = area
            .actor(actor)
            .ok_or("Kazham pass lacks a required key encounter")?;
        let binding = area.actor_binding(actor);
        if a.source_row != row
            || a.name != name
            || a.role != crate::area::Role::Hostile
            || binding.entity_source != source
            || binding.entity_slot != 6720 + u32::from(ordinal)
            || !crate::landscapes::VERIFIED
                .iter()
                .any(|v| v.area == ordinal && v.scene == binding.scene)
        {
            return Err("Kazham key encounter has an unknown owned identity/source/role".into());
        }
    }
    Ok(())
}
/// Only the two missing source-bound key encounters may be appended by this
/// migration. The Fort fighter is already present and cannot be replay-added.
pub fn validate_key_expansion(
    before: &crate::area::Definition,
    after: &crate::area::Definition,
) -> Result<(), String> {
    before.validate_extension(after)?;
    let (actor, row, name, source) = match after.binding().area_ordinal {
        143 => (0x0108f134, 308, "Copper Quadav", 0x9ea3aacddf6b4693),
        145 => (0x01091191, 401, "Yagudo Votary", 0x694248c40645f80a),
        _ => return Err("Unsupported Kazham key population expansion".into()),
    };
    let added = after
        .actors()
        .iter()
        .filter(|a| before.actor(a.id).is_none())
        .collect::<Vec<_>>();
    if added.len() != 1
        || added[0].id != actor
        || added[0].source_row != row
        || added[0].name != name
        || added[0].role != crate::area::Role::Hostile
        || after.actor_binding(actor).entity_source != source
        || after.actor_binding(actor).entity_slot != 6720 + u32::from(after.binding().area_ordinal)
    {
        return Err("Kazham key expansion must retain existing actors and add exactly its source-bound encounter".into());
    }
    crate::landscapes::validate(after)?;
    crate::enemies::builtin()?.validate_area(after)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Pass {
    #[default]
    None,
    Keys,
    Purchased,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    #[default]
    Idle,
    Waiting,
    Flying,
    Ready,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Route {
    ToKazham = 1,
    ToJeuno = 2,
}
impl Route {
    pub const ALL: [Self; 2] = [Self::ToKazham, Self::ToJeuno];
    pub fn source_area(self) -> u16 {
        match self {
            Self::ToKazham => 246,
            Self::ToJeuno => 250,
        }
    }
    pub fn destination_area(self) -> u16 {
        match self {
            Self::ToKazham => 250,
            Self::ToJeuno => 246,
        }
    }
    pub fn source_scene(self) -> u64 {
        match self {
            Self::ToKazham => 0xc89eb4d32409a24a,
            Self::ToJeuno => 0x801b308e3376f92b,
        }
    }
    pub fn destination_scene(self) -> u64 {
        match self {
            Self::ToKazham => 0x801b308e3376f92b,
            Self::ToJeuno => 0xc89eb4d32409a24a,
        }
    }
    pub fn reverse(self) -> Self {
        match self {
            Self::ToKazham => Self::ToJeuno,
            Self::ToJeuno => Self::ToKazham,
        }
    }
    /// Return clerk is an authored offline service on this verified owned NPC.
    /// Its retail ticket-selling role has not been established.
    pub fn actor(self) -> u32 {
        match self {
            Self::ToKazham => GUDDAL,
            Self::ToJeuno => 0x010fa053,
        }
    }
    pub fn for_area(area: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.source_area() == area)
    }
    pub fn departure(self) -> u32 {
        match self {
            Self::ToKazham => 340 * 144,
            Self::ToJeuno => 160 * 144,
        }
    }
    /// Joining at the exact departure uses that departure; otherwise wait for
    /// the next one. The authored clock's epoch is not the retail epoch.
    pub fn wait(self, clock: crate::clock::WorldClock) -> u32 {
        (u64::from(self.departure()) + u64::from(PERIOD) - clock.ticks() % u64::from(PERIOD)) as u32
            % PERIOD
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Delivery {
    Inventory(Item),
    Pending(Item),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Book {
    enabled: bool,
    accepted: bool,
    pass: Pass,
    pending: u8,
    phase: Phase,
    route: Option<Route>,
    remaining: u32,
    nonce: u32,
}
impl Book {
    pub fn pages(self, ordinal: u16, actor: u32, bag: Bag, wallet: Wallet) -> Option<Vec<String>> {
        let route = Route::for_area(ordinal)?;
        if actor != route.actor() {
            return None;
        }
        if !self.enabled {
            return Some(vec![
                "Kazham passage requires the complete content pack and an explicit save upgrade."
                    .into(),
            ]);
        }
        if self.has_pass() {
            return Some(vec![format!("Your airship pass for Kazham is recorded. The fare is 200 gil each way. Reserve a voyage below to wait for the next departure, then make the two-hour Vana'diel flight. Carried gil: {}. Pause freezes the wait and flight.",wallet.gil()),
                "This offline service uses a dock queue and loading transition. Cancelling refunds the unspent fare. The pass is permanent; rank 5's city airship pass is separate.".into()]);
        }
        Some(vec!["Airship pass for Kazham: accept the request below, then bring Guddal one Ghelsba Chest Key, one Palborough Chest Key and one Giddeus Chest Key. Alternatively, choose the explicit 148,000 gil purchase. No level or nation rank is required.".into(),
            format!("Carried keys: Ghelsba {} / Palborough {} / Giddeus {}. Fight the selected Orcish Fighter in Fort Ghelsba, Copper Quadav in Palborough Mines and Yagudo Votary in Giddeus. This offline pack uses an authored 25% drop chance. Collect any pending key from Items.",bag.count(KEYS[0]),bag.count(KEYS[1]),bag.count(KEYS[2]))])
    }
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn accepted(self) -> bool {
        self.accepted
    }
    pub fn pass(self) -> Pass {
        self.pass
    }
    pub fn has_pass(self) -> bool {
        self.pass != Pass::None
    }
    pub fn phase(self) -> Phase {
        self.phase
    }
    pub fn busy(self) -> bool {
        self.phase != Phase::Idle
    }
    pub fn remaining(self) -> u32 {
        self.remaining
    }
    pub fn route(self) -> Option<Route> {
        self.route
    }
    pub fn ready(self) -> Option<(Route, u32)> {
        (self.phase == Phase::Ready).then(|| (self.route.expect("validated voyage"), self.nonce))
    }
    pub fn pending(self, item: Item) -> bool {
        KEYS.iter()
            .position(|i| *i == item)
            .is_some_and(|i| self.pending & (1 << i) != 0)
    }
    pub fn pending_count(self) -> u16 {
        self.pending.count_ones() as u16
    }
    /// Explicit complete-content adoption, never an automatic decoder grant.
    pub fn adopt(&mut self, career: Career, complete: bool) -> Result<bool, String> {
        validate_definition()?;
        if !complete || !crate::campaign::nation_play(career.campaign()) {
            return Err("Complete Kazham access/acquisition pack required; preserve save".into());
        }
        if self.enabled {
            return Ok(false);
        }
        if *self != Self::default() {
            return Err("Disabled Kazham book contains state".into());
        }
        self.enabled = true;
        Ok(true)
    }
    pub(crate) fn accept(&mut self) -> bool {
        if !self.enabled || self.accepted || self.has_pass() || self.busy() {
            return false;
        }
        self.accepted = true;
        true
    }
    pub(crate) fn trade(&mut self, bag: &mut Bag) -> bool {
        if !self.enabled || !self.accepted || self.has_pass() || self.busy() {
            return false;
        }
        let mut next = *bag;
        for key in KEYS {
            if !next.remove(key, 1) {
                return false;
            }
        }
        self.pass = Pass::Keys;
        *bag = next;
        true
    }
    pub(crate) fn purchase(&mut self, wallet: &mut Wallet) -> bool {
        if !self.enabled || !self.accepted || self.has_pass() || self.busy() {
            return false;
        }
        let mut next = *wallet;
        if !next.debit(PURCHASE) {
            return false;
        }
        self.pass = Pass::Purchased;
        *wallet = next;
        true
    }
    /// Only the authority's already-attributed, one-time victory edge calls
    /// this. No past kills are scanned on adoption or Continue. Three bounded
    /// overflow claims are independent of the legacy ten-entry material pool.
    pub(crate) fn award(
        &mut self,
        actor: u32,
        roll: u8,
        bag: &mut Bag,
        storage: Storage,
    ) -> Option<Delivery> {
        if !self.enabled || self.has_pass() || roll >= 25 {
            return None;
        }
        let i = match actor {
            0x0108d071 => 0,
            0x0108f134 => 1,
            0x01091191 => 2,
            _ => return None,
        };
        let key = KEYS[i];
        if bag.count(key) > 0 || storage.count(key) > 0 || self.pending(key) {
            return None;
        }
        if bag.add(key, 1) {
            Some(Delivery::Inventory(key))
        } else {
            self.pending |= 1 << i;
            Some(Delivery::Pending(key))
        }
    }
    pub(crate) fn collect(&mut self, bag: &mut Bag) -> u16 {
        if !self.enabled || self.busy() {
            return 0;
        }
        let mut n = 0;
        for (i, key) in KEYS.into_iter().enumerate() {
            if self.pending(key) && bag.add(key, 1) {
                self.pending &= !(1 << i);
                n += 1;
            }
        }
        n
    }
    pub(crate) fn begin(
        &mut self,
        route: Route,
        clock: crate::clock::WorldClock,
        wallet: Wallet,
    ) -> bool {
        if !self.enabled
            || !self.has_pass()
            || self.busy()
            || wallet.gil() < FARE
            || !wallet.enabled()
        {
            return false;
        }
        let Some(nonce) = self.nonce.checked_add(1) else {
            return false;
        };
        let wait = route.wait(clock);
        self.nonce = nonce;
        self.route = Some(route);
        self.phase = if wait == 0 {
            Phase::Flying
        } else {
            Phase::Waiting
        };
        self.remaining = if wait == 0 { FLIGHT } else { wait };
        true
    }
    /// Exactly once for each unpaused fixed world tick; countdown transitions
    /// do not fast-forward on Continue. The caller advances WorldClock as well.
    pub(crate) fn tick(&mut self) {
        if !matches!(self.phase, Phase::Waiting | Phase::Flying) {
            return;
        }
        self.remaining -= 1;
        if self.remaining == 0 {
            if self.phase == Phase::Waiting {
                self.phase = Phase::Flying;
                self.remaining = FLIGHT;
            } else {
                self.phase = Phase::Ready;
            }
        }
    }
    pub(crate) fn cancel(&mut self) -> bool {
        let busy = self.busy();
        self.phase = Phase::Idle;
        self.route = None;
        self.remaining = 0;
        busy
    }
    /// Staged checkpoint only: fare and destination must be one durable host
    /// transaction. A duplicate/stale/incorrect permit cannot charge again.
    pub fn pay(&mut self, wallet: &mut Wallet, route: Route, nonce: u32) -> bool {
        if self.ready() != Some((route, nonce)) {
            return false;
        }
        let mut next = *wallet;
        if !next.debit(FARE) {
            return false;
        }
        self.cancel();
        *wallet = next;
        true
    }
    pub fn validate(
        self,
        career: Career,
        bag: Bag,
        storage: Storage,
        wallet: Wallet,
        clock: crate::clock::WorldClock,
    ) -> Result<(), String> {
        self.record_valid()?;
        for key in KEYS {
            if u32::from(bag.count(key))
                + u32::from(storage.count(key))
                + u32::from(self.pending(key))
                > 1
            {
                return Err("Duplicate Kazham passage key; preserve save".into());
            }
            if !self.enabled && (bag.count(key) > 0 || storage.count(key) > 0) {
                return Err(
                    "Kazham keys require their explicit content record; preserve save".into(),
                );
            }
        }
        if self.enabled && !crate::campaign::nation_play(career.campaign()) {
            return Err("Kazham passage requires its campaign".into());
        }
        if self.busy() && (!wallet.enabled() || wallet.gil() < FARE) {
            return Err("Saved airship reservation lacks its fare; preserve save".into());
        }
        if self.phase == Phase::Waiting
            && (clock.ticks() + u64::from(self.remaining)) % u64::from(PERIOD)
                != u64::from(self.route.unwrap().departure())
        {
            return Err(
                "Saved airship departure differs from the world clock; preserve save".into(),
            );
        }
        Ok(())
    }
    fn record_valid(self) -> Result<(), String> {
        validate_definition()?;
        if !self.enabled {
            return if self == Self::default() {
                Ok(())
            } else {
                Err("Disabled Kazham record contains state".into())
            };
        }
        if self.pending & !7 != 0
            || self.has_pass() && !self.accepted
            || self.busy() && (!self.has_pass() || self.nonce == 0 || self.route.is_none())
            || self.phase == Phase::Idle && (self.route.is_some() || self.remaining != 0)
            || self.phase == Phase::Waiting && !(1..PERIOD).contains(&self.remaining)
            || self.phase == Phase::Flying && !(1..=FLIGHT).contains(&self.remaining)
            || self.phase == Phase::Ready && self.remaining != 0
        {
            return Err("Invalid Kazham pass/voyage phase; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.record_valid()?;
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"KAZ1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16] = u8::from(self.accepted);
        b[17] = self.pass as u8;
        b[18] = self.pending;
        b[19] = self.phase as u8;
        b[20] = self.route.map_or(0, |r| r as u8);
        b[24..28].copy_from_slice(&self.remaining.to_le_bytes());
        b[28..32].copy_from_slice(&self.nonce.to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid Kazham record extent; preserve save".into());
        }
        if b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if &b[..4] != b"KAZ1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[16] > 1
            || b[21..24] != [0; 3]
            || b[32..].iter().any(|n| *n != 0)
        {
            return Err("Unknown Kazham record revision/identity; preserve save".into());
        }
        let s = Self {
            enabled: true,
            accepted: b[16] == 1,
            pass: match b[17] {
                0 => Pass::None,
                1 => Pass::Keys,
                2 => Pass::Purchased,
                _ => return Err("Unknown Kazham pass origin".into()),
            },
            pending: b[18],
            phase: match b[19] {
                0 => Phase::Idle,
                1 => Phase::Waiting,
                2 => Phase::Flying,
                3 => Phase::Ready,
                _ => return Err("Unknown Kazham voyage phase".into()),
            },
            route: match b[20] {
                0 => None,
                1 => Some(Route::ToKazham),
                2 => Some(Route::ToJeuno),
                _ => return Err("Unknown Kazham route".into()),
            },
            remaining: u32::from_le_bytes(b[24..28].try_into().unwrap()),
            nonce: u32::from_le_bytes(b[28..32].try_into().unwrap()),
        };
        s.record_valid()?;
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> (Book, Career, Wallet) {
        let c = Career::start_campaign_encounters(
            crate::jobs::Job::WhiteMage,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let mut b = Book::default();
        b.adopt(c, true).unwrap();
        let mut w = Wallet::default().prepare();
        assert!(w.credit(PURCHASE + FARE * 3));
        (b, c, w)
    }
    #[test]
    fn kazham_pass_trade_and_purchase_are_distinct_atomic_and_permanent() {
        let (mut b, c, mut w) = fixture();
        let mut bag = Bag::default();
        assert!(bag.add(KEYS[0], 1));
        assert!(!b.trade(&mut bag));
        assert!(b.accept());
        let before = (b, bag, w);
        assert!(!b.trade(&mut bag));
        assert_eq!((b, bag, w), before);
        assert!(bag.add(KEYS[1], 1));
        assert!(!b.trade(&mut bag));
        assert!(bag.add(KEYS[2], 1));
        assert!(b.trade(&mut bag));
        assert_eq!(b.pass(), Pass::Keys);
        assert_eq!(w, before.2);
        assert!(KEYS.into_iter().all(|k| bag.count(k) == 0));
        let saved = Book::decode(&b.encode().unwrap()).unwrap();
        assert_eq!(b, saved);
        assert!(!b.accept());
        assert!(!b.purchase(&mut w));
        assert!(!b.trade(&mut bag));
        b.validate(
            c,
            bag,
            Storage::default(),
            w,
            crate::clock::WorldClock::default(),
        )
        .unwrap();
        let (mut p, _, _) = fixture();
        assert!(p.accept());
        let mut poor = Wallet::default().prepare();
        assert!(poor.credit(PURCHASE - 1));
        let prior = (p, poor);
        assert!(!p.purchase(&mut poor));
        assert_eq!((p, poor), prior);
        assert!(poor.credit(1));
        assert!(p.purchase(&mut poor));
        assert_eq!(poor.gil(), 0);
        assert_eq!(p.pass(), Pass::Purchased);
        assert!(!p.purchase(&mut poor));
    }
    #[test]
    fn kazham_key_claims_have_bounded_lossless_overflow_and_no_duplicates() {
        let (mut b, c, w) = fixture();
        let mut bag = Bag::default();
        for item in [
            Item::TrailToken,
            Item::TrainingSalve,
            Item::TrainingBlade,
            Item::HealingPrimer,
            Item::ElementalPrimer,
            Item::BatFang,
            Item::BatWing,
            Item::RabbitHide,
            Item::BirdFeather,
            Item::Sleepshroom,
        ] {
            bag.add(item, 1);
        }
        assert!(!bag.add(KEYS[0], 1));
        let storage = Storage::default();
        assert_eq!(b.award(0x0108d071, 25, &mut bag, storage), None);
        assert_eq!(b.award(0x0108d072, 0, &mut bag, storage), None);
        for (actor, key) in [0x0108d071, 0x0108f134, 0x01091191].into_iter().zip(KEYS) {
            assert_eq!(
                b.award(actor, 24, &mut bag, storage),
                Some(Delivery::Pending(key))
            );
            assert_eq!(b.award(actor, 0, &mut bag, storage), None);
        }
        assert_eq!(b.pending_count(), 3);
        assert_eq!(b.collect(&mut bag), 0);
        let mut restored = Book::decode(&b.encode().unwrap()).unwrap();
        for item in [Item::TrailToken, Item::TrainingSalve, Item::TrainingBlade] {
            assert!(bag.remove(item, bag.count(item)));
        }
        assert_eq!(restored.collect(&mut bag), 3);
        assert_eq!(restored.pending_count(), 0);
        assert_eq!(restored.collect(&mut bag), 0);
        assert_eq!(restored.award(0x0108d071, 0, &mut bag, storage), None);
        assert!(!bag.add(KEYS[0], 1));
        restored
            .validate(c, bag, storage, w, crate::clock::WorldClock::default())
            .unwrap();
        // A separately stored copy also blocks a fresh kill reward.
        let mut stored = Storage::default();
        assert!(stored.transfer(&mut bag, KEYS[0], 1, 1, true));
        assert_eq!(restored.award(0x0108d071, 0, &mut bag, stored), None);
        assert!(bag.add(KEYS[0], 1)); // direct fixture corruption, not a valid host transaction
        assert!(restored
            .validate(c, bag, stored, w, crate::clock::WorldClock::default())
            .is_err());
    }
    #[test]
    fn kazham_reference_departures_wait_and_flight_survive_restart_and_charge_once() {
        for route in Route::ALL {
            let (mut b, c, mut w) = fixture();
            assert!(b.accept());
            assert!(b.purchase(&mut w));
            let funds = w;
            let mut clock =
                crate::clock::WorldClock::decode(u64::from(route.departure()) - 2).unwrap();
            assert!(b.begin(route, clock, w));
            assert_eq!((b.phase(), b.remaining()), (Phase::Waiting, 2));
            assert!(!b.begin(route, clock, w));
            assert_eq!(w, funds);
            clock.tick();
            b.tick();
            b.validate(c, Bag::default(), Storage::default(), w, clock)
                .unwrap();
            assert_eq!((b.phase(), b.remaining()), (Phase::Waiting, 1));
            b = Book::decode(&b.encode().unwrap()).unwrap();
            clock.tick();
            b.tick();
            assert_eq!((b.phase(), b.remaining()), (Phase::Flying, FLIGHT));
            for _ in 0..FLIGHT - 1 {
                clock.tick();
                b.tick();
            }
            assert_eq!(b.remaining(), 1);
            let mut resumed = Book::decode(&b.encode().unwrap()).unwrap();
            assert_eq!(resumed, b);
            let paused = resumed; // no tick is called while paused/offline
            assert_eq!(resumed, paused);
            clock.tick();
            resumed.tick();
            let (r, nonce) = resumed.ready().unwrap();
            resumed.tick();
            assert_eq!(resumed.ready(), Some((r, nonce)));
            let before = resumed;
            assert!(!resumed.pay(&mut w, r, nonce + 1));
            assert_eq!(resumed, before);
            assert_eq!(w, funds);
            let mut empty = Wallet::default().prepare();
            assert!(!resumed.pay(&mut empty, r, nonce));
            assert_eq!(resumed, before);
            assert!(resumed.pay(&mut w, r, nonce));
            assert_eq!(w.gil(), funds.gil() - FARE);
            assert!(!resumed.pay(&mut w, r, nonce));
            assert!(resumed.has_pass());
            assert!(!resumed.busy());
            assert!(resumed.begin(route, clock, w));
            assert_ne!(resumed.nonce, nonce);
            assert!(resumed.cancel());
            assert_eq!(w.gil(), funds.gil() - FARE);
            assert!(!resumed.pay(&mut w, r, nonce));
        }
    }
    #[test]
    fn kazham_schedule_has_no_rank_level_gate_and_cycles_at_midnight() {
        for route in Route::ALL {
            let departure = u64::from(route.departure());
            for period in [0, 1, 4, 11] {
                let at = departure + period * u64::from(PERIOD);
                assert_eq!(route.wait(crate::clock::WorldClock::decode(at).unwrap()), 0);
                assert_eq!(
                    route.wait(crate::clock::WorldClock::decode(at + 1).unwrap()),
                    PERIOD - 1
                );
                assert_eq!(
                    route.wait(crate::clock::WorldClock::decode(at - 1).unwrap()),
                    1
                );
            }
            let (mut b, _, mut w) = fixture(); // unlevelled WHM, no nation progress
            assert!(b.accept());
            assert!(b.purchase(&mut w));
            assert!(b.begin(
                route,
                crate::clock::WorldClock::decode(departure).unwrap(),
                w
            ));
            assert_eq!(b.phase(), Phase::Flying);
        }
        assert_eq!(
            Route::ToKazham.wait(crate::clock::WorldClock::default()),
            220 * 144
        );
        assert_eq!(
            Route::ToJeuno.wait(crate::clock::WorldClock::default()),
            40 * 144
        );
    }
    #[test]
    fn kazham_record_rejects_unknowns_invalid_phases_and_unfunded_or_shifted_reservations() {
        let (mut b, c, mut w) = fixture();
        assert!(b.accept());
        assert!(b.purchase(&mut w));
        let clock = crate::clock::WorldClock::default();
        assert!(b.begin(Route::ToKazham, clock, w));
        let bytes = b.encode().unwrap();
        for (at, value) in [
            (0, b'X'),
            (4, 2),
            (8, 0),
            (16, 2),
            (17, 3),
            (18, 8),
            (19, 4),
            (20, 3),
            (21, 1),
            (32, 1),
            (95, 1),
        ] {
            let mut bad = bytes;
            bad[at] = value;
            if bad == bytes {
                bad[at] ^= 1;
            }
            assert!(Book::decode(&bad).is_err(), "accepted byte{at}");
        }
        assert!(Book::decode(&bytes[..95]).is_err());
        assert_eq!(Book::decode(&[0; 96]).unwrap(), Book::default());
        let mut shifted = clock;
        shifted.tick();
        assert!(b
            .validate(c, Bag::default(), Storage::default(), w, shifted)
            .is_err());
        assert!(b
            .validate(
                c,
                Bag::default(),
                Storage::default(),
                Wallet::default(),
                clock
            )
            .is_err());
        let mut bag = Bag::default();
        assert!(bag.add(KEYS[0], 1));
        assert!(Book::default()
            .validate(c, bag, Storage::default(), w, clock)
            .is_err());
        assert!(Book::default().adopt(c, false).is_err());
    }
}
