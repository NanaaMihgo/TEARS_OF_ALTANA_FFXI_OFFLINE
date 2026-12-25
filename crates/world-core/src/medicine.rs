//! Finite owned Echo Drops and bounded player/companion item channels.
//! This record does not own spell casts. Authority enforces mutually exclusive
//! item/cast channels, costs, living placement and normal action opportunities.
use crate::{
    inventory::{Bag, Item},
    jobs::Career,
    party::Member,
};
pub const SOURCE: &str = include_str!("../content/campaign/medicine.txt");
pub const RECORD_SIZE: usize = 96;
pub const SUPPLY_SOURCE: &str = include_str!("../content/campaign/medicine-supply.txt");
pub const EXTRA_SOURCE: &str = include_str!("../content/campaign/additional-medicine.txt");
pub const REMEDIES_SOURCE: &str = include_str!("../content/campaign/medicine-remedies.txt");
pub const REMEDY_SUPPLY_SOURCE: &str =
    include_str!("../content/campaign/medicine-remedy-supply.txt");
pub const LEGACY_EXTRA_SOURCE: &str = "# Stable references extend the existing MED1 item channel, not a second channel.\nFFXI_ADDITIONAL_MEDICINE 1\nrecord MDX1 revision1 entries16 fixed512 item-id revision fingerprint stocks6 selected7\npolicy frozen-MED1-owns-activation-aftercast-and-Echo-stock no-parallel-item-channel\npolicy first-ownership-or-transfer-permanent-adoption preserve-timers-and-old-stock\npolicy self-only-specific-recovery no-hp-mp-or-retry-refund no-free-supplies\npolicy companion-own-stock12 silence-casters poison-all blind-physical conserve-when-unaffected\npolicy legacy-item-timing-approximation activation60 aftercast120 host60 pause-freeze\n";
pub const MAX_REMEDIES: usize = 16;
pub const EXTRA_SIZE: usize = 64 + MAX_REMEDIES * 28;
pub const DAMAGE_ITEMS: [Item; 3] = [Item::Antidote, Item::EyeDrops, Item::HolyWater];
pub const ALL_ITEMS: [Item; 4] = [
    Item::EchoDrops,
    Item::Antidote,
    Item::EyeDrops,
    Item::HolyWater,
];
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RemedyStock {
    item: Option<Item>,
    stock: [u16; 6],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemedyEffect {
    Affliction(crate::friendly_afflictions::Effect),
    CombatCurse,
}
impl RemedyEffect {
    pub fn label(self) -> &'static str {
        match self {
            Self::Affliction(effect) => effect.label(),
            Self::CombatCurse => "Curse",
        }
    }
}
pub fn effect(item: Item) -> Option<RemedyEffect> {
    use crate::friendly_afflictions::Effect;
    match item {
        Item::EchoDrops => Some(RemedyEffect::Affliction(Effect::Silence)),
        Item::Antidote => Some(RemedyEffect::Affliction(Effect::Poison)),
        Item::EyeDrops => Some(RemedyEffect::Affliction(Effect::Blind)),
        Item::HolyWater => Some(RemedyEffect::CombatCurse),
        _ => None,
    }
}
pub fn remedy_active(
    item: Item,
    actor: u8,
    afflictions: crate::friendly_afflictions::Field,
    curse: crate::combat_curse::Context,
) -> bool {
    match effect(item) {
        Some(RemedyEffect::Affliction(effect)) => afflictions.remaining(actor, effect) > 0,
        Some(RemedyEffect::CombatCurse) => curse.remaining(actor) > 0,
        None => false,
    }
}
pub fn remove_remedy(
    item: Item,
    actor: u8,
    afflictions: &mut crate::friendly_afflictions::Field,
    party: &mut crate::party_battle::State,
) -> bool {
    match effect(item) {
        Some(RemedyEffect::Affliction(effect)) => afflictions.remove(actor, effect),
        Some(RemedyEffect::CombatCurse) if party.combat_curse().remaining(actor) > 0 => {
            party.clear_combat_curse(actor);
            true
        }
        _ => false,
    }
}
pub fn remedy_offer(item: Item) -> crate::area_shop::Offer {
    crate::area_shop::Offer {
        item,
        buy: match item {
            Item::Antidote => 100,
            Item::EyeDrops => 150,
            Item::HolyWater => 350,
            _ => unreachable!(),
        },
        sell: 0,
    }
}
pub fn validate_extra_definition() -> Result<(), String> {
    if !EXTRA_SOURCE.lines().filter(|l|!l.is_empty()&&!l.starts_with('#')).eq([
        "FFXI_ADDITIONAL_MEDICINE 1",
        "record MDX1 revision2 entries16 fixed512 item-id revision fingerprint stocks6 selected7; restore revision1",
        "policy frozen-MED1-owns-activation-aftercast-and-Echo-stock no-parallel-item-channel",
        "policy first-ownership-or-transfer-permanent-adoption preserve-timers-and-old-stock",
        "policy self-only-specific-recovery no-hp-mp-or-retry-refund no-free-supplies",
        "policy companion-own-stock12 silence-casters poison-all blind-physical holy-water-combat-curse conserve-when-unaffected",
        "policy legacy-item-timing-approximation activation60 aftercast120 host60 pause-freeze",
    ]) || !REMEDIES_SOURCE.lines().filter(|l|!l.is_empty()&&!l.starts_with('#')).eq([
        "item.antidote|1|4148|Antidote|Poison|12|60|120",
        "item.eye-drops|1|4150|Eye Drops|Blind|12|60|120",
        "item.holy-water|1|4154|Holy Water|CombatCurse|12|60|120",
    ]) {return Err("Unknown additional medicine definitions; preserve save".into());}
    Ok(())
}
fn extra_identity(revision: u32) -> u64 {
    let source = if revision == 1 {
        LEGACY_EXTRA_SOURCE
    } else {
        EXTRA_SOURCE
    };
    crate::area::fingerprint(&[source.as_bytes(), &identity().to_le_bytes()].concat())
}
fn item_fingerprint(item: Item) -> u64 {
    let row = REMEDIES_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .nth(
            DAMAGE_ITEMS
                .iter()
                .position(|i| *i == item)
                .expect("known remedy"),
        )
        .unwrap();
    crate::area::fingerprint(row.as_bytes())
}
pub fn validate_remedy_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    validate_extra_definition()?;
    if !REMEDY_SUPPLY_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_MEDICINE_REMEDY_SUPPLY 1",
            "source 1 item.antidote.valeriano 230 17719424 4148 gil 100 no-resale",
            "source 1 item.eye-drops.valeriano 230 17719424 4150 gil 150 no-resale",
            "source 1 item.holy-water.valeriano 230 17719424 4154 gil 350 no-resale",
        ])
    {
        return Err("Unknown remedy supply policy".into());
    }
    if !shops
        .iter()
        .any(|s| DAMAGE_ITEMS.iter().any(|i| s.offer(*i).is_some()))
    {
        return Ok(false);
    }
    if !validate_sources(shops)? {
        return Err("Remedies require complete Echo Drops supplies".into());
    }
    let suppliers = shops
        .iter()
        .filter(|s| s.actor() == crate::additional_magic::SUPPLIER)
        .collect::<Vec<_>>();
    if suppliers.len() != 1
        || DAMAGE_ITEMS
            .iter()
            .any(|i| suppliers[0].offer(*i) != Some(remedy_offer(*i)))
    {
        return Err("Missing/conflicting Antidote, Eye Drops, or Holy Water supply".into());
    }
    Ok(true)
}
pub fn offer() -> crate::area_shop::Offer {
    crate::area_shop::Offer {
        item: Item::EchoDrops,
        buy: 800,
        sell: 0,
    }
}
pub fn validate_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    validate_definition()?;
    if !SUPPLY_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_MEDICINE_SUPPLY 1",
            "source 1 item.echo-drops.valeriano 230 17719424 4151 gil 800 no-resale",
        ])
    {
        return Err("Unknown medicine acquisition revision".into());
    }
    let suppliers = shops
        .iter()
        .filter(|s| s.offer(Item::EchoDrops).is_some())
        .collect::<Vec<_>>();
    if suppliers.is_empty() {
        return Ok(false);
    }
    if suppliers.len() != 1
        || suppliers[0].actor() != crate::additional_magic::SUPPLIER
        || suppliers[0].offer(Item::EchoDrops) != Some(offer())
    {
        return Err("Missing/conflicting medicine supply".into());
    }
    Ok(true)
}
pub const ACTIVATION: u16 = 60;
pub const AFTERCAST: u16 = 120;
pub const STACK: u16 = 12;
pub const TRANSFER_RANGE: f32 = 10.;
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_MEDICINE 1",
            "item 4151 1 item.echo-drops silence self stack12 activation60 aftercast120",
            "policy host60 pause-freeze reserve-until-completion paralysis-consumes-at-attempt",
            "policy movement-death-sleep-order-cancel-retains-item damage-does-not-cancel",
            "policy companion-own-stock12 transfer-nearby10-out-of-combat no-free-resupply",
            "record MED1 revision1 actors7 stock6 global-travel-retain",
        ])
    {
        return Err("Unknown medicine revision; preserve save".into());
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    enabled: bool,
    remaining: [u16; 7],
    aftercast: [u16; 7],
    stock: [u16; 6],
    extra: bool,
    selected: [Option<Item>; 7],
    entries: [RemedyStock; MAX_REMEDIES],
}
impl State {
    pub fn extra_enabled(self) -> bool {
        self.extra
    }
    pub fn tracked(self, item: Item) -> bool {
        item == Item::EchoDrops || self.entries.iter().any(|e| e.item == Some(item))
    }
    pub fn track(&mut self, item: Item) -> Result<bool, String> {
        if item == Item::EchoDrops {
            return Ok(false);
        }
        validate_extra_definition()?;
        if !self.enabled || !DAMAGE_ITEMS.contains(&item) {
            return Err("Remedy requires adopted medicine channel".into());
        }
        if self.tracked(item) {
            return Ok(false);
        }
        let e = self
            .entries
            .iter_mut()
            .find(|e| e.item.is_none())
            .ok_or("Medicine references full")?;
        e.item = Some(item);
        self.extra = true;
        self.entries
            .sort_by_key(|e| e.item.map_or(u32::MAX, |i| i as u32));
        Ok(true)
    }
    pub fn current_item(self, actor: u8) -> Item {
        self.selected
            .get(actor as usize)
            .copied()
            .flatten()
            .unwrap_or(Item::EchoDrops)
    }
    pub fn stock_item(self, m: Member, item: Item) -> u16 {
        if item == Item::EchoDrops {
            return self.stock(m);
        }
        self.entries
            .iter()
            .find(|e| e.item == Some(item))
            .map_or(0, |e| e.stock[m as usize - 1])
    }
    fn stock_slot(&mut self, m: Member, item: Item) -> &mut u16 {
        if item == Item::EchoDrops {
            return &mut self.stock[m as usize - 1];
        }
        &mut self
            .entries
            .iter_mut()
            .find(|e| e.item == Some(item))
            .expect("tracked remedy")
            .stock[m as usize - 1]
    }
    pub fn validate_storage(self, storage: crate::storage::Storage) -> Result<(), String> {
        if DAMAGE_ITEMS
            .iter()
            .any(|i| storage.count(*i) > 0 && !self.tracked(*i))
        {
            return Err("Stored remedy lacks its saved reference".into());
        }
        Ok(())
    }
    fn extra_valid(self) -> Result<(), String> {
        validate_extra_definition()?;
        if !self.extra
            && (self.entries != [RemedyStock::default(); MAX_REMEDIES]
                || self.selected != [None; 7])
        {
            return Err("Disabled additional medicine contains state".into());
        }
        if self.extra && (!self.enabled || self.entries[0].item.is_none()) {
            return Err("Orphaned medicine references".into());
        }
        let mut sorted = self.entries;
        sorted.sort_by_key(|e| e.item.map_or(u32::MAX, |i| i as u32));
        if sorted != self.entries {
            return Err("Unsorted medicine references".into());
        }
        let mut prior = 0;
        for e in self.entries {
            if let Some(item) = e.item {
                if !DAMAGE_ITEMS.contains(&item)
                    || item as u32 <= prior
                    || e.stock.iter().any(|n| *n > STACK)
                {
                    return Err("Invalid medicine reference/stock".into());
                }
                prior = item as u32;
            } else if e != RemedyStock::default() {
                return Err("Nonzero medicine tail".into());
            }
        }
        for (actor, item) in self.selected.into_iter().enumerate() {
            if item.is_some_and(|i| {
                i == Item::EchoDrops || !self.tracked(i) || !self.busy(actor as u8)
            }) {
                return Err("Invalid selected medicine/cast phase".into());
            }
        }
        Ok(())
    }
    pub fn encode_extra(self) -> Result<[u8; EXTRA_SIZE], String> {
        self.record_valid()?;
        let mut b = [0; EXTRA_SIZE];
        if !self.extra {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"MDX1");
        b[4..8].copy_from_slice(&2u32.to_le_bytes());
        b[8..16].copy_from_slice(&extra_identity(2).to_le_bytes());
        for (i, item) in self.selected.into_iter().enumerate() {
            b[16 + i * 4..20 + i * 4].copy_from_slice(&item.map_or(0, |i| i as u32).to_le_bytes());
        }
        b[44..46].copy_from_slice(
            &(self.entries.iter().filter(|e| e.item.is_some()).count() as u16).to_le_bytes(),
        );
        for (i, e) in self.entries.into_iter().enumerate() {
            if let Some(item) = e.item {
                let at = 64 + i * 28;
                b[at..at + 4].copy_from_slice(&(item as u32).to_le_bytes());
                b[at + 4..at + 8].copy_from_slice(&1u32.to_le_bytes());
                b[at + 8..at + 16].copy_from_slice(&item_fingerprint(item).to_le_bytes());
                for (n, qty) in e.stock.into_iter().enumerate() {
                    b[at + 16 + n * 2..at + 18 + n * 2].copy_from_slice(&qty.to_le_bytes());
                }
            }
        }
        Ok(b)
    }
    pub fn restore_extra(&mut self, b: &[u8]) -> Result<(), String> {
        if b.len() != EXTRA_SIZE || self.extra {
            return Err("Conflicting medicine extension extent".into());
        }
        if b == [0; EXTRA_SIZE] {
            return Ok(());
        }
        let count = u16::from_le_bytes(b[44..46].try_into().unwrap()) as usize;
        let revision = u32::from_le_bytes(b[4..8].try_into().unwrap());
        if &b[..4] != b"MDX1"
            || !matches!(revision, 1 | 2)
            || b[8..16] != extra_identity(revision).to_le_bytes()
            || !(1..=MAX_REMEDIES).contains(&count)
            || b[46..64].iter().any(|v| *v != 0)
            || b[64 + count * 28..].iter().any(|v| *v != 0)
        {
            return Err("Unknown medicine extension revision; preserve save".into());
        }
        let mut next = *self;
        next.extra = true;
        for (i, s) in next.selected.iter_mut().enumerate() {
            let id = u32::from_le_bytes(b[16 + i * 4..20 + i * 4].try_into().unwrap());
            *s = if id == 0 {
                None
            } else {
                Some(Item::decode(id)?)
            };
        }
        for (i, e) in next.entries.iter_mut().take(count).enumerate() {
            let at = 64 + i * 28;
            let item = Item::decode(u32::from_le_bytes(b[at..at + 4].try_into().unwrap()))?;
            if !(if revision == 1 {
                [Item::Antidote, Item::EyeDrops].contains(&item)
            } else {
                DAMAGE_ITEMS.contains(&item)
            }) || b[at + 4..at + 8] != 1u32.to_le_bytes()
                || b[at + 8..at + 16] != item_fingerprint(item).to_le_bytes()
            {
                return Err("Unknown medicine item reference".into());
            }
            *e = RemedyStock {
                item: Some(item),
                stock: std::array::from_fn(|n| {
                    u16::from_le_bytes(b[at + 16 + n * 2..at + 18 + n * 2].try_into().unwrap())
                }),
            };
        }
        next.record_valid()?;
        *self = next;
        Ok(())
    }
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn adopt(&mut self, c: Career, ready: bool) -> Result<bool, String> {
        validate_definition()?;
        if !ready || !crate::campaign::nation_play(c.campaign()) {
            return Err("Complete recovery content required for medicine".into());
        }
        if self.enabled {
            return Ok(false);
        }
        if *self != Self::default() {
            return Err("Disabled medicine contains state".into());
        }
        self.enabled = true;
        Ok(true)
    }
    pub fn remaining(self, actor: u8) -> u16 {
        self.remaining.get(usize::from(actor)).copied().unwrap_or(0)
    }
    pub fn aftercast(self, actor: u8) -> u16 {
        self.aftercast.get(usize::from(actor)).copied().unwrap_or(0)
    }
    pub fn busy(self, actor: u8) -> bool {
        self.remaining(actor) > 0
    }
    pub fn locked(self, actor: u8) -> bool {
        self.busy(actor) || self.aftercast(actor) > 0
    }
    pub fn stock(self, m: Member) -> u16 {
        self.stock[m as usize - 1]
    }
    pub fn transfer(&mut self, bag: &mut Bag, m: Member, count: u16, deposit: bool) -> bool {
        self.transfer_item(bag, m, Item::EchoDrops, count, deposit)
    }
    pub fn transfer_item(
        &mut self,
        bag: &mut Bag,
        m: Member,
        item: Item,
        count: u16,
        deposit: bool,
    ) -> bool {
        if !self.enabled
            || count == 0
            || count > STACK
            || self.busy(m as u8)
            || effect(item).is_none()
        {
            return false;
        }
        let mut candidate = *self;
        if candidate.track(item).is_err() {
            return false;
        }
        let mut next_bag = *bag;
        let slot = candidate.stock_slot(m, item);
        let next = if deposit {
            let Some(n) = slot.checked_add(count).filter(|n| *n <= STACK) else {
                return false;
            };
            if !next_bag.remove(item, count) {
                return false;
            }
            n
        } else {
            let Some(n) = slot.checked_sub(count) else {
                return false;
            };
            if !next_bag.add(item, count) {
                return false;
            }
            n
        };
        *slot = next;
        *self = candidate;
        *bag = next_bag;
        true
    }
    pub fn begin(&mut self, actor: u8) -> bool {
        self.begin_item(actor, Item::EchoDrops)
    }
    pub fn begin_item(&mut self, actor: u8, item: Item) -> bool {
        if effect(item).is_none() {
            return false;
        }
        if !self.enabled || actor > 6 || self.locked(actor) {
            return false;
        }
        if self.track(item).is_err() {
            return false;
        }
        self.selected[usize::from(actor)] = (item != Item::EchoDrops).then_some(item);
        self.remaining[usize::from(actor)] = ACTIVATION;
        true
    }
    pub fn failed_attempt(&mut self, actor: u8) {
        if self.enabled && actor <= 6 && !self.busy(actor) {
            self.aftercast[usize::from(actor)] = AFTERCAST;
        }
    }
    pub fn cancel(&mut self, actor: u8) -> bool {
        let Some(t) = self.remaining.get_mut(usize::from(actor)) else {
            return false;
        };
        let changed = *t > 0;
        *t = 0;
        self.selected[usize::from(actor)] = None;
        changed
    }
    pub fn consume_companion(&mut self, m: Member) -> bool {
        self.consume_companion_item(m, Item::EchoDrops)
    }
    pub fn consume_companion_item(&mut self, m: Member, item: Item) -> bool {
        if self.stock_item(m, item) == 0 {
            return false;
        }
        let n = self.stock_slot(m, item);
        if *n == 0 {
            return false;
        }
        *n -= 1;
        true
    }
    /// Call once per unpaused world tick; returns exactly one completion edge.
    /// The host publishes that edge's item payment and effect together.
    pub fn tick(&mut self, actor: u8, cancel: bool) -> bool {
        if !self.enabled || actor > 6 {
            return false;
        }
        let i = usize::from(actor);
        self.aftercast[i] = self.aftercast[i].saturating_sub(1);
        if cancel {
            self.cancel(actor);
            return false;
        }
        if self.remaining[i] == 0 {
            return false;
        }
        self.remaining[i] -= 1;
        if self.remaining[i] == 0 {
            self.selected[i] = None;
            self.aftercast[i] = AFTERCAST;
            return true;
        }
        false
    }
    pub fn validate(
        self,
        c: Career,
        ready: bool,
        bag: Bag,
        alive: bool,
        party: crate::party_battle::State,
    ) -> Result<(), String> {
        self.record_valid()?;
        if DAMAGE_ITEMS
            .iter()
            .any(|i| bag.count(*i) > 0 && !self.tracked(*i))
        {
            return Err("Carried remedy lacks its saved item reference; preserve save".into());
        }
        if self.enabled && (!ready || !crate::campaign::nation_play(c.campaign())) {
            return Err("Medicine lacks its recovery prerequisites".into());
        }
        if self.busy(0) && (!alive || bag.count(self.current_item(0)) == 0) {
            return Err("Saved medicine lacks living owner/reserved item".into());
        }
        for m in Member::ALL {
            if !c.party().is_recruited(m) && ALL_ITEMS.iter().any(|i| self.stock_item(m, *i) > 0) {
                return Err("Unrecruited companion owns medicine".into());
            }
            if self.busy(m as u8)
                && (!c.party().is_active(m)
                    || !party.used()
                    || !party.actor(m).placed
                    || party.actor(m).hp == 0
                    || party.order() != crate::party_battle::Order::Assist
                    || self.stock_item(m, self.current_item(m as u8)) == 0
                    || party.actor(m).cast != u16::MAX
                    || party.actor(m).swing != u16::MAX)
            {
                return Err("Saved companion medicine lacks its living owner/item/channel".into());
            }
        }
        Ok(())
    }
    fn record_valid(self) -> Result<(), String> {
        validate_definition()?;
        self.extra_valid()?;
        if !self.enabled && self != Self::default()
            || self.remaining.iter().any(|n| *n > ACTIVATION)
            || self.aftercast.iter().any(|n| *n > AFTERCAST)
            || self.stock.iter().any(|n| *n > STACK)
            || self
                .remaining
                .iter()
                .zip(self.aftercast)
                .any(|(r, a)| *r > 0 && a > 0)
        {
            return Err("Invalid medicine state; preserve save".into());
        }
        Ok(())
    }
    pub fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.record_valid()?;
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"MED1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        for i in 0..7 {
            b[16 + i * 4..18 + i * 4].copy_from_slice(&self.remaining[i].to_le_bytes());
            b[18 + i * 4..20 + i * 4].copy_from_slice(&self.aftercast[i].to_le_bytes());
        }
        for (i, n) in self.stock.iter().enumerate() {
            b[44 + i * 2..46 + i * 2].copy_from_slice(&n.to_le_bytes());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown medicine extent; preserve save".into());
        }
        if b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if &b[..4] != b"MED1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != identity().to_le_bytes()
            || b[56..].iter().any(|v| *v != 0)
        {
            return Err("Unknown medicine revision; preserve save".into());
        }
        let word = |at| u16::from_le_bytes(b[at..at + 2].try_into().unwrap());
        let s = Self {
            enabled: true,
            remaining: std::array::from_fn(|i| word(16 + i * 4)),
            aftercast: std::array::from_fn(|i| word(18 + i * 4)),
            stock: std::array::from_fn(|i| word(44 + i * 2)),
            ..Default::default()
        };
        s.record_valid()?;
        Ok(s)
    }
}

