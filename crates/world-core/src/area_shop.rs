//! Explicit authored field supply prices. No merchant or price is inferred from names.
use crate::{
    area::{fingerprint, Definition as Area, Role},
    currency::Wallet,
    inventory::{Bag, Item},
};
pub const LEGACY_MAX_OFFERS: usize = 32;
pub const MAX_OFFERS: usize = 64;
pub const HASTE_MAX_OFFERS: usize = 65;
pub const ENSPELL_II_MAX_OFFERS: usize = 71;
pub const STATUS_RECOVERY_MAX_OFFERS: usize = 71;
/// Shop version 22 (the authored endgame stock) may use the 80-offer extent;
/// other expanded catalogs remain bounded by `MAX_OFFERS`.
pub const EXTENDED_MAX_OFFERS: usize = 80;
pub const COMPLETE_MAX_OFFERS: usize = 160;
pub const MAX_BYTES: usize = 48 + COMPLETE_MAX_OFFERS * 16;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub item: Item,
    pub buy: u32,
    pub sell: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    population: u64,
    actor: u32,
    offers: Vec<Offer>,
    rules: u64,
    identity: u64,
}
fn historical_rules(version: u32) -> Option<u64> {
    match version {
        // Immutable candidate packs retain these rule identities. The trade
        // behavior is unchanged; accepting them preserves saved shop bindings.
        10 => Some(0xdcad_0744_d187_4ce8),
        11 => Some(fingerprint(
            &[
                b"own-area-shop-v11:support-magic-v1".as_slice(),
                &crate::support_magic::legacy_identity().to_le_bytes(),
                &historical_rules(10).unwrap().to_le_bytes(),
            ]
            .concat(),
        )),
        12 => Some(0x000f_332b_f09e_b279),
        14 => Some(0x983d_4389_f260_82ba),
        // The checked Southern recovery suppliers were baked under these
        // immutable additive revisions before their policies were folded into
        // the current rule chain. Their offer rows still require ordinary
        // actor, item, price, extent, and checksum validation on decode.
        24 => Some(0x2c79_1a65_65b7_1218),
        25 => Some(0x50b9_52d9_bc7b_7fab),
        28 => Some(0x50ea_cd61_1a2b_dc84),
        // Immutable terminal endgame packages were baked before the party
        // recovery catalog changed the support-magic rule chain. Their v22
        // offers and trade behavior are unchanged; accept this prior binding
        // so the endgame shop remains readable and can be explicitly upgraded.
        22 => Some(0x51de_ffae_e797_fe2b),
        _ => None,
    }
}
fn historical_rules_match(version: u32, saved: u64) -> bool {
    historical_rules(version) == Some(saved)
        // A separately staged Southern damage-recovery supplier used this
        // valid v14 identity before the control catalog was consolidated.
        // Keep that additive stock readable alongside the published v14 form.
        || version == 14 && saved == 0x9173_d3aa_fcef_cb3f
        // The terminal Southern remedy supplier is an immutable v15 sidecar
        // from the checked status-remedies stage, with unchanged offer rows.
        || version == 15 && saved == 0x9d0b_9fab_8931_5fba
        // The verified v44 private candidate's Southern supplier was baked
        // before Banishga extended the additive spell identity chain.
        || version == 25 && saved == 0xcf2a_9c49_b691_25bf
        // The terminal Southern stat-gear supplier is the checked ranged-v1
        // sidecar; its added rows preserve the prior remedies and spell stock.
        || version == 17 && saved == 0x2bd0_9da2_a178_f883
        // Port San d'Oria's terminal ranged shop also retains its prior
        // 32-offer item-use stock under this checked v21 sidecar identity.
        || version == 21 && saved == 0x531c_cf74_5c1f_967f
        // The frozen v26 candidate's Southern recovery shop was staged under
        // the then-current pre-Cura v25 rules identity.
        || version == 25 && saved == 0x6335_c7d7_21ab_63ab
        // The frozen v27 Cura candidate and its checked supplier stage carry
        // two later v25 Southern-shop bindings. Preserve them so a subsequent
        // catalog revision can rebake the same validated offers.
        || version == 25
            && matches!(
                saved,
                0x3582_c32c_7858_fefd
                    | 0xd05a_9112_8ea6_d9d2
                    | 0xb32f_f7a4_5a4e_7512
                    | 0x88aa_db90_fb33_f486
            )
        // The immutable v43 candidate's 52-offer Southern recovery shop was
        // built before Esuna extended the additional-magic source identity.
        || version == 25 && saved == 0x535d_effa_dfaa_4df2
        // The immutable v45 Southern supplier predates Sacrifice's addition
        // to the additional-magic catalog; its offers and trade policy are unchanged.
        || version == 25 && saved == 0x7244_068b_b832_7f4b
        // The immutable v49 Southern supplier predates the Stun control-catalog
        // addition. Its offers and trade policy are unchanged; the candidate
        // rebaker explicitly rebinds it to the current rules identity.
        || version == 25 && saved == 0x4346_43b5_a51b_202e
        // The immutable v50 Southern supplier predates Flash's control-catalog
        // addition. Preserve its 52 validated offers so the v51 rebaker can
        // explicitly bind them to the current rules identity.
        || version == 25 && saved == 0x0b33_2c29_6aff_de76
        // The immutable v34 rank-ten candidate's Celestina revision29 shop
        // predates Dia III's control-catalog addition; offer rows are unchanged.
        || version == 29 && saved == 0xbda1_5b43_f096_7baa
}
/// Whether the engine refuses an item in a shop's offers: the treasury key,
/// the two Beadeaux quest items (the quest pouch keeps them), and the
/// engine's own training placeholders. `lsb_shops`' quest-supply rule asks
/// this before it lists an item, so the two can never disagree.
pub fn refused_item(item: Item) -> bool {
    matches!(
        item,
        Item::DelkfuttKey | Item::QuadavCharm | Item::QuadavAuguryShell
    ) || matches!(item, Item::TrailToken | Item::TrainingBlade)
}