#[cfg(test)]
mod remedy_tests {
    use super::*;
    fn state() -> State {
        let c = Career::start_campaign(
            crate::jobs::Job::WhiteMage,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let mut s = State::default();
        s.adopt(c, true).unwrap();
        s
    }
    #[test]
    fn new_references_retain_legacy_bytes_and_the_single_paid_channel() {
        let mut old = state();
        assert!(old.begin(0));
        for _ in 0..31 {
            assert!(!old.tick(0, false));
        }
        let prefix = old.encode().unwrap();
        let mut next = old;
        next.track(Item::Antidote).unwrap();
        next.track(Item::EyeDrops).unwrap();
        assert_eq!(next.encode().unwrap(), prefix);
        assert_eq!(old.encode_extra().unwrap(), [0; EXTRA_SIZE]);
        let mut restored = State::decode(&prefix).unwrap();
        restored
            .restore_extra(&next.encode_extra().unwrap())
            .unwrap();
        assert_eq!(restored, next);
        assert!(!restored.begin_item(0, Item::Antidote));
        for _ in 31..59 {
            assert!(!restored.tick(0, false));
        }
        assert!(restored.tick(0, false));
        assert_eq!(restored.aftercast(0), 120);
        assert!(!restored.begin_item(0, Item::EyeDrops));
        for _ in 0..120 {
            restored.tick(0, false);
        }
        assert!(restored.begin_item(0, Item::Antidote));
        assert_eq!(restored.current_item(0), Item::Antidote);
        assert!(!restored.begin(0));
        assert!(restored.cancel(0));
        assert_eq!(restored.current_item(0), Item::EchoDrops);
        assert!(restored.extra_enabled());
    }
    #[test]
    fn finite_item_stocks_transfer_atomically_and_do_not_share_quantities() {
        let mut s = state();
        let mut bag = Bag::default();
        bag.add(Item::Antidote, 12);
        bag.add(Item::EyeDrops, 2);
        let m = Member::SanDoriaGuardian;
        assert!(s.transfer_item(&mut bag, m, Item::EyeDrops, 1, true));
        // Inserting a lower stable ID must retain the existing item's stock.
        assert!(s.transfer_item(&mut bag, m, Item::Antidote, 12, true));
        assert_eq!(s.stock_item(m, Item::Antidote), 12);
        assert_eq!(s.stock_item(m, Item::EyeDrops), 1);
        assert_eq!(s.stock(m), 0);
        let before = s;
        let before_bag = bag;
        assert!(!s.transfer_item(&mut bag, m, Item::Antidote, 1, true));
        assert_eq!((s, bag), (before, before_bag));
        assert!(!s.transfer_item(&mut bag, m, Item::EyeDrops, 2, false));
        assert_eq!((s, bag), (before, before_bag));
        assert!(s.consume_companion_item(m, Item::EyeDrops));
        assert!(!s.consume_companion_item(m, Item::EyeDrops));
        assert_eq!(s.stock_item(m, Item::Antidote), 12);
        assert!(s.transfer_item(&mut bag, m, Item::Antidote, 12, false));
        assert_eq!(bag.count(Item::Antidote), 12);
        assert_eq!(s.stock_item(m, Item::Antidote), 0);
        assert!(s.extra_enabled());
    }
    #[test]
    fn extra_codec_rejects_bad_references_flags_and_partial_restore_atomically() {
        let mut s = state();
        s.track(Item::Antidote).unwrap();
        s.begin_item(0, Item::Antidote);
        for _ in 0..37 {
            s.tick(0, false);
        }
        let bytes = s.encode_extra().unwrap();
        assert_eq!(bytes.len(), 512);
        let prefix = s.encode().unwrap();
        let old = State::decode(&prefix).unwrap();
        for at in [0, 4, 8, 16, 44, 45, 46, 63, 64, 68, 72, 80, 83, 511] {
            let mut bad = bytes;
            bad[at] ^= 128;
            let mut candidate = old;
            assert!(candidate.restore_extra(&bad).is_err(), "offset{at}");
            assert_eq!(candidate, old);
        }
        let mut good = old;
        good.restore_extra(&bytes).unwrap();
        assert_eq!(good, s);
        let mut legacy = bytes;
        legacy[4..8].copy_from_slice(&1u32.to_le_bytes());
        legacy[8..16].copy_from_slice(&extra_identity(1).to_le_bytes());
        let mut migrated = old;
        migrated.restore_extra(&legacy).unwrap();
        assert_eq!(migrated, s);
        assert_eq!(
            u32::from_le_bytes(migrated.encode_extra().unwrap()[4..8].try_into().unwrap()),
            2
        );
        assert!(good.restore_extra(&bytes).is_err());
        assert!(good.restore_extra(&[0; EXTRA_SIZE]).is_err());
    }
}