impl Definition {
    pub fn new(area: &Area, actor: u32, offers: Vec<Offer>) -> Result<Self, String> {
        Self::checked(area, actor, offers, false, None)
    }
    /// A session shop (re705 town shopkeepers) for an actor the authority
    /// adds outside the area's population. The same offer checks apply; the
    /// actor must not be a population row, and the shop is never bound into
    /// a checkpoint.
    pub fn for_session_actor(area: &Area, actor: u32, offers: Vec<Offer>) -> Result<Self, String> {
        Self::checked(area, actor, offers, true, None)
    }
    /// re775: a town resident's LandSandBoat shop or an Auction House
    /// counter (`lsb_shops`): a session shop whose offer list may hold up to
    /// `lsb_shops::AUCTION_MAX_OFFERS` rows. Never encoded or bound.
    pub fn for_resident(area: &Area, actor: u32, offers: Vec<Offer>) -> Result<Self, String> {
        Self::checked(
            area,
            actor,
            offers,
            true,
            Some(crate::lsb_shops::AUCTION_MAX_OFFERS),
        )
    }
    fn checked(
        area: &Area,
        actor: u32,
        mut offers: Vec<Offer>,
        session: bool,
        bound: Option<usize>,
    ) -> Result<Self, String> {
        offers.sort_unstable_by_key(|o| o.item as u32);
        let has_endgame = offers
            .iter()
            .any(|o| crate::endgame_gear::definition(o.item).is_some());
        let has_party_recovery_tier = offers.iter().any(|o| {
            matches!(
                o.item,
                Item::CuragaIIScroll
                    | Item::CuragaIIIScroll
                    | Item::CuragaIVScroll
                    | Item::CuraScroll
            )
        });
        let has_haste = offers.iter().any(|o| o.item == Item::HasteScroll);
        let has_blink = offers.iter().any(|o| o.item == Item::BlinkScroll);
        let has_aquaveil = offers.iter().any(|o| o.item == Item::AquaveilScroll);
        let has_stun = offers.iter().any(|o| o.item == Item::StunScroll);
        let has_flash = offers.iter().any(|o| o.item == Item::FlashScroll);
        let has_enspell = offers.iter().any(|o| {
            matches!(
                o.item,
                Item::EnfireScroll
                    | Item::EnblizzardScroll
                    | Item::EnaeroScroll
                    | Item::EnstoneScroll
                    | Item::EnthunderScroll
                    | Item::EnwaterScroll
            )
        });
        let has_enspell_ii = offers.iter().any(|o| {
            matches!(
                o.item,
                Item::EnfireIIScroll
                    | Item::EnblizzardIIScroll
                    | Item::EnaeroIIScroll
                    | Item::EnstoneIIScroll
                    | Item::EnthunderIIScroll
                    | Item::EnwaterIIScroll
            )
        });
        let has_erase = offers.iter().any(|o| o.item == Item::EraseScroll);
        let limit = if offers.iter().any(|o| {
            crate::wave_b_supplies::contains(o.item)
                || o.item
                    .real_scroll()
                    .is_some_and(|s| crate::complete_magic::contains(s.spell()))
        }) {
            COMPLETE_MAX_OFFERS
        } else if offers.iter().any(|o| {
            o.item
                .real_scroll()
                .is_some_and(|s| s.spell().elemental_area())
                || o.item == Item::HolyWater
        }) {
            EXTENDED_MAX_OFFERS
        } else if has_erase {
            STATUS_RECOVERY_MAX_OFFERS
        } else if has_enspell_ii {
            ENSPELL_II_MAX_OFFERS
        } else if has_haste || has_blink || has_aquaveil || has_stun || has_flash || has_enspell {
            HASTE_MAX_OFFERS
        } else if has_endgame {
            EXTENDED_MAX_OFFERS
        } else if has_party_recovery_tier
            || offers.iter().any(|o| {
                crate::medicine::DAMAGE_ITEMS.contains(&o.item)
                    || crate::progression_gear::contains(o.item)
                    || crate::family_weapons::definition(o.item).is_some()
                    || crate::shield_gear::definition(o.item).is_some()
                    || crate::ranged_gear::definition(o.item).is_some()
            })
        {
            MAX_OFFERS
        } else {
            LEGACY_MAX_OFFERS
        };
        let limit = bound.unwrap_or(limit);
        let actor_ok = if session {
            actor != 0 && area.actor(actor).is_none()
        } else {
            area.actor(actor)
                .is_some_and(|a| a.role == Role::Interactable)
        };
        if !actor_ok
            || offers.is_empty()
            || offers.len() > limit
            || offers.windows(2).any(|w| w[0].item == w[1].item)
            || offers.iter().any(|o| {
                refused_item(o.item)
                    || (o.buy == 0 && o.sell == 0)
                    || o.item == Item::CrystalBass && o.sell != 0
                    || o.buy > crate::currency::MAX_GIL
                    || o.sell > crate::currency::MAX_GIL
                    || (o.buy > 0 && o.sell > o.buy)
            })
        {
            return Err("Invalid authored shop actor/items/prices.".into());
        }
        let mut d = Self {
            population: area.identity(),
            actor,
            offers,
            rules: 0,
            identity: 0,
        };
        d.rules = rules_for(d.version());
        d.identity = fingerprint(&d.payload());
        if d.identity == 0 {
            return Err("Reserved zero shop identity.".into());
        }
        Ok(d)
    }
    pub fn prepare_pool(
        &self,
        pool: crate::loot::Pool,
        wins: u32,
    ) -> Result<crate::loot::Pool, String> {
        if self
            .offers
            .iter()
            .any(|o| matches!(o.item, Item::YagudoFeather | Item::RockSalt))
        {
            pool.prepare_midgame(wins)
        } else if self.offers.iter().any(|o| {
            matches!(
                o.item,
                Item::InsectWing | Item::LizardSkin | Item::LizardTail | Item::AnimalGlue
            )
        }) {
            pool.prepare_valkurm(wins)
        } else if self.offers.iter().any(|o| o.item == Item::Sleepshroom) {
            pool.prepare_sleepshroom(wins)
        } else if self.offers.iter().any(|o| o.item == Item::BirdFeather) {
            pool.prepare_bird(wins)
        } else if self.offers.iter().any(|o| o.item == Item::BombAsh) {
            pool.prepare_bombash(wins)
        } else if self.offers.iter().any(|o| o.item == Item::RabbitHide) {
            pool.prepare_rabbit(wins)
        } else if self
            .offers
            .iter()
            .any(|o| matches!(o.item, Item::BatWing | Item::BatFang))
        {
            pool.prepare_materials(wins)
        } else {
            Ok(pool)
        }
    }
    /// Called only after the host has established safe nearby shop context.
    /// Purchase and supported campaign gear-policy adoption publish together.
    pub(crate) fn trade_character(
        &self,
        career: &mut crate::jobs::Career,
        bag: &mut Bag,
        wallet: &mut Wallet,
        item: Item,
        count: u16,
        sell: bool,
    ) -> Result<(), &'static str> {
        if crate::loadout::definition(item).is_some() && !bag.loadout.enabled() {
            return Err("Upgrade campaign equipment rules first");
        }
        let (mut next_career, mut next_bag, mut next_wallet) = (*career, *bag, *wallet);
        self.trade(&mut next_bag, &mut next_wallet, item, count, sell)?;
        if !sell && item == Item::AshStaff && !next_career.upgrades_enabled() {
            if next_career.campaign().is_none() {
                return Err("Equipment upgrade career required");
            }
            if !next_career
                .adopt_upgrade_rules(crate::jobs::ChangeContext {
                    alive: true,
                    at_job_change_location: true,
                    ..Default::default()
                })
                .map_err(|_| "Equipment policy adoption failed")?
            {
                return Err("Equipment policy adoption unavailable");
            }
        }
        *career = next_career;
        *bag = next_bag;
        *wallet = next_wallet;
        Ok(())
    }
    /// Add the exact revision1 armor offers, retaining all predecessor prices.
    pub fn with_armor(&self, area: &Area) -> Result<Self, String> {
        self.validate_area(area)?;
        let mut offers = self.offers.clone();
        for a in crate::loadout::catalog()? {
            if self.offer(a.item).is_some() {
                return Err("Predecessor already contains armor offers".into());
            }
            offers.push(Offer {
                item: a.item,
                buy: a.buy,
                sell: a.sell,
            });
        }
        Self::new(area, self.actor, offers)
    }
    pub fn actor(&self) -> u32 {
        self.actor
    }
    /// Preserve every offer while explicitly rebinding a validated population revision.
    pub fn rebind(&self, area: &Area) -> Result<Self, String> {
        let mut next = Self::new(area, self.actor, self.offers.clone())?;
        next.rules = self.rules;
        next.identity = fingerprint(&next.payload());
        Ok(next)
    }
    pub fn identity(&self) -> u64 {
        self.identity
    }
    pub fn population(&self) -> u64 {
        self.population
    }
    pub fn offers(&self) -> &[Offer] {
        &self.offers
    }
    pub fn offer(&self, item: Item) -> Option<Offer> {
        self.offers.iter().find(|o| o.item == item).copied()
    }
    pub fn validate_area(&self, area: &Area) -> Result<(), String> {
        if self.rebind(area)? != *self {
            return Err("Shop differs from loaded population.".into());
        }
        Ok(())
    }
    fn version(&self) -> u32 {
        if self
            .offers
            .iter()
            .any(|offer| crate::wave_b_supplies::contains(offer.item))
        {
            return 45;
        }
        if crate::complete_magic::has_offers(self) {
            return 44;
        }
        if crate::elemental_area_magic::has_offers(self) {
            return 43;
        }
        if self.offers.iter().any(|o| o.item == Item::HolyWater) {
            return 42;
        }
        if self.offers.iter().any(|o| o.item == Item::EraseScroll) {
            return 41;
        }
        if self.offers.iter().any(|o| {
            matches!(
                o.item,
                Item::EnfireIIScroll
                    | Item::EnblizzardIIScroll
                    | Item::EnaeroIIScroll
                    | Item::EnstoneIIScroll
                    | Item::EnthunderIIScroll
                    | Item::EnwaterIIScroll
            )
        }) {
            return 40;
        }
        if self.offers.iter().any(|o| {
            matches!(
                o.item,
                Item::EnfireScroll
                    | Item::EnblizzardScroll
                    | Item::EnaeroScroll
                    | Item::EnstoneScroll
                    | Item::EnthunderScroll
                    | Item::EnwaterScroll
            )
        }) {
            return 39;
        }
        if self.offers.iter().any(|o| o.item == Item::FlashScroll) {
            return 38;
        }
        if self.offers.iter().any(|o| o.item == Item::StunScroll) {
            return 37;
        }
        if self.offers.iter().any(|o| o.item == Item::AquaveilScroll) {
            return 36;
        }
        if self.offers.iter().any(|o| o.item == Item::BlinkScroll) {
            return 35;
        }
        if self.offers.iter().any(|o| o.item == Item::SacrificeScroll) {
            return 34;
        }
        if self
            .offers
            .iter()
            .any(|o| matches!(o.item, Item::BanishgaScroll | Item::BanishgaIIScroll))
        {
            return 33;
        }
        if self.offers.iter().any(|o| o.item == Item::EsunaScroll) {
            return 32;
        }
        if self.offers.iter().any(|o| o.item == Item::PoisongaScroll) {
            return 31;
        }
        if self.offers.iter().any(|o| o.item == Item::HasteScroll) {
            return 30;
        }
        if self.offers.iter().any(|o| o.item == Item::RaiseIIScroll) {
            return 29;
        }
        if self.offers.iter().any(|o| o.item == Item::CuraScroll) {
            return 28;
        }
        if self.offers.iter().any(|o| o.item == Item::CuraScroll) {
            return 28;
        }
        if self.offers.iter().any(|o| o.item == Item::ReposeScroll) {
            return 27;
        }
        if self.offers.iter().any(|o| o.item == Item::CursnaScroll) {
            return 25;
        }
        if self.offers.iter().any(|o| o.item == Item::HolyScroll) {
            return 26;
        }
        if self
            .offers
            .iter()
            .any(|o| matches!(o.item, Item::StonaScroll | Item::VirunaScroll))
        {
            return 24;
        }
        if self.offers.iter().any(|o| {
            matches!(
                o.item,
                Item::CuragaIIScroll | Item::CuragaIIIScroll | Item::CuragaIVScroll
            )
        }) {
            return 23;
        }
        if self
            .offers
            .iter()
            .any(|o| crate::endgame_gear::definition(o.item).is_some())
        {
            return 22;
        }
        if self
            .offers
            .iter()
            .any(|o| crate::ranged_gear::definition(o.item).is_some())
        {
            return 21;
        }
        if self
            .offers
            .iter()
            .any(|o| crate::shield_gear::definition(o.item).is_some())
        {
            return 20;
        }
        if self
            .offers
            .iter()
            .any(|o| crate::family_weapons::definition(o.item).is_some())
        {
            return 19;
        }
        if self
            .offers
            .iter()
            .any(|o| crate::progression_gear::contains(o.item))
        {
            return 18;
        }
        if self
            .offers
            .iter()
            .any(|o| crate::stat_gear::definition(o.item).is_some())
        {
            return 17;
        }
        if self.offers.iter().any(|o| o.item == Item::StoneskinScroll) {
            return 16;
        }
        if self
            .offers
            .iter()
            .any(|o| crate::medicine::DAMAGE_ITEMS.contains(&o.item))
        {
            return 15;
        }
        if self.offers.iter().any(|o| o.item == Item::EchoDrops) {
            return 14;
        }
        if self
            .offers
            .iter()
            .any(|o| o.item.real_scroll().is_some_and(|s| s.spell().additional()))
        {
            return 13;
        }
        if self
            .offers
            .iter()
            .any(|o| o.item.real_scroll().is_some_and(|s| s.spell().control()))
        {
            return 12;
        }
        if self
            .offers
            .iter()
            .any(|o| o.item.real_scroll().is_some_and(|s| s.spell().support()))
        {
            return 11;
        }
        if self
            .offers
            .iter()
            .any(|o| matches!(o.item, Item::RaiseScroll | Item::CuragaScroll))
        {
            return 10;
        }
        if self
            .offers
            .iter()
            .any(|o| o.item.real_scroll().is_some_and(|s| !s.spell().legacy()))
        {
            return 9;
        }
        if self
            .offers
            .iter()
            .any(|o| crate::loadout::definition(o.item).is_some())
        {
            return 8;
        }
        if self.offers.iter().any(|o| {
            crate::midgame::is_weapon(o.item)
                || matches!(o.item, Item::YagudoFeather | Item::RockSalt)
        }) {
            7
        } else if self.offers.iter().any(|o| o.item == Item::CrystalBass) {
            6
        } else if self.offers.iter().any(|o| {
            matches!(
                o.item,
                Item::InsectWing | Item::LizardSkin | Item::LizardTail | Item::AnimalGlue
            )
        }) {
            5
        } else if self.offers.iter().any(|o| o.item == Item::Sleepshroom) {
            4
        } else if self.offers.iter().any(|o| o.item == Item::BirdFeather) {
            3
        } else if self.offers.iter().any(|o| o.item == Item::RabbitHide) {
            2
        } else {
            1
        }
    }
    fn payload(&self) -> Vec<u8> {
        let mut b = vec![0; 40];
        b[..8].copy_from_slice(b"FFXISHOP");
        b[8..12].copy_from_slice(&self.version().to_le_bytes());
        b[12..14].copy_from_slice(&(self.offers.len() as u16).to_le_bytes());
        b[16..24].copy_from_slice(&self.population.to_le_bytes());
        b[24..32].copy_from_slice(&self.rules.to_le_bytes());
        b[32..36].copy_from_slice(&self.actor.to_le_bytes());
        for o in &self.offers {
            b.extend((o.item as u32).to_le_bytes());
            b.extend(o.buy.to_le_bytes());
            b.extend(o.sell.to_le_bytes());
            b.extend([0; 4]);
        }
        b
    }
    pub fn encode(&self) -> Vec<u8> {
        let mut b = self.payload();
        b.extend(self.identity.to_le_bytes());
        b
    }
    pub fn decode(b: &[u8], area: &Area) -> Result<Self, String> {
        if !(64..=MAX_BYTES).contains(&b.len())
            || &b[..8] != b"FFXISHOP"
            || b[14..16] != [0; 2]
            || b[36..40] != [0; 4]
        {
            return Err("Invalid shop extent or reserved header bytes.".into());
        }
        let version = u32::from_le_bytes(b[8..12].try_into().unwrap());
        if !matches!(version, 1..=45) {
            return Err("Unsupported shop revision.".into());
        }
        if u64::from_le_bytes(b[16..24].try_into().unwrap()) != area.identity() {
            return Err("Shop population does not match the loaded area.".into());
        }
        let saved_rules = u64::from_le_bytes(b[24..32].try_into().unwrap());
        if saved_rules != rules_for(version) && !historical_rules_match(version, saved_rules) {
            return Err(format!(
                "Shop rules identity does not match revision {version}: saved {saved_rules:016x}, current {:016x}.",
                rules_for(version)
            ));
        }
        let n = u16::from_le_bytes(b[12..14].try_into().unwrap()) as usize;
        let tail = b.len() - 8;
        if n == 0
            || n > if matches!(version, 44 | 45) {
                COMPLETE_MAX_OFFERS
            } else if matches!(version, 42 | 43) {
                EXTENDED_MAX_OFFERS
            } else if version == 41 {
                STATUS_RECOVERY_MAX_OFFERS
            } else if version == 40 {
                ENSPELL_II_MAX_OFFERS
            } else if version == 22 {
                EXTENDED_MAX_OFFERS
            } else if version == 33 {
                HASTE_MAX_OFFERS + 1
            } else if matches!(version, 30..=32 | 35..=39) {
                HASTE_MAX_OFFERS
            } else if version == 23 || version == 24 || version >= 15 {
                MAX_OFFERS
            } else {
                LEGACY_MAX_OFFERS
            }
            || b.len() != 48 + n * 16
            || fingerprint(&b[..tail]) != u64::from_le_bytes(b[tail..].try_into().unwrap())
        {
            return Err("Invalid shop row extent/checksum.".into());
        }
        let mut offers = Vec::new();
        for row in b[40..tail].as_chunks::<16>().0 {
            if row[12..16] != [0; 4] {
                return Err("Nonzero shop row padding.".into());
            }
            offers.push(Offer {
                item: Item::decode(u32::from_le_bytes(row[..4].try_into().unwrap()))?,
                buy: u32::from_le_bytes(row[4..8].try_into().unwrap()),
                sell: u32::from_le_bytes(row[8..12].try_into().unwrap()),
            });
        }
        let mut d = Self::new(
            area,
            u32::from_le_bytes(b[32..36].try_into().unwrap()),
            offers,
        )?;
        if d.version() != version {
            return Err("Shop feature revision differs from its offers.".into());
        }
        d.rules = saved_rules;
        d.identity = fingerprint(&d.payload());
        if d.encode() != b {
            return Err("Noncanonical shop offers.".into());
        }
        Ok(d)
    }
    /// Validate on copies before publishing either balance or bag.
    pub fn trade(
        &self,
        bag: &mut Bag,
        wallet: &mut Wallet,
        item: Item,
        count: u16,
        sell: bool,
    ) -> Result<(), &'static str> {
        if !(1..=109).contains(&count) {
            return Err("Invalid quantity");
        }
        let offer = self.offer(item).ok_or("Item unavailable here")?;
        let unit = if sell { offer.sell } else { offer.buy };
        if unit == 0 {
            return Err(if sell {
                "Item cannot be sold here"
            } else {
                "Item cannot be bought here"
            });
        }
        if sell {
            return sell_to(bag, wallet, item, count, unit);
        }
        let total = unit.checked_mul(u32::from(count)).ok_or("Price overflow")?;
        let mut next_bag = *bag;
        let mut next_wallet = *wallet;
        if !next_wallet.debit(total) {
            return Err("Not enough gil");
        }
        if !next_bag.add(item, count) {
            return Err("Inventory is full");
        }
        *bag = next_bag;
        *wallet = next_wallet;
        Ok(())
    }
}
/// Hand `count` of `item` to a shopkeeper for `unit` gil each. Validates on
/// copies before publishing either balance or bag.
pub fn sell_to(
    bag: &mut Bag,
    wallet: &mut Wallet,
    item: Item,
    count: u16,
    unit: u32,
) -> Result<(), &'static str> {
    if !(1..=109).contains(&count) {
        return Err("Invalid quantity");
    }
    if crate::loadout::definition(item).is_some() && !bag.loadout.enabled() {
        return Err("Upgrade campaign equipment rules first");
    }
    let total = unit.checked_mul(u32::from(count)).ok_or("Price overflow")?;
    let (mut next_bag, mut next_wallet) = (*bag, *wallet);
    if !next_bag.remove(item, count) {
        return Err("Item not owned or equipped");
    }
    if !next_wallet.credit(total) {
        return Err("Gil limit reached");
    }
    *bag = next_bag;
    *wallet = next_wallet;
    Ok(())
}
fn rules_for(version: u32) -> u64 {
    match version {
        45 => fingerprint(
            &[
                b"own-area-shop-v45:wave-b-paid-stock:bounded160".as_slice(),
                &crate::wave_b_supplies::identity().to_le_bytes(),
                &rules_for(22).to_le_bytes(),
            ]
            .concat(),
        ),
        44 => fingerprint(
            &[
                b"own-area-shop-v44:complete-magic:bounded160".as_slice(),
                &crate::complete_magic::identity().to_le_bytes(),
                &rules_for(43).to_le_bytes(),
            ]
            .concat(),
        ),
        43 => fingerprint(
            &[
                b"own-area-shop-v43:elemental-area-family:bounded80".as_slice(),
                &crate::elemental_area_magic::identity().to_le_bytes(),
                &rules_for(42).to_le_bytes(),
            ]
            .concat(),
        ),
        42 => fingerprint(
            &[
                b"own-area-shop-v42:holy-water-combat-curse-remedy:bounded80".as_slice(),
                crate::medicine::REMEDIES_SOURCE.as_bytes(),
                crate::medicine::REMEDY_SUPPLY_SOURCE.as_bytes(),
                &rules_for(41).to_le_bytes(),
            ]
            .concat(),
        ),
        41 => fingerprint(
            &[
                b"own-area-shop-v41:erase-status-recovery-scroll:bounded71".as_slice(),
                crate::additional_magic::STATUS_RECOVERY_SOURCE.as_bytes(),
                crate::additional_magic::STATUS_RECOVERY_SUPPLY_SOURCE.as_bytes(),
                &rules_for(40).to_le_bytes(),
            ]
            .concat(),
        ),
        40 => fingerprint(
            &[
                b"own-area-shop-v40:paid-enspell-ii-scrolls:bounded71".as_slice(),
                crate::support_magic::ENSPELL_II_SOURCE.as_bytes(),
                &rules_for(39).to_le_bytes(),
            ]
            .concat(),
        ),
        39 => fingerprint(
            &[
                b"own-area-shop-v39:paid-enspell-i-scrolls:bounded65".as_slice(),
                crate::support_magic::ENSPELL_SOURCE.as_bytes(),
                &rules_for(38).to_le_bytes(),
            ]
            .concat(),
        ),
        38 => fingerprint(
            &[
                b"own-area-shop-v38:paid-flash-scroll:bounded65".as_slice(),
                crate::control_magic::FLASH_POLICY.as_bytes(),
                crate::control_magic::FLASH_ROW.as_bytes(),
                &rules_for(37).to_le_bytes(),
            ]
            .concat(),
        ),
        37 => fingerprint(
            &[
                b"own-area-shop-v37:paid-stun-scroll:bounded65".as_slice(),
                crate::control_magic::STUN_POLICY.as_bytes(),
                crate::control_magic::STUN_ROW.as_bytes(),
                &rules_for(36).to_le_bytes(),
            ]
            .concat(),
        ),
        36 => 0x1e85_c49a_a101_ee47,
        35 => fingerprint(
            &[
                b"own-area-shop-v35:paid-blink-scroll:bounded65".as_slice(),
                crate::support_magic::BLINK_SOURCE.as_bytes(),
                &rules_for(34).to_le_bytes(),
            ]
            .concat(),
        ),
        34 => fingerprint(
            &[
                b"own-area-shop-v34:sacrifice-transfer-scroll:bounded65".as_slice(),
                crate::additional_magic::SACRIFICE_SOURCE.as_bytes(),
                &crate::additional_magic::identity().to_le_bytes(),
                &rules_for(33).to_le_bytes(),
            ]
            .concat(),
        ),
        33 => fingerprint(
            &[
                b"own-area-shop-v33:banishga-party-area-light-damage:bounded65".as_slice(),
                crate::additional_magic::BANISH_SOURCE.as_bytes(),
                &crate::additional_magic::pre_sacrifice_identity().to_le_bytes(),
                &rules_for(32).to_le_bytes(),
            ]
            .concat(),
        ),
        32 => fingerprint(
            &[
                b"own-area-shop-v32:esuna-party-ailment-cleanse:bounded65".as_slice(),
                crate::additional_magic::ESUNA_SOURCE.as_bytes(),
                &crate::additional_magic::pre_banishga_identity().to_le_bytes(),
                &rules_for(31).to_le_bytes(),
            ]
            .concat(),
        ),
        31 => fingerprint(
            &[
                b"own-area-shop-v31:poisonga-control-scroll:bounded65".as_slice(),
                crate::control_magic::SOURCE.as_bytes(),
                &crate::control_magic::identity().to_le_bytes(),
                &rules_for(30).to_le_bytes(),
            ]
            .concat(),
        ),
        30 => fingerprint(
            &[
                b"own-area-shop-v30:haste-scroll-supply:bounded65".as_slice(),
                crate::support_magic::HASTE_SOURCE.as_bytes(),
                &crate::support_magic::identity().to_le_bytes(),
                &rules_for(29).to_le_bytes(),
            ]
            .concat(),
        ),
        29 => fingerprint(
            &[
                b"own-area-shop-v29:raise-ii-scroll-supply:bounded64".as_slice(),
                crate::party_magic::SOURCE.as_bytes(),
                &rules_for(28).to_le_bytes(),
            ]
            .concat(),
        ),
        28 => fingerprint(
            &[
                b"own-area-shop-v28:cura-scroll-supply:bounded64".as_slice(),
                crate::party_magic::SOURCE.as_bytes(),
                &rules_for(27).to_le_bytes(),
            ]
            .concat(),
        ),
        27 => fingerprint(
            &[
                b"own-area-shop-v27:repose-scroll-supply:bounded64".as_slice(),
                crate::control_magic::SOURCE.as_bytes(),
                &rules_for(26).to_le_bytes(),
            ]
            .concat(),
        ),
        26 => fingerprint(
            &[
                b"own-area-shop-v26:holy-scroll-supply:bounded64".as_slice(),
                crate::additional_magic::HOLY_SOURCE.as_bytes(),
                crate::additional_magic::HOLY_SUPPLY_SOURCE.as_bytes(),
                &rules_for(25).to_le_bytes(),
            ]
            .concat(),
        ),
        // Freeze the last rules identity used by the v57 Southern supplier.
        // Later catalog additions belong in a new shop revision and must not
        // rewrite the identity of already-baked shops.
        25 => 0xb115_366c_0327_3ff2,
        // Freeze the pre-Erase Stona/Viruna shop identity. The current catalog
        // appends Erase to those source files, but old revision-24/25 shops
        // must continue to decode with the exact policy they were created with.
        24 => 0x2c79_1a65_65b7_1218,
        1 => rules_identity(),
        2 => fingerprint(
            &[
                b"own-area-shop-v2:owned856".as_slice(),
                &rules_identity().to_le_bytes(),
            ]
            .concat(),
        ),
        3 => fingerprint(
            &[
                b"own-area-shop-v3:owned847".as_slice(),
                &rules_for(2).to_le_bytes(),
            ]
            .concat(),
        ),
        4 => fingerprint(
            &[
                b"own-area-shop-v4:documented-item4374".as_slice(),
                &rules_for(3).to_le_bytes(),
            ]
            .concat(),
        ),
        5 => fingerprint(
            &[
                b"own-area-shop-v5:owned846,852,926,937".as_slice(),
                &rules_for(4).to_le_bytes(),
            ]
            .concat(),
        ),
        6 => fingerprint(
            &[
                b"own-area-shop-v6:owned4528:stack12:no-crystal-bass-sale".as_slice(),
                &rules_for(5).to_le_bytes(),
            ]
            .concat(),
        ),
        7 => fingerprint(
            &[
                b"own-area-shop-v7:midgame-owned-weapons:owned841,936".as_slice(),
                &rules_for(6).to_le_bytes(),
            ]
            .concat(),
        ),
        8 => fingerprint(
            &[
                b"own-area-shop-v8:armor-v1".as_slice(),
                &crate::loadout::identity().to_le_bytes(),
                &rules_for(7).to_le_bytes(),
            ]
            .concat(),
        ),
        9 => fingerprint(
            &[
                b"own-area-shop-v9:magic75-v1".as_slice(),
                &crate::campaign_magic::identity().to_le_bytes(),
                &rules_for(8).to_le_bytes(),
            ]
            .concat(),
        ),
        10 => fingerprint(
            &[
                b"own-area-shop-v10:party-magic-v1".as_slice(),
                &crate::party_magic::identity().to_le_bytes(),
                &rules_for(9).to_le_bytes(),
            ]
            .concat(),
        ),
        21 => fingerprint(
            &[
                b"own-area-shop-v21:typed-paid-ranged:bounded64".as_slice(),
                crate::ranged_gear::SOURCE.as_bytes(),
                crate::ranged_skills::SOURCE.as_bytes(),
                crate::ranged_combat::SOURCE.as_bytes(),
                &rules_for(20).to_le_bytes(),
            ]
            .concat(),
        ),
        22 => fingerprint(
            &[
                b"own-area-shop-v22:authored-endgame-gear:bounded80".as_slice(),
                crate::endgame_gear::SOURCE.as_bytes(),
                crate::progression_gear::SOURCE.as_bytes(),
                &rules_for(21).to_le_bytes(),
            ]
            .concat(),
        ),
        20 => fingerprint(
            &[
                b"own-area-shop-v20:defensive-shields:bounded64".as_slice(),
                crate::shield_gear::SOURCE.as_bytes(),
                crate::defensive_skills::SOURCE.as_bytes(),
                &rules_for(19).to_le_bytes(),
            ]
            .concat(),
        ),
        19 => fingerprint(
            &[
                b"own-area-shop-v19:melee-families:bounded64".as_slice(),
                crate::family_weapons::SOURCE.as_bytes(),
                crate::extra_skills::SOURCE.as_bytes(),
                &rules_for(18).to_le_bytes(),
            ]
            .concat(),
        ),
        18 => fingerprint(
            &[
                b"own-area-shop-v18:ordinary-progression:bounded64".as_slice(),
                crate::progression_gear::SOURCE.as_bytes(),
                crate::progression_weapons::SOURCE.as_bytes(),
                crate::progression_armor::SOURCE.as_bytes(),
                &rules_for(17).to_le_bytes(),
            ]
            .concat(),
        ),
        17 => fingerprint(
            &[
                b"own-area-shop-v17:stat-gear".as_slice(),
                crate::stat_gear::SOURCE.as_bytes(),
                &rules_for(16).to_le_bytes(),
            ]
            .concat(),
        ),
        16 => fingerprint(
            &[
                b"own-area-shop-v16:stoneskin".as_slice(),
                crate::stoneskin::SOURCE.as_bytes(),
                crate::stoneskin::PROGRESSION_SOURCE.as_bytes(),
                &rules_for(15).to_le_bytes(),
            ]
            .concat(),
        ),
        15 => fingerprint(
            &[
                b"own-area-shop-v15:remedies:bounded64:legacy32".as_slice(),
                crate::medicine::LEGACY_EXTRA_SOURCE.as_bytes(),
                &rules_for(14).to_le_bytes(),
            ]
            .concat(),
        ),
        14 => fingerprint(
            &[
                b"own-area-shop-v14:medicine-v1".as_slice(),
                &crate::medicine::identity().to_le_bytes(),
                &rules_for(13).to_le_bytes(),
            ]
            .concat(),
        ),
        13 => fingerprint(
            &[
                b"own-area-shop-v13:additional-magic-v1".as_slice(),
                &crate::additional_magic::identity().to_le_bytes(),
                &rules_for(12).to_le_bytes(),
            ]
            .concat(),
        ),
        12 => fingerprint(
            &[
                b"own-area-shop-v12:control-magic-v1".as_slice(),
                &crate::control_magic::identity().to_le_bytes(),
                &rules_for(11).to_le_bytes(),
            ]
            .concat(),
        ),
        23 => fingerprint(
            &[
                b"own-area-shop-v23:curaga-iv-party-recovery:bounded64".as_slice(),
                &crate::campaign_magic::identity().to_le_bytes(),
                &crate::party_magic::identity().to_le_bytes(),
                &crate::support_magic::identity().to_le_bytes(),
                &crate::control_magic::identity().to_le_bytes(),
                &rules_for(11).to_le_bytes(),
            ]
            .concat(),
        ),
        11 => fingerprint(
            &[
                b"own-area-shop-v11:support-magic-v1".as_slice(),
                &crate::support_magic::identity().to_le_bytes(),
                &rules_for(10).to_le_bytes(),
            ]
            .concat(),
        ),
        _ => 0,
    }
}

#[cfg(test)]
mod remedy_capacity_tests {
    use super::*;
    #[test]
    fn new_shop_revision_extends_capacity_without_loosening_legacy_bounds_or_prices() {
        let id = crate::additional_magic::SUPPLIER;
        let area = Area::new_with_spawn(
            crate::area::Binding {
                scene: 42,
                area_ordinal: 230,
                entity_slot: 6950,
                entity_source: 1,
                area_source: 2,
            },
            vec![crate::area::Actor {
                id,
                source_row: 1,
                name: "Valeriano".into(),
                home: glam::Vec3::new(2., 0., 2.),
                radius: 0.3,
                height: 1.,
                role: Role::Interactable,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let offers = crate::spellbook::Spell::EXTENDED
            .iter()
            .take(33)
            .map(|s| Offer {
                item: s.definition().scroll.item(),
                buy: 100,
                sell: 0,
            })
            .collect::<Vec<_>>();
        let old = Definition::new(&area, id, offers[..32].to_vec()).unwrap();
        let old_bytes = old.encode();
        assert!(Definition::new(&area, id, offers).is_err());
        let mut expanded = old.offers().to_vec();
        expanded.extend([Item::Antidote, Item::EyeDrops].map(crate::medicine::remedy_offer));
        let new = Definition::new(&area, id, expanded).unwrap();
        assert_eq!(new.version(), 15);
        assert_eq!(new.offers().len(), 34);
        assert_eq!(Definition::decode(&new.encode(), &area).unwrap(), new);
        assert_eq!(
            Binding::new(&old).extend(&old, &new).unwrap(),
            Binding::new(&new)
        );
        assert_eq!(
            Definition::decode(&old_bytes, &area).unwrap().encode(),
            old_bytes
        );
        let mut full = crate::spellbook::Spell::CONTROL_COMPLETE
            .iter()
            .filter(|spell| {
                !matches!(
                    spell,
                    crate::spellbook::Spell::CuragaII
                        | crate::spellbook::Spell::CuragaIII
                        | crate::spellbook::Spell::CuragaIV
                        | crate::spellbook::Spell::Repose
                        | crate::spellbook::Spell::Cura
                        | crate::spellbook::Spell::RaiseII
                        | crate::spellbook::Spell::DiaIII
                        | crate::spellbook::Spell::SlowII
                        | crate::spellbook::Spell::ParalyzeII
                        | crate::spellbook::Spell::Poisonga
                        | crate::spellbook::Spell::Blink
                        | crate::spellbook::Spell::Aquaveil
                        | crate::spellbook::Spell::Stun
                        | crate::spellbook::Spell::Flash
                        | crate::spellbook::Spell::Enfire
                        | crate::spellbook::Spell::Enblizzard
                        | crate::spellbook::Spell::Enaero
                        | crate::spellbook::Spell::Enstone
                        | crate::spellbook::Spell::Enthunder
                        | crate::spellbook::Spell::Enwater
                ) && !crate::spellbook::Spell::ENSPELL_NEW.contains(spell)
            })
            .map(|s| Offer {
                item: s.definition().scroll.item(),
                buy: 100,
                sell: 0,
            })
            .collect::<Vec<_>>();
        full.extend([Item::Antidote, Item::EyeDrops].map(crate::medicine::remedy_offer));
        assert_eq!(full.len(), 65);
        assert!(Definition::new(&area, id, full.clone()).is_ok());
        full.push(crate::medicine::offer());
        assert!(Definition::new(&area, id, full).is_err());
        for revision in [14u32, 16] {
            let mut bad = new.encode();
            bad[8..12].copy_from_slice(&revision.to_le_bytes());
            if revision == 14 {
                bad[24..32].copy_from_slice(&rules_for(14).to_le_bytes());
            }
            let end = bad.len() - 8;
            let hash = fingerprint(&bad[..end]);
            bad[end..].copy_from_slice(&hash.to_le_bytes());
            assert!(Definition::decode(&bad, &area).is_err());
        }
    }
    #[test]
    fn endgame_shop_revision22_extends_capacity_without_loosening_lower_bounds() {
        let id = crate::endgame_gear::ARMOR_SUPPLIER;
        let area = Area::new_with_spawn(
            crate::area::Binding {
                scene: 44,
                area_ordinal: 248,
                entity_slot: 6964,
                entity_source: 1,
                area_source: 2,
            },
            vec![crate::area::Actor {
                id,
                source_row: 1,
                name: "Graegham".into(),
                home: glam::Vec3::new(2., 0., 2.),
                radius: 0.3,
                height: 1.,
                role: Role::Interactable,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let scroll = |s: &crate::spellbook::Spell| Offer {
            item: s.definition().scroll.item(),
            buy: 100,
            sell: 0,
        };
        // Revisions 15..=21 keep their exact 64-offer bound.
        let mut bounded64 = crate::spellbook::Spell::CONTROL_COMPLETE
            .iter()
            .filter(|spell| {
                !matches!(
                    spell,
                    crate::spellbook::Spell::CuragaII
                        | crate::spellbook::Spell::CuragaIII
                        | crate::spellbook::Spell::CuragaIV
                        | crate::spellbook::Spell::Repose
                        | crate::spellbook::Spell::Cura
                        | crate::spellbook::Spell::RaiseII
                        | crate::spellbook::Spell::DiaIII
                        | crate::spellbook::Spell::SlowII
                        | crate::spellbook::Spell::ParalyzeII
                        | crate::spellbook::Spell::Poisonga
                        | crate::spellbook::Spell::Haste
                        | crate::spellbook::Spell::Blink
                        | crate::spellbook::Spell::Aquaveil
                        | crate::spellbook::Spell::Stun
                        | crate::spellbook::Spell::Flash
                ) && !crate::spellbook::Spell::ENSPELL_NEW.contains(spell)
            })
            .map(scroll)
            .collect::<Vec<_>>();
        bounded64.extend([Item::Antidote, Item::EyeDrops].map(crate::medicine::remedy_offer));
        bounded64.truncate(63);
        bounded64.push(crate::ranged_gear::offers().unwrap()[0]);
        assert_eq!(bounded64.len(), 64);
        let bounded = Definition::new(&area, id, bounded64.clone()).unwrap();
        assert_eq!(bounded.version(), 21);
        bounded64.push(crate::medicine::offer());
        assert!(Definition::new(&area, id, bounded64).is_err());
        // Revision 22 extends the bound to 80 and no further.
        let mut extended = vec![crate::endgame_gear::offers_for(id).unwrap()[0]];
        extended.extend(
            crate::spellbook::Spell::CONTROL_COMPLETE
                .iter()
                .filter(|spell| {
                    !matches!(
                        spell,
                        crate::spellbook::Spell::CuragaII
                            | crate::spellbook::Spell::CuragaIII
                            | crate::spellbook::Spell::CuragaIV
                            | crate::spellbook::Spell::Repose
                            | crate::spellbook::Spell::Cura
                            | crate::spellbook::Spell::RaiseII
                            | crate::spellbook::Spell::DiaIII
                            | crate::spellbook::Spell::SlowII
                            | crate::spellbook::Spell::ParalyzeII
                            | crate::spellbook::Spell::Poisonga
                            | crate::spellbook::Spell::Aquaveil
                            | crate::spellbook::Spell::Haste
                            | crate::spellbook::Spell::Blink
                            | crate::spellbook::Spell::Stun
                            | crate::spellbook::Spell::Flash
                    ) && !crate::spellbook::Spell::ENSPELL_NEW.contains(spell)
                })
                .map(scroll),
        );
        extended.extend([Item::Antidote, Item::EyeDrops].map(crate::medicine::remedy_offer));
        extended.extend(
            crate::progression_armor::offers()
                .unwrap()
                .into_iter()
                .take(15),
        );
        assert_eq!(extended.len(), EXTENDED_MAX_OFFERS);
        let new = Definition::new(&area, id, extended.clone()).unwrap();
        assert_eq!(new.version(), 22);
        assert_eq!(new.encode().len(), 48 + EXTENDED_MAX_OFFERS * 16);
        assert_eq!(Definition::decode(&new.encode(), &area).unwrap(), new);
        assert!(Binding::new(&bounded).extend(&bounded, &new).is_err());
        extended.extend(
            crate::progression_armor::offers()
                .unwrap()
                .into_iter()
                .skip(9)
                .take(1),
        );
        assert_eq!(extended.len(), EXTENDED_MAX_OFFERS + 1);
        assert!(Definition::new(&area, id, extended).is_err());
        // A hand-built 65-offer revision 21 sidecar is still refused by the decoder.
        let mut payload = bounded.encode()[..bounded.encode().len() - 8].to_vec();
        payload[12..14].copy_from_slice(&65u16.to_le_bytes());
        payload.extend((crate::medicine::offer().item as u32).to_le_bytes());
        payload.extend(200u32.to_le_bytes());
        payload.extend(0u32.to_le_bytes());
        payload.extend([0; 4]);
        let mut oversized = payload.clone();
        oversized.extend(fingerprint(&payload).to_le_bytes());
        assert_eq!(oversized.len(), 48 + 65 * 16);
        assert!(Definition::decode(&oversized, &area).is_err());
    }
}

#[cfg(test)]
mod historical_endgame_shop_tests {
    use super::*;

    #[test]
    fn prior_v22_endgame_sidecar_rules_remain_decodable() {
        let actor = crate::endgame_gear::ARMOR_SUPPLIER;
        let area = Area::new_with_spawn(
            crate::area::Binding {
                scene: 44,
                area_ordinal: 248,
                entity_slot: 6964,
                entity_source: 1,
                area_source: 2,
            },
            vec![crate::area::Actor {
                id: actor,
                source_row: 1,
                name: "Graegham".into(),
                home: glam::Vec3::new(2., 0., 2.),
                radius: 0.3,
                height: 1.,
                role: Role::Interactable,
            }],
            glam::Vec3::ZERO,
        )
        .unwrap();
        let current = Definition::new(
            &area,
            actor,
            vec![crate::endgame_gear::offers_for(actor).unwrap()[0]],
        )
        .unwrap();
        assert_eq!(current.version(), 22);
        let mut old = current.encode();
        old[24..32].copy_from_slice(&historical_rules(22).unwrap().to_le_bytes());
        let tail = old.len() - 8;
        let identity = fingerprint(&old[..tail]);
        old[tail..].copy_from_slice(&identity.to_le_bytes());

        let decoded = Definition::decode(&old, &area).unwrap();
        assert_eq!(decoded.version(), 22);
        assert_eq!(decoded.actor(), actor);
        assert_eq!(decoded.offers(), current.offers());
        assert_ne!(decoded.identity(), current.identity());
    }
}

#[cfg(test)]
mod party_spell_capacity_tests {
    use super::*;

    #[test]
    fn mhaura_scroll_supplier_uses_poisonga_revision_and_roundtrips() {
        let actor = crate::support_magic::SUPPLIER;
        let area = Area::new_with_spawn(
            crate::area::Binding {
                scene: 249,
                area_ordinal: 249,
                entity_slot: 6969,
                entity_source: 1,
                area_source: 2,
            },
            vec![crate::area::Actor {
                id: actor,
                source_row: 1,
                name: "Celestina".into(),
                home: glam::Vec3::new(-6.0, 4.0, 92.0),
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            glam::Vec3::new(0.0, 4.0, 102.0),
        )
        .unwrap();
        let offers = crate::control_magic::catalog()
            .iter()
            .chain(crate::support_magic::catalog())
            .chain(crate::party_magic::catalog())
            .filter(|e| {
                !matches!(
                    e.definition.spell,
                    crate::spellbook::Spell::Cura
                        | crate::spellbook::Spell::DiaIII
                        | crate::spellbook::Spell::SlowII
                        | crate::spellbook::Spell::ParalyzeII
                        | crate::spellbook::Spell::Aquaveil
                        | crate::spellbook::Spell::Stun
                        | crate::spellbook::Spell::Flash
                ) && e.definition.effect != crate::spellbook::Effect::Enspell
            })
            .map(|e| Offer {
                item: e.definition.scroll.item(),
                buy: e.buy,
                sell: 0,
            })
            .collect::<Vec<_>>();
        assert_eq!(offers.len(), 42);
        let shop = Definition::new(&area, actor, offers.clone()).unwrap();
        assert_eq!(shop.version(), 35);
        assert_eq!(shop.offers().len(), 42);
        assert_eq!(Definition::decode(&shop.encode(), &area).unwrap(), shop);
        crate::control_magic::validate_supplier(&shop).unwrap();
        assert!(crate::support_magic::validate_sources(&[&shop]).unwrap());
        assert!(crate::party_magic::validate_sources(&[&shop]).unwrap());

        let mut aquaveil_offers = offers;
        let aquaveil = crate::support_magic::entry(crate::spellbook::Spell::Aquaveil);
        aquaveil_offers.push(Offer {
            item: aquaveil.definition.scroll.item(),
            buy: aquaveil.buy,
            sell: 0,
        });
        let aquaveil_shop = Definition::new(&area, actor, aquaveil_offers).unwrap();
        assert_eq!(aquaveil_shop.version(), 36);
        assert_eq!(aquaveil_shop.offers().len(), 43);
        assert_eq!(
            Definition::decode(&aquaveil_shop.encode(), &area).unwrap(),
            aquaveil_shop
        );
        crate::control_magic::validate_supplier(&aquaveil_shop).unwrap();
        assert!(crate::support_magic::validate_aquaveil_sources(&[&aquaveil_shop]).unwrap());

        let stun = crate::control_magic::entry(crate::spellbook::Spell::Stun);
        let mut stun_offers = aquaveil_shop.offers().to_vec();
        stun_offers.push(Offer {
            item: stun.definition.scroll.item(),
            buy: stun.buy,
            sell: 0,
        });
        let stun_shop = Definition::new(&area, actor, stun_offers).unwrap();
        assert_eq!(stun_shop.version(), 37);
        assert_eq!(stun_shop.offers().len(), 44);
        assert_eq!(
            Definition::decode(&stun_shop.encode(), &area).unwrap(),
            stun_shop
        );
        crate::control_magic::validate_supplier(&stun_shop).unwrap();

        let flash = crate::control_magic::entry(crate::spellbook::Spell::Flash);
        let mut flash_offers = stun_shop.offers().to_vec();
        flash_offers.push(Offer {
            item: flash.definition.scroll.item(),
            buy: flash.buy,
            sell: 0,
        });
        let flash_shop = Definition::new(&area, actor, flash_offers).unwrap();
        assert_eq!(flash_shop.version(), 38);
        assert_eq!(flash_shop.offers().len(), 45);
        assert_eq!(
            Definition::decode(&flash_shop.encode(), &area).unwrap(),
            flash_shop
        );
        crate::control_magic::validate_supplier(&flash_shop).unwrap();
        assert!(crate::control_magic::validate_sources(&[&flash_shop]).unwrap());

        let mut enspell_offers = flash_shop.offers().to_vec();
        for entry in crate::support_magic::catalog().iter().filter(|entry| {
            entry.definition.effect == crate::spellbook::Effect::Enspell
                && !crate::spellbook::Spell::ENSPELL_NEW[6..].contains(&entry.definition.spell)
        }) {
            enspell_offers.push(Offer {
                item: entry.definition.scroll.item(),
                buy: entry.buy,
                sell: 0,
            });
        }
        let enspell_shop = Definition::new(&area, actor, enspell_offers).unwrap();
        assert_eq!(enspell_shop.version(), 39);
        assert_eq!(enspell_shop.offers().len(), 51);
        assert_eq!(
            Definition::decode(&enspell_shop.encode(), &area).unwrap(),
            enspell_shop
        );
        crate::control_magic::validate_supplier(&enspell_shop).unwrap();
        crate::support_magic::validate_sources(&[&enspell_shop]).unwrap();
        let mut enspell_ii_offers = enspell_shop.offers().to_vec();
        for entry in crate::support_magic::catalog().iter().filter(|entry| {
            crate::spellbook::Spell::ENSPELL_NEW[6..].contains(&entry.definition.spell)
        }) {
            enspell_ii_offers.push(Offer {
                item: entry.definition.scroll.item(),
                buy: entry.buy,
                sell: 0,
            });
        }
        let enspell_ii_shop = Definition::new(&area, actor, enspell_ii_offers).unwrap();
        assert_eq!(enspell_ii_shop.version(), 40);
        assert_eq!(enspell_ii_shop.offers().len(), 57);
        assert_eq!(
            Definition::decode(&enspell_ii_shop.encode(), &area).unwrap(),
            enspell_ii_shop
        );
        crate::control_magic::validate_supplier(&enspell_ii_shop).unwrap();
        crate::support_magic::validate_sources(&[&enspell_ii_shop]).unwrap();
        let mut bounded65 = enspell_shop.offers().to_vec();
        bounded65.extend(
            crate::progression_armor::offers()
                .unwrap()
                .into_iter()
                .take(14),
        );
        let bounded_enspell = Definition::new(&area, actor, bounded65.clone()).unwrap();
        assert_eq!(bounded_enspell.offers().len(), HASTE_MAX_OFFERS);
        assert_eq!(
            Definition::decode(&bounded_enspell.encode(), &area).unwrap(),
            bounded_enspell
        );
        bounded65.push(crate::ranged_gear::offers().unwrap()[0]);
        assert!(Definition::new(&area, actor, bounded65).is_err());
    }

    #[test]
    fn mhaura_poisonga_revision31_and_esuna_revision32_roundtrip() {
        let actor = crate::support_magic::SUPPLIER;
        let area = Area::new_with_spawn(
            crate::area::Binding {
                scene: 249,
                area_ordinal: 249,
                entity_slot: 6969,
                entity_source: 1,
                area_source: 2,
            },
            vec![crate::area::Actor {
                id: actor,
                source_row: 1,
                name: "Celestina".into(),
                home: glam::Vec3::new(-6.0, 4.0, 92.0),
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            glam::Vec3::new(0.0, 4.0, 102.0),
        )
        .unwrap();
        let offers = crate::control_magic::catalog()
            .iter()
            .chain(crate::support_magic::catalog())
            .chain(crate::party_magic::catalog())
            .filter(|entry| {
                !matches!(
                    entry.definition.spell,
                    crate::spellbook::Spell::DiaIII
                        | crate::spellbook::Spell::SlowII
                        | crate::spellbook::Spell::ParalyzeII
                        | crate::spellbook::Spell::Blink
                        | crate::spellbook::Spell::Aquaveil
                        | crate::spellbook::Spell::Stun
                        | crate::spellbook::Spell::Flash
                ) && entry.definition.effect != crate::spellbook::Effect::Enspell
            })
            .chain(
                crate::additional_magic::BANISH_SPELLS.map(crate::additional_magic::banish_entry),
            )
            .chain(std::iter::once(crate::additional_magic::holy_entry()))
            .map(|entry| Offer {
                item: entry.definition.scroll.item(),
                buy: entry.buy,
                sell: 0,
            })
            .collect::<Vec<_>>();
        assert_eq!(offers.len(), 48);
        assert!(offers.iter().any(|offer| offer.item == Item::HasteScroll));
        assert!(offers
            .iter()
            .any(|offer| offer.item == Item::PoisongaScroll));
        let legacy_offers = offers
            .iter()
            .copied()
            .filter(|offer| !matches!(offer.item, Item::BanishgaScroll | Item::BanishgaIIScroll))
            .collect::<Vec<_>>();
        assert_eq!(legacy_offers.len(), 46);
        let v31_shop = Definition::new(&area, actor, legacy_offers.clone()).unwrap();
        assert_eq!(v31_shop.version(), 31);
        assert_eq!(v31_shop.rules, rules_for(31));
        assert_eq!(
            Definition::decode(&v31_shop.encode(), &area).unwrap(),
            v31_shop
        );
        let mut v32_offers = legacy_offers;
        v32_offers.push(crate::additional_magic::esuna_offer());
        assert_eq!(v32_offers.len(), 47);
        let v32_shop = Definition::new(&area, actor, v32_offers).unwrap();
        assert_eq!(v32_shop.version(), 32);
        assert_eq!(v32_shop.rules, rules_for(32));
        assert_eq!(
            Definition::decode(&v32_shop.encode(), &area).unwrap(),
            v32_shop
        );

        let mut banishga_offers = offers.clone();
        banishga_offers.push(crate::additional_magic::esuna_offer());
        assert_eq!(banishga_offers.len(), 49);
        let banishga_shop = Definition::new(&area, actor, banishga_offers).unwrap();
        assert_eq!(banishga_shop.version(), 33);
        assert_eq!(banishga_shop.rules, rules_for(33));
        assert_eq!(
            Definition::decode(&banishga_shop.encode(), &area).unwrap(),
            banishga_shop
        );
        let prior_offers = offers
            .into_iter()
            .filter(|offer| {
                !matches!(
                    offer.item,
                    Item::PoisongaScroll
                        | Item::HasteScroll
                        | Item::BanishgaScroll
                        | Item::BanishgaIIScroll
                )
            })
            .collect::<Vec<_>>();
        let prior_shop = Definition::new(&area, actor, prior_offers).unwrap();
        assert_eq!(prior_shop.version(), 29);
        let mut prior = prior_shop.encode();
        prior[24..32].copy_from_slice(&0xbda1_5b43_f096_7baau64.to_le_bytes());
        let end = prior.len() - 8;
        let checksum = fingerprint(&prior[..end]);
        prior[end..].copy_from_slice(&checksum.to_le_bytes());
        let decoded_prior = Definition::decode(&prior, &area).unwrap();
        assert_eq!(decoded_prior.version(), 29);
        assert_eq!(decoded_prior.offers(), prior_shop.offers());
        assert_eq!(decoded_prior.rules, 0xbda1_5b43_f096_7baa);
        assert!(crate::additional_magic::validate_holy_sources(&[&v31_shop]).unwrap());
        assert!(crate::additional_magic::validate_esuna_sources(&[&v32_shop]).unwrap());
        assert!(crate::additional_magic::validate_banish_sources(&[&banishga_shop]).unwrap());
    }

    #[test]
    fn mhaura_sacrifice_revision34_preserves_v33_and_validates_paid_source() {
        let actor = crate::support_magic::SUPPLIER;
        let area = Area::new_with_spawn(
            crate::area::Binding {
                scene: 249,
                area_ordinal: 249,
                entity_slot: 6969,
                entity_source: 1,
                area_source: 2,
            },
            vec![crate::area::Actor {
                id: actor,
                source_row: 1,
                name: "Celestina".into(),
                home: glam::Vec3::new(-6.0, 4.0, 92.0),
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            glam::Vec3::new(0.0, 4.0, 102.0),
        )
        .unwrap();
        let mut offers = crate::control_magic::catalog()
            .iter()
            .chain(crate::support_magic::catalog())
            .chain(crate::party_magic::catalog())
            .filter(|entry| {
                !matches!(
                    entry.definition.spell,
                    crate::spellbook::Spell::DiaIII
                        | crate::spellbook::Spell::SlowII
                        | crate::spellbook::Spell::ParalyzeII
                        | crate::spellbook::Spell::Blink
                        | crate::spellbook::Spell::Aquaveil
                        | crate::spellbook::Spell::Stun
                        | crate::spellbook::Spell::Flash
                ) && entry.definition.effect != crate::spellbook::Effect::Enspell
            })
            .chain(
                crate::additional_magic::BANISH_SPELLS.map(crate::additional_magic::banish_entry),
            )
            .chain(std::iter::once(crate::additional_magic::holy_entry()))
            .chain(std::iter::once(crate::additional_magic::esuna_entry()))
            .map(|entry| Offer {
                item: entry.definition.scroll.item(),
                buy: entry.buy,
                sell: 0,
            })
            .collect::<Vec<_>>();
        assert_eq!(offers.len(), 49);
        let v33 = Definition::new(&area, actor, offers.clone()).unwrap();
        assert_eq!(v33.version(), 33);
        assert_eq!(Definition::decode(&v33.encode(), &area).unwrap(), v33);
        offers.push(crate::additional_magic::sacrifice_offer());
        let v34 = Definition::new(&area, actor, offers).unwrap();
        assert_eq!(v34.version(), 34);
        assert_eq!(v34.offers().len(), 50);
        assert_eq!(Definition::decode(&v34.encode(), &area).unwrap(), v34);
        assert!(crate::additional_magic::validate_sacrifice_sources(&[&v34]).unwrap());
        assert!(!crate::additional_magic::validate_sacrifice_sources(&[&v33]).unwrap());
    }

    #[test]
    fn southern_cursna_shop_revision_25_roundtrips_with_prior_recovery_offers() {
        let actor = crate::additional_magic::SUPPLIER;
        let area = Area::new_with_spawn(
            crate::area::Binding {
                scene: 249,
                area_ordinal: 230,
                entity_slot: 6969,
                entity_source: 1,
                area_source: 2,
            },
            vec![crate::area::Actor {
                id: actor,
                source_row: 1,
                name: "Valeriano".into(),
                home: glam::Vec3::new(-6.0, 4.0, 92.0),
                radius: 0.3,
                height: 1.8,
                role: Role::Interactable,
            }],
            glam::Vec3::new(0.0, 4.0, 102.0),
        )
        .unwrap();
        let prior_offers = vec![
            crate::stoneskin::offer(),
            crate::additional_magic::status_recovery_offer(crate::spellbook::Spell::Stona),
            crate::additional_magic::status_recovery_offer(crate::spellbook::Spell::Viruna),
            crate::additional_magic::cursna_offer(),
        ];
        let prior = Definition::new(&area, actor, prior_offers).unwrap();
        let offers = prior
            .offers()
            .iter()
            .copied()
            .chain([crate::additional_magic::erase_offer()])
            .collect();
        let shop = Definition::new(&area, actor, offers).unwrap();
        assert_eq!(shop.version(), 41);
        assert_eq!(shop.offers().len(), 5);
        assert_eq!(Definition::decode(&shop.encode(), &area).unwrap(), shop);
        for prior_rules in [
            0x3582_c32c_7858_fefdu64,
            0xd05a_9112_8ea6_d9d2,
            0xb32f_f7a4_5a4e_7512,
        ] {
            let mut encoded = prior.encode();
            encoded[24..32].copy_from_slice(&prior_rules.to_le_bytes());
            let end = encoded.len() - 8;
            let checksum = fingerprint(&encoded[..end]);
            encoded[end..].copy_from_slice(&checksum.to_le_bytes());
            let migrated = Definition::decode(&encoded, &area).unwrap();
            assert_eq!(migrated.version(), 25);
            assert_eq!(migrated.offers(), prior.offers());
            assert_eq!(migrated.rules, prior_rules);
        }
        assert!(crate::additional_magic::validate_cursna_sources(&[&shop]).unwrap());
        assert!(crate::additional_magic::validate_status_recovery_sources(&[&shop]).unwrap());
    }
}
pub fn rules_identity() -> u64 {
    fingerprint(b"own-area-shop-v1:explicit-interactable:authored-fixed-prices:no-free-items:no-arbitrage:whole-atomic-trades:quantity1-99:no-quest-sales")
}

pub const RECORD_SIZE: usize = 24;
/// World-local shop identity; the wallet travels with the character.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Binding {
    population: u64,
    definition: u64,
}
impl Binding {
    /// Explicit additive content revision. Existing prices/drops and policy stay exact.
    pub fn extend(self, before: &Definition, after: &Definition) -> Result<Self, String> {
        if self != Self::new(before)
            || before.version() > after.version()
            || before.actor != after.actor
            || before
                .offers
                .iter()
                .any(|o| after.offer(o.item) != Some(*o))
        {
            return Err(
                "Population extension changed an existing reward, service or policy.".into(),
            );
        }
        Ok(Self::new(after))
    }

    pub fn migrate_population(
        self,
        before: &Definition,
        after: &Definition,
    ) -> Result<Self, String> {
        if self != Self::new(before) || before.actor != after.actor || before.offers != after.offers
        {
            return Err("Population migration changed saved service or rewards.".into());
        }
        Ok(Self::new(after))
    }
    pub fn new(def: &Definition) -> Self {
        Self {
            population: def.population(),
            definition: def.identity(),
        }
    }
    pub fn enabled(self) -> bool {
        self.definition != 0
    }
    pub fn identity(self) -> u64 {
        self.definition
    }
    pub fn validate(self, area: u64) -> Result<(), String> {
        if self == Self::default() || (area != 0 && self.population == area && self.definition != 0)
        {
            Ok(())
        } else {
            Err("Invalid area shop binding context.".into())
        }
    }
    /// Legacy activation is in memory only and never grants past rewards.
    pub fn prepare(self, def: Option<&Definition>, area: u64) -> Result<Self, String> {
        self.validate(area)?;
        match def {
            Some(def)
                if def.population() == area && (!self.enabled() || self == Self::new(def)) =>
            {
                Ok(Self::new(def))
            }
            None if !self.enabled() => Ok(self),
            _ => Err("Saved area shop differs from the loaded definition.".into()),
        }
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.enabled() {
            b[..4].copy_from_slice(b"ASH1");
            b[8..16].copy_from_slice(&self.population.to_le_bytes());
            b[16..24].copy_from_slice(&self.definition.to_le_bytes());
        }
        b
    }
    pub fn decode(bytes: &[u8], area: u64) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid area shop record extent.".into());
        }
        if bytes == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        if &bytes[..4] != b"ASH1" || bytes[4..8] != [0; 4] {
            return Err("Invalid area shop record header.".into());
        }
        let value = Self {
            population: u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
            definition: u64::from_le_bytes(bytes[16..24].try_into().unwrap()),
        };
        if !value.enabled() {
            return Err("Noncanonical area shop record.".into());
        }
        value.validate(area)?;
        Ok(value)
    }
}

#[cfg(test)]
mod campaign_tests {
    use super::*;
    #[test]
    fn known_immutable_shop_policy_revisions_preserve_saved_bindings() {
        use crate::area::{Actor, Binding as AreaBinding};
        let actor = 0x0106_5201;
        let area = Area::new(
            AreaBinding {
                scene: 100,
                area_ordinal: 110,
                entity_slot: 6801,
                entity_source: 1,
                area_source: 2,
            },
            vec![Actor {
                id: actor,
                source_row: 1,
                name: "Shop".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.2,
                role: Role::Interactable,
            }],
        )
        .unwrap();
        for (item, legacy_identity) in [
            (Item::RaiseScroll, historical_rules(10).unwrap()),
            (Item::GravityScroll, historical_rules(12).unwrap()),
            (Item::EchoDrops, historical_rules(14).unwrap()),
        ] {
            let current = Definition::new(
                &area,
                actor,
                vec![Offer {
                    item,
                    buy: 100,
                    sell: 0,
                }],
            )
            .unwrap();
            let version = current.version();
            assert!(matches!(version, 10 | 12 | 14));
            let mut legacy_bytes = current.encode();
            legacy_bytes[24..32].copy_from_slice(&legacy_identity.to_le_bytes());
            let tail = legacy_bytes.len() - 8;
            let saved_identity = fingerprint(&legacy_bytes[..tail]);
            legacy_bytes[tail..].copy_from_slice(&saved_identity.to_le_bytes());

            let legacy = Definition::decode(&legacy_bytes, &area).unwrap();
            assert_eq!(legacy.version(), version);
            assert_eq!(legacy.encode(), legacy_bytes);
            assert_eq!(legacy.identity(), saved_identity);
            assert_ne!(legacy.identity(), current.identity());
            legacy.validate_area(&area).unwrap();
            let binding = Binding::new(&legacy);
            assert_eq!(
                binding.prepare(Some(&legacy), area.identity()).unwrap(),
                binding
            );
            assert!(binding.prepare(Some(&current), area.identity()).is_err());
        }
    }
    #[test]
    fn field_manual_sells_earned_bomb_ash_without_granting_items_or_gil() {
        use crate::area::{Actor, Binding};
        let actor = 0x01065272;
        let area = Area::new(
            Binding {
                scene: 43,
                area_ordinal: 101,
                entity_slot: 6821,
                entity_source: 3,
                area_source: 4,
            },
            vec![Actor {
                id: actor,
                source_row: 617,
                name: "Field Manual".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.2,
                role: Role::Interactable,
            }],
        )
        .unwrap();
        let shop = Definition::new(
            &area,
            actor,
            vec![Offer {
                item: Item::BombAsh,
                buy: 0,
                sell: 50,
            }],
        )
        .unwrap();
        assert_eq!(Definition::decode(&shop.encode(), &area).unwrap(), shop);
        let mut bag = Bag::default();
        assert!(bag.add(Item::BombAsh, 1));
        let mut wallet = Wallet::default().prepare();
        assert!(shop
            .trade(&mut bag, &mut wallet, Item::BombAsh, 1, true)
            .is_ok());
        assert_eq!(bag.count(Item::BombAsh), 0);
        assert_eq!(wallet.gil(), 50);
        let final_state = (bag, wallet);
        assert!(shop
            .trade(&mut bag, &mut wallet, Item::BombAsh, 1, true)
            .is_err());
        assert_eq!((bag, wallet), final_state);
    }

    #[test]
    fn field_manual_sells_earned_bird_feather() {
        use crate::area::{Actor, Binding};
        let actor = 0x010662a1;
        let area = Area::new(
            Binding {
                scene: 44,
                area_ordinal: 102,
                entity_slot: 6822,
                entity_source: 5,
                area_source: 6,
            },
            vec![Actor {
                id: actor,
                source_row: 665,
                name: "Field Manual".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.2,
                role: Role::Interactable,
            }],
        )
        .unwrap();
        let shop = Definition::new(
            &area,
            actor,
            vec![Offer {
                item: Item::BirdFeather,
                buy: 0,
                sell: 12,
            }],
        )
        .unwrap();
        assert_eq!(Definition::decode(&shop.encode(), &area).unwrap(), shop);
        let mut bag = Bag::default();
        assert!(bag.add(Item::BirdFeather, 1));
        let mut wallet = Wallet::default().prepare();
        shop.trade(&mut bag, &mut wallet, Item::BirdFeather, 1, true)
            .unwrap();
        assert_eq!(bag.count(Item::BirdFeather), 0);
        assert_eq!(wallet.gil(), 12);
    }

    #[test]
    fn field_manual_sells_earned_sleepshroom_with_authored_value() {
        use crate::area::{Actor, Binding};
        let actor = 0x010662a1;
        let area = Area::new(
            Binding {
                scene: 45,
                area_ordinal: 102,
                entity_slot: 6822,
                entity_source: 5,
                area_source: 6,
            },
            vec![Actor {
                id: actor,
                source_row: 665,
                name: "Field Manual".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.2,
                role: Role::Interactable,
            }],
        )
        .unwrap();
        let shop = Definition::new(
            &area,
            actor,
            vec![Offer {
                item: Item::Sleepshroom,
                buy: 0,
                sell: 25,
            }],
        )
        .unwrap();
        assert_eq!(&shop.encode()[8..12], &4u32.to_le_bytes());
        assert_eq!(Definition::decode(&shop.encode(), &area).unwrap(), shop);
        let mut bag = Bag::default();
        assert!(bag.add(Item::Sleepshroom, 1));
        let mut wallet = Wallet::default().prepare();
        shop.trade(&mut bag, &mut wallet, Item::Sleepshroom, 1, true)
            .unwrap();
        assert_eq!(bag.count(Item::Sleepshroom), 0);
        assert_eq!(wallet.gil(), 25);
    }

    #[test]
    fn earned_hides_buy_each_starter_upgrade_with_atomic_campaign_adoption() {
        use crate::{
            area::{Actor, Binding},
            campaign::Campaign,
            jobs::{Career, Job},
        };
        let actor = 0x010642fd;
        let area = Area::new(
            Binding {
                scene: 42,
                area_ordinal: 100,
                entity_slot: 6820,
                entity_source: 1,
                area_source: 2,
            },
            vec![Actor {
                id: actor,
                source_row: 753,
                name: "Fixture".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.2,
                role: Role::Interactable,
            }],
        )
        .unwrap();
        let mut offers = vec![Offer {
            item: Item::RabbitHide,
            buy: 0,
            sell: 20,
        }];
        offers.extend(
            [Item::BronzeKnife, Item::BronzeSword, Item::AshStaff].map(|item| Offer {
                item,
                buy: 40,
                sell: 0,
            }),
        );
        let def = Definition::new(&area, actor, offers).unwrap();
        let bytes = def.encode();
        assert_eq!(&bytes[8..12], &2u32.to_le_bytes());
        assert_eq!(Definition::decode(&bytes, &area).unwrap(), def);
        let mut bad = bytes.clone();
        bad[8..12].copy_from_slice(&1u32.to_le_bytes());
        bad[24..32].copy_from_slice(&rules_identity().to_le_bytes());
        let n = bad.len() - 8;
        let hash = fingerprint(&bad[..n]);
        bad[n..].copy_from_slice(&hash.to_le_bytes());
        assert!(Definition::decode(&bad, &area).is_err());
        for job in Job::ALL {
            let mut career = Career::start_campaign_encounters(job, Campaign::SanDoria).unwrap();
            let mut bag = Bag::default();
            assert!(bag.add(crate::equipment::starter(job), 1));
            bag.weapon = Some(crate::equipment::starter(job));
            let old_damage = crate::job_content::strike_damage(
                career,
                bag,
                Default::default(),
                crate::roles::Role::Medic,
            )
            .unwrap();
            let item = Item::decode(crate::equipment_upgrades::for_job(job).item_id).unwrap();
            let mut wallet = Wallet::default().prepare();
            let initial = (career, bag, wallet);
            assert!(def
                .trade_character(&mut career, &mut bag, &mut wallet, item, 1, false)
                .is_err());
            assert_eq!((career, bag, wallet), initial);
            assert!(bag.add(Item::RabbitHide, 2));
            def.trade_character(
                &mut career,
                &mut bag,
                &mut wallet,
                Item::RabbitHide,
                2,
                true,
            )
            .unwrap();
            assert_eq!(wallet.gil(), 40);
            def.trade_character(&mut career, &mut bag, &mut wallet, item, 1, false)
                .unwrap();
            assert_eq!(wallet.gil(), 0);
            assert!(crate::equipment::allowed(career, item));
            bag.weapon = Some(item);
            assert!(
                crate::job_content::strike_damage(
                    career,
                    bag,
                    Default::default(),
                    crate::roles::Role::Medic
                )
                .unwrap()
                    > old_damage
            );
            assert_eq!(career.campaign(), initial.0.campaign());
            let rules = crate::job_content::rules_for(career).unwrap();
            assert_eq!(
                career.progress(job, rules).unwrap().total_xp,
                initial.0.progress(job, rules).unwrap().total_xp
            );
            assert_eq!(
                Career::decode(&career.encode(rules).unwrap(), rules).unwrap(),
                career
            );
            let bought = (career, bag, wallet);
            assert!(def
                .trade_character(&mut career, &mut bag, &mut wallet, item, 1, false)
                .is_err());
            assert_eq!((career, bag, wallet), bought);
        }
    }

    #[test]
    fn field_manual_sells_owned_valkurm_materials_under_the_new_shop_revision() {
        use crate::area::{Actor, Binding};
        let actor = 0x010662a1;
        let area = Area::new(
            Binding {
                scene: 45,
                area_ordinal: 102,
                entity_slot: 6822,
                entity_source: 5,
                area_source: 6,
            },
            vec![Actor {
                id: actor,
                source_row: 665,
                name: "Field Manual".into(),
                home: glam::Vec3::ZERO,
                radius: 0.3,
                height: 1.2,
                role: Role::Interactable,
            }],
        )
        .unwrap();
        let old = Definition::new(
            &area,
            actor,
            vec![Offer {
                item: Item::Sleepshroom,
                buy: 0,
                sell: 25,
            }],
        )
        .unwrap();
        let shop = Definition::new(
            &area,
            actor,
            vec![
                Offer {
                    item: Item::Sleepshroom,
                    buy: 0,
                    sell: 25,
                },
                Offer {
                    item: Item::LizardSkin,
                    buy: 0,
                    sell: 12,
                },
            ],
        )
        .unwrap();
        assert_eq!(&shop.encode()[8..12], &5u32.to_le_bytes());
        assert_eq!(Definition::decode(&shop.encode(), &area).unwrap(), shop);
        super::Binding::new(&old).extend(&old, &shop).unwrap();
        let pool = shop.prepare_pool(crate::loot::Pool::start(), 0).unwrap();
        assert!(pool.valkurm_enabled());
        let mut bag = Bag::default();
        assert!(bag.add(Item::LizardSkin, 1));
        let mut wallet = Wallet::default().prepare();
        shop.trade(&mut bag, &mut wallet, Item::LizardSkin, 1, true)
            .unwrap();
        assert_eq!((bag.count(Item::LizardSkin), wallet.gil()), (0, 12));
    }
}
