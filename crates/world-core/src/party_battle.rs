//! Offline companion combat. Roles use versioned job, weapon and spell rules. AI thresholds and shared encounter enmity are authored.
use crate::{
    jobs::{Career, Job},
    party::{Member, Party},
    spellbook::Spell,
};
pub const RECORD_SIZE: usize = 32 + 6 * 52;
pub const ADDITIONAL_SIZE: usize = 96;
pub const STATUS_RECOVERY_SIZE: usize = 48;
pub const CURSE_CURSNA_SIZE: usize = 64;
/// Esuna/Erase/Sacrifice companion pack:4 magic +4 revision +8 identity +
/// 6 actors *3 spells *2 cooldown bytes +4 reserved. Appended so save115 stays
/// byte-for-byte readable.
pub const STATUS_CLEANSE_SIZE: usize = 56;
pub const STATUS_CLEANSE_SOURCE: &str = include_str!("../content/campaign/companion-cleanse.txt");
/// Fixed selection order, matching the authored ailment priority.
pub const STATUS_CLEANSE_SPELLS: [Spell; 3] = [Spell::Esuna, Spell::Erase, Spell::Sacrifice];
/// Saved cooldowns for the companion AI's Raise and area-healing spells. Kept
/// outside NPC1 so existing companion toolkit records remain byte-identical.
pub const AI_RECASTS_SIZE: usize = 16 + 6 * 7 * 2;
pub const AI_MAGIC_SOURCE: &str = include_str!("../content/campaign/companion-ai-magic.txt");
const AI_SPELLS: [Spell; 7] = [
    Spell::Raise,
    Spell::RaiseII,
    Spell::Cura,
    Spell::Curaga,
    Spell::CuragaII,
    Spell::CuragaIII,
    Spell::CuragaIV,
];
fn ai_recasts_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"companion-ai-raise-area-healing-recasts-v1".as_slice(),
            AI_MAGIC_SOURCE.as_bytes(),
            &crate::party_magic::identity().to_le_bytes(),
            &crate::companion_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn validate_ai_magic() -> Result<(), String> {
    if !AI_MAGIC_SOURCE
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .eq([
            "FFXI_COMPANION_AI_MAGIC 1",
            "record NAR1 revision1 append-only save115 journal-r99 6-casters 7-independent-cooldowns",
            "policy raise active-placed-fallen-companion only highest-eligible-tier no-duplicate-pending-cast paid-mp-recast weakness",
            "policy area-healing cura-caster-centered curaga-target-centered existing-range-area-los minimum-two-wounded minimum-mp-sufficient-otherwise-strongest-affordable",
        ])
    {
        return Err("Unknown companion healing AI definition revision".into());
    }
    Ok(())
}
fn curse_cursna_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"combat-curse-cursna-extension-v1".as_slice(),
            crate::combat_curse::SOURCE.as_bytes(),
            crate::additional_magic::CURSNA_SOURCE.as_bytes(),
            crate::additional_magic::CURSNA_SUPPLY_SOURCE.as_bytes(),
        ]
        .concat(),
    )
}
pub const ADDITIONAL_SOURCE: &str = include_str!("../content/campaign/companion-recovery.txt");
pub const DAMAGE_RECOVERY_SOURCE: &str =
    include_str!("../content/campaign/companion-damage-recovery.txt");
pub fn validate_damage_recovery() -> Result<(), String> {
    if !DAMAGE_RECOVERY_SOURCE.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).eq([
        "FFXI_COMPANION_DAMAGE_RECOVERY 1",
        "record NPR1 revision2 same96bytes old-two-recasts-retained new-two-recasts-packed10bits",
        "policy first-eligible-attempt-permanent-adoption living-placed-assist shared-mp-and-recasts",
        "policy critical-cure35 silence-casters paralysis poison blind-melee ordinary-cure65",
        "policy poison-and-blind-main-WHM-levels no-item-or-mp-grants preserve-paid-retry-locks",
        "policy shared-divine-seal-veil target-centered-radius10 line-of-sight no-outsiders",
    ]) { return Err("Unknown companion damage recovery policy".into()); }
    Ok(())
}
fn damage_recovery_identity() -> u64 {
    crate::area::fingerprint(
        &[
            ADDITIONAL_SOURCE.as_bytes(),
            DAMAGE_RECOVERY_SOURCE.as_bytes(),
            &crate::additional_magic::fingerprint(Spell::Poisona).to_le_bytes(),
            &crate::additional_magic::fingerprint(Spell::Blindna).to_le_bytes(),
            &additional_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
fn additional_identity() -> u64 {
    crate::area::fingerprint(
        &[
            ADDITIONAL_SOURCE.as_bytes(),
            &crate::additional_magic::fingerprint(Spell::Paralyna).to_le_bytes(),
            &crate::additional_magic::fingerprint(Spell::Silena).to_le_bytes(),
            &crate::companion_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
fn status_recovery_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"offline-companion-stona-viruna-recovery-v1".as_slice(),
            &additional_identity().to_le_bytes(),
            &crate::additional_magic::fingerprint(Spell::Stona).to_le_bytes(),
            &crate::additional_magic::fingerprint(Spell::Viruna).to_le_bytes(),
        ]
        .concat(),
    )
}
/// Authored cleanse policy identity. Derived from the prior Stona/Viruna pack so
/// the three-spell behaviour cannot be adopted without it, and from the owned
/// spell fingerprints so costs/timing changes invalidate saved cooldowns.
fn status_cleanse_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"offline-companion-esuna-erase-sacrifice-v1".as_slice(),
            &status_recovery_identity().to_le_bytes(),
            &crate::additional_magic::fingerprint(Spell::Esuna).to_le_bytes(),
            &crate::additional_magic::fingerprint(Spell::Erase).to_le_bytes(),
            &crate::additional_magic::fingerprint(Spell::Sacrifice).to_le_bytes(),
            STATUS_CLEANSE_SOURCE.as_bytes(),
        ]
        .concat(),
    )
}
pub fn validate_status_cleanse_definition() -> Result<(), String> {
    let rows: Vec<_> = STATUS_CLEANSE_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    if rows
        != [
            "FFXI_COMPANION_CLEANSE 1",
            "catalog cleanse-magic-v1 esuna erase sacrifice",
            "policy esuna caster-carries-ailment remove-same-ailment-self-and-nearby-party radius10 requires-two-afflicted",
            "policy erase one-ailment-per-cast selected-party-member priority-silence-paralyze-poison-blind-petrify-virus-curse",
            "policy sacrifice transfer-one-ailment-to-caster selected-party-member-never-caster skip-ailment-caster-already-carries",
            "policy independent-recasts paid-start order-interrupt incoming-interrupt leveldrop-interrupt no-free-resources",
        ]
    {
        return Err("Unknown companion cleanse definition revision".into());
    }
    for spell in STATUS_CLEANSE_SPELLS {
        let definition = crate::additional_magic::definition(spell);
        if definition.mp == 0 || definition.recast_ticks == 0 {
            return Err("Companion cleanse spell lacks owned cost/timing".into());
        }
    }
    Ok(())
}
const SOURCE: &str = include_str!("../content/campaign/companions.txt");
fn identity() -> u64 {
    let mut bytes = SOURCE
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .into_bytes();
    bytes.extend(crate::spellbook::mechanics_identity().to_le_bytes());
    bytes.extend(crate::resources::identity().to_le_bytes());
    bytes.extend(crate::campaign_timing::identity(false).to_le_bytes());
    crate::area::fingerprint(&bytes)
}
pub fn validate_definition() -> Result<(), String> {
    crate::companion_magic::validate_definition()?;
    let rows = SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect::<Vec<_>>();
    let supported = [
        "FFXI_COMPANIONS 1",
        "member 1 1 sandoria.vanguard 2 0",
        "member 2 1 sandoria.guardian 1 16534",
        "member 3 1 sandoria.healer 3 17068",
        "member 4 1 sandoria.mage 4 17104",
        "member 5 1 sandoria.scout 6 16482",
        "member 6 1 sandoria.support 5 16534",
        "policy shared-target-v1 provoke-level5-recast1800-threat300 cure-threshold65 rest-hp10-mp1",
    ];
    if rows != supported {
        return Err("Unknown companion definition revision".into());
    }
    Ok(())
}
const NONE: u16 = u16::MAX;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Order {
    Follow = 1,
    #[default]
    Assist = 2,
    Hold = 3,
    Retreat = 4,
}
impl Order {
    pub const ALL: [Self; 4] = [Self::Follow, Self::Assist, Self::Hold, Self::Retreat];
    pub fn decode(v: u8) -> Result<Self, String> {
        Self::ALL
            .into_iter()
            .find(|x| *x as u8 == v)
            .ok_or_else(|| "Unknown party order".into())
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Follow => "Follow",
            Self::Assist => "Assist",
            Self::Hold => "Hold",
            Self::Retreat => "Retreat",
        }
    }
}
pub fn job(m: Member) -> Job {
    match m {
        Member::SanDoriaVanguard => Job::Monk,
        Member::SanDoriaGuardian => Job::Warrior,
        Member::SanDoriaHealer => Job::WhiteMage,
        Member::SanDoriaMage => Job::BlackMage,
        Member::SanDoriaRanger => Job::Thief,
        Member::SanDoriaSupport => Job::RedMage,
    }
}
pub fn label(m: Member) -> &'static str {
    if let Some(name) = SEAT_LABELS.read().ok().and_then(|l| l[index(m)]) {
        return name;
    }
    archetype_label(m)
}
/// The seat's own (authored companion) label, ignoring alter egos.
pub fn archetype_label(m: Member) -> &'static str {
    match m {
        Member::SanDoriaVanguard => "Vanguard",
        Member::SanDoriaGuardian => "Guardian",
        Member::SanDoriaHealer => "Healer",
        Member::SanDoriaMage => "Mage",
        Member::SanDoriaRanger => "Scout",
        Member::SanDoriaSupport => "Support",
    }
}
fn index(m: Member) -> usize {
    m as usize - 1
}
fn career(m: Member, level: u8) -> Career {
    career_for(job(m), level).expect("bundled companion job")
}
/// re875: the engine companion career of `job` at `level` (`None` for a
/// job without a campaign start).
fn career_for(job: Job, level: u8) -> Option<Career> {
    let mut c = Career::start_campaign_encounters(job, crate::campaign::Campaign::SanDoria).ok()?;
    if level > crate::campaign::SUPPORTED_LEVEL {
        // Internal combat profile only; player unlocks still require Maat's quest.
        c.unlock_first_limit_break().ok()?;
    }
    if level > 55 {
        c.unlock_mountains().ok()?;
    }
    if level > 60 {
        c.unlock_crests().ok()?;
    }
    if level > 65 {
        c.unlock_clouds().ok()?;
    }
    if level > 70 {
        c.unlock_stars().ok()?;
    }
    // re791: the Nomad Moogle's limits for a companion above 75.
    let mut from = crate::campaign::MAAT_LEVEL_LIMIT;
    for cap in crate::campaign::POST_75_CAPS {
        if level > from {
            c.unlock_beyond(cap).ok()?;
        }
        from = cap;
    }
    let xp = crate::campaign::progression_99().ok()?.threshold(level)?;
    c.award(xp, crate::job_content::rules_for(c).ok()?).ok()?;
    Some(c)
}
/// Gate N4 (engine-authored balance, docs/CAMPAIGN.md "Battlefield
/// balance"): the weapon a companion swings in the physical model. It was
/// always its creation-kit weapon (`equipment::campaign_starter`, e.g. the
/// Guardian's Onion Sword, DMG 5), so a level-55 party's melee companions
/// struck a level-50 boss for 6-14. A companion now carries the best shop
/// weapon of its starter's skill that its job may equip at its level (the
/// supply `mission_check::outfit` dresses the player from: the starter,
/// midgame, progression and family weapon catalogs), by DMG. Its swing
/// cadence stays the authored companion cycle. Unarmed (Vanguard) and an
/// unchanged best keep the starter.
pub fn companion_weapon(m: Member, level: u8) -> Option<crate::inventory::Item> {
    static TABLE: std::sync::OnceLock<Vec<Option<crate::inventory::Item>>> =
        std::sync::OnceLock::new();
    let level = level.clamp(1, crate::post75::MAX_LEVEL);
    let table = TABLE.get_or_init(|| {
        (1..=crate::post75::MAX_LEVEL)
            .flat_map(|level| Member::ALL.map(move |m| best_weapon(m, level)))
            .collect()
    });
    table[(usize::from(level) - 1) * 6 + index(m)]
}
fn best_weapon(m: Member, level: u8) -> Option<crate::inventory::Item> {
    let starter = crate::equipment::campaign_starter(job(m))?;
    let mut kit = crate::inventory::Bag::default();
    kit.add(starter, 1);
    kit.weapon = Some(starter);
    let skill = crate::melee_skills::weapon(kit);
    let c = career(m, level);
    let dmg = |i: crate::inventory::Item| crate::equipment::definition(i).map_or(0, |w| w.damage);
    let mut best = (dmg(starter), starter);
    for w in crate::equipment::WEAPONS
        .iter()
        .chain(crate::midgame::WEAPONS.iter())
        .chain(crate::progression_weapons::weapons().unwrap_or(&[]))
        .chain(crate::family_weapons::weapons().unwrap_or(&[]))
    {
        let mut b = crate::inventory::Bag::default();
        if !b.add(w.item, 1) || !b.equip(Some(w.item), c) {
            continue;
        }
        if crate::melee_skills::weapon(b) == skill && dmg(w.item) > best.0 {
            best = (dmg(w.item), w.item);
        }
    }
    Some(best.1)
}
#[derive(Clone, Copy)]
struct Profile {
    caps: crate::resources::Caps,
    damage: u16,
    cycle: u16,
    hands: u16,
}
fn profile(m: Member, level: u8) -> Profile {
    static PROFILES: std::sync::OnceLock<Vec<Profile>> = std::sync::OnceLock::new();
    let values = PROFILES.get_or_init(|| {
        // Player-earned cap75 uses the same derived companion profiles. Keep
        // levels1..70 identical while admitting the existing Stars progression.
        // re791: to 99 through the Nomad Moogle's earned limits.
        (1..=crate::campaign::post_75_rules(crate::post75::MAX_LEVEL)
            .expect("bundled cap99 EXP")
            .level_cap())
            .flat_map(|level| {
                Member::ALL.map(|m| {
                    let c = career(m, level);
                    let mut b = crate::inventory::Bag::default();
                    if let Some(w) = crate::equipment::campaign_starter(job(m)) {
                        b.add(w, 1);
                        b.weapon = Some(w);
                    }
                    Profile {
                        caps: crate::resources::caps(c),
                        damage: crate::job_content::strike_damage(
                            c,
                            b,
                            Default::default(),
                            crate::roles::Role::Guard,
                        )
                        .expect("companion weapon"),
                        cycle: crate::weapon_timing::cycle(c, b),
                        hands: crate::campaign_timing::hands(c, b),
                    }
                })
            })
            .collect()
    });
    values[(usize::from(level) - 1) * 6 + index(m)]
}
fn companion_spell(shared: bool, s: Spell) -> &'static crate::spellbook::Definition {
    if s.support() {
        crate::support_magic::definition(s)
    } else if s.additional() {
        crate::additional_magic::definition(s)
    } else if shared {
        crate::party_magic::definition(s)
    } else {
        s.definition()
    }
}

/// re823: the definition a companion casts `s` with (shared tiered magic).
pub fn companion_definition(s: Spell) -> &'static crate::spellbook::Definition {
    companion_spell(true, s)
}

/// Physical companion cooldown channels, including the single shared support
/// timer. This order is part of the separate BTM1 receipt dictionary.
pub(crate) fn companion_slot(spell: Spell) -> Option<u8> {
    if spell.support() {
        return Some(36);
    }
    if let Some(slot) = Spell::SUPPORTED.iter().position(|s| *s == spell) {
        return Some(slot as u8);
    }
    if let Some(slot) = AI_SPELLS.iter().position(|s| *s == spell) {
        return Some(29 + slot as u8);
    }
    match spell {
        Spell::Stoneskin => Some(37),
        Spell::Paralyna => Some(38),
        Spell::Silena => Some(39),
        Spell::Poisona => Some(40),
        Spell::Blindna => Some(41),
        Spell::Stona => Some(42),
        Spell::Viruna => Some(43),
        Spell::Cursna => Some(44),
        Spell::Esuna => Some(45),
        Spell::Erase => Some(46),
        Spell::Sacrifice => Some(47),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct SupportTarget {
    slot: u8,
    hp: u16,
    hp_cap: u16,
    mp: u16,
    mp_cap: u16,
}
fn choose_support_spell(
    job: Job,
    level: u8,
    budget: u16,
    target: SupportTarget,
    effects: crate::support_magic::Effects,
    ready: impl Fn(Spell) -> bool,
) -> Option<Spell> {
    use crate::spellbook::Effect;
    Spell::SUPPORT_NEW
        .into_iter()
        .filter(|spell| {
            let definition = crate::support_magic::definition(*spell);
            if !definition.eligible(job, level) || definition.mp > budget || !ready(*spell) {
                return false;
            }
            let current = effects.buff_for(target.slot, *spell);
            let current_power = effects.power(
                target.slot,
                match definition.effect {
                    Effect::Defense => 0,
                    Effect::MagicDefense => 1,
                    Effect::Regeneration => 2,
                    Effect::Refresh => 3,
                    Effect::AttackSpeed => 4,
                    _ => return false,
                },
            );
            let current_is_stronger = current_power > crate::support_magic::entry(*spell).potency;
            let current_is_maintained = current_power > 0 && current.remaining > 1800;
            match definition.effect {
                Effect::Defense | Effect::MagicDefense => {
                    !current_is_stronger && !current_is_maintained
                }
                Effect::Regeneration => {
                    target.hp < target.hp_cap && !current_is_stronger && !current_is_maintained
                }
                Effect::Refresh => {
                    target.mp < target.mp_cap && !current_is_stronger && !current_is_maintained
                }
                Effect::AttackSpeed => !current_is_stronger && !current_is_maintained,
                _ => false,
            }
        })
        .min_by_key(|spell| {
            let rank = match crate::support_magic::definition(*spell).effect {
                Effect::Defense => 0,
                Effect::MagicDefense => 1,
                Effect::Regeneration => 2,
                Effect::Refresh => 3,
                Effect::AttackSpeed => 4,
                _ => u8::MAX,
            };
            (
                rank,
                std::cmp::Reverse(crate::support_magic::entry(*spell).potency),
            )
        })
}
pub fn caps(m: Member, level: u8) -> crate::resources::Caps {
    profile(m, level).caps
}
fn loadout(m: Member, level: u8) -> (u16, u16, u16) {
    let p = profile(m, level);
    (p.damage, p.cycle, p.hands)
}
/// Reconstruct a paid historical companion cycle without depending on today's
/// level or buffs. The native effect is the exact Haste input to the existing
/// base transform; the final multiplier includes the existing Ward/Slow bridge.
pub(crate) fn tempo_melee_base(
    member: Member,
    proof: crate::bard_tempo::CompanionMeleeProof,
) -> Option<(u16, u16)> {
    if !(1..=crate::post75::MAX_LEVEL).contains(&proof.level)
        || proof.native_effect > 43
        || proof.cycle_percent == 0
        || job(member) == Job::WhiteMage
    {
        return None;
    }
    let (_, cycle, hands) = loadout(member, proof.level);
    let hasted = crate::equipment_mods::hasted_cycle_value(cycle, u16::from(proof.native_effect));
    let cycle =
        (u32::from(hasted) * u32::from(proof.cycle_percent) / 100).min(u32::from(u16::MAX)) as u16;
    (cycle > 0).then_some((cycle, hands))
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Actor {
    pub hp: u16,
    pub mp: u16,
    pub tp: u16,
    pub threat: u16,
    pub melee_recast: u16,
    pub swing: u16,
    pub cure_recast: u16,
    pub stone_recast: u16,
    pub provoke_recast: u16,
    pub cast: u16,
    pub spell: u16,
    pub heal_target: u8,
    pub position: glam::Vec3,
    pub heading: f32,
    pub placed: bool,
    pub moving: bool,
    pub route_home: glam::Vec3,
}
impl Default for Actor {
    fn default() -> Self {
        Self {
            hp: 0,
            mp: 0,
            tp: 0,
            threat: 0,
            melee_recast: 0,
            swing: NONE,
            cure_recast: 0,
            stone_recast: 0,
            provoke_recast: 0,
            cast: NONE,
            spell: 0,
            heal_target: 0,
            position: glam::Vec3::ZERO,
            heading: 0.,
            placed: false,
            moving: false,
            route_home: glam::Vec3::ZERO,
        }
    }
}
pub(crate) struct Movement {
    pub scene: u64,
    pub owner: glam::Vec3,
    pub enemy: Option<glam::Vec3>,
    /// The melee reach to `enemy` (`crate::monster_size::melee_reach`).
    pub enemy_reach: f32,
    pub asleep: [bool; 6],
    /// re834/re836: the seated alter egos have engaged `enemy` (once the
    /// master has engaged it or the party has claimed it). Until then they
    /// keep the idle formation; authored companions ignore it.
    pub engaged: bool,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub absorption: crate::absorption::Field,
    pub enhancing: crate::stoneskin::Progress,
    pub attributes: crate::attributes::Context,
    pub race_attributes: crate::race_attributes::Context,
    pub physical: crate::physical::Context,
    /// Earned WAR/MNK job traits. Effects are gated on adoption so the batch can
    /// be compared before and after, matching every other content pack.
    pub traits: crate::job_traits::Context,
    /// Appended WHM/BLM/RDM/THF trait extension plus Petrify/Gravity. Same
    /// adoption rule; its own frozen extent.
    pub traits_extra: crate::job_traits_extra::Context,
    used: bool,
    level: u8,
    order: Order,
    target: u32,
    player_threat: u16,
    scene: u64,
    actors: [Actor; 6],
    weakness: [u16; 6],
    shared_spells: bool,
    tiered: bool,
    spell_recasts: [[u16; crate::companion_magic::EXTRA_SPELLS]; 6],
    ai_recasts_enabled: bool,
    ai_recasts: [[u16; 7]; 6],
    support_recasts: [u16; 6],
    additional: bool,
    damage_recovery: bool,
    additional_recasts: [[u16; 4]; 6],
    status_recovery: bool,
    status_recasts: [[u16; 2]; 6],
    combat_curse: crate::combat_curse::Context,
    cursna_enabled: bool,
    cursna_recasts: [u16; 6],
    /// Esuna/Erase/Sacrifice pack. Appended after Cursna so CRS1 stays exact.
    status_cleanse: bool,
    status_cleanse_recasts: [[u16; 3]; 6],
    /// re823: alter egos bound to seats (`crate::trust`). Never part of these
    /// records: TRU1 holds the bindings and the host binds them on restore.
    seats: [Seat; 6],
    /// re823: this tick's gambit decision per seat, set by the authority
    /// just before the tick and consumed by it (never retained).
    plans: [Option<crate::gambit::Choice>; 6],
    /// re824: the alter egos' own actions (Sentinel, Hasso, Third Eye,
    /// Meditate, Retaliation, Despoil, Flash/Paralyze/Slow): session-only,
    /// never part of these records.
    pub trust_fx: crate::trust_combat::Field,
    /// re824: this tick's seat-to-enemy spell reach (LandSandBoat's 20.0
    /// spell range and sight), set with the plans and consumed by the tick.
    spell_reach: [bool; 6],
    /// re875: a character companion's own equipment (`seat_gear`):
    /// session-only, never part of these records (the companion's own save
    /// holds the gear; the host stages it).
    seat_gear: [Option<SeatGear>; 6],
}

/// re875: what a character companion's own equipment gives its seat at the
/// party level (retail Level Sync: gear whose level is above the level the
/// seat fights at gives nothing, a weapon above it is not drawn into the
/// fight). The seat swings `weapon` (else its job's starter) with the
/// engine's own strike damage, cadence and hands for that job and level,
/// and its armor's DEF reduces the physical hits it takes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeatGear {
    pub weapon: Option<crate::inventory::Item>,
    pub damage: u16,
    pub cycle: u16,
    pub hands: u16,
    pub defense: u16,
}

/// re875: the profile a character companion's equipment gives a seat of
/// job `job` fighting at `level`; `None` when the job has no engine
/// combat profile (the seat keeps its engine companion profile).
pub fn seat_gear(job: Job, level: u8, bag: &crate::inventory::Bag) -> Option<SeatGear> {
    let level = level.clamp(1, crate::post75::MAX_LEVEL);
    let c = career_for(job, level)?;
    let starter = crate::equipment::campaign_starter(job);
    let mut kit = crate::inventory::Bag::default();
    let synced = bag
        .weapon
        .filter(|w| crate::equipment::definition(*w).is_some())
        .filter(|w| crate::equipment::allowed(c, *w));
    let mut weapon = None;
    for w in [synced, starter].into_iter().flatten() {
        let mut b = crate::inventory::Bag::default();
        if b.add(w, 1) && b.equip(Some(w), c) {
            kit = b;
            weapon = Some(w);
            break;
        }
    }
    let damage =
        crate::job_content::strike_damage(c, kit, Default::default(), crate::roles::Role::Guard)
            .ok()?;
    let defense = crate::loadout::Slot::ALL
        .into_iter()
        .skip(1)
        .filter_map(|s| bag.loadout.get(s))
        .filter_map(crate::loadout::definition)
        .filter(|a| a.level <= level && a.jobs & (1 << job as u8) != 0)
        .map(|a| a.defense)
        .fold(0u16, u16::saturating_add);
    Some(SeatGear {
        weapon,
        damage,
        cycle: crate::weapon_timing::cycle(c, kit),
        hands: crate::campaign_timing::hands(c, kit),
        defense,
    })
}

/// re823: an alter ego bound to a companion seat. The seat keeps its
/// engine combat profile (melee cadence, damage); HP, MP and magic follow
/// `job`/`sub` at the party level, and decisions come from gambits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Seat {
    pub job: Option<Job>,
    pub sub: Option<Job>,
    /// The Trust spell bound here (`None`: a character companion).
    pub trust: Option<u16>,
    pub role: crate::gambit::Role,
}
impl Seat {
    pub fn bound(self) -> bool {
        self.job.is_some()
    }
}

/// re823: seat labels for presentation, set by the viewer from the current
/// state (never by the authority, so concurrent tests keep the archetype
/// labels). Index: seat - 1.
static SEAT_LABELS: std::sync::RwLock<[Option<&'static str>; 6]> =
    std::sync::RwLock::new([None; 6]);
/// re823: show alter-ego names in place of the archetype labels.
pub fn set_seat_labels(labels: [Option<&'static str>; 6]) {
    if let Ok(mut l) = SEAT_LABELS.write() {
        if *l != labels {
            *l = labels;
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Defended(Member, crate::melee_skills::Skill),
    Hit(Member, u16),
    SpellHit(Member, Spell, u16),
    SpellHeal(Member, Spell, u8, u16),
    StatusRemoved(Member, Spell, u8),
    Barrier(Member, u16),
    Hurt(Member, u16),
    Cast(Member, Spell),
    Support(Member, Spell, u8),
    Heal(Member, u8, u16),
    Wake(Member, u8),
    Provoke(Member),
    Paralyzed(Member, crate::friendly_afflictions::Action),
    Ability(Member, crate::job_abilities::Ability),
    /// re823: an alter ego's weapon skill / TP move (LandSandBoat mob skill
    /// id; 0: a character companion's own weapon skill) and its damage.
    WeaponSkill(Member, u16, u16),
    /// re824: an alter ego's own ability (`crate::trust_combat`).
    TrustAbility(Member, crate::trust_combat::Action),
    /// re824: an alter ego's enfeeble completed on the enemy (the authority
    /// rolls and lays it).
    Enfeeble(Member, Spell),
    /// re824: Third Eye anticipated the attack.
    Anticipated(Member),
    /// re824: Retaliation's counter and its damage.
    Counter(Member, u16),
    /// re830: an alter ego readies a TP move (LandSandBoat mob skill id):
    /// it lands as `WeaponSkill` once its readying window has passed.
    Readies(Member, u16),
    /// re830: a readied TP move was interrupted (sleep, stun, a fall).
    ReadyInterrupted(Member, u16),
    /// re830: an alter-ego Bard begins a song / sang it (LandSandBoat spell
    /// id; the authority lays it on the party in its radius).
    SongBegin(Member, u16),
    Song(Member, u16),
}

/// re823: LandSandBoat's Provoke ability id (gambit data).
pub const PROVOKE: u16 = 35;
/// re823: the engine job ability for a LandSandBoat ability id an alter
/// ego's gambit names (the timed abilities companions can carry).
pub fn engine_ability(id: u16) -> Option<crate::job_abilities::Ability> {
    use crate::job_abilities::Ability;
    Some(match id {
        31 => Ability::Berserk,
        33 => Ability::Defender,
        34 => Ability::Aggressor,
        36 => Ability::Focus,
        37 => Ability::Dodge,
        _ => return None,
    })
}
/// re823: an alter ego's weapon skill damage: its engine melee hit scaled
/// by the TP spent (x2 at 1000 TP, x3 at 2000, x4 at 3000). Engine-authored;
/// the retail fTP and stat modifiers of each TP move are not modelled.
pub fn weapon_skill_damage(hit: u16, tp: u16) -> u16 {
    let tp = u32::from(tp.clamp(1000, 3000));
    (u32::from(hit) * (1000 + tp) / 1000).min(u32::from(u16::MAX)) as u16
}
/// The damage of an alter ego's TP move from a hit of `hit`: its own values
/// where it has them (`trust_combat::signature`).
pub(crate) fn move_damage(skill: u16, hit: u16, tp: u16) -> u16 {
    crate::trust_combat::signature(skill)
        .map_or_else(|| weapon_skill_damage(hit, tp), |s| s.damage(hit, tp))
}
pub(crate) struct HealingRules<'a> {
    pub bard_attributes: [[i16; 7]; 7],
    pub career: Career,
    pub stoneskin: bool,
    pub attributes: bool,
    pub support_ai: bool,
    pub abilities: &'a mut crate::job_abilities::State,
    pub effects: &'a mut crate::support_magic::Effects,
    pub player_mp: &'a mut u16,
    pub player_mp_cap: u16,
    /// Selected center to recipient, including radius10 and line of sight.
    pub area_reach: [[bool; 7]; 7],
    pub summoner_magic_attack: [u16; 7],
}
/// Optional action gates and recovery for actors without tactical melee rules.
/// Kept distinct from Sleep, which also drives recovery and healer priorities.
pub(crate) struct ActionRules {
    pub blocked: [bool; 6],
    pub fallback_cycle_percent: [u16; 6],
    pub legacy_payload: bool,
}
pub(crate) struct TempoRules<'a> {
    pub receipts: &'a mut crate::bard_tempo::Book,
    /// Authenticated Player+six-companion captures supplied by the authority.
    pub capture: [crate::bard_tempo::Capture; 7],
    /// Ward is a separate authenticated floor, not a frame-start Haste sample.
    pub ward_haste: [u8; 7],
}
impl TempoRules<'_> {
    fn final_cycle_percent(&self, member: Member, native_effect: u16, slow_percent: u16) -> u16 {
        let haste = native_effect.max(u16::from(self.ward_haste[member as usize]));
        let ratio = 100u32 * u32::from(100 - haste) / u32::from(100 - native_effect).max(1);
        (u32::from(slow_percent) * ratio / 100).max(1) as u16
    }
    fn payment_capture(
        &self,
        member: Member,
        healing: Option<&HealingRules<'_>>,
    ) -> crate::bard_tempo::Capture {
        let mut capture = self.capture[member as usize];
        capture.native = healing
            .map_or(0, |rules| rules.effects.haste_percent(member as u8))
            .max(u16::from(self.ward_haste[member as usize]))
            .min(43) as u8;
        capture
    }
}
pub(crate) struct MeleeRules {
    pub physical: Option<crate::physical::CompanionResolution>,
    pub physical_percent: [u16; 6],
    pub cycle_percent: [u16; 6],
    pub hits: [bool; 6],
    pub tp: [u16; 6],
}
impl State {
    pub fn additional_enabled(self) -> bool {
        self.additional
    }
    pub fn recovery_revision(self) -> u32 {
        if self.damage_recovery {
            2
        } else {
            u32::from(self.additional)
        }
    }
    pub fn status_recovery_enabled(self) -> bool {
        self.status_recovery
    }
    pub fn cursna_enabled(self) -> bool {
        self.cursna_enabled
    }
    pub fn status_cleanse_enabled(self) -> bool {
        self.status_cleanse
    }
    /// True when the cleanse pack holds state that only save116 can express.
    pub fn status_cleanse_used(self) -> bool {
        self.status_cleanse
            || self
                .status_cleanse_recasts
                .iter()
                .flatten()
                .any(|t| *t != 0)
    }
    /// Per-actor cooldown for one cleanse spell, for presentation and tests.
    pub fn cleanse_recast(self, m: Member, spell: Spell) -> u16 {
        STATUS_CLEANSE_SPELLS
            .iter()
            .position(|s| *s == spell)
            .map_or(0, |n| self.status_cleanse_recasts[index(m)][n])
    }
    pub fn curse_cursna_used(self) -> bool {
        self.cursna_enabled
            || (0..7).any(|actor| self.combat_curse.remaining(actor) > 0)
            || self.cursna_recasts.iter().any(|ticks| *ticks > 0)
    }
    pub fn combat_curse(self) -> crate::combat_curse::Context {
        self.combat_curse
    }
    pub fn apply_combat_curse(&mut self, actor: u8) -> u16 {
        self.combat_curse.apply(actor)
    }
    pub fn clear_combat_curse(&mut self, actor: u8) {
        self.combat_curse.clear(actor);
    }
    pub fn restore_combat_curse(&mut self, actor: u8, ticks: u16) -> Result<(), String> {
        self.combat_curse.restore_actor(actor, ticks)
    }
    pub fn tick_combat_curse(&mut self) {
        self.combat_curse.tick();
    }
    pub fn adopt_cursna(&mut self) -> Result<bool, String> {
        if !self.shared_spells || !self.tiered || !self.status_recovery {
            return Err("Cursna companions require the prior shared Stona/Viruna pack".into());
        }
        let changed = !self.cursna_enabled;
        self.cursna_enabled = true;
        Ok(changed)
    }
    pub fn encode_curse_cursna(self) -> [u8; CURSE_CURSNA_SIZE] {
        let mut b = [0; CURSE_CURSNA_SIZE];
        if !self.cursna_enabled
            && self.combat_curse == Default::default()
            && self.cursna_recasts.iter().all(|t| *t == 0)
        {
            return b;
        }
        b[..4].copy_from_slice(b"CRS1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&curse_cursna_identity().to_le_bytes());
        for actor in 0..7 {
            b[16 + actor * 2..18 + actor * 2]
                .copy_from_slice(&self.combat_curse.remaining(actor as u8).to_le_bytes());
        }
        for actor in 0..6 {
            b[30 + actor * 2..32 + actor * 2]
                .copy_from_slice(&self.cursna_recasts[actor].to_le_bytes());
        }
        b[42] = u8::from(self.cursna_enabled);
        b
    }
    pub fn restore_curse_cursna(&mut self, b: &[u8]) -> Result<(), String> {
        if b.len() != CURSE_CURSNA_SIZE {
            return Err("Unknown Curse/Cursna extent".into());
        }
        if b == [0; CURSE_CURSNA_SIZE] {
            return Ok(());
        }
        if &b[..4] != b"CRS1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != curse_cursna_identity().to_le_bytes()
            || b[43..].iter().any(|v| *v != 0)
            || b[42] > 1
            || self.cursna_enabled
        {
            return Err("Unknown/conflicting Curse/Cursna extension".into());
        }
        let mut curse = crate::combat_curse::Context::default();
        for actor in 0..7 {
            let at = 16 + actor * 2;
            let ticks = u16::from_le_bytes([b[at], b[at + 1]]);
            curse.restore_actor(actor as u8, ticks)?;
        }
        let mut recasts = [0; 6];
        for (actor, recast) in recasts.iter_mut().enumerate() {
            let at = 30 + actor * 2;
            *recast = u16::from_le_bytes([b[at], b[at + 1]]);
            if *recast
                > crate::additional_magic::definition(crate::spellbook::Spell::Cursna).recast_ticks
            {
                return Err("Saved Cursna companion cooldown exceeds bound".into());
            }
        }
        let enabled = b[42] != 0;
        if enabled && (!self.status_recovery || !self.shared_spells || !self.tiered) {
            return Err("Cursna extension lacks its prior recovery pack".into());
        }
        self.combat_curse = curse;
        self.cursna_enabled = enabled;
        self.cursna_recasts = recasts;
        Ok(())
    }
    pub fn adopt_status_recovery(&mut self) -> Result<bool, String> {
        if !self.shared_spells || !self.tiered {
            return Err("Stona/Viruna companions require shared tiered magic".into());
        }
        let changed = !self.status_recovery;
        self.status_recovery = true;
        Ok(changed)
    }
    /// Adopt the Esuna/Erase/Sacrifice pack. Requires the prior Cursna record so
    /// the authored ailment chain stays ordered.
    pub fn adopt_status_cleanse(&mut self) -> Result<bool, String> {
        validate_status_cleanse_definition()?;
        if !self.cursna_enabled {
            return Err("Esuna/Erase/Sacrifice companions require the prior Cursna pack".into());
        }
        let changed = !self.status_cleanse;
        self.status_cleanse = true;
        Ok(changed)
    }
    pub fn encode_status_cleanse(self) -> [u8; STATUS_CLEANSE_SIZE] {
        let mut b = [0; STATUS_CLEANSE_SIZE];
        if self.status_cleanse {
            b[..4].copy_from_slice(b"NCL1");
            b[4..8].copy_from_slice(&1u32.to_le_bytes());
            b[8..16].copy_from_slice(&status_cleanse_identity().to_le_bytes());
            for (actor, spells) in self.status_cleanse_recasts.iter().enumerate() {
                for (spell, ticks) in spells.iter().enumerate() {
                    let at = 16 + (actor * 3 + spell) * 2;
                    b[at..at + 2].copy_from_slice(&ticks.to_le_bytes());
                }
            }
        }
        b
    }
    pub fn restore_status_cleanse(&mut self, b: &[u8]) -> Result<(), String> {
        if b.len() != STATUS_CLEANSE_SIZE {
            return Err("Unknown Esuna/Erase/Sacrifice companion extent".into());
        }
        if b == [0; STATUS_CLEANSE_SIZE] {
            return Ok(());
        }
        if !self.cursna_enabled
            || &b[..4] != b"NCL1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != status_cleanse_identity().to_le_bytes()
            || b[52..].iter().any(|v| *v != 0)
            || self.status_cleanse
        {
            return Err("Unknown/conflicting Esuna/Erase/Sacrifice companion record".into());
        }
        let mut next = *self;
        next.status_cleanse = true;
        for (actor, recasts) in next.status_cleanse_recasts.iter_mut().enumerate() {
            for (spell, definition) in STATUS_CLEANSE_SPELLS
                .iter()
                .map(|spell| crate::additional_magic::definition(*spell))
                .enumerate()
            {
                let at = 16 + (actor * 3 + spell) * 2;
                let ticks = u16::from_le_bytes([b[at], b[at + 1]]);
                if ticks > definition.recast_ticks {
                    return Err("Esuna/Erase/Sacrifice companion cooldown exceeds bound".into());
                }
                recasts[spell] = ticks;
            }
        }
        *self = next;
        Ok(())
    }
    pub fn encode_status_recovery(self) -> [u8; STATUS_RECOVERY_SIZE] {
        let mut b = [0; STATUS_RECOVERY_SIZE];
        if self.status_recovery {
            b[..4].copy_from_slice(b"NSR1");
            b[4..8].copy_from_slice(&1u32.to_le_bytes());
            b[8..16].copy_from_slice(&status_recovery_identity().to_le_bytes());
            for (actor, spells) in self.status_recasts.iter().enumerate() {
                for (spell, ticks) in spells.iter().enumerate() {
                    let at = 16 + (actor * 2 + spell) * 2;
                    b[at..at + 2].copy_from_slice(&ticks.to_le_bytes());
                }
            }
        }
        b
    }
    pub fn restore_status_recovery(&mut self, b: &[u8]) -> Result<(), String> {
        if b.len() != STATUS_RECOVERY_SIZE {
            return Err("Unknown Stona/Viruna companion recovery extent".into());
        }
        if b == [0; STATUS_RECOVERY_SIZE] {
            return Ok(());
        }
        if !self.shared_spells
            || !self.tiered
            || &b[..4] != b"NSR1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != status_recovery_identity().to_le_bytes()
            || b[40..].iter().any(|v| *v != 0)
            || self.status_recovery
        {
            return Err("Unknown/conflicting Stona/Viruna companion recovery record".into());
        }
        let mut next = *self;
        next.status_recovery = true;
        for (actor, recasts) in next.status_recasts.iter_mut().enumerate() {
            for (spell, recast) in recasts.iter_mut().enumerate() {
                let at = 16 + (actor * 2 + spell) * 2;
                let ticks = u16::from_le_bytes([b[at], b[at + 1]]);
                if ticks
                    > crate::additional_magic::definition(
                        crate::additional_magic::STATUS_RECOVERY[spell],
                    )
                    .recast_ticks
                {
                    return Err("Stona/Viruna companion cooldown exceeds bound".into());
                }
                *recast = ticks;
            }
        }
        *self = next;
        Ok(())
    }
    pub fn adopt_additional(&mut self) -> Result<bool, String> {
        if !self.tiered {
            return Err("Companion recovery requires tiered shared spells".into());
        }
        let changed = !self.additional;
        self.additional = true;
        Ok(changed)
    }
    pub fn encode_additional(self) -> [u8; ADDITIONAL_SIZE] {
        let mut b = [0; ADDITIONAL_SIZE];
        if !self.additional {
            return b;
        }
        b[..4].copy_from_slice(b"NPR1");
        b[4..8].copy_from_slice(&self.recovery_revision().to_le_bytes());
        b[8..16].copy_from_slice(
            &if self.damage_recovery {
                damage_recovery_identity()
            } else {
                additional_identity()
            }
            .to_le_bytes(),
        );
        for (i, original) in self.actors.iter().enumerate() {
            let mut a = *original;
            if a.spell == Spell::Stoneskin as u16 {
                a.spell = 0;
                a.cast = NONE;
                a.heal_target = 0;
            }
            let at = 16 + i * 12;
            b[at..at + 2].copy_from_slice(&self.additional_recasts[i][0].to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&self.additional_recasts[i][1].to_le_bytes());
            b[at + 4..at + 6].copy_from_slice(&a.spell.to_le_bytes());
            b[at + 6..at + 8].copy_from_slice(&a.cast.to_le_bytes());
            b[at + 8] = a.heal_target;
            if self.damage_recovery {
                let packed = u32::from(self.additional_recasts[i][2])
                    | (u32::from(self.additional_recasts[i][3]) << 10);
                b[at + 9..at + 12].copy_from_slice(&packed.to_le_bytes()[..3]);
            }
        }
        b
    }
    pub fn restore_additional(
        &mut self,
        b: &[u8],
        c: Career,
        round: Option<crate::practice::Round>,
    ) -> Result<(), String> {
        if b.len() != ADDITIONAL_SIZE {
            return Err("Unknown companion recovery extent".into());
        }
        if b == [0; ADDITIONAL_SIZE] {
            return Ok(());
        }
        let revision = u32::from_le_bytes(b[4..8].try_into().unwrap());
        let identity = match revision {
            1 => additional_identity(),
            2 => damage_recovery_identity(),
            _ => return Err("Unknown companion recovery revision; preserve save".into()),
        };
        if self.additional
            || !self.tiered
            || &b[..4] != b"NPR1"
            || b[8..16] != identity.to_le_bytes()
            || b[88..].iter().any(|v| *v != 0)
            || self
                .actors
                .iter()
                .any(|a| a.cast != NONE || a.spell != 0 || a.heal_target != 0)
        {
            return Err("Unknown/conflicting companion recovery revision; preserve save".into());
        }
        let mut next = *self;
        next.additional = true;
        next.damage_recovery = revision == 2;
        for (i, a) in next.actors.iter_mut().enumerate() {
            let at = 16 + i * 12;
            let word = |n| u16::from_le_bytes(b[n..n + 2].try_into().unwrap());
            if revision == 1 && b[at + 9..at + 12] != [0; 3] || b[at + 11] & 0xf0 != 0 {
                return Err("Unknown companion cast flags".into());
            }
            let packed = u32::from_le_bytes([b[at + 9], b[at + 10], b[at + 11], 0]);
            next.additional_recasts[i] = [
                word(at),
                word(at + 2),
                (packed & 1023) as u16,
                (packed >> 10) as u16,
            ];
            a.spell = word(at + 4);
            a.cast = word(at + 6);
            a.heal_target = b[at + 8];
        }
        next.validate(c, round)?;
        *self = next;
        Ok(())
    }
    pub fn encode_enhancing(self) -> Result<[u8; crate::stoneskin::RECORD_SIZE], String> {
        self.enhancing.validate()?;
        let mut b = [0; crate::stoneskin::RECORD_SIZE];
        if !self.enhancing.enabled() {
            return Ok(b);
        }
        b[..4].copy_from_slice(b"ENH1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&crate::stoneskin::identity().to_le_bytes());
        b[16..18].copy_from_slice(&self.enhancing.player.to_le_bytes());
        for (i, a) in self.actors.iter().enumerate() {
            let p = 64 + i * 24;
            b[p..p + 2].copy_from_slice(&self.enhancing.npc[i].to_le_bytes());
            b[p + 2..p + 4].copy_from_slice(&self.enhancing.recasts[i].to_le_bytes());
            b[p + 4..p + 6].copy_from_slice(
                &if a.spell == Spell::Stoneskin as u16 {
                    a.cast
                } else {
                    NONE
                }
                .to_le_bytes(),
            );
        }
        Ok(b)
    }
    pub fn restore_enhancing(
        &mut self,
        b: &[u8],
        c: Career,
        round: Option<crate::practice::Round>,
    ) -> Result<(), String> {
        if b.len() != crate::stoneskin::RECORD_SIZE {
            return Err("Invalid enhancing extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return if self.enhancing.enabled() {
                Err("Missing adopted enhancing record".into())
            } else {
                Ok(())
            };
        }
        if self.enhancing.enabled()
            || &b[..4] != b"ENH1"
            || b[4..8] != 1u32.to_le_bytes()
            || b[8..16] != crate::stoneskin::identity().to_le_bytes()
            || b[18..64].iter().chain(&b[208..]).any(|v| *v != 0)
        {
            return Err("Unknown/conflicting enhancing revision or padding".into());
        }
        let mut next = *self;
        next.enhancing.adopt();
        next.enhancing.player = u16::from_le_bytes(b[16..18].try_into().unwrap());
        for i in 0..6 {
            let p = 64 + i * 24;
            if b[p + 6..p + 24].iter().any(|v| *v != 0) {
                return Err("Nonzero enhancing row padding".into());
            }
            next.enhancing.npc[i] = u16::from_le_bytes(b[p..p + 2].try_into().unwrap());
            next.enhancing.recasts[i] = u16::from_le_bytes(b[p + 2..p + 4].try_into().unwrap());
            let elapsed = u16::from_le_bytes(b[p + 4..p + 6].try_into().unwrap());
            if elapsed != NONE {
                if next.actors[i].cast != NONE {
                    return Err("Conflicting companion cast channels".into());
                }
                next.actors[i].spell = Spell::Stoneskin as u16;
                next.actors[i].cast = elapsed;
                next.actors[i].heal_target = Member::ALL[i] as u8;
            }
        }
        next.validate(c, round)?;
        *self = next;
        Ok(())
    }
    /// The spell or song a companion is casting: its id, the ticks it has
    /// cast and its casting time (presentation).
    pub fn casting(self, m: Member) -> Option<(u16, u16, u16)> {
        let a = self.actor(m);
        if a.cast == NONE {
            return self.trust_fx.cast_progress(index(m));
        }
        let spell = Spell::decode(a.spell).ok()?;
        let cast = companion_spell(self.shared_spells, spell).casting_ticks;
        Some((a.spell, a.cast, cast))
    }
    pub fn casting_pose(self, m: Member) -> Option<u16> {
        let a = self.actor(m);
        if a.cast == NONE {
            // re824: an alter ego's enfeeble.
            return self.trust_fx.casting_pose(index(m));
        }
        let spell = Spell::decode(a.spell).ok()?;
        let cast = companion_spell(self.shared_spells, spell).casting_ticks;
        Some((a.cast.saturating_mul(30) / cast).min(30))
    }
    pub fn tiered_magic(self) -> bool {
        self.tiered
    }
    pub fn adopt_tiered_magic(&mut self) -> Result<bool, String> {
        if self.tiered {
            return Ok(false);
        }
        self.adopt_shared_spells()?;
        self.tiered = true;
        Ok(true)
    }
    pub fn spell_recast(self, m: Member, s: Spell) -> u16 {
        if s.support() {
            return if self.shared_spells {
                self.support_recasts[index(m)]
            } else {
                u16::MAX
            };
        }
        if s == Spell::Stoneskin {
            return self.enhancing.recast(m);
        }
        if s == Spell::Cursna {
            return if self.cursna_enabled {
                self.cursna_recasts[index(m)]
            } else {
                u16::MAX
            };
        }
        if let Some(n) = STATUS_CLEANSE_SPELLS.iter().position(|v| *v == s) {
            return if self.status_cleanse {
                self.status_cleanse_recasts[index(m)][n]
            } else {
                u16::MAX
            };
        }
        if let Some(n) = crate::additional_magic::EVERY.iter().position(|v| *v == s) {
            return if self.additional {
                self.additional_recasts[index(m)][n]
            } else {
                u16::MAX
            };
        }
        if let Some(n) = crate::additional_magic::STATUS_RECOVERY
            .iter()
            .position(|v| *v == s)
        {
            return if self.status_recovery {
                self.status_recasts[index(m)][n]
            } else {
                0
            };
        }
        match s {
            Spell::Cure => self.actor(m).cure_recast,
            Spell::Stone => self.actor(m).stone_recast,
            _ if AI_SPELLS.contains(&s) => {
                self.ai_recasts[index(m)][AI_SPELLS
                    .iter()
                    .position(|spell| *spell == s)
                    .expect("AI spell")]
            }
            _ => self.spell_recasts[index(m)]
                .get(s.index() - 2)
                .copied()
                .unwrap_or(u16::MAX),
        }
    }
    /// Raw physical clocks, without the disabled-policy sentinel used by AI.
    pub(crate) fn tempo_spell_raw(&self, m: Member, slot: u8) -> Option<u16> {
        let i = index(m);
        Some(match slot {
            0 => self.actors[i].cure_recast,
            1 => self.actors[i].stone_recast,
            2..=28 => self.spell_recasts[i][usize::from(slot - 2)],
            29..=35 => self.ai_recasts[i][usize::from(slot - 29)],
            36 => self.support_recasts[i],
            37 => self.enhancing.recasts[i],
            38..=41 => self.additional_recasts[i][usize::from(slot - 38)],
            42..=43 => self.status_recasts[i][usize::from(slot - 42)],
            44 => self.cursna_recasts[i],
            45..=47 => self.status_cleanse_recasts[i][usize::from(slot - 45)],
            _ => return None,
        })
    }
    /// Uses the producer's actual selected legacy/shared timing policy. Merely
    /// inspecting a timing cannot adopt any of its content extensions.
    pub(crate) fn tempo_spell_base(&self, spell: Spell) -> Option<u16> {
        let slot = companion_slot(spell)?;
        let available = self.used
            && match slot {
                0..=1 => true,
                2..=35 => self.tiered,
                36 => self.shared_spells,
                37 => self.enhancing.enabled(),
                38..=41 => self.additional,
                42..=43 => self.status_recovery,
                44 => self.cursna_enabled,
                45..=47 => self.status_cleanse,
                _ => false,
            };
        available.then(|| companion_spell(self.shared_spells, spell).recast_ticks)
    }
    pub(crate) fn tempo_pending_cast(&self, m: Member) -> Option<(u8, Spell, u16)> {
        let actor = &self.actors[index(m)];
        if actor.cast == NONE {
            return None;
        }
        let spell = Spell::decode(actor.spell).ok()?;
        Some((companion_slot(spell)?, spell, actor.cast))
    }
    pub(crate) fn tempo_actor_busy(&self, m: Member) -> bool {
        let actor = &self.actors[index(m)];
        actor.cast != NONE || actor.swing != NONE
    }
    pub(crate) fn tempo_clear_spell(
        &mut self,
        m: Member,
        slot: u8,
        subject: Spell,
        expected_raw: u16,
    ) -> Result<bool, String> {
        if companion_slot(subject) != Some(slot) || self.tempo_spell_base(subject).is_none() {
            return Err("Tempo clear lacks its exact companion spell channel/policy".into());
        }
        if self.tempo_actor_busy(m) || self.tempo_spell_raw(m, slot) != Some(expected_raw) {
            return Ok(false);
        }
        let i = index(m);
        match slot {
            0 => self.actors[i].cure_recast = 0,
            1 => self.actors[i].stone_recast = 0,
            2..=28 => self.spell_recasts[i][usize::from(slot - 2)] = 0,
            29..=35 => self.ai_recasts[i][usize::from(slot - 29)] = 0,
            36 => self.support_recasts[i] = 0,
            // start_recast ignores its ticks argument for Stoneskin and would
            // restart the full clock. Clear only the already-checked raw timer.
            37 => self.enhancing.recasts[i] = 0,
            38..=41 => self.additional_recasts[i][usize::from(slot - 38)] = 0,
            42..=43 => self.status_recasts[i][usize::from(slot - 42)] = 0,
            44 => self.cursna_recasts[i] = 0,
            45..=47 => self.status_cleanse_recasts[i][usize::from(slot - 45)] = 0,
            _ => unreachable!("validated companion channel"),
        }
        Ok(true)
    }
    pub(crate) fn tempo_melee_raw(&self, m: Member) -> u16 {
        self.actors[index(m)].melee_recast
    }
    pub(crate) fn tempo_clear_melee(&mut self, m: Member, expected_raw: u16) -> bool {
        if !self.used || self.tempo_actor_busy(m) || self.tempo_melee_raw(m) != expected_raw {
            return false;
        }
        self.actors[index(m)].melee_recast = 0;
        true
    }
    fn normalize_tempo_member(
        &mut self,
        m: Member,
        book: &mut crate::bard_tempo::Book,
    ) -> Result<(), String> {
        use crate::bard_tempo::Channel;
        for slot in 0..48 {
            let channel = Channel::CompanionSpell { member: m, slot };
            if let Some(receipt) = book.receipt(channel) {
                let raw = self.tempo_spell_raw(m, slot).expect("canonical channel");
                book.observe(channel, receipt.subject, u32::from(raw))?;
                if let Some(maturity) = book.maturity(channel, self.tempo_actor_busy(m)) {
                    if self.tempo_clear_spell(m, slot, Spell::decode(receipt.subject)?, raw)? {
                        book.consume_matured(maturity)?;
                    }
                }
            }
        }
        let channel = Channel::CompanionMelee(m);
        if book.receipt(channel).is_some() {
            let raw = self.tempo_melee_raw(m);
            book.observe(channel, 0, u32::from(raw))?;
            if let Some(maturity) = book.maturity(channel, self.tempo_actor_busy(m)) {
                if self.tempo_clear_melee(m, raw) {
                    book.consume_matured(maturity)?;
                }
            }
        }
        Ok(())
    }
    fn normalize_tempo(&mut self, book: &mut crate::bard_tempo::Book) -> Result<(), String> {
        for member in Member::ALL {
            self.normalize_tempo_member(member, book)?;
        }
        Ok(())
    }
    fn start_recast(&mut self, m: Member, s: Spell, ticks: u16) {
        if s.support() {
            self.support_recasts[index(m)] = ticks;
            return;
        }
        if s == Spell::Stoneskin {
            self.enhancing.start(m);
            return;
        }
        if s == Spell::Cursna {
            self.cursna_enabled = true;
            self.cursna_recasts[index(m)] = ticks;
            return;
        }
        if let Some(n) = STATUS_CLEANSE_SPELLS.iter().position(|v| *v == s) {
            self.status_cleanse = true;
            self.status_cleanse_recasts[index(m)][n] = ticks;
            return;
        }
        if let Some(n) = crate::additional_magic::EVERY.iter().position(|v| *v == s) {
            self.additional_recasts[index(m)][n] = ticks;
            return;
        }
        if let Some(n) = crate::additional_magic::STATUS_RECOVERY
            .iter()
            .position(|v| *v == s)
        {
            self.status_recovery = true;
            self.status_recasts[index(m)][n] = ticks;
            return;
        }
        match s {
            Spell::Cure => self.actors[index(m)].cure_recast = ticks,
            Spell::Stone => self.actors[index(m)].stone_recast = ticks,
            _ if AI_SPELLS.contains(&s) => {
                self.ai_recasts_enabled = true;
                self.ai_recasts[index(m)][AI_SPELLS
                    .iter()
                    .position(|spell| *spell == s)
                    .expect("AI spell")] = ticks;
            }
            _ => self.spell_recasts[index(m)][s.index() - 2] = ticks,
        }
    }
    pub fn ai_recasts_used(self) -> bool {
        self.ai_recasts_enabled
    }
    pub fn adopt_ai_recasts(&mut self) -> Result<bool, String> {
        if !self.used || !self.tiered {
            return Err("Companion Raise/area-healing AI requires tiered companion magic".into());
        }
        if self.ai_recasts_enabled {
            return Ok(false);
        }
        if self.actors.iter().any(|actor| actor.cast != NONE) {
            return Err("Finish or interrupt companion casts before adopting AI cooldowns".into());
        }
        self.ai_recasts_enabled = true;
        Ok(true)
    }
    pub fn encode_ai_recasts(self) -> [u8; AI_RECASTS_SIZE] {
        let mut bytes = [0; AI_RECASTS_SIZE];
        if !self.ai_recasts_enabled {
            return bytes;
        }
        bytes[..4].copy_from_slice(b"NAR1");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[8..16].copy_from_slice(&ai_recasts_identity().to_le_bytes());
        for (i, timer) in self.ai_recasts.iter().flatten().enumerate() {
            let at = 16 + i * 2;
            bytes[at..at + 2].copy_from_slice(&timer.to_le_bytes());
        }
        bytes
    }
    pub fn restore_ai_recasts(&mut self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() != AI_RECASTS_SIZE {
            return Err("Invalid companion AI recast extent".into());
        }
        if bytes.iter().all(|byte| *byte == 0) {
            self.ai_recasts_enabled = false;
            self.ai_recasts = [[0; 7]; 6];
            return Ok(());
        }
        if &bytes[..4] != b"NAR1"
            || u32::from_le_bytes(bytes[4..8].try_into().unwrap()) != 1
            || bytes[8..16] != ai_recasts_identity().to_le_bytes()
        {
            return Err("Unknown companion AI recast revision".into());
        }
        for (i, timer) in self.ai_recasts.iter_mut().flatten().enumerate() {
            let at = 16 + i * 2;
            *timer = u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap());
        }
        self.ai_recasts_enabled = true;
        Ok(())
    }
    pub fn encode_toolkit(self) -> [u8; crate::companion_magic::RECORD_SIZE] {
        let mut b = [0; crate::companion_magic::RECORD_SIZE];
        if !self.tiered {
            return b;
        }
        b[..4].copy_from_slice(b"NPC1");
        b[4..8].copy_from_slice(&2u32.to_le_bytes());
        b[8..16].copy_from_slice(&crate::companion_magic::identity().to_le_bytes());
        for (i, t) in self.spell_recasts.iter().flatten().enumerate() {
            b[16 + i * 2..18 + i * 2].copy_from_slice(&t.to_le_bytes());
        }
        for (i, t) in self.support_recasts.iter().enumerate() {
            b[340 + i * 2..342 + i * 2].copy_from_slice(&t.to_le_bytes());
        }
        b
    }
    fn restore_toolkit(&mut self, b: &[u8]) -> Result<(), String> {
        if b.len() != crate::companion_magic::RECORD_SIZE {
            return Err("Invalid companion toolkit extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            self.tiered = false;
            self.spell_recasts = [[0; 27]; 6];
            self.support_recasts = [0; 6];
            return Ok(());
        }
        let revision = u32::from_le_bytes(b[4..8].try_into().unwrap());
        let legacy = revision == 1
            && b[8..16] == crate::companion_magic::legacy_identity().to_le_bytes()
            && b[340..].iter().all(|v| *v == 0);
        let current = revision == 2
            && (b[8..16] == crate::companion_magic::identity().to_le_bytes()
                || b[8..16] == crate::companion_magic::previous_identity().to_le_bytes());
        if &b[..4] != b"NPC1" || !(legacy || current) {
            return Err("Unknown companion toolkit revision".into());
        }
        self.tiered = true;
        for (i, t) in self.spell_recasts.iter_mut().flatten().enumerate() {
            *t = u16::from_le_bytes(b[16 + i * 2..18 + i * 2].try_into().unwrap());
        }
        if current {
            for (i, t) in self.support_recasts.iter_mut().enumerate() {
                *t = u16::from_le_bytes(b[340 + i * 2..342 + i * 2].try_into().unwrap());
            }
        }
        Ok(())
    }
    pub fn shared_spells(self) -> bool {
        self.shared_spells
    }
    pub fn adopt_shared_spells(&mut self) -> Result<bool, String> {
        if !self.used || self.shared_spells {
            return Ok(false);
        }
        if self.actors.iter().any(|a| a.cast != NONE) {
            return Err("Finish or interrupt companion casts before upgrading shared magic".into());
        }
        self.shared_spells = true;
        Ok(true)
    }
    pub fn recovery_used(self) -> bool {
        self.weakness.iter().any(|t| *t > 0)
    }
    pub fn weakness_ticks(self, m: Member) -> u16 {
        self.weakness[index(m)]
    }
    pub fn member_caps(self, m: Member) -> crate::resources::Caps {
        let base = match self.seats[index(m)] {
            Seat {
                job: Some(job),
                sub,
                ..
            } => crate::resources::caps_for(job, self.level, sub),
            _ => caps(m, self.level),
        };
        crate::party_magic::weak_caps(base, self.weakness_ticks(m))
    }
    /// re823: the job a seat fights and casts as (its alter ego's, else the
    /// engine companion's).
    pub fn seat_job(self, m: Member) -> Job {
        self.seats[index(m)].job.unwrap_or_else(|| job(m))
    }
    pub fn seat(self, m: Member) -> Seat {
        self.seats[index(m)]
    }
    /// re875: a character companion seat's equipment profile.
    pub fn seat_gear(self, m: Member) -> Option<SeatGear> {
        self.seat_gear[index(m)]
    }
    /// re875: set (or clear) a bound character companion seat's equipment
    /// profile; ignored for a seat that is not a character companion.
    pub fn set_seat_gear(&mut self, m: Member, gear: Option<SeatGear>) {
        let i = index(m);
        self.seat_gear[i] = gear.filter(|_| self.seats[i].bound() && self.seats[i].trust.is_none());
    }
    /// re875: the melee profile (damage, cycle, hands) a seat fights with:
    /// a character companion's own equipment, else the engine companion's.
    fn seat_loadout(self, m: Member) -> (u16, u16, u16) {
        self.seat_gear[index(m)].map_or_else(
            || loadout(m, self.level),
            |g| (g.damage, g.cycle, g.hands.max(1)),
        )
    }
    pub fn seats(self) -> [Seat; 6] {
        self.seats
    }
    /// re823: bind the alter egos of TRU1 (`trust::battle_seats`). HP and
    /// MP stay within the new caps.
    pub fn bind_seats(&mut self, seats: [Seat; 6]) {
        for (i, s) in seats.iter().enumerate() {
            if !s.bound() || s.trust != self.seats[i].trust {
                self.trust_fx.clear(i);
            }
            // re875: a character companion's gear leaves with it.
            if !s.bound() || s.trust.is_some() || s.job != self.seats[i].job {
                self.seat_gear[i] = None;
            }
        }
        self.seats = seats;
        if !self.used {
            return;
        }
        for m in Member::ALL {
            let cap = self.member_caps(m);
            let a = &mut self.actors[index(m)];
            a.hp = a.hp.min(cap.hp);
            a.mp = a.mp.min(cap.mp);
        }
    }
    /// re823: whether a seat may cast `spell` now for a gambit: a spell the
    /// companion tick resolves, `known` to the alter ego, idle, paid MP and
    /// its recast over.
    pub fn gambit_castable(self, m: Member, spell: u16, known: bool) -> bool {
        let Ok(s) = Spell::decode(spell) else {
            return false;
        };
        if !known || companion_slot(s).is_none() || !self.tiered || !self.shared_spells {
            return false;
        }
        // A spell of a companion pack the character has not adopted stays
        // out of reach, as for the authored companions.
        let adopted = if crate::additional_magic::EVERY.contains(&s) {
            self.additional
        } else if crate::additional_magic::STATUS_RECOVERY.contains(&s) {
            self.status_recovery
        } else if s == Spell::Cursna {
            self.cursna_enabled
        } else if STATUS_CLEANSE_SPELLS.contains(&s) {
            self.status_cleanse
        } else if AI_SPELLS.contains(&s) {
            self.ai_recasts_enabled
        } else {
            s != Spell::Stoneskin
        };
        if !adopted {
            return false;
        }
        // The support spells companions maintain (as the authored upkeep):
        // never Blink, Aquaveil or an enspell, which only the player holds.
        if s.support()
            && !matches!(
                crate::support_magic::definition(s).effect,
                crate::spellbook::Effect::Defense
                    | crate::spellbook::Effect::MagicDefense
                    | crate::spellbook::Effect::Regeneration
                    | crate::spellbook::Effect::Refresh
                    | crate::spellbook::Effect::AttackSpeed
            )
        {
            return false;
        }
        let a = self.actors[index(m)];
        a.cast == NONE && a.mp >= companion_spell(true, s).mp && self.spell_recast(m, s) == 0
    }
    /// re823: the bound seats' own HP and MP (TRU1 keeps them; the legacy
    /// records keep the `persistable` view).
    pub fn seat_resources(self) -> crate::trust::Resources {
        std::array::from_fn(|i| {
            if self.seats[i].bound() {
                (self.actors[i].hp, self.actors[i].mp)
            } else {
                (0, 0)
            }
        })
    }
    /// re823: restore the bound seats' HP and MP from TRU1 (after
    /// [`Self::bind_seats`]), within their caps. `true` when a value stood
    /// above today's maximum and came down to it ([`Self::lower_to_caps`]).
    pub fn restore_seat_resources(&mut self, r: crate::trust::Resources) -> Result<bool, String> {
        let mut lowered = false;
        for m in Member::ALL {
            let i = index(m);
            if !self.seats[i].bound() {
                continue;
            }
            let cap = self.member_caps(m);
            let (hp, mp) = r[i];
            if hp.max(mp) > crate::resources::MAX_RESOURCE || (hp == 0) != (self.actors[i].hp == 0)
            {
                return Err("Alter-ego resources exceed their caps".into());
            }
            lowered |= hp > cap.hp || mp > cap.mp;
            self.actors[i].hp = hp.min(cap.hp);
            self.actors[i].mp = mp.min(cap.mp);
        }
        Ok(lowered)
    }
    /// Every seat's HP and MP.
    pub fn resources(&self) -> crate::trust::Resources {
        self.actors.map(|a| (a.hp, a.mp))
    }
    /// Every seat's HP and MP as the bytes of a record ([`Self::encode`])
    /// hold them, whatever today's maximums are.
    pub fn recorded_resources(b: &[u8; RECORD_SIZE]) -> crate::trust::Resources {
        let n = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
        std::array::from_fn(|i| (n(32 + i * 52), n(34 + i * 52)))
    }
    /// A record keeps HP and MP that were within the maximums of the build
    /// that wrote it. A maximum may be another one today (a trait's or a
    /// job's numbers were corrected), and that is no reason to refuse the
    /// file: what stands above it comes down to it.
    fn lower_to_caps(&mut self) {
        for m in Member::ALL {
            let cap = self.member_caps(m);
            let a = &mut self.actors[index(m)];
            if a.hp.max(a.mp) <= crate::resources::MAX_RESOURCE {
                a.hp = a.hp.min(cap.hp);
                a.mp = a.mp.min(cap.mp);
            }
        }
    }
    /// re823: this tick's gambit choices (consumed by the next tick).
    pub fn set_plans(&mut self, plans: [Option<crate::gambit::Choice>; 6]) {
        self.plans = plans;
    }
    /// re824: the alter egos' enemy spell reach for the next tick.
    pub fn set_spell_reach(&mut self, reach: [bool; 6]) {
        self.spell_reach = reach;
    }
    /// re823: an alter ego joins a seat with full HP and MP and no pending
    /// action or cooldown of the seat's previous occupant.
    pub fn seat_joined(&mut self, m: Member) {
        let i = index(m);
        self.weakness[i] = 0;
        self.trust_fx.clear(i);
        if !self.used {
            return;
        }
        let cap = self.member_caps(m);
        let a = &mut self.actors[i];
        a.hp = cap.hp;
        a.mp = cap.mp;
        a.tp = 0;
        a.threat = 0;
        a.swing = NONE;
        a.cast = NONE;
        a.spell = 0;
        a.heal_target = 0;
    }
    /// re823: a battle adopted for alter egos only (no authored roster): the
    /// unused battle the character holds (every magic pack and context it
    /// adopted kept, as the roster's adoption keeps them), now in use at the
    /// character's level.
    pub fn adopt_for_alter_egos(c: Career, previous: Self, shared: bool) -> Result<Self, String> {
        if previous.used {
            return Err("The companion battle is already in use".into());
        }
        let level = c
            .progress(
                c.main().ok_or("Select a starting job")?,
                crate::job_content::rules_for(c)?,
            )?
            .level;
        let mut s = Self {
            used: true,
            level,
            ..previous
        };
        for m in Member::ALL {
            let cap = caps(m, level);
            s.actors[index(m)] = Actor {
                hp: cap.hp,
                mp: cap.mp,
                ..Actor::default()
            };
        }
        // The roster's adoption: shared magic with the player's party magic.
        if shared {
            s.adopt_shared_spells()?;
        }
        Ok(s)
    }
    /// re823: the unused battle a released last alter ego leaves behind (the
    /// character-wide contexts kept).
    pub fn released_alter_egos(self) -> Self {
        Self {
            // The character's own adoptions (an unused battle keeps these).
            tiered: self.tiered,
            additional: self.additional,
            damage_recovery: self.damage_recovery,
            status_recovery: self.status_recovery,
            absorption: self.absorption,
            enhancing: self.enhancing,
            attributes: self.attributes,
            race_attributes: self.race_attributes,
            physical: self.physical,
            traits: self.traits,
            traits_extra: self.traits_extra,
            combat_curse: {
                let mut c = crate::combat_curse::Context::default();
                c.restore_actor(0, self.combat_curse.remaining(0)).ok();
                c
            },
            ..Self::default()
        }
    }
    /// re823: the state a save keeps: an alter ego's pending cast is let go
    /// and its HP/MP held within both its own and its seat's base caps, so
    /// the legacy records (validated before TRU1 is read) stay valid.
    pub fn persistable(mut self) -> Self {
        self.plans = [None; 6];
        self.spell_reach = [false; 6];
        for m in Member::ALL {
            let i = index(m);
            if !self.seats[i].bound() {
                continue;
            }
            let own = self.member_caps(m);
            let seat = crate::party_magic::weak_caps(caps(m, self.level), self.weakness[i]);
            let a = &mut self.actors[i];
            a.hp = a.hp.min(own.hp).min(seat.hp);
            a.mp = a.mp.min(own.mp).min(seat.mp);
            if a.hp == 0 {
                a.swing = NONE;
            }
            if a.cast != NONE {
                a.cast = NONE;
                a.spell = 0;
                a.heal_target = 0;
            }
        }
        self
    }
    pub fn tick_recovery(&mut self) {
        for t in &mut self.weakness {
            *t = t.saturating_sub(1);
        }
    }
    pub fn heal_member(&mut self, p: Party, m: Member, amount: u16) -> u16 {
        if !self.used || !p.is_active(m) || self.actor(m).hp == 0 {
            return 0;
        }
        let cap = self.member_caps(m).hp;
        let amount = if self.combat_curse.remaining(m as u8) > 0 {
            crate::job_traits::reduce(amount, crate::combat_curse::HEALING_REDUCTION_PERCENT)
        } else {
            amount
        };
        let a = &mut self.actors[index(m)];
        let n = cap.saturating_sub(a.hp).min(amount);
        a.hp += n;
        n
    }
    /// Restores up to `amount` HP to a living member; what it gained.
    pub fn restore_member(&mut self, p: Party, m: Member, amount: u16) -> u16 {
        if !self.used || !p.is_active(m) || self.actor(m).hp == 0 {
            return 0;
        }
        let cap = self.member_caps(m).hp;
        let a = &mut self.actors[index(m)];
        let n = cap.saturating_sub(a.hp).min(amount);
        a.hp += n;
        n
    }
    pub fn refresh_member(&mut self, p: Party, m: Member, amount: u16) -> u16 {
        if !self.used || !p.is_active(m) || self.actor(m).hp == 0 {
            return 0;
        }
        let cap = self.member_caps(m).mp;
        let a = &mut self.actors[index(m)];
        let n = cap.saturating_sub(a.mp).min(amount);
        a.mp += n;
        n
    }
    pub fn tractor(&mut self, m: Member, position: glam::Vec3) -> bool {
        if !self.actor(m).placed || self.actor(m).hp != 0 || !position.is_finite() {
            return false;
        }
        self.actors[index(m)].position = position;
        true
    }
    pub fn raise_complete(&mut self, p: Party, m: Member, tier: u8) -> bool {
        if !(1..=3).contains(&tier) || !self.raise_member_tier(p, m, tier > 1) {
            return false;
        }
        self.weakness[index(m)] = match tier {
            1 => 18000,
            2 => 12000,
            _ => 9000,
        };
        true
    }
    pub fn raise_member(&mut self, p: Party, m: Member) -> bool {
        self.raise_member_tier(p, m, false)
    }
    pub fn raise_member_tier(&mut self, p: Party, m: Member, improved: bool) -> bool {
        if !self.used || !p.is_active(m) || self.actor(m).hp != 0 || !self.actor(m).placed {
            return false;
        }
        self.weakness[index(m)] = crate::party_magic::WEAKNESS_TICKS;
        let caps = self.member_caps(m);
        let a = &mut self.actors[index(m)];
        a.hp = if improved { caps.hp } else { 1 };
        a.mp = if improved { caps.mp } else { 0 };
        a.tp = 0;
        a.threat = 0;
        a.swing = NONE;
        a.cast = NONE;
        a.spell = 0;
        a.heal_target = 0;
        true
    }
    pub fn encode_prefix(mut self) -> [u8; RECORD_SIZE] {
        self.absorption = Default::default();
        self.enhancing = Default::default();
        self.attributes = Default::default();
        self.race_attributes = Default::default();
        self.physical = Default::default();
        if self.additional {
            for a in &mut self.actors {
                a.cast = NONE;
                a.spell = 0;
                a.heal_target = 0;
            }
            self.additional = false;
            self.additional_recasts = [[0; 4]; 6];
            self.damage_recovery = false;
        }
        self.weakness = [0; 6];
        self.shared_spells = false;
        self.tiered = false;
        self.status_recovery = false;
        self.status_recasts = [[0; 2]; 6];
        self.cursna_enabled = false;
        self.cursna_recasts = [0; 6];
        self.status_cleanse = false;
        self.status_cleanse_recasts = [[0; 3]; 6];
        self.combat_curse = Default::default();
        self.spell_recasts = [[0; 27]; 6];
        self.support_recasts = [0; 6];
        self.encode()
    }
    pub fn encode_recovery(self) -> [u8; crate::party_magic::RECOVERY_SIZE] {
        let mut b = [0; crate::party_magic::RECOVERY_SIZE];
        if !self.recovery_used() && !self.shared_spells {
            return b;
        }
        b[..4].copy_from_slice(b"WKN1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&crate::party_magic::identity().to_le_bytes());
        for (i, t) in self.weakness.iter().enumerate() {
            b[16 + i * 2..18 + i * 2].copy_from_slice(&t.to_le_bytes());
        }
        b[28] = u8::from(self.shared_spells);
        b
    }
    pub fn restore_recovery(&mut self, b: &[u8]) -> Result<(), String> {
        if b.len() != crate::party_magic::RECOVERY_SIZE {
            return Err("Invalid recovery extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            self.weakness = [0; 6];
            self.shared_spells = false;
            return Ok(());
        }
        if !self.used
            || &b[..4] != b"WKN1"
            || b[4..8] != 1u32.to_le_bytes()
            || (b[8..16] != crate::party_magic::identity().to_le_bytes()
                && b[8..16] != crate::party_magic::legacy_identity().to_le_bytes())
            || b[28] > 1
            || b[29..].iter().any(|v| *v != 0)
        {
            return Err("Unknown recovery revision".into());
        }
        let mut next = *self;
        next.shared_spells = b[28] != 0;
        next.weakness = std::array::from_fn(|i| {
            u16::from_le_bytes(b[16 + i * 2..18 + i * 2].try_into().unwrap())
        });
        let mut canonical = next.encode_recovery();
        canonical[8..16].copy_from_slice(&b[8..16]);
        if next
            .weakness
            .iter()
            .any(|t| *t > crate::party_magic::WEAKNESS_TICKS)
            || canonical != b
        {
            return Err("Invalid recovery duration/canonical state".into());
        }
        *self = next;
        Ok(())
    }

    pub fn used(self) -> bool {
        self.used
    }
    pub fn level(self) -> u8 {
        self.level
    }
    pub fn order(self) -> Order {
        self.order
    }
    pub fn drain_mp(&mut self, m: Member, amount: u16) -> u16 {
        let actor = &mut self.actors[m as usize - 1];
        if !actor.placed || actor.hp == 0 {
            return 0;
        }
        let actual = amount.min(actor.mp);
        actor.mp -= actual;
        actual
    }
    pub fn actor(self, m: Member) -> Actor {
        self.actors[index(m)]
    }
    /// Scene to which placed companion bodies currently belong.
    pub fn placement_scene(self) -> u64 {
        self.scene
    }
    /// Analytical auxiliary acceptance setup only; preserves all sidecars.
    #[cfg(test)]
    pub(crate) fn auxiliary_test_actor(&mut self, m: Member) -> &mut Actor {
        &mut self.actors[index(m)]
    }
    #[cfg(test)]
    pub(crate) fn auxiliary_test_weakness(&mut self, m: Member, ticks: u16) {
        self.weakness[index(m)] = ticks;
    }
    #[cfg(test)]
    pub(crate) fn auxiliary_test_scene(&mut self, scene: u64) {
        self.scene = scene;
    }
    /// Deposit a bounded real TP transfer. Geometry and roster eligibility are
    /// checked by the action; unavailable or defeated actors accept nothing.
    pub(crate) fn grant_tp(&mut self, member: Member, requested: u16) -> u16 {
        if !self.used {
            return 0;
        }
        let actor = &mut self.actors[index(member)];
        if actor.hp == 0 || !actor.placed {
            return 0;
        }
        let accepted = requested.min(3000u16.saturating_sub(actor.tp));
        actor.tp += accepted;
        accepted
    }
    /// Remove only the real bounded amount requested by an authoritative TP
    /// consumer. Wyvern Subtle Blow requests part of this impact's gain only.
    pub(crate) fn withdraw_tp(&mut self, member: Member, requested: u16) -> u16 {
        if !self.used {
            return 0;
        }
        let actor = &mut self.actors[index(member)];
        let actual = requested.min(actor.tp);
        actor.tp -= actual;
        actual
    }

    pub(crate) fn status_pulse(&mut self, m: Member, heal: u16, damage: u16) -> u16 {
        let cap = self.member_caps(m).hp;
        let damage = self.absorption.absorb(m as u8, damage);
        let a = &mut self.actors[index(m)];
        if a.hp == 0 {
            return 0;
        }
        let total = u32::from(a.hp) + u32::from(heal);
        a.hp = total.saturating_sub(u32::from(damage)).min(u32::from(cap)) as u16;
        let amount = u32::from(damage).min(total) as u16;
        if a.hp == 0 {
            self.sleep_member(m);
        }
        amount
    }
    pub fn adopt(c: Career) -> Result<Self, String> {
        if !crate::campaign::nation_play(c.campaign())
            || !c.party().is_recruited(Member::SanDoriaHealer)
        {
            return Err(
                "Complete the introductory field objective before recruiting a party".into(),
            );
        }
        let level = c
            .progress(
                c.main().ok_or("Select a starting job")?,
                crate::job_content::rules_for(c)?,
            )?
            .level;
        let mut s = Self {
            used: true,
            level,
            ..Self::default()
        };
        for m in Member::ALL {
            let cap = caps(m, level);
            s.actors[index(m)] = Actor {
                hp: cap.hp,
                mp: cap.mp,
                ..Actor::default()
            };
        }
        // Carry earned healer exhaustion; adoption cannot refill its mana or recast.
        s.actors[index(Member::SanDoriaHealer)].mp = c.healer_companion_mp();
        s.actors[index(Member::SanDoriaHealer)].cure_recast = c.healer_companion_cure_recast();
        Ok(s)
    }
    pub fn set_order(&mut self, o: Order) -> bool {
        if !self.used || self.order == o {
            return false;
        }
        self.order = o;
        if o != Order::Assist {
            self.cancel_actions();
        }
        true
    }
    pub fn cancel_actions(&mut self) {
        for m in Member::ALL {
            self.interrupt_spell(m);
            self.actors[index(m)].swing = NONE;
        }
    }
    /// The MP the spell `m` is casting has set aside: it is spent when the
    /// spell completes and given back when it is interrupted
    /// (`crate::mp_refund`).
    fn set_aside(&self, m: Member) -> u16 {
        let a = self.actors[index(m)];
        match Spell::decode(a.spell) {
            Ok(spell) if a.cast != NONE => companion_spell(self.shared_spells, spell).mp,
            _ => 0,
        }
    }
    /// A companion's MP as it is shown, with what its cast has set aside.
    pub fn member_mana(&self, m: Member) -> u16 {
        let mp = self.actors[index(m)].mp;
        mp.saturating_add(self.set_aside(m))
            .min(self.member_caps(m).mp.max(mp))
    }
    pub(crate) fn interrupt_spell(&mut self, m: Member) {
        let mp = if self.actors[index(m)].hp > 0 {
            self.member_mana(m)
        } else {
            self.actors[index(m)].mp
        };
        let a = &mut self.actors[index(m)];
        a.mp = mp;
        a.cast = NONE;
        a.spell = 0;
        a.heal_target = 0;
    }
    pub(crate) fn sleep_member(&mut self, m: Member) {
        self.trust_fx.interrupt(index(m));
        self.trust_fx.interrupt_song(index(m));
        self.interrupt_spell(m);
        let a = &mut self.actors[index(m)];
        a.swing = NONE;
        a.moving = false;
    }
    pub fn reset_encounter(&mut self, target: u32) {
        if !self.used {
            return;
        }
        if self.target != target {
            self.target = target;
            self.player_threat = 0;
            for a in &mut self.actors {
                a.threat = 0;
            }
            for m in Member::ALL {
                let a = &mut self.actors[index(m)];
                a.swing = NONE;
                if !Spell::decode(a.spell).is_ok_and(|s| s.friendly()) {
                    self.interrupt_spell(m);
                }
            }
        }
    }
    pub fn player_hit(&mut self, n: u16) {
        if self.used {
            self.player_threat = self.player_threat.saturating_add(n);
        }
    }
    pub fn defender(self, p: Party) -> Option<Member> {
        if !self.used {
            return None;
        }
        p.members()
            .filter(|m| {
                self.actor(*m).hp > 0
                    && self.actor(*m).placed
                    && self.actor(*m).threat > self.player_threat
            })
            .max_by_key(|m| self.actor(*m).threat)
    }
    pub fn melee_delay(self, m: Member, effects: crate::support_magic::Effects) -> u16 {
        let (_, cycle, hands) = self.seat_loadout(m);
        crate::equipment_mods::hasted_cycle_value(cycle, effects.haste_percent(m as u8)) / hands
    }
    pub fn hurt_physical(&mut self, m: Member, n: u16, modern: bool) -> Event {
        // re824: Despoil's Attack Down, then the alter ego's Third Eye,
        // Sentinel and Retaliation (`crate::trust_combat`).
        let n = self.trust_fx.enemy_attack(self.target, n);
        let i = index(m);
        // re875: a character companion's armor (its own save's gear, at
        // the party level) when the physical model, which counts it in the
        // companion's DEF, is not adopted.
        let n = match self.seat_gear[i] {
            Some(g) if !self.physical.enabled() && n > 0 => {
                crate::loadout::physical_damage(n, g.defense)
            }
            _ => n,
        };
        let n = if self.seats[i].bound() && self.actor(m).hp > 0 {
            let taken = self.trust_fx.physical(i, n);
            if taken.anticipated {
                return Event::Anticipated(m);
            }
            taken.damage
        } else {
            n
        };
        let before = self.actor(m).tp;
        let event = self.hurt(m, n);
        let damaged = matches!(event, Event::Hurt(_, amount) if amount > 0);
        if modern && damaged && self.actor(m).hp == 0 {
            self.actors[index(m)].tp = 0;
        } else if modern && damaged {
            self.actors[index(m)].tp = before
                .saturating_add(crate::melee_skills::tp_for_delay(240) / 3)
                .min(3000);
        }
        event
    }
    pub fn hurt(&mut self, m: Member, n: u16) -> Event {
        let steady = self.seats[index(m)].trust.is_some();
        let n = if self.actor(m).hp > 0 {
            self.absorption.absorb(m as u8, n)
        } else {
            0
        };
        if n > 0 {
            // re824: damage interrupts a character companion's enfeeble; a
            // Trust's casts and songs go on (LandSandBoat's TryInterruptSpell).
            if !steady {
                self.trust_fx.interrupt(index(m));
                self.trust_fx.interrupt_song(index(m));
            }
        }
        let a = &mut self.actors[index(m)];
        let before = a.hp;
        a.hp = a.hp.saturating_sub(n);
        if n > 0 && !steady {
            a.cast = NONE;
            a.spell = 0;
            a.heal_target = 0;
        }
        if a.hp == 0 {
            self.absorption.clear(m as u8);
            a.swing = NONE;
            a.cast = NONE;
            a.spell = 0;
            a.heal_target = 0;
            a.threat = 0;
            if steady {
                self.trust_fx.interrupt(index(m));
                self.trust_fx.interrupt_song(index(m));
            }
        }
        Event::Hurt(m, before - a.hp)
    }
    pub fn reconcile_level(&mut self, c: Career) {
        if !self.used {
            return;
        }
        let level = c
            .progress(c.main().unwrap(), crate::job_content::rules_for(c).unwrap())
            .unwrap()
            .level;
        if level != self.level {
            self.level = level;
            for m in Member::ALL {
                let cap = self.member_caps(m);
                let a = &mut self.actors[index(m)];
                a.hp = a.hp.min(cap.hp);
                a.mp = a.mp.min(cap.mp);
                if a.cast != NONE
                    && Spell::decode(a.spell).is_ok_and(|spell| {
                        !companion_spell(self.shared_spells, spell).eligible(job(m), level)
                    })
                {
                    a.cast = NONE;
                    a.spell = 0;
                    a.heal_target = 0;
                }
            }
        }
    }
    pub fn need_rest(self, p: Party) -> bool {
        self.used
            && p.members().any(|m| {
                let a = self.actor(m);
                let cap = self.member_caps(m);
                a.hp < cap.hp || a.mp < cap.mp
            })
    }
    pub fn recover(&mut self, p: Party) {
        self.recover_without(p, [false; 6], None);
    }
    /// The living alter egos of `p` that are not `blocked` recover with a
    /// pulse of the player's rest. ENGINE-AUTHORED: during a fight a little;
    /// out of one (`rest`: what the pulse gives the player) HP and MP, all of
    /// them, no less than the player and at least a thirtieth of their own
    /// maximum. That is LandSandBoat's settled pace for an alter ego out of
    /// combat (a twentieth every three seconds) at the engine's pulse of two.
    pub(crate) fn recover_without(&mut self, p: Party, blocked: [bool; 6], rest: Option<u16>) {
        if !self.used {
            return;
        }
        for m in p.members() {
            let cap = self.member_caps(m);
            let a = &mut self.actors[index(m)];
            if a.hp > 0 && !blocked[index(m)] {
                let (hp, mp) = rest.map_or((10, 1), |pulse| {
                    let share = |cap: u16| cap.div_ceil(30).max(pulse);
                    (share(cap.hp), share(cap.mp))
                });
                a.hp = a.hp.saturating_add(hp).min(cap.hp);
                a.mp = a.mp.saturating_add(mp).min(cap.mp);
            }
        }
    }
    pub fn revive_member_at_home(&mut self, m: Member) {
        self.weakness[index(m)] = 0;
        if self.used && self.actor(m).hp == 0 {
            let cap = self.member_caps(m);
            let a = &mut self.actors[index(m)];
            a.hp = cap.hp;
            a.mp = cap.mp;
        }
    }
    pub fn revive_at_home(&mut self, p: Party) {
        self.weakness = [0; 6];
        if !self.used {
            return;
        }
        for m in p.members() {
            let cap = self.member_caps(m);
            let a = &mut self.actors[index(m)];
            a.hp = cap.hp;
            a.mp = cap.mp;
        }
        self.reset_encounter(0);
    }
    /// Authored cleanse priority over the modeled ailments: the four friendly
    /// afflictions first, then Petrify, Virus and the actor-scoped combat Curse.
    fn cleanse_ailment(
        self,
        afflictions: Option<&crate::friendly_afflictions::Field>,
        slot: u8,
    ) -> Option<crate::additional_magic::SacrificeAilment> {
        let friendly = afflictions.and_then(|f| {
            [
                crate::friendly_afflictions::Effect::Silence,
                crate::friendly_afflictions::Effect::Paralyze,
                crate::friendly_afflictions::Effect::Poison,
                crate::friendly_afflictions::Effect::Blind,
            ]
            .into_iter()
            .find(|effect| f.remaining(slot, *effect) > 0)
            .map(crate::additional_magic::SacrificeAilment::Friendly)
        });
        friendly
            .or_else(|| {
                (self.traits_extra.petrify(slot) > 0)
                    .then_some(crate::additional_magic::SacrificeAilment::Petrify)
            })
            .or_else(|| {
                (self.traits.virus(slot) > 0)
                    .then_some(crate::additional_magic::SacrificeAilment::Virus)
            })
            .or_else(|| {
                (self.combat_curse.remaining(slot) > 0)
                    .then_some(crate::additional_magic::SacrificeAilment::Curse)
            })
    }
    /// A placed, living, revivable slot:0 is the player,1-6 are party members.
    fn cleanse_living(self, target: u8, player_hp: u16) -> bool {
        if target == 0 {
            return player_hp > 0;
        }
        Member::decode(target).is_ok_and(|member| {
            let a = self.actor(member);
            a.hp > 0 && a.placed
        })
    }
    /// Remove one modeled ailment from a slot in the authored cleanse order.
    fn erase_member_ailment(
        &mut self,
        field: Option<&mut crate::friendly_afflictions::Field>,
        slot: u8,
    ) -> bool {
        let Some(ailment) = self.cleanse_ailment(field.as_deref(), slot) else {
            return false;
        };
        match ailment {
            crate::additional_magic::SacrificeAilment::Friendly(effect) => {
                field.is_some_and(|field| field.remove(slot, effect))
            }
            crate::additional_magic::SacrificeAilment::Petrify => {
                let active = self.traits_extra.petrified(slot);
                self.traits_extra.clear_petrify(slot);
                active
            }
            crate::additional_magic::SacrificeAilment::Virus => {
                let active = self.traits.virus(slot) > 0;
                self.traits.clear_virus(slot);
                active
            }
            crate::additional_magic::SacrificeAilment::Curse => {
                let active = self.combat_curse.remaining(slot) > 0;
                self.combat_curse.clear(slot);
                active
            }
        }
    }
    /// Move one modeled friendly ailment from a party slot onto the caster. The
    /// field retains the longer duration and stronger recipient potency.
    fn sacrifice_to_caster(
        &mut self,
        field: Option<&mut crate::friendly_afflictions::Field>,
        from: u8,
        caster: u8,
    ) -> bool {
        let Some(crate::additional_magic::SacrificeAilment::Friendly(effect)) =
            self.cleanse_ailment(field.as_deref(), from)
        else {
            return false;
        };
        field.is_some_and(|field| field.transfer(from, caster, effect))
    }
    fn recovery_targets(
        self,
        p: Party,
        primary: u8,
        player_hp: u16,
        area_reach: &[[bool; 7]; 7],
    ) -> Vec<u8> {
        std::iter::once(0)
            .chain(p.members().map(|m| m as u8))
            .filter(|target| {
                area_reach[usize::from(primary)][usize::from(*target)]
                    && if *target == 0 {
                        player_hp > 0
                    } else {
                        let a = self.actor(Member::decode(*target).expect("active member"));
                        a.hp > 0 && a.placed
                    }
            })
            .collect()
    }
    /// Shared target is an initial offline enmity approximation, not per-enemy hate.
    pub fn tick(
        &mut self,
        p: Party,
        round: Option<&mut crate::practice::Round>,
        reachable: [bool; 6],
        heal_reach: [[bool; 7]; 6],
        player_hp: &mut u16,
        player_cap: u16,
    ) -> Vec<Event> {
        self.tick_with_sleep(
            p,
            round,
            (reachable, heal_reach, [false; 7]),
            player_hp,
            player_cap,
        )
    }
    pub(crate) fn tick_with_sleep(
        &mut self,
        p: Party,
        round: Option<&mut crate::practice::Round>,
        context: ([bool; 6], [[bool; 7]; 6], [bool; 7]),
        player_hp: &mut u16,
        player_cap: u16,
    ) -> Vec<Event> {
        self.tick_with_melee(p, round, context, player_hp, player_cap, None)
    }
    pub(crate) fn tick_with_melee(
        &mut self,
        p: Party,
        round: Option<&mut crate::practice::Round>,
        context: ([bool; 6], [[bool; 7]; 6], [bool; 7]),
        player_hp: &mut u16,
        player_cap: u16,
        melee: Option<MeleeRules>,
    ) -> Vec<Event> {
        self.tick_with_afflictions(p, round, context, player_hp, player_cap, melee, None)
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_with_afflictions(
        &mut self,
        p: Party,
        round: Option<&mut crate::practice::Round>,
        context: ([bool; 6], [[bool; 7]; 6], [bool; 7]),
        player_hp: &mut u16,
        player_cap: u16,
        melee: Option<MeleeRules>,
        afflictions: Option<(
            &mut crate::friendly_afflictions::Field,
            &mut crate::melee_skills::State,
        )>,
    ) -> Vec<Event> {
        self.tick_with_healing(
            p,
            round,
            context,
            player_hp,
            player_cap,
            melee,
            afflictions,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_with_healing(
        &mut self,
        p: Party,
        round: Option<&mut crate::practice::Round>,
        context: ([bool; 6], [[bool; 7]; 6], [bool; 7]),
        player_hp: &mut u16,
        player_cap: u16,
        melee: Option<MeleeRules>,
        afflictions: Option<(
            &mut crate::friendly_afflictions::Field,
            &mut crate::melee_skills::State,
        )>,
        healing_rules: Option<HealingRules<'_>>,
    ) -> Vec<Event> {
        self.tick_with_healing_blocked(
            p,
            round,
            context,
            ActionRules {
                blocked: [false; 6],
                legacy_payload: false,
                fallback_cycle_percent: [100; 6],
            },
            player_hp,
            player_cap,
            melee,
            afflictions,
            healing_rules,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_with_healing_blocked(
        &mut self,
        p: Party,
        round: Option<&mut crate::practice::Round>,
        context: ([bool; 6], [[bool; 7]; 6], [bool; 7]),
        action_rules: ActionRules,
        player_hp: &mut u16,
        player_cap: u16,
        melee: Option<MeleeRules>,
        afflictions: Option<(
            &mut crate::friendly_afflictions::Field,
            &mut crate::melee_skills::State,
        )>,
        healing_rules: Option<HealingRules<'_>>,
    ) -> Vec<Event> {
        self.tick_with_healing_tempo(
            p,
            round,
            context,
            action_rules,
            player_hp,
            player_cap,
            melee,
            afflictions,
            healing_rules,
            None,
        )
        .expect("legacy companion tick cannot fail tempo validation")
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_with_healing_tempo(
        &mut self,
        p: Party,
        mut round: Option<&mut crate::practice::Round>,
        context: ([bool; 6], [[bool; 7]; 6], [bool; 7]),
        action_rules: ActionRules,
        player_hp: &mut u16,
        player_cap: u16,
        melee: Option<MeleeRules>,
        mut afflictions: Option<(
            &mut crate::friendly_afflictions::Field,
            &mut crate::melee_skills::State,
        )>,
        mut healing_rules: Option<HealingRules<'_>>,
        mut tempo: Option<TempoRules<'_>>,
    ) -> Result<Vec<Event>, String> {
        use crate::friendly_afflictions::{Action, Attempt, CHANCE_PERCENT};
        let (reachable, heal_reach, asleep) = context;
        // re823: this tick's gambit choices, consumed here.
        let plans = std::mem::take(&mut self.plans);
        let spell_reach = std::mem::take(&mut self.spell_reach);
        if let Some(rules) = tempo.as_ref() {
            rules.receipts.validate()?;
            if !rules.receipts.adopted()
                || rules.capture.iter().any(|c| c.native > 43 || c.march > 43)
                || rules.ward_haste.iter().any(|haste| *haste > 43)
            {
                return Err(
                    "Companion tempo requires adopted receipts and bounded captures".into(),
                );
            }
        }
        if !self.used {
            return Ok(vec![]);
        }
        let shared_spells = self.shared_spells;
        self.enhancing.tick();
        for timer in &mut self.support_recasts {
            *timer = timer.saturating_sub(1);
        }
        for t in self.additional_recasts.iter_mut().flatten() {
            *t = t.saturating_sub(1);
        }
        for t in self.status_recasts.iter_mut().flatten() {
            *t = t.saturating_sub(1);
        }
        for t in &mut self.cursna_recasts {
            *t = t.saturating_sub(1);
        }
        for t in self.status_cleanse_recasts.iter_mut().flatten() {
            *t = t.saturating_sub(1);
        }
        for t in self.spell_recasts.iter_mut().flatten() {
            *t = t.saturating_sub(1);
        }
        for t in self.ai_recasts.iter_mut().flatten() {
            *t = t.saturating_sub(1);
        }
        let mut events = Vec::new();
        for a in &mut self.actors {
            a.melee_recast = a.melee_recast.saturating_sub(1);
            a.cure_recast = a.cure_recast.saturating_sub(1);
            a.stone_recast = a.stone_recast.saturating_sub(1);
            a.provoke_recast = a.provoke_recast.saturating_sub(1);
        }
        // re824: the alter egos' effects; Meditate's regain.
        let regained = self.trust_fx.tick();
        for (i, tp) in regained.into_iter().enumerate() {
            if tp > 0 && self.actors[i].hp > 0 {
                self.actors[i].tp = self.actors[i].tp.saturating_add(tp).min(3000);
            }
        }
        if let Some(rules) = tempo.as_mut() {
            self.normalize_tempo(rules.receipts)?;
        }
        let fighting = round.as_ref().is_some_and(|r| r.active());
        // re824: the threat each seat holds before acting (Sentinel's
        // enmity bonus scales what it gains this tick).
        let threat_before: [u16; 6] = std::array::from_fn(|i| self.actors[i].threat);
        if self.order != Order::Assist || *player_hp == 0 {
            self.cancel_actions();
            if let Some(rules) = tempo.as_mut() {
                self.normalize_tempo(rules.receipts)?;
            }
            return Ok(events);
        }
        if !fighting {
            self.reset_encounter(0);
            if let Some(rules) = tempo.as_mut() {
                self.normalize_tempo(rules.receipts)?;
            }
        }
        for m in p.members() {
            let i = index(m);
            let reachable = reachable[i];
            // re823: an alter ego's job and gambit decision (crate::trust).
            let seat_job = self.seat_job(m);
            let gambit = self.seats[i].bound();
            let planned = if gambit { plans[i] } else { None };
            if asleep[usize::from(m as u8)] || action_rules.blocked[i] {
                // re830: a sleep or stun interrupts a readied move or song.
                if let Some(r) = self.trust_fx.interrupt_ready(i) {
                    events.push(Event::ReadyInterrupted(m, r.skill));
                }
                self.trust_fx.interrupt_song(i);
                self.sleep_member(m);
                if let Some(rules) = tempo.as_mut() {
                    self.normalize_tempo_member(m, rules.receipts)?;
                }
                continue;
            }
            if self.actors[i].hp == 0 || !self.actors[i].placed {
                continue;
            }
            let silenced = afflictions
                .as_ref()
                .is_some_and(|(f, _)| f.silenced(m as u8));
            if silenced {
                self.trust_fx.interrupt(i);
                self.trust_fx.interrupt_song(i);
                self.interrupt_spell(m);
                if let Some(rules) = tempo.as_mut() {
                    self.normalize_tempo_member(m, rules.receipts)?;
                }
            }
            let a = self.actors[i];
            if a.cast != NONE {
                let spell = Spell::decode(a.spell).expect("validated companion cast");
                let next = a.cast + 1;
                self.actors[i].cast = next;
                if next >= companion_spell(shared_spells, spell).casting_ticks {
                    self.actors[i].cast = NONE;
                    self.actors[i].spell = 0;
                    self.actors[i].heal_target = 0;
                    if spell == Spell::Stoneskin {
                        if let Some(h) = healing_rules.as_ref().filter(|h| h.stoneskin) {
                            // re851: an alter ego's skill is its own job's
                            // cap at the party level (retail Trusts do not
                            // learn); the seat's earned skill is the
                            // authored companion's.
                            let skill = if self.seats[i].bound() {
                                crate::stoneskin::cap(seat_job, self.level)
                            } else {
                                self.enhancing.member_skill(m, self.level)
                            };
                            let power = crate::stoneskin::potency(
                                skill,
                                if h.attributes {
                                    (i32::from(
                                        crate::attributes::companion(m, self.level)
                                            .get(crate::attributes::Attribute::Mind),
                                    ) + i32::from(
                                        h.bard_attributes[m as usize]
                                            [crate::attributes::Attribute::Mind as usize],
                                    ))
                                    .clamp(1, 999) as u16
                                } else {
                                    crate::stoneskin::mind(seat_job, self.level)
                                },
                            );
                            self.absorption
                                .adopt(h.career, true)
                                .expect("validated paid companion context");
                            if self
                                .absorption
                                .apply(m as u8, power, crate::stoneskin::DURATION)
                            {
                                if !self.seats[i].bound() {
                                    self.enhancing.train_member(m, self.level);
                                }
                                events.push(Event::Barrier(m, power));
                            }
                        }
                    } else if matches!(spell, Spell::Raise | Spell::RaiseII) {
                        let target = a.heal_target;
                        if let Ok(target) = Member::decode(target) {
                            if heal_reach[i][usize::from(target as u8)]
                                && self.actor(target).hp == 0
                                && self.actor(target).placed
                            {
                                self.raise_member_tier(p, target, spell == Spell::RaiseII);
                            }
                        }
                    } else if spell.support() {
                        // re823: Protectra and Shellra (an alter ego's) cover
                        // the whole party in reach.
                        let targets: Vec<u8> = if (125..=134).contains(&(spell as u16)) {
                            std::iter::once(0)
                                .chain(p.members().map(|t| t as u8))
                                .collect()
                        } else {
                            vec![a.heal_target]
                        };
                        for target in targets {
                            let living = if target == 0 {
                                *player_hp > 0
                            } else {
                                Member::decode(target).is_ok_and(|t| {
                                    p.is_active(t) && self.actor(t).placed && self.actor(t).hp > 0
                                })
                            };
                            if living && heal_reach[i][usize::from(target)] {
                                if let Some(h) = healing_rules.as_mut() {
                                    if h.effects.apply(target, spell) {
                                        self.actors[i].threat =
                                            self.actors[i].threat.saturating_add(1);
                                        // re851: only an authored companion
                                        // earns enhancing skill, and only
                                        // with the character's additional
                                        // magic (the progression's record).
                                        if !self.seats[i].bound() && self.additional {
                                            self.enhancing.train_member(m, self.level);
                                        }
                                        events.push(Event::Support(m, spell, target));
                                    }
                                }
                            }
                        }
                    } else if let Some(effect) = crate::additional_magic::ailment(spell) {
                        let target = a.heal_target;
                        let living = if target == 0 {
                            *player_hp > 0
                        } else {
                            Member::decode(target).is_ok_and(|t| {
                                p.is_active(t) && self.actor(t).placed && self.actor(t).hp > 0
                            })
                        };
                        if living && heal_reach[i][usize::from(target)] {
                            let area = healing_rules
                                .as_ref()
                                .filter(|h| h.abilities.veiled_cast(m as u8, spell));
                            let targets = area.map_or_else(
                                || vec![target],
                                |h| self.recovery_targets(p, target, *player_hp, &h.area_reach),
                            );
                            for target in targets {
                                if afflictions
                                    .as_mut()
                                    .is_some_and(|(f, _)| f.remove(target, effect))
                                {
                                    self.actors[i].threat = self.actors[i].threat.saturating_add(1);
                                    events.push(Event::StatusRemoved(m, spell, target));
                                }
                            }
                        }
                    } else if crate::additional_magic::STATUS_RECOVERY.contains(&spell)
                        || spell == Spell::Cursna
                    {
                        let target = a.heal_target;
                        let removed = match spell {
                            Spell::Stona if self.traits_extra.petrified(target) => {
                                self.traits_extra.clear_petrify(target);
                                true
                            }
                            Spell::Viruna if self.traits.virus(target) > 0 => {
                                self.traits.clear_virus(target);
                                true
                            }
                            Spell::Cursna if self.combat_curse.remaining(target) > 0 => {
                                self.combat_curse.clear(target);
                                true
                            }
                            _ => false,
                        };
                        if removed {
                            events.push(Event::StatusRemoved(m, spell, target));
                            self.actors[i].threat = self.actors[i].threat.saturating_add(1);
                        }
                    } else if STATUS_CLEANSE_SPELLS.contains(&spell) {
                        let target = a.heal_target;
                        match spell {
                            // Caster-centered: remove the caster's shared ailment
                            // from every reachable living slot that carries it.
                            Spell::Esuna => {
                                let carried = afflictions
                                    .as_ref()
                                    .and_then(|(field, _)| field.esuna_effect(m as u8));
                                if let Some(effect) = carried {
                                    // Slot 0 is the player and is not a roster
                                    // member, so name it explicitly.
                                    let targets: Vec<u8> = std::iter::once(0)
                                        .chain(p.members().map(|t| t as u8))
                                        .filter(|t| {
                                            self.cleanse_living(*t, *player_hp)
                                                && heal_reach[i][usize::from(*t)]
                                        })
                                        .collect();
                                    for slot in targets {
                                        if afflictions
                                            .as_mut()
                                            .is_some_and(|(field, _)| field.remove(slot, effect))
                                        {
                                            events.push(Event::StatusRemoved(m, spell, slot));
                                            self.actors[i].threat =
                                                self.actors[i].threat.saturating_add(1);
                                        }
                                    }
                                }
                            }
                            // One ailment from the selected member, authored order.
                            Spell::Erase => {
                                if self.cleanse_living(target, *player_hp)
                                    && heal_reach[i][usize::from(target)]
                                    && self.erase_member_ailment(
                                        afflictions.as_mut().map(|(field, _)| &mut **field),
                                        target,
                                    )
                                {
                                    events.push(Event::StatusRemoved(m, spell, target));
                                    self.actors[i].threat = self.actors[i].threat.saturating_add(1);
                                }
                            }
                            // Move the member's ailment onto the caster.
                            Spell::Sacrifice
                                if self.cleanse_living(target, *player_hp)
                                    && heal_reach[i][usize::from(target)] =>
                            {
                                let transferred = self.sacrifice_to_caster(
                                    afflictions.as_mut().map(|(field, _)| &mut **field),
                                    target,
                                    m as u8,
                                );
                                if transferred {
                                    events.push(Event::StatusRemoved(m, spell, target));
                                    self.actors[i].threat = self.actors[i].threat.saturating_add(1);
                                }
                            }
                            _ => {}
                        }
                    } else if spell.healing() {
                        let amount = if self.tiered {
                            crate::companion_magic::potency(spell)
                        } else {
                            crate::spellbook::CURE_STARTER_HP
                        };
                        let amount = healing_rules.as_ref().map_or(amount, |h| {
                            h.abilities.healing_amount(m as u8, spell, amount)
                        });
                        let amount = if self.combat_curse.remaining(a.heal_target) > 0 {
                            crate::job_traits::reduce(
                                amount,
                                crate::combat_curse::HEALING_REDUCTION_PERCENT,
                            )
                        } else {
                            amount
                        };
                        let area_center = if spell == Spell::Cura {
                            Some(m as u8)
                        } else if matches!(
                            spell,
                            Spell::Curaga | Spell::CuragaII | Spell::CuragaIII | Spell::CuragaIV
                        ) {
                            Some(a.heal_target)
                        } else {
                            None
                        };
                        let targets = area_center
                            .and_then(|center| {
                                healing_rules.as_ref().map(|h| {
                                    self.recovery_targets(p, center, *player_hp, &h.area_reach)
                                })
                            })
                            .unwrap_or_else(|| vec![a.heal_target]);
                        for target_slot in targets {
                            let healed = if !heal_reach[i][usize::from(target_slot)] {
                                0
                            } else if target_slot == 0 {
                                let n = player_cap.saturating_sub(*player_hp).min(amount);
                                *player_hp += n;
                                n
                            } else {
                                let t = Member::decode(target_slot).unwrap();
                                let cap = self.member_caps(t);
                                let target = &mut self.actors[index(t)];
                                if !p.is_active(t) || target.hp == 0 {
                                    0
                                } else {
                                    let n = cap.hp.saturating_sub(target.hp).min(amount);
                                    target.hp += n;
                                    n
                                }
                            };
                            self.actors[i].threat =
                                self.actors[i].threat.saturating_add(healed / 2);
                            events.push(if self.tiered {
                                Event::SpellHeal(m, spell, target_slot, healed)
                            } else {
                                Event::Heal(m, target_slot, healed)
                            });
                            if asleep[usize::from(target_slot)]
                                && heal_reach[i][usize::from(target_slot)]
                                && (if target_slot == 0 {
                                    *player_hp > 0
                                } else {
                                    let t = Member::decode(target_slot).unwrap();
                                    p.is_active(t) && self.actor(t).hp > 0
                                })
                            {
                                events.push(Event::Wake(m, target_slot));
                            }
                        }
                    } else if reachable {
                        if let Some(r) = round.as_mut() {
                            let base = if self.tiered {
                                crate::companion_magic::potency(spell)
                            } else {
                                crate::spellbook::STONE_STARTER_DAMAGE
                            };
                            let bonus = healing_rules
                                .as_ref()
                                .map_or(0, |h| h.summoner_magic_attack[m as usize]);
                            let (base, own) =
                                crate::trust_combat::nuke(self.seats[i].trust, self.level, base);
                            let damage = r.support_magic_damage(crate::job_traits_extra::scale_up(
                                base,
                                bonus + own,
                            ));
                            self.actors[i].threat = self.actors[i].threat.saturating_add(damage);
                            events.push(if self.tiered {
                                Event::SpellHit(m, spell, damage)
                            } else {
                                Event::Hit(m, damage)
                            });
                        }
                    }
                    if let Some(h) = healing_rules.as_mut() {
                        h.abilities.clear_sealed_cast(m as u8);
                    }
                    if let Some(rules) = tempo.as_mut() {
                        self.normalize_tempo_member(m, rules.receipts)?;
                    }
                }
                continue;
            }
            // re824: an alter ego's Retaliation counter, enfeeble cast in
            // progress, or new enfeeble (`crate::trust_combat`).
            if gambit && self.trust_fx.take_counter(i) && fighting && reachable {
                if let Some(r) = round.as_mut().filter(|r| r.active() && r.enemy_hp > 0) {
                    let landed = melee.as_ref().is_none_or(|rules| rules.hits[i]);
                    let half = afflictions.as_mut().is_some_and(|(_, rng)| {
                        rng.roll(crate::trust_combat::Field::counter_rate(100) as u8)
                    });
                    if landed && half {
                        let (damage, _, _) = self.seat_loadout(m);
                        let damage = self.trust_fx.enemy_defense(self.target, damage);
                        let n = r.support_damage(damage);
                        self.actors[i].threat = self.actors[i].threat.saturating_add(n);
                        events.push(Event::Counter(m, n));
                    }
                }
            }
            let cast_reach = reachable || spell_reach[i];
            // re830: a readied TP move lands once its window has passed.
            if gambit && self.trust_fx.readying(i).is_some() {
                if !fighting {
                    self.trust_fx.interrupt_ready(i);
                } else if let Some(ready) = self.trust_fx.advance_ready(i) {
                    if let Some(r) = round.as_mut().filter(|r| r.active() && reachable) {
                        let (damage, _, _) = self.seat_loadout(m);
                        let n = r.support_damage(move_damage(ready.skill, damage, ready.tp));
                        self.actors[i].threat = self.actors[i].threat.saturating_add(n);
                        events.push(Event::WeaponSkill(m, ready.skill, n));
                    }
                }
                continue;
            }
            // re830: a song being sung (no MP; begun in a fight, it is
            // finished after it).
            if gambit && self.trust_fx.song_casting(i).is_some() {
                if let Some(id) = self.trust_fx.advance_song(i) {
                    if let Some(row) = crate::trust_combat::song(id) {
                        self.actors[i].threat = self.actors[i].threat.saturating_add(row.threat());
                    }
                    events.push(Event::Song(m, id));
                }
                continue;
            }
            if gambit {
                if let Some(crate::gambit::Choice::Cast { spell, .. }) = planned {
                    // re830: alter egos act once engaged (LandSandBoat runs
                    // the gambits in the combat tick).
                    if crate::trust_combat::song(spell).is_some() && fighting {
                        let attempt = afflictions.as_mut().map_or(Attempt::Proceed, |(f, rng)| {
                            f.attempt(m as u8, Action::Spell, || rng.roll(CHANCE_PERCENT))
                        });
                        if attempt == Attempt::Paralyzed {
                            events.push(Event::Paralyzed(m, Action::Spell));
                        } else if self.trust_fx.begin_song(i, spell) {
                            events.push(Event::SongBegin(m, spell));
                        }
                        continue;
                    }
                }
            }
            if gambit && self.trust_fx.casting(i).is_some() {
                if !fighting {
                    self.trust_fx.interrupt(i);
                } else if let Some(e) = self.trust_fx.advance_cast(i) {
                    let row = e.row();
                    if self.actors[i].mp >= row.mp && cast_reach {
                        self.actors[i].mp -= row.mp;
                        self.actors[i].threat = self.actors[i].threat.saturating_add(row.threat());
                        events.push(Event::Enfeeble(m, e.spell()));
                    }
                }
                continue;
            }
            if gambit {
                if let Some(crate::gambit::Choice::Cast { spell, .. }) = planned {
                    if let Some(e) = crate::trust_combat::Enfeeble::from_spell(spell) {
                        if fighting && cast_reach && a.mp >= e.row().mp {
                            let attempt =
                                afflictions.as_mut().map_or(Attempt::Proceed, |(f, rng)| {
                                    f.attempt(m as u8, Action::Spell, || rng.roll(CHANCE_PERCENT))
                                });
                            if attempt == Attempt::Paralyzed {
                                events.push(Event::Paralyzed(m, Action::Spell));
                            } else if self.trust_fx.begin_cast(i, e) {
                                events.push(Event::Cast(m, e.spell()));
                            }
                        }
                        continue;
                    }
                }
            }
            let healing = matches!(seat_job, Job::WhiteMage | Job::RedMage);
            let mut heal_target = None;
            let mut percent = u32::from(*player_hp) * 100 / u32::from(player_cap.max(1));
            if (percent <= 65 || asleep[0]) && heal_reach[i][0] {
                heal_target = Some(0);
            }
            if healing {
                for target in p.members() {
                    let t = self.actor(target);
                    if t.hp == 0 {
                        continue;
                    }
                    let cap = self.member_caps(target);
                    let value = u32::from(t.hp) * 100 / u32::from(cap.hp);
                    let current_asleep = heal_target.is_some_and(|t| asleep[usize::from(t)]);
                    if !current_asleep
                        && ((value <= 65 && value < percent) || asleep[usize::from(target as u8)])
                        && heal_reach[i][usize::from(target as u8)]
                    {
                        percent = value;
                        heal_target = Some(target as u8);
                    }
                }
            }
            let spell = if gambit {
                match planned {
                    Some(crate::gambit::Choice::Cast { spell, target }) => {
                        Spell::decode(spell).ok().inspect(|s| {
                            heal_target = if s.friendly() {
                                Some(target.unwrap_or(m as u8))
                            } else {
                                None
                            };
                        })
                    }
                    _ => None,
                }
            } else if self.tiered {
                let raise = healing
                    .then(|| {
                        p.members().find_map(|target| {
                            let actor = self.actor(target);
                            if actor.hp != 0
                                || !actor.placed
                                || !heal_reach[i][usize::from(target as u8)]
                                || self.actors.iter().any(|pending| {
                                    pending.cast != NONE
                                        && pending.heal_target == target as u8
                                        && matches!(
                                            Spell::decode(pending.spell),
                                            Ok(Spell::Raise | Spell::RaiseII)
                                        )
                                })
                            {
                                return None;
                            }
                            [Spell::RaiseII, Spell::Raise]
                                .into_iter()
                                .find(|spell| {
                                    let def = companion_spell(true, *spell);
                                    def.eligible(seat_job, self.level)
                                        && a.mp >= def.mp
                                        && self.spell_recast(m, *spell) == 0
                                })
                                .map(|spell| (spell, target as u8))
                        })
                    })
                    .flatten()
                    .map(|(spell, target)| {
                        heal_target = Some(target);
                        spell
                    });
                let heal = healing.then_some(heal_target).flatten().and_then(|target| {
                    let (hp, cap) = if target == 0 {
                        (*player_hp, player_cap)
                    } else {
                        let target = Member::decode(target).unwrap();
                        (self.actor(target).hp, self.member_caps(target).hp)
                    };
                    let missing = cap.saturating_sub(hp);
                    let sealed = healing_rules.as_ref().is_some_and(|h| {
                        h.abilities
                            .remaining(m as u8, crate::job_abilities::Ability::DivineSeal)
                            > 0
                    });
                    crate::companion_magic::choose_cure(
                        seat_job,
                        self.level,
                        a.mp,
                        if sealed { missing.div_ceil(2) } else { missing },
                        |s| self.spell_recast(m, s) == 0,
                    )
                });
                let area_heal = if healing {
                    healing_rules.as_ref().and_then(|rules| {
                        let mut candidates = Vec::new();
                        for spell in [
                            Spell::Cura,
                            Spell::Curaga,
                            Spell::CuragaII,
                            Spell::CuragaIII,
                            Spell::CuragaIV,
                        ] {
                            let def = companion_spell(true, spell);
                            if !def.eligible(seat_job, self.level)
                                || a.mp < def.mp
                                || self.spell_recast(m, spell) != 0
                            {
                                continue;
                            }
                            let centers: Vec<u8> = if spell == Spell::Cura {
                                vec![m as u8]
                            } else {
                                std::iter::once(0)
                                    .chain(p.members().map(|member| member as u8))
                                    .filter(|target| heal_reach[i][usize::from(*target)])
                                    .collect()
                            };
                            for center in centers {
                                let affected: Vec<u8> = self
                                    .recovery_targets(p, center, *player_hp, &rules.area_reach)
                                    .into_iter()
                                    .filter(|target| {
                                        heal_reach[i][usize::from(*target)]
                                            && if *target == 0 {
                                                *player_hp < player_cap
                                            } else {
                                                let recipient =
                                                    Member::decode(*target).expect("active member");
                                                self.actor(recipient).hp
                                                    < self.member_caps(recipient).hp
                                            }
                                    })
                                    .collect();
                                if affected.len() < 2 {
                                    continue;
                                }
                                let largest_missing = affected
                                    .iter()
                                    .map(|target| {
                                        if *target == 0 {
                                            player_cap.saturating_sub(*player_hp)
                                        } else {
                                            let recipient =
                                                Member::decode(*target).expect("active member");
                                            self.member_caps(recipient)
                                                .hp
                                                .saturating_sub(self.actor(recipient).hp)
                                        }
                                    })
                                    .max()
                                    .unwrap_or(0);
                                candidates.push((
                                    spell,
                                    center,
                                    def.mp,
                                    crate::companion_magic::potency(spell),
                                    largest_missing,
                                ));
                            }
                        }
                        candidates
                            .iter()
                            .filter(|candidate| candidate.3 >= candidate.4)
                            .min_by_key(|candidate| candidate.2)
                            .or_else(|| {
                                candidates.iter().max_by_key(|candidate| {
                                    (candidate.3, std::cmp::Reverse(candidate.2))
                                })
                            })
                            .map(|candidate| (candidate.0, candidate.1))
                    })
                } else {
                    None
                }
                .map(|(spell, center)| {
                    heal_target = Some(center);
                    spell
                });
                let recovery = if self.additional {
                    afflictions.as_ref().and_then(|(f, _)| {
                        [
                            Spell::Silena,
                            Spell::Paralyna,
                            Spell::Poisona,
                            Spell::Blindna,
                        ]
                        .into_iter()
                        .find_map(|s| {
                            let d = companion_spell(true, s);
                            if !d.eligible(seat_job, self.level)
                                || a.mp < d.mp
                                || self.spell_recast(m, s) != 0
                            {
                                return None;
                            }
                            let effect = crate::additional_magic::ailment(s).unwrap();
                            std::iter::once(0)
                                .chain(p.members().map(|t| t as u8))
                                .find(|t| {
                                    let living = if *t == 0 {
                                        *player_hp > 0
                                    } else {
                                        Member::decode(*t).is_ok_and(|m| {
                                            self.actor(m).placed && self.actor(m).hp > 0
                                        })
                                    };
                                    let caster = if *t == 0 {
                                        true
                                    } else {
                                        Member::decode(*t).is_ok_and(|t| {
                                            matches!(
                                                self.seat_job(t),
                                                Job::WhiteMage | Job::BlackMage | Job::RedMage
                                            )
                                        })
                                    };
                                    living
                                        && (s != Spell::Silena || caster)
                                        && (s != Spell::Blindna
                                            || *t == 0
                                            || Member::decode(*t).is_ok_and(|t| {
                                                matches!(
                                                    self.seat_job(t),
                                                    Job::Warrior
                                                        | Job::Monk
                                                        | Job::Thief
                                                        | Job::RedMage
                                                )
                                            }))
                                        && heal_reach[i][usize::from(*t)]
                                        && f.remaining(*t, effect) > 0
                                })
                                .map(|t| (s, t))
                        })
                    })
                } else {
                    None
                };
                let trait_recovery = if self.status_recovery {
                    crate::additional_magic::STATUS_RECOVERY
                        .into_iter()
                        .find_map(|s| {
                            let definition = companion_spell(true, s);
                            let status_index = usize::from(s == Spell::Viruna);
                            if !definition.eligible(seat_job, self.level)
                                || a.mp < definition.mp
                                || self.spell_recast(m, s) != 0
                            {
                                return None;
                            }
                            std::iter::once(0)
                                .chain(p.members().map(|t| t as u8))
                                .find(|target| {
                                    let living = if *target == 0 {
                                        *player_hp > 0
                                    } else {
                                        Member::decode(*target).is_ok_and(|member| {
                                            self.actor(member).placed && self.actor(member).hp > 0
                                        })
                                    };
                                    let afflicted = if status_index == 0 {
                                        self.traits_extra.petrified(*target)
                                    } else {
                                        self.traits.virus(*target) > 0
                                    };
                                    living && afflicted && heal_reach[i][usize::from(*target)]
                                })
                                .map(|target| (s, target))
                        })
                } else {
                    None
                };
                let curse_recovery = if self.cursna_enabled {
                    let s = Spell::Cursna;
                    let definition = companion_spell(true, s);
                    if definition.eligible(seat_job, self.level)
                        && a.mp >= definition.mp
                        && self.spell_recast(m, s) == 0
                    {
                        std::iter::once(0)
                            .chain(p.members().map(|t| t as u8))
                            .find(|target| {
                                let living = if *target == 0 {
                                    *player_hp > 0
                                } else {
                                    Member::decode(*target).is_ok_and(|member| {
                                        self.actor(member).placed && self.actor(member).hp > 0
                                    })
                                };
                                living
                                    && self.combat_curse.remaining(*target) > 0
                                    && heal_reach[i][usize::from(*target)]
                            })
                            .map(|target| (s, target))
                    } else {
                        None
                    }
                } else {
                    None
                };
                // Authored Esuna/Erase/Sacrifice selection. Each cast is paid and
                // independently cooldowned; the caster never targets itself with
                // Erase or Sacrifice.
                let cleanse_recovery = if self.status_cleanse {
                    let effects = afflictions.as_ref().map(|(field, _)| &**field);
                    let readiness = |s: Spell| {
                        let definition = companion_spell(true, s);
                        definition.eligible(seat_job, self.level)
                            && a.mp >= definition.mp
                            && self.spell_recast(m, s) == 0
                    };
                    let others = || {
                        std::iter::once(0u8)
                            .chain(p.members().map(|t| t as u8))
                            .filter(|t| *t != m as u8)
                            .filter(|t| {
                                self.cleanse_living(*t, *player_hp)
                                    && heal_reach[i][usize::from(*t)]
                            })
                    };
                    let esuna = if readiness(Spell::Esuna) {
                        effects
                            .and_then(|field| field.esuna_effect(m as u8))
                            .and_then(|effect| {
                                let shared = others()
                                    .filter(|t| {
                                        effects.is_some_and(|field| field.remaining(*t, effect) > 0)
                                    })
                                    .count();
                                (shared > 0).then_some((Spell::Esuna, m as u8))
                            })
                    } else {
                        None
                    };
                    let erase = if readiness(Spell::Erase) {
                        others()
                            .find(|t| self.cleanse_ailment(effects, *t).is_some())
                            .map(|t| (Spell::Erase, t))
                    } else {
                        None
                    };
                    // Sacrifice is only a net gain when the caster does not
                    // already carry the same ailment.
                    let sacrifice = if readiness(Spell::Sacrifice) {
                        others()
                            .find(|t| {
                                self.cleanse_ailment(effects, *t).is_some_and(|ailment| {
                                    matches!(
                                        ailment,
                                        crate::additional_magic::SacrificeAilment::Friendly(_)
                                    ) && self.cleanse_ailment(effects, m as u8) != Some(ailment)
                                })
                            })
                            .map(|t| (Spell::Sacrifice, t))
                    } else {
                        None
                    };
                    esuna.or(erase).or(sacrifice)
                } else {
                    None
                };
                let recovery = recovery
                    .or(trait_recovery)
                    .or(curse_recovery)
                    .or(cleanse_recovery);
                let heal = if percent <= 35 && heal.is_some() {
                    heal
                } else if let Some((s, t)) = recovery {
                    heal_target = Some(t);
                    Some(s)
                } else {
                    area_heal.or(heal)
                };
                raise.or(heal).or_else(|| {
                    let allowed = healing_rules.as_ref().is_some_and(|h| h.stoneskin);
                    let reserve = crate::companion_magic::reserve(
                        seat_job,
                        self.level,
                        self.member_caps(m).mp,
                    );
                    if allowed
                        && fighting
                        && crate::stoneskin::DEFINITION.eligible(seat_job, self.level)
                        && self.absorption.at(m as u8).capacity == 0
                        && self.enhancing.recast(m) == 0
                        && a.mp.saturating_sub(reserve) >= crate::stoneskin::DEFINITION.mp
                    {
                        heal_target = Some(m as u8);
                        return Some(Spell::Stoneskin);
                    }
                    if let Some(h) = healing_rules.as_ref().filter(|h| h.support_ai) {
                        let budget = a.mp.saturating_sub(crate::companion_magic::reserve(
                            seat_job,
                            self.level,
                            self.member_caps(m).mp,
                        ));
                        for target in std::iter::once(0).chain(p.members().map(|t| t as u8)) {
                            if !heal_reach[i][usize::from(target)] {
                                continue;
                            }
                            let support_pending = self.actors.iter().any(|actor| {
                                actor.cast != NONE
                                    && actor.heal_target == target
                                    && Spell::decode(actor.spell).is_ok_and(Spell::support)
                            });
                            if support_pending {
                                continue;
                            }
                            let (hp, hp_cap, mp, mp_cap) = if target == 0 {
                                (*player_hp, player_cap, *h.player_mp, h.player_mp_cap)
                            } else {
                                let member = Member::decode(target).expect("party member target");
                                let actor = self.actor(member);
                                let caps = self.member_caps(member);
                                (actor.hp, caps.hp, actor.mp, caps.mp)
                            };
                            if let Some(spell) = choose_support_spell(
                                seat_job,
                                self.level,
                                budget,
                                SupportTarget {
                                    slot: target,
                                    hp,
                                    hp_cap,
                                    mp,
                                    mp_cap,
                                },
                                *h.effects,
                                |s| self.spell_recast(m, s) == 0,
                            ) {
                                heal_target = Some(target);
                                return Some(spell);
                            }
                        }
                    }
                    if !fighting || !reachable || !matches!(seat_job, Job::BlackMage | Job::RedMage)
                    {
                        return None;
                    }
                    // Gate N4: no offensive spell into a magic barrier (the
                    // Shadow Lord's first form); the caster keeps its MP for
                    // the vulnerable windows instead of nuking for 0.
                    if round
                        .as_ref()
                        .is_some_and(|r| r.barrier() == crate::shadow_battle::Barrier::Magic)
                    {
                        return None;
                    }
                    let budget = a.mp.saturating_sub(crate::companion_magic::reserve(
                        seat_job,
                        self.level,
                        self.member_caps(m).mp,
                    ));
                    crate::companion_magic::choose_damage(
                        seat_job,
                        self.level,
                        budget,
                        round.as_ref().unwrap().enemy_hp,
                        |s| self.spell_recast(m, s) == 0,
                    )
                })
            } else if healing
                && heal_target.is_some()
                && a.cure_recast == 0
                && a.mp >= companion_spell(shared_spells, Spell::Cure).mp
            {
                Some(Spell::Cure)
            } else if fighting
                && matches!(seat_job, Job::BlackMage | Job::RedMage)
                && reachable
                && a.stone_recast == 0
                && a.mp >= companion_spell(shared_spells, Spell::Stone).mp
            {
                Some(Spell::Stone)
            } else {
                None
            };
            if let Some(spell) = spell.filter(|_| !silenced) {
                let def = companion_spell(shared_spells, spell);
                if gambit || def.eligible(seat_job, self.level) {
                    self.damage_recovery |= crate::additional_magic::DAMAGE_SPELLS.contains(&spell);
                    if let Some(h) = healing_rules.as_mut() {
                        use crate::job_abilities::Ability;
                        let critical = spell.healing()
                            && percent <= 35
                            && heal_target.is_some_and(|target| {
                                let (hp, cap) = if target == 0 {
                                    (*player_hp, player_cap)
                                } else {
                                    let t = Member::decode(target).unwrap();
                                    (self.actor(t).hp, self.member_caps(t).hp)
                                };
                                cap.saturating_sub(hp)
                                    > if self.tiered {
                                        crate::companion_magic::potency(spell)
                                    } else {
                                        crate::spellbook::CURE_STARTER_HP
                                    }
                            });
                        let veil = self.level >= 50
                            && crate::additional_magic::ailment(spell).is_some_and(|effect| {
                                let target = heal_target.expect("recovery selected a target");
                                afflictions.as_ref().is_some_and(|(f, _)| {
                                    self.recovery_targets(p, target, *player_hp, &h.area_reach)
                                        .into_iter()
                                        .filter(|t| f.remaining(*t, effect) > 0)
                                        .count()
                                        >= 2
                                })
                            });
                        if fighting
                            && !gambit
                            && seat_job == Job::WhiteMage
                            && self.level >= 15
                            && !a.moving
                            && a.swing == NONE
                            && (critical || veil)
                            && h.abilities.begin(m as u8, Ability::DivineSeal, true)
                        {
                            let attempt =
                                afflictions.as_mut().map_or(Attempt::Proceed, |(f, rng)| {
                                    f.attempt(m as u8, Action::Ability, || rng.roll(CHANCE_PERCENT))
                                });
                            if attempt == Attempt::Paralyzed {
                                h.abilities.cancel(m as u8, Ability::DivineSeal);
                                events.push(Event::Paralyzed(m, Action::Ability));
                            } else {
                                events.push(Event::Ability(m, Ability::DivineSeal));
                            }
                            continue;
                        }
                    }
                    let attempt = afflictions.as_mut().map_or(Attempt::Proceed, |(f, rng)| {
                        f.attempt(m as u8, Action::Spell, || rng.roll(CHANCE_PERCENT))
                    });
                    if attempt == Attempt::Paralyzed {
                        if let Some(h) = healing_rules.as_mut() {
                            h.abilities.begin_sealed_cast(
                                m as u8,
                                spell,
                                seat_job == Job::WhiteMage && self.level >= 50,
                            );
                            h.abilities.clear_sealed_cast(m as u8);
                        }
                        events.push(Event::Paralyzed(m, Action::Spell));
                    }
                    if attempt != Attempt::Proceed {
                        continue;
                    }
                    let a = &mut self.actors[i];
                    a.mp -= def.mp;
                    a.cast = 0;
                    a.spell = spell as u16;
                    a.heal_target = if spell.friendly() {
                        heal_target.unwrap()
                    } else {
                        0
                    };
                    a.swing = NONE;
                    self.start_recast(m, spell, def.recast_ticks);
                    if let Some(rules) = tempo.as_mut() {
                        let channel = crate::bard_tempo::Channel::CompanionSpell {
                            member: m,
                            slot: companion_slot(spell).expect("actual companion spell"),
                        };
                        // A new successful payment replaces this physical clock.
                        // Zero-March starts must also retire the preceding receipt.
                        rules.receipts.retire(channel);
                        let capture = rules.payment_capture(m, healing_rules.as_ref());
                        rules.receipts.capture(
                            channel,
                            u32::from(def.recast_ticks),
                            spell as u16,
                            capture,
                            0,
                        )?;
                    }
                    if let Some(h) = healing_rules.as_mut() {
                        h.abilities.begin_sealed_cast(
                            m as u8,
                            spell,
                            seat_job == Job::WhiteMage && self.level >= 50,
                        );
                    }
                    events.push(Event::Cast(m, spell));
                    continue;
                }
            }
            if !fighting {
                continue;
            }
            let provoke = if gambit {
                matches!(
                    planned,
                    Some(crate::gambit::Choice::Ability {
                        ability: PROVOKE,
                        ..
                    })
                )
            } else {
                m == Member::SanDoriaGuardian && self.level >= 5
            };
            if provoke && a.provoke_recast == 0 && reachable {
                self.actors[i].provoke_recast = 1800;
                let attempt = afflictions.as_mut().map_or(Attempt::Proceed, |(f, rng)| {
                    f.attempt(m as u8, Action::Ability, || rng.roll(CHANCE_PERCENT))
                });
                if attempt == Attempt::Paralyzed {
                    events.push(Event::Paralyzed(m, Action::Ability));
                } else {
                    self.actors[i].threat = self.actors[i].threat.saturating_add(300);
                    events.push(Event::Provoke(m));
                }
            }
            if gambit {
                match planned {
                    Some(crate::gambit::Choice::Ability { ability, .. }) if ability != PROVOKE => {
                        if let (Some(ab), Some(h)) =
                            (engine_ability(ability), healing_rules.as_mut())
                        {
                            if h.abilities.begin(m as u8, ab, true) {
                                events.push(Event::Ability(m, ab));
                            }
                        } else if let Some(act) = crate::trust_combat::Action::from_lsb(ability) {
                            // re824: Despoil needs the enemy in reach.
                            let usable = act != crate::trust_combat::Action::Despoil || reachable;
                            if usable && self.trust_fx.recast(i, act) == 0 {
                                let attempt =
                                    afflictions.as_mut().map_or(Attempt::Proceed, |(f, rng)| {
                                        f.attempt(m as u8, Action::Ability, || {
                                            rng.roll(CHANCE_PERCENT)
                                        })
                                    });
                                if attempt == Attempt::Paralyzed {
                                    events.push(Event::Paralyzed(m, Action::Ability));
                                } else if self.trust_fx.begin(i, act, seat_job) {
                                    self.actors[i].threat =
                                        self.actors[i].threat.saturating_add(act.row().threat());
                                    events.push(Event::TrustAbility(m, act));
                                }
                            }
                        }
                    }
                    Some(crate::gambit::Choice::TpMove { skill })
                        if reachable
                            && a.swing == NONE
                            && crate::trust_combat::move_tp(skill, a.tp).is_some() =>
                    {
                        // re830: a move with a LandSandBoat readying time
                        // readies first ("readies", the TP spent now).
                        let tp = crate::trust_combat::move_tp(skill, a.tp).unwrap_or(a.tp);
                        let window = crate::trust_combat::ready_ticks(skill);
                        if window > 0 && round.as_ref().is_some_and(|r| r.active()) {
                            if self.trust_fx.begin_ready(i, skill, window, tp) {
                                self.actors[i].tp = 0;
                                events.push(Event::Readies(m, skill));
                            }
                            continue;
                        }
                        if let Some(r) = round.as_mut().filter(|r| r.active()) {
                            let (damage, _, _) = self.seat_loadout(m);
                            let n = r.support_damage(move_damage(skill, damage, tp));
                            self.actors[i].tp = 0;
                            self.actors[i].threat = self.actors[i].threat.saturating_add(n);
                            events.push(Event::WeaponSkill(m, skill, n));
                            continue;
                        }
                    }
                    _ => {}
                }
            }
            if seat_job == Job::WhiteMage {
                continue;
            }
            let (damage, cycle, hands) = self.seat_loadout(m);
            let native_effect = healing_rules
                .as_ref()
                .map_or(0, |rules| rules.effects.haste_percent(m as u8));
            let cycle_percent = melee
                .as_ref()
                .map_or(action_rules.fallback_cycle_percent[i], |r| {
                    r.cycle_percent[i]
                });
            // Tempo receives Slow alone. Compose the existing Ward bridge here
            // using the current effect, after earlier actors' Haste releases.
            // The legacy None path retains its already-composed multiplier.
            let cycle_percent = tempo.as_ref().map_or(cycle_percent, |rules| {
                rules.final_cycle_percent(m, native_effect, cycle_percent)
            });
            let cycle = crate::equipment_mods::hasted_cycle_value(cycle, native_effect);
            let cycle =
                (u32::from(cycle) * u32::from(cycle_percent) / 100).min(u32::from(u16::MAX)) as u16;
            // re824: Hasso's ability haste.
            let cycle = (u32::from(cycle) * u32::from(10_000 - self.trust_fx.haste(i)) / 10_000)
                .max(1) as u16;
            // re830: an alter-ego Bard's March on this seat.
            let cycle = (u32::from(cycle) * u32::from(10_000 - self.trust_fx.march_haste(i + 1))
                / 10_000)
                .max(1) as u16;
            if a.swing != NONE {
                let elapsed = a.swing + 1;
                self.actors[i].swing = if elapsed >= 30 { NONE } else { elapsed };
                if reachable && (elapsed == 15 || (hands == 2 && elapsed == 21)) {
                    if let Some(r) = round.as_mut() {
                        let hit = melee.as_ref().is_none_or(|rules| rules.hits[i]);
                        let damage = (u32::from(damage)
                            * u32::from(
                                melee
                                    .as_ref()
                                    .map_or(100, |rules| rules.physical_percent[i]),
                            )
                            / 100)
                            .min(u32::from(u16::MAX)) as u16;
                        let resolved = if !hit
                            || !r.active()
                            || r.barrier() == crate::shadow_battle::Barrier::Physical
                        {
                            0
                        } else if let Some(physics) =
                            melee.as_ref().and_then(|rules| rules.physical)
                        {
                            let (_, rng) = afflictions
                                .as_mut()
                                .expect("physical context requires saved skill/status stream");
                            let outcome = physics.resolve_defended(m, rng);
                            if let Some(skill) = outcome.defense {
                                events.push(Event::Defended(m, skill));
                            }
                            outcome.damage
                        } else {
                            damage
                        };
                        let resolved = self.trust_fx.enemy_defense(self.target, resolved);
                        let n = r.support_damage(resolved);
                        self.actors[i].threat = self.actors[i].threat.saturating_add(n);
                        if n > 0 || melee.is_none() || action_rules.legacy_payload && hit {
                            self.actors[i].tp = self.actors[i]
                                .tp
                                .saturating_add(melee.as_ref().map_or(100, |rules| rules.tp[i]))
                                .min(3000);
                        }
                        events.push(Event::Hit(m, n));
                    }
                }
            } else if a.melee_recast == 0 && reachable {
                self.actors[i].melee_recast = cycle;
                if let Some(rules) = tempo.as_mut() {
                    let channel = crate::bard_tempo::Channel::CompanionMelee(m);
                    rules.receipts.retire(channel);
                    let proof = crate::bard_tempo::CompanionMeleeProof {
                        level: self.level,
                        native_effect: u8::try_from(native_effect)
                            .map_err(|_| "Companion native Haste exceeds tempo proof bound")?,
                        cycle_percent: u8::try_from(cycle_percent)
                            .map_err(|_| "Companion final cadence exceeds tempo proof bound")?,
                    };
                    let capture = rules.payment_capture(m, healing_rules.as_ref());
                    rules.receipts.capture_companion_melee(
                        m,
                        u32::from(cycle),
                        capture,
                        hands as u8,
                        proof,
                    )?;
                }
                let attempt = afflictions.as_mut().map_or(Attempt::Proceed, |(f, rng)| {
                    f.attempt(m as u8, Action::Melee, || rng.roll(CHANCE_PERCENT))
                });
                if attempt == Attempt::Paralyzed {
                    events.push(Event::Paralyzed(m, Action::Melee));
                } else {
                    self.actors[i].swing = 0;
                }
            }
        }
        // re824: Sentinel's enmity bonus on what each seat gained this tick.
        for (i, before) in threat_before.into_iter().enumerate() {
            let bonus = self.trust_fx.enmity_bonus(i);
            let a = &mut self.actors[i];
            if bonus > 0 && a.hp > 0 && a.threat > before {
                let extra = u32::from(a.threat - before) * u32::from(bonus) / 100;
                a.threat = a
                    .threat
                    .saturating_add(extra.min(u32::from(u16::MAX)) as u16);
            }
        }
        if let Some(r) = round {
            r.player_hp = *player_hp;
        }
        if let Some(rules) = tempo.as_mut() {
            self.normalize_tempo(rules.receipts)?;
        }
        Ok(events)
    }
    pub fn validate(self, c: Career, round: Option<crate::practice::Round>) -> Result<(), String> {
        validate_damage_recovery()?;
        validate_ai_magic()?;
        self.absorption.validate()?;
        self.enhancing.validate()?;
        self.combat_curse.validate()?;
        validate_status_cleanse_definition()?;
        if !self.additional && self.additional_recasts.iter().flatten().any(|t| *t != 0)
            || !self.status_recovery && self.status_recasts.iter().flatten().any(|t| *t != 0)
            || !self.cursna_enabled && self.cursna_recasts.iter().any(|t| *t != 0)
            || !self.status_cleanse
                && self
                    .status_cleanse_recasts
                    .iter()
                    .flatten()
                    .any(|t| *t != 0)
            || self.status_cleanse && !self.cursna_enabled
            || self.additional && !self.tiered
            || self.status_recovery && (!self.shared_spells || !self.tiered)
            || self.damage_recovery && !self.additional
            || !self.ai_recasts_enabled && self.ai_recasts.iter().flatten().any(|t| *t != 0)
            || !self.damage_recovery && self.additional_recasts.iter().any(|r| r[2..] != [0; 2])
            || !self.damage_recovery
                && self.actors.iter().any(|a| {
                    crate::additional_magic::DAMAGE_SPELLS
                        .iter()
                        .any(|s| *s as u16 == a.spell)
                })
        {
            return Err("Companion recovery policy mismatch".into());
        }
        for recasts in self.additional_recasts {
            for (i, ticks) in recasts.into_iter().enumerate() {
                if ticks
                    > crate::additional_magic::definition(crate::additional_magic::EVERY[i])
                        .recast_ticks
                {
                    return Err("Companion recovery recast exceeds bound".into());
                }
            }
        }
        for recasts in self.status_recasts {
            for (i, ticks) in recasts.into_iter().enumerate() {
                if ticks
                    > crate::additional_magic::definition(
                        crate::additional_magic::STATUS_RECOVERY[i],
                    )
                    .recast_ticks
                {
                    return Err("Stona/Viruna companion cooldown exceeds bound".into());
                }
            }
        }
        if self.ai_recasts_enabled {
            for recasts in self.ai_recasts {
                for (i, ticks) in recasts.into_iter().enumerate() {
                    if ticks > companion_spell(true, AI_SPELLS[i]).recast_bound() {
                        return Err("Companion AI recast exceeds bound".into());
                    }
                }
            }
        }
        if self
            .cursna_recasts
            .iter()
            .any(|ticks| *ticks > crate::additional_magic::definition(Spell::Cursna).recast_ticks)
        {
            return Err("Cursna companion cooldown exceeds bound".into());
        }
        for recasts in self.status_cleanse_recasts {
            for (i, ticks) in recasts.into_iter().enumerate() {
                if ticks
                    > crate::additional_magic::definition(STATUS_CLEANSE_SPELLS[i]).recast_ticks
                {
                    return Err("Esuna/Erase/Sacrifice companion cooldown exceeds bound".into());
                }
            }
        }
        if self
            .support_recasts
            .iter()
            .any(|v| *v > crate::support_magic::definition(Spell::RegenIII).recast_ticks)
            || !self.shared_spells && self.support_recasts.iter().any(|v| *v != 0)
            || !self.tiered && self.spell_recasts.iter().flatten().any(|v| *v != 0)
            || self.tiered && self.used && !self.shared_spells
        {
            return Err("Companion toolkit policy mismatch".into());
        }
        if !self.used {
            let mut empty = self;
            empty.tiered = false;
            empty.additional = false;
            empty.damage_recovery = false;
            empty.status_recovery = false;
            empty.absorption = Default::default();
            empty.enhancing = Default::default();
            empty.attributes = Default::default();
            empty.race_attributes = Default::default();
            empty.physical = Default::default();
            // Job traits are a character-wide adoption recorded beside the other
            // content contexts; an unused companion battle must not reject them.
            empty.traits = Default::default();
            empty.traits_extra = Default::default();
            empty.support_recasts = [0; 6];
            // The player's Curse is character state even before a companion
            // battle has been initialized. Companion Curse slots remain subject
            // to the unused-state rejection below.
            empty.combat_curse.clear(0);
            return if empty == Self::default() {
                Ok(())
            } else {
                Err("Unused companion battle contains state".into())
            };
        }
        if !crate::campaign::nation_play(c.campaign())
            || !(1..=crate::job_content::rules_for(c)?.level_cap()).contains(&self.level)
            // re823: a battle adopted for alter egos has only their seats recruited.
            || !Member::ALL.into_iter().any(|m| c.party().is_recruited(m))
            || round.is_some_and(|r| r.companion_cure_cast_elapsed().is_some())
        {
            return Err("Incompatible companion battle campaign or legacy cast".into());
        }
        for m in Member::ALL {
            let a = self.actor(m);
            let cap = self.member_caps(m);
            if c.solo_trial() && a.placed {
                return Err("Solo trial cannot retain companion poses".into());
            }
            for (n, t) in self.spell_recasts[index(m)].iter().enumerate() {
                if *t > crate::companion_magic::definition(Spell::SUPPORTED[n + 2]).recast_bound() {
                    return Err("Companion spell cooldown exceeds bound".into());
                }
            }
            if !a.route_home.is_finite()
                || a.route_home.abs().max_element() > 1_000_000.
                || !a.placed && a.route_home != glam::Vec3::ZERO
                || !a.position.is_finite()
                || a.position.abs().max_element() > 1_000_000.
                || !a.heading.is_finite()
                || (!a.placed && (a.position != glam::Vec3::ZERO || a.heading != 0. || a.moving))
                || a.placed && self.scene == 0
            {
                return Err("Invalid companion pose".into());
            }

            if a.hp > cap.hp
                || a.mp > cap.mp
                || a.tp > 3000
                || a.melee_recast > 600
                || a.provoke_recast > 1800
                || a.cure_recast > companion_spell(self.shared_spells, Spell::Cure).recast_ticks
                || a.stone_recast > companion_spell(self.shared_spells, Spell::Stone).recast_bound()
                || a.swing != NONE && a.swing >= 30
            {
                return Err("Invalid companion resource/cooldown".into());
            }
            if a.swing != NONE
                && (a.hp == 0
                    || !c.party().is_active(m)
                    || self.order != Order::Assist
                    || round.is_none_or(|r| !r.active()))
            {
                return Err("Invalid pending companion melee".into());
            }
            if a.cast == NONE {
                if a.spell != 0 || a.heal_target != 0 {
                    return Err("Idle companion has a spell target".into());
                }
            } else {
                let s = Spell::decode(a.spell)?;
                if !(self.additional && s.additional())
                    && !(self.shared_spells && s.support())
                    && !(if self.tiered {
                        Spell::SUPPORTED.as_slice()
                    } else {
                        Spell::ALL.as_slice()
                    })
                    .contains(&s)
                {
                    return Err("Unsupported companion spell policy".into());
                }
                if s == Spell::Stoneskin && (!self.enhancing.enabled() || a.heal_target != m as u8)
                {
                    return Err(
                        "Saved companion Stoneskin lacks its self-cast progression record".into(),
                    );
                }
                let definition = companion_spell(self.shared_spells, s);
                let paid = definition.paid_cast(a.cast, self.spell_recast(m, s));
                // The two spells of the first toolkit keep their recast apart
                // from the cast.
                let longest = paid.unwrap_or(if s.legacy() {
                    definition.cast_bound()
                } else {
                    0
                });
                if a.cast >= longest
                    || !self.seats[index(m)].bound()
                        && !companion_spell(self.shared_spells, s).eligible(job(m), self.level)
                    || a.hp == 0
                    || !c.party().is_active(m)
                    || self.order != Order::Assist
                    || !s.friendly() && round.is_none_or(|r| !r.active())
                    || !s.friendly() && a.heal_target != 0
                    || s.friendly() && a.heal_target > 6
                    || AI_SPELLS.contains(&s) && (!self.ai_recasts_enabled || paid.is_none())
                {
                    return Err("Invalid companion cast state".into());
                }
            }
        }
        Ok(())
    }
    /// Character resources are compared independently of area-local poses.
    pub fn without_poses(mut self) -> Self {
        self.scene = 0;
        for a in &mut self.actors {
            a.placed = false;
            a.moving = false;
            a.position = glam::Vec3::ZERO;
            a.route_home = glam::Vec3::ZERO;
            a.heading = 0.;
        }
        self
    }
    pub fn arrive(&mut self) {
        self.cancel_actions();
        *self = self.without_poses();
        self.reset_encounter(0);
    }
    pub fn validate_scene(
        self,
        world: &crate::collision::CollisionWorld,
        scene: u64,
    ) -> Result<(), String> {
        if !self.used || self.scene == 0 {
            return Ok(());
        }
        if self.scene != scene {
            return Err("Companion poses belong to another area".into());
        }
        for a in self.actors.iter().filter(|a| a.placed) {
            let hit = world
                .ground(
                    glam::Vec2::new(a.position.x, a.position.z),
                    a.position.y + 0.1,
                )
                .ok_or("Companion floor is missing")?;
            if (hit.height - a.position.y).abs() > 0.1 || !world.can_stand(a.position, 0.3) {
                return Err("Companion pose is obstructed".into());
            }
        }
        Ok(())
    }
    /// Bounded local routing and live collision, using the same grounded motor.
    pub(crate) fn move_members(
        &mut self,
        world: &std::sync::Arc<crate::collision::CollisionWorld>,
        p: Party,
        context: Movement,
        bodies: &[crate::collision::BodyObstacle],
        navigation: &mut std::collections::BTreeMap<u8, (glam::Vec3, crate::navigation::Navigator)>,
    ) {
        use glam::{Vec2, Vec3, Vec3Swizzles};
        let Movement {
            scene,
            owner,
            enemy,
            enemy_reach,
            asleep,
            engaged,
        } = context;
        if !self.used {
            return;
        }
        if self.scene != scene {
            self.arrive();
            self.scene = scene;
            navigation.clear();
        }
        let offsets = [
            Vec3::new(-2., 0., 3.),
            Vec3::new(2., 0., 3.),
            Vec3::new(-2., 0., 6.),
            Vec3::new(2., 0., 6.),
            Vec3::new(-2., 0., 9.),
            Vec3::new(2., 0., 9.),
        ];
        // What the companions may still search this tick, for all of them.
        let mut work = crate::navigation::DETOUR_WORK;
        for m in p.members() {
            let i = index(m);
            if asleep[i] {
                self.actors[i].moving = false;
                continue;
            }
            let other_bodies = self
                .actors
                .iter()
                .enumerate()
                .filter(|(slot, a)| {
                    *slot != i && a.placed && a.hp > 0 && p.is_active(Member::ALL[*slot])
                })
                .map(|(_, a)| crate::collision::BodyObstacle {
                    feet: a.position,
                    radius: 0.3,
                    height: 1.8,
                })
                .collect::<Vec<_>>();
            let current = self.actors[i];
            let face = if Spell::decode(current.spell).is_ok_and(|s| s.friendly()) {
                if current.heal_target == 0 {
                    Some(owner)
                } else {
                    Some(
                        self.actor(
                            Member::decode(current.heal_target).expect("validated heal target"),
                        )
                        .position,
                    )
                }
            } else {
                enemy
            };
            // re834: the other seated alter egos (placed, standing) and this
            // one's formation leader: the alter ego seated before it, else
            // the master (LandSandBoat's follow-the-one-in-front).
            let seated = |slot: usize, a: &Actor| {
                self.seats[slot].bound() && a.placed && a.hp > 0 && p.is_active(Member::ALL[slot])
            };
            let trust_peers: Vec<(Vec3, bool)> = self
                .actors
                .iter()
                .enumerate()
                .filter(|(slot, b)| *slot != i && seated(*slot, b))
                .map(|(_, b)| (b.position, b.moving))
                .collect();
            let leader = self.actors[..i]
                .iter()
                .enumerate()
                .rev()
                .find(|(slot, b)| seated(*slot, b))
                .map(|(_, b)| b.position);
            let stalled = navigation.get(&(m as u8)).map_or(0, |e| e.1.stalled);
            let a = &mut self.actors[i];
            a.moving = false;
            let mut obstacles = bodies.to_vec();
            obstacles.extend(other_bodies);
            obstacles.push(crate::collision::BodyObstacle {
                feet: owner,
                radius: 0.3,
                height: 1.8,
            });
            // re833: an alter ego left far behind (stuck, or the master
            // warped) is placed beside the master again, as LandSandBoat
            // warps a Trust past its warp distance.
            // So is one that has got nowhere for a while, unless it is nearer
            // to the enemy than the master.
            let bound = self.seats[i].bound();
            let lost = navigation
                .get(&(m as u8))
                .is_some_and(|e| e.1.lost >= crate::trust_movement::LOST)
                && a.position.distance(owner) > 3.
                && enemy
                    .filter(|_| self.order == Order::Assist && engaged)
                    .is_none_or(|at| owner.distance(at) < a.position.distance(at));
            let warp = bound
                && a.placed
                && a.hp > 0
                && (lost || a.position.distance(owner) > crate::trust_movement::WARP_DISTANCE);
            if !a.placed || warp {
                let desired = owner + offsets[i];
                let candidates = std::iter::once(desired).chain((0..32).map(|n| {
                    let angle = n as f32 * std::f32::consts::TAU / 16.;
                    owner + Vec3::new(angle.cos(), 0., angle.sin()) * if n < 16 { 2. } else { 4. }
                }));
                let position = candidates
                    .filter_map(|pos| {
                        world
                            .ground(pos.xz(), owner.y + 1.)
                            .map(|g| Vec3::new(pos.x, g.height, pos.z))
                    })
                    .find(|pos| {
                        (pos.y - owner.y).abs() <= 1.
                            && world.can_stand(*pos, 0.3)
                            && !obstacles.iter().any(|b| b.blocks(*pos))
                    });
                if let Some(position) = position {
                    a.position = position;
                    a.route_home = position;
                    a.placed = true;
                    if let Some((_, navigator)) = navigation.get_mut(&(m as u8)) {
                        navigator.arrives();
                        navigator.through = None;
                    }
                } else if !warp {
                    continue;
                }
            }
            if self.order == Order::Assist {
                if let Some(target) = face {
                    let delta = target - a.position;
                    if delta.length_squared() > 0.0001 {
                        a.heading = delta.x.atan2(delta.z);
                    }
                }
            }
            if a.hp == 0 || self.order == Order::Hold || a.cast != NONE || a.swing != NONE {
                continue;
            }
            // One inside an object goes on to the far side of it first.
            if let Some((_, navigator)) = navigation.get_mut(&(m as u8)).filter(|_| bound) {
                if let Some((from, to)) = navigator.through {
                    const STEP: f32 = crate::collision::RUN_SPEED / 60.;
                    let whole = (to - from).xz().length().max(STEP);
                    let left = (to - a.position).xz();
                    if left.length() <= STEP || left.length() > whole + 1. {
                        if left.length() <= STEP {
                            a.position = to;
                        }
                        navigator.through = None;
                        navigator.arrives();
                    } else {
                        let at = a.position.xz() + left.normalize() * STEP;
                        let gone = 1. - (left.length() - STEP) / whole;
                        a.position =
                            Vec3::new(at.x, from.y + (to.y - from.y) * gone.clamp(0., 1.), at.y);
                        a.heading = (-left.x).atan2(-left.y);
                    }
                    a.moving = true;
                    continue;
                }
            }
            // re833: an alter ego moves by its Trust's movement type
            // (`crate::trust_movement`); the authored companions keep theirs.
            let stance = bound.then(|| crate::trust_movement::stance(self.seats[i]));
            let melee = self.order == Order::Assist
                && match stance {
                    Some(stance) => stance == crate::trust_movement::Stance::Melee,
                    None => matches!(job(m), Job::Monk | Job::Warrior | Job::Thief),
                };
            let fighting = match (stance, enemy) {
                (Some(stance), Some(at)) if self.order == Order::Assist && engaged => {
                    let ground = (&**world, owner.y.max(at.y) + 8.);
                    match crate::trust_movement::step_reaching(
                        &ground,
                        stance,
                        i,
                        a.position,
                        current.moving,
                        owner,
                        at,
                        enemy_reach,
                    ) {
                        crate::trust_movement::Step::Hold => {
                            // re834: LandSandBoat's declump: an alter ego
                            // standing within 1.5 of a still one sidesteps
                            // round the target.
                            match crate::trust_movement::declump(
                                &ground,
                                a.position,
                                at,
                                &trust_peers,
                            ) {
                                Some(side) => Some(side),
                                None => {
                                    let delta = at - a.position;
                                    if delta.length_squared() > 0.0001 {
                                        a.heading = delta.x.atan2(delta.z);
                                    }
                                    if let Some(e) = navigation.get_mut(&(m as u8)) {
                                        e.1.arrives();
                                    }
                                    continue;
                                }
                            }
                        }
                        // re834: one pressed against a peer on its way in
                        // (its step stalled) sidesteps round the target
                        // first, as the declump would move the other.
                        crate::trust_movement::Step::Goal(goal) => {
                            let blocked: Vec<(Vec3, bool)> =
                                trust_peers.iter().map(|(p, _)| (*p, false)).collect();
                            Some(
                                (stalled >= 6)
                                    .then(|| {
                                        crate::trust_movement::declump(
                                            &ground, a.position, at, &blocked,
                                        )
                                    })
                                    .flatten()
                                    .unwrap_or(goal),
                            )
                        }
                        crate::trust_movement::Step::Follow => None,
                    }
                }
                _ => None,
            };
            let formation = match (fighting, stance) {
                (None, Some(_)) => {
                    let first = leader.is_none();
                    match crate::trust_movement::formation(
                        a.position,
                        leader.unwrap_or(owner),
                        first,
                    ) {
                        Some(spot) => Some(spot),
                        None => {
                            // In formation: stand, facing the master.
                            let delta = owner - a.position;
                            if self.order != Order::Assist && delta.length_squared() > 0.0001 {
                                a.heading = delta.x.atan2(delta.z);
                            }
                            if let Some(e) = navigation.get_mut(&(m as u8)) {
                                e.1.arrives();
                            }
                            continue;
                        }
                    }
                }
                _ => None,
            };
            let desired = if let Some(goal) = fighting.or(formation) {
                goal
            } else if melee && stance.is_none() {
                enemy
                    .map(|pos| {
                        pos + Vec3::new(
                            (i as f32 * 1.1).cos() * 1.8,
                            0.,
                            (i as f32 * 1.1).sin() * 1.8,
                        )
                    })
                    .unwrap_or(owner + offsets[i])
            } else {
                owner + offsets[i]
            };
            let stand = |p: Vec3| {
                world
                    .ground(p.xz(), owner.y + 8.)
                    .map(|g| Vec3::new(p.x, g.height, p.z))
                    .filter(|pos| world.can_stand(*pos, 0.3))
            };
            // Gate N4: a melee companion whose own spot beside the enemy is
            // not standable (a wall, a pillar) tries the rest of the 1.8 ring
            // around it before falling back to the player, so it keeps
            // fighting an enemy that moved (it used to stand idle at the
            // player's side for the rest of the fight).
            let ring = |pos: Vec3| {
                (1..8).find_map(|k| {
                    let angle = i as f32 * 1.1 + k as f32 * std::f32::consts::TAU / 8.;
                    stand(pos + Vec3::new(angle.cos() * 1.8, 0., angle.sin() * 1.8))
                })
            };
            let mut goal = stand(desired)
                .or_else(|| enemy.filter(|_| melee && stance.is_none()).and_then(ring))
                .unwrap_or(owner);
            // re833: an alter ego steps straight (with side steps) where the
            // route graph has no waypoint, as a melee companion does.
            let direct = melee || stance.is_some();
            let far_goal = goal;
            if a.position.xz().distance(goal.xz()) > 10. {
                let look = a.position.xz() + (goal.xz() - a.position.xz()).normalize() * 10.;
                if let Some(hit) = world.ground(look, a.position.y + 8.) {
                    goal = Vec3::new(look.x, hit.height, look.y);
                }
            }
            if a.position.xz().distance(goal.xz()) < 0.5 {
                if let Some(e) = navigation.get_mut(&(m as u8)) {
                    e.1.arrives();
                }
                continue;
            }
            let entry = navigation.entry(m as u8).or_insert_with(|| {
                (
                    a.route_home,
                    crate::navigation::Navigator::new(world.clone(), a.route_home, vec![]),
                )
            });
            if entry.0 != a.route_home {
                *entry = (
                    a.route_home,
                    crate::navigation::Navigator::new(world.clone(), a.route_home, vec![]),
                );
            }
            // re833: and an alter ego's route graph moves with it when its
            // goal lies near the graph's edge.
            if entry.0.distance(a.position) > 10.
                || stance.is_some() && entry.0.distance(goal) > 14.
            {
                a.route_home = a.position;
                *entry = (
                    a.position,
                    crate::navigation::Navigator::new(world.clone(), a.position, vec![]),
                );
            }
            // Gate N4: with no route waypoint, a melee companion steps
            // straight at a nearby enemy goal (the collision step still
            // stops it at walls and bodies).
            let mut route = entry.1.waypoint(a.position, goal);
            // re834: an alter ego whose straight step has stayed blocked
            // with no route waypoint walks a detour round the obstacle
            // (a grid search over the collision, `navigation::detour`).
            if route.is_none() && stance.is_some() && (entry.1.stalled >= 6 || entry.1.detouring())
            {
                route = entry
                    .1
                    .detour_waypoint(a.position, far_goal, &obstacles, &mut work);
            }
            let routed = route.is_some();
            let next = match route {
                Some(next) => next,
                None if direct && a.position.distance(goal) <= 10. => goal,
                None if stance.is_some() => far_goal,
                None => continue,
            };
            let delta = next - a.position;
            let yaw = (-delta.x).atan2(-delta.z);
            // Gate N4: a melee companion blocked head-on (a body or wall
            // between it and its spot) tries a side step, so it is not
            // pinned beside the player for the rest of the fight.
            let turns: &[f32] = if direct {
                &[0., 0.8, -0.8, 1.6, -1.6]
            } else {
                &[0.]
            };
            let mut straight_off = false;
            let mut straight_blocked = false;
            for turn in turns {
                let mut actor = crate::collision::Player::new(a.position);
                actor.tick_with_obstacles(world, Vec2::Y, yaw + turn, 1. / 60., &obstacles);
                if !actor.motion.airborne() {
                    // re833: the straight step barely nearing its waypoint
                    // (a wall it slides along).
                    if *turn == 0. {
                        let near = |p: Vec3| p.xz().distance(next.xz());
                        straight_blocked = near(a.position) - near(actor.position) < 0.02;
                    }
                    a.moving = actor.position.distance_squared(a.position) > 0.000001;
                    a.position = actor.position;
                    a.heading = actor.heading;
                    if a.moving {
                        break;
                    }
                } else if *turn == 0. {
                    straight_off = true;
                }
            }
            if stance.is_some() {
                if let Some(entry) = navigation.get_mut(&(m as u8)) {
                    if straight_blocked || !a.moving {
                        entry.1.stalled = entry.1.stalled.saturating_add(1);
                    } else {
                        entry.1.stalled = 0;
                    }
                    entry.1.gets_nowhere(a.position);
                    // Held up by an object or a thin wall, it walks through.
                    if entry.1.stalled >= 6 && entry.1.stalled % 6 == 0 {
                        let taken = |p: Vec3| obstacles.iter().any(|b| b.blocks(p));
                        entry.1.through = [next, far_goal]
                            .into_iter()
                            .find_map(|to| {
                                crate::trust_movement::far_side(world, a.position, to, taken)
                            })
                            .map(|to| (a.position, to));
                    }
                }
            }
            let gap = far_goal.y - a.position.y;
            let ledge = straight_off && gap < -1.5 || !routed && straight_blocked && gap > 2.;
            if stance.is_none() || a.moving && !ledge {
                continue;
            }
            // re833: an alter ego whose way to a goal below runs off a
            // ledge drops down it (onto ground no lower than the goal's level),
            // as the master did; one below a ledge it cannot climb, with no
            // route up, is placed beside the master again (LandSandBoat
            // warps a Trust that cannot reach).
            if gap < -1.5 {
                let toward = (next - a.position).xz().normalize_or_zero();
                let landing = [0.35f32, 0.7, 1.0, 1.5].into_iter().find_map(|reach| {
                    [0f32, 0.5, -0.5, 1.0, -1.0].into_iter().find_map(|turn| {
                        let dir = Vec2::from_angle(turn).rotate(toward);
                        let at = a.position.xz() + dir * reach;
                        let top = world.ground(at, a.position.y + 0.5)?.height;
                        let land = Vec3::new(at.x, top, at.y);
                        (top < a.position.y - 1.
                            && top >= far_goal.y - 1.5
                            && world.can_stand(land, 0.3)
                            && !obstacles.iter().any(|b| b.blocks(land)))
                        .then_some(land)
                    })
                });
                if let Some(land) = landing {
                    let delta = land - a.position;
                    a.heading = (-delta.x).atan2(-delta.z);
                    a.position = land;
                    a.moving = true;
                }
            } else if gap > 2. && !routed && a.position.xz().distance(far_goal.xz()) > 3. {
                let beside = (0..16).find_map(|n| {
                    let angle = n as f32 * std::f32::consts::TAU / 16.;
                    let p = owner + Vec3::new(angle.cos(), 0., angle.sin()) * 2.;
                    world
                        .ground(p.xz(), owner.y + 1.)
                        .map(|g| Vec3::new(p.x, g.height, p.z))
                        .filter(|p| {
                            (p.y - owner.y).abs() <= 1.
                                && world.can_stand(*p, 0.3)
                                && !obstacles.iter().any(|b| b.blocks(*p))
                        })
                });
                if let Some(p) = beside.filter(|p| (p.y - a.position.y).abs() > 2.) {
                    a.position = p;
                    a.route_home = p;
                    a.moving = true;
                }
            }
        }
    }
    pub fn healing_reach(
        self,
        world: &crate::collision::CollisionWorld,
        p: Party,
        owner: glam::Vec3,
    ) -> [[bool; 7]; 6] {
        Member::ALL.map(|m| {
            let a = self.actor(m);
            std::array::from_fn(|i| {
                let target = if i == 0 {
                    Some(owner)
                } else {
                    let member = Member::ALL[i - 1];
                    let b = self.actor(member);
                    (p.is_active(member) && b.placed).then_some(b.position)
                };
                a.placed
                    && target.is_some_and(|pos| {
                        a.position.distance(pos) <= crate::spellbook::STARTER_RANGE_METRES
                            && world
                                .segment_hit(a.position + glam::Vec3::Y, pos + glam::Vec3::Y)
                                .is_none()
                    })
            })
        })
    }
    /// Which members can act on the enemy at `enemy`: a caster within its
    /// spell range, any other within `melee_reach`
    /// (`crate::monster_size::melee_reach`).
    pub fn action_reach(self, p: Party, enemy: Option<glam::Vec3>, melee_reach: f32) -> [bool; 6] {
        Member::ALL.map(|m| {
            let a = self.actor(m);
            p.is_active(m)
                && a.placed
                && enemy.is_some_and(|pos| {
                    a.position.distance(pos)
                        // re824: an alter ego's own job decides its reach.
                        <= if matches!(self.seat_job(m), Job::BlackMage | Job::RedMage) {
                            crate::spellbook::STARTER_RANGE_METRES
                        } else {
                            melee_reach
                        }
                })
        })
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        assert!(
            !self.absorption.enabled()
                && !self.enhancing.enabled()
                && !self.attributes.enabled()
                && !self.race_attributes.enabled()
                && !self.physical.enabled(),
            "Absorption needs its separate SKN1 record"
        );
        assert!(
            !self.additional
                && !self.recovery_used()
                && !self.shared_spells
                && !self.tiered
                && !self.status_recovery
                && self.status_recasts.iter().flatten().all(|t| *t == 0)
                && self.support_recasts.iter().all(|t| *t == 0)
                && self.spell_recasts.iter().flatten().all(|t| *t == 0),
            "Companion recovery/shared/status magic needs a separate save record"
        );
        let mut b = [0; RECORD_SIZE];
        if !self.used {
            return b;
        }
        b[..8].copy_from_slice(b"FFXIPBT1");
        b[8] = self.level;
        b[9] = self.order as u8;
        b[10..12].copy_from_slice(&self.player_threat.to_le_bytes());
        b[12..16].copy_from_slice(&self.target.to_le_bytes());
        b[16..24].copy_from_slice(&identity().to_le_bytes());
        b[24..32].copy_from_slice(&self.scene.to_le_bytes());
        for (i, a) in self.actors.iter().enumerate() {
            let r = &mut b[32 + i * 52..32 + (i + 1) * 52];
            for (n, v) in [
                a.hp,
                a.mp,
                a.tp,
                a.threat,
                a.melee_recast,
                a.swing,
                a.cure_recast,
                a.stone_recast,
                a.provoke_recast,
                a.cast,
            ]
            .into_iter()
            .enumerate()
            {
                r[n * 2..n * 2 + 2].copy_from_slice(&v.to_le_bytes());
            }
            r[20] = u8::try_from(a.spell).expect("legacy companion spell ID");
            r[21] = a.heal_target;
            r[22] = u8::from(a.placed);
            r[23] = u8::from(a.moving);
            for (n, v) in a.route_home.to_array().into_iter().enumerate() {
                r[40 + n * 4..44 + n * 4].copy_from_slice(&v.to_le_bytes());
            }
            for (n, v) in a
                .position
                .to_array()
                .into_iter()
                .chain([a.heading])
                .enumerate()
            {
                r[24 + n * 4..28 + n * 4].copy_from_slice(&v.to_le_bytes());
            }
        }
        b
    }
    pub fn decode(
        b: &[u8],
        c: Career,
        round: Option<crate::practice::Round>,
    ) -> Result<Self, String> {
        Self::decode_inner(b, c, round, None, None)
    }
    pub fn decode_with_recovery(
        b: &[u8],
        c: Career,
        round: Option<crate::practice::Round>,
        recovery: &[u8],
    ) -> Result<Self, String> {
        Self::decode_inner(b, c, round, Some(recovery), None)
    }
    pub fn decode_with_toolkit(
        b: &[u8],
        c: Career,
        round: Option<crate::practice::Round>,
        recovery: &[u8],
        toolkit: &[u8],
    ) -> Result<Self, String> {
        Self::decode_inner(b, c, round, Some(recovery), Some(toolkit))
    }
    pub fn decode_with_status_recovery(
        b: &[u8],
        c: Career,
        round: Option<crate::practice::Round>,
        recovery: &[u8],
        toolkit: &[u8],
        status_recovery: &[u8],
    ) -> Result<Self, String> {
        let mut state = Self::decode_with_toolkit(b, c, round, recovery, toolkit)?;
        state.restore_status_recovery(status_recovery)?;
        state.validate(c, round)?;
        Ok(state)
    }
    fn decode_inner(
        b: &[u8],
        c: Career,
        round: Option<crate::practice::Round>,
        recovery: Option<&[u8]>,
        toolkit: Option<&[u8]>,
    ) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Companion battle extent mismatch".into());
        }
        if b == [0; RECORD_SIZE] {
            let mut empty = Self::default();
            if let Some(b) = recovery {
                empty.restore_recovery(b)?;
            }
            if let Some(b) = toolkit {
                empty.restore_toolkit(b)?;
            }
            empty.validate(c, round)?;
            return Ok(empty);
        }
        if &b[..8] != b"FFXIPBT1" || b[16..24] != identity().to_le_bytes() {
            return Err("Unknown companion battle revision".into());
        }
        let n = |r: &[u8], i: usize| u16::from_le_bytes(r[i * 2..i * 2 + 2].try_into().unwrap());
        let mut s = Self {
            used: true,
            level: b[8],
            order: Order::decode(b[9])?,
            player_threat: n(b, 5),
            scene: u64::from_le_bytes(b[24..32].try_into().unwrap()),
            target: u32::from_le_bytes(b[12..16].try_into().unwrap()),
            ..Self::default()
        };
        for (i, a) in s.actors.iter_mut().enumerate() {
            let r = &b[32 + i * 52..32 + (i + 1) * 52];
            if r[22] > 1 || r[23] > 1 {
                return Err("Companion reserved bytes".into());
            }
            *a = Actor {
                hp: n(r, 0),
                mp: n(r, 1),
                tp: n(r, 2),
                threat: n(r, 3),
                melee_recast: n(r, 4),
                swing: n(r, 5),
                cure_recast: n(r, 6),
                stone_recast: n(r, 7),
                provoke_recast: n(r, 8),
                cast: n(r, 9),
                spell: u16::from(r[20]),
                heal_target: r[21],
                placed: r[22] == 1,
                moving: r[23] == 1,
                position: glam::Vec3::from_array(
                    [24, 28, 32].map(|n| f32::from_le_bytes(r[n..n + 4].try_into().unwrap())),
                ),
                heading: f32::from_le_bytes(r[36..40].try_into().unwrap()),
                route_home: glam::Vec3::from_array(
                    [40, 44, 48].map(|n| f32::from_le_bytes(r[n..n + 4].try_into().unwrap())),
                ),
            };
        }
        if let Some(b) = recovery {
            s.restore_recovery(b)?;
        }
        if let Some(b) = toolkit {
            s.restore_toolkit(b)?;
        }
        if (1..=crate::post75::MAX_LEVEL).contains(&s.level) {
            s.lower_to_caps();
        }
        s.validate(c, round)?;
        Ok(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn samurai_tp_deposit_accepts_only_real_capacity_on_a_living_placed_actor() {
        let member = Member::SanDoriaHealer;
        let mut c =
            Career::start_campaign(Job::Warrior, crate::campaign::Campaign::SanDoria).unwrap();
        c.recruit_companion(member).unwrap();
        let mut state = State::adopt(c).unwrap();
        assert_eq!(state.grant_tp(member, 1000), 0);
        state.actors[index(member)].placed = true;
        state.actors[index(member)].tp = 2950;
        assert_eq!(state.grant_tp(member, 1000), 50);
        assert_eq!(state.actor(member).tp, 3000);
        assert_eq!(state.grant_tp(member, 1), 0);
        state.actors[index(member)].hp = 0;
        state.actors[index(member)].tp = 0;
        assert_eq!(state.grant_tp(member, 1000), 0);
        assert_eq!(state.actor(member).tp, 0);
    }

    #[test]
    fn solo_player_curse_is_valid_without_permitting_unused_companion_state() {
        let career =
            Career::start_campaign(Job::Warrior, crate::campaign::Campaign::SanDoria).unwrap();
        let mut state = State::default();
        state.apply_combat_curse(0);
        assert!(!state.used());
        state.validate(career, None).unwrap();
        state.apply_combat_curse(1);
        assert!(state.validate(career, None).is_err());
    }
    #[test]
    fn companion_profiles_71_through75_keep_actual_level_resources_and_restart() {
        for level in 71..=75 {
            for member in Member::ALL {
                let c = career(member, level);
                assert_eq!(
                    c.progress(job(member), crate::job_content::rules_for(c).unwrap())
                        .unwrap()
                        .level,
                    level,
                );
                assert_eq!(caps(member, level), crate::resources::caps(c));
            }
            let mut c = career(Member::SanDoriaGuardian, level);
            for member in Member::ALL {
                c.recruit_companion(member).unwrap();
            }
            let state = State::adopt(c).unwrap();
            assert_eq!(state.level(), level);
            state.validate(c, None).unwrap();
            assert_eq!(State::decode(&state.encode(), c, None).unwrap(), state);
        }
    }
    pub(super) fn setup() -> (Career, State, crate::practice::Round) {
        let mut c =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(5)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        for m in Member::ALL {
            c.recruit_companion(m).unwrap();
        }
        for m in Member::ALL[..5].iter().copied() {
            c.invite_companion(m).unwrap();
        }
        let mut state = State::adopt(c).unwrap();
        state.scene = crate::nation_mission::DAVOI_SCENE;
        for a in &mut state.actors {
            a.placed = true;
        }
        let round = crate::practice::Round::for_career(
            crate::practice::Opponent::Area(0x01095006),
            crate::resources::caps(c).hp,
            c,
        )
        .unwrap();
        (c, state, round)
    }
    fn tiered_setup() -> (Career, State, crate::practice::Round) {
        let (mut c, _, _) = setup();
        let prior = c
            .progress(Job::Warrior, crate::job_content::rules_for(c).unwrap())
            .unwrap()
            .total_xp;
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap()
                - prior,
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        let mut s = State::adopt(c).unwrap();
        s.adopt_tiered_magic().unwrap();
        s.scene = crate::nation_mission::DAVOI_SCENE;
        for a in &mut s.actors {
            a.placed = true;
        }
        let healer = Member::SanDoriaHealer;
        s.actors[index(healer)].mp = s.member_caps(healer).mp;
        let r = crate::practice::Round::for_career(
            crate::practice::Opponent::Area(0x01095006),
            crate::resources::caps(c).hp,
            c,
        )
        .unwrap();
        (c, s, r)
    }
    fn tempo_step(
        c: Career,
        state: &mut State,
        round: Option<&mut crate::practice::Round>,
        hp: &mut u16,
        book: &mut crate::bard_tempo::Book,
        capture: crate::bard_tempo::Capture,
    ) -> Vec<Event> {
        state
            .tick_with_healing_tempo(
                c.party(),
                round,
                ([false; 6], [[true; 7]; 6], [false; 7]),
                ActionRules {
                    blocked: [false; 6],
                    legacy_payload: false,
                    fallback_cycle_percent: [100; 6],
                },
                hp,
                1000,
                None,
                None,
                None,
                Some(TempoRules {
                    ward_haste: [0; 7],
                    receipts: book,
                    capture: [capture; 7],
                }),
            )
            .unwrap()
    }
    #[test]
    fn companion_tempo_dictionary_and_borrowed_guards_preserve_physical_aliases() {
        let subjects = [
            Spell::Cure,
            Spell::Stone,
            Spell::CureII,
            Spell::CureIII,
            Spell::CureIV,
            Spell::CureV,
            Spell::Fire,
            Spell::FireII,
            Spell::FireIII,
            Spell::FireIV,
            Spell::Blizzard,
            Spell::BlizzardII,
            Spell::BlizzardIII,
            Spell::BlizzardIV,
            Spell::Aero,
            Spell::AeroII,
            Spell::AeroIII,
            Spell::AeroIV,
            Spell::StoneII,
            Spell::StoneIII,
            Spell::StoneIV,
            Spell::Thunder,
            Spell::ThunderII,
            Spell::ThunderIII,
            Spell::ThunderIV,
            Spell::Water,
            Spell::WaterII,
            Spell::WaterIII,
            Spell::WaterIV,
            Spell::Raise,
            Spell::RaiseII,
            Spell::Cura,
            Spell::Curaga,
            Spell::CuragaII,
            Spell::CuragaIII,
            Spell::CuragaIV,
            Spell::Protect,
            Spell::Stoneskin,
            Spell::Paralyna,
            Spell::Silena,
            Spell::Poisona,
            Spell::Blindna,
            Spell::Stona,
            Spell::Viruna,
            Spell::Cursna,
            Spell::Esuna,
            Spell::Erase,
            Spell::Sacrifice,
        ];
        for (slot, subject) in subjects.into_iter().enumerate() {
            assert_eq!(companion_slot(subject), Some(slot as u8));
        }
        for subject in Spell::EXTENDED.into_iter().filter(|s| s.support()) {
            assert_eq!(companion_slot(subject), Some(36));
        }
        assert_eq!(companion_slot(Spell::Drain), None);
        let (_, mut state, _) = tiered_setup();
        let healer = Member::SanDoriaHealer;
        let before = state;
        for slot in 0..48 {
            assert_eq!(state.tempo_spell_raw(healer, slot), Some(0));
        }
        assert_eq!(state.tempo_spell_raw(healer, 48), None);
        assert_eq!(state, before, "borrowed probes never adopt content");
        // Analytic paid-clock fixtures isolate exact alias and clear boundaries;
        // these calls do not claim spell acquisition or an AI payment.
        state.start_recast(healer, Spell::ProtectIII, 330);
        assert_eq!(state.tempo_spell_raw(healer, 36), Some(330));
        assert_eq!(state.spell_recast(healer, Spell::Haste), 330);
        use crate::bard_tempo::{Book, Capture, Channel};
        let channel = Channel::CompanionSpell {
            member: healer,
            slot: 36,
        };
        let mut book = Book::default();
        book.adopt();
        assert!(book
            .capture(
                channel,
                330,
                Spell::ProtectIII as u16,
                Capture {
                    native: 0,
                    march: 43
                },
                0
            )
            .unwrap());
        let prior = book;
        assert!(book
            .capture(
                channel,
                1200,
                Spell::Haste as u16,
                Capture {
                    native: 0,
                    march: 43
                },
                0
            )
            .is_err());
        assert_eq!(book, prior, "all support subjects share one receipt");
        assert_eq!(
            book.receipt(channel).unwrap().subject,
            Spell::ProtectIII as u16
        );
        let paid = state;
        assert!(state
            .tempo_clear_spell(healer, 36, Spell::Cure, 330)
            .is_err());
        assert!(!state
            .tempo_clear_spell(healer, 36, Spell::ProtectIII, 329)
            .unwrap());
        assert_eq!(state, paid);
        assert!(state
            .tempo_clear_spell(healer, 36, Spell::ProtectIII, 330)
            .unwrap());
        assert_eq!(state.spell_recast(healer, Spell::Haste), 0);
        state.start_recast(healer, Spell::Stoneskin, 0);
        assert!(state
            .tempo_clear_spell(healer, 37, Spell::Stoneskin, 1800)
            .unwrap());
        assert_eq!(
            state.enhancing.recast(healer),
            0,
            "clear never restarts Stoneskin"
        );
    }
    #[test]
    fn companion_tempo_zero_capture_keeps_exact_legacy_actions_and_clocks() {
        let (c, mut old, mut old_round) = setup();
        old.actors[index(Member::SanDoriaHealer)].mp = old.member_caps(Member::SanDoriaHealer).mp;
        let mut next = old;
        let mut next_round = old_round;
        let (mut old_hp, mut next_hp) = (100, 100);
        let mut book = crate::bard_tempo::Book::default();
        assert!(book.adopt());
        let mut saw_cure = false;
        for _ in 0..160 {
            let events = old.tick(
                c.party(),
                Some(&mut old_round),
                [false; 6],
                [[true; 7]; 6],
                &mut old_hp,
                1000,
            );
            let accelerated = tempo_step(
                c,
                &mut next,
                Some(&mut next_round),
                &mut next_hp,
                &mut book,
                crate::bard_tempo::Capture {
                    native: 0,
                    march: 0,
                },
            );
            saw_cure |= events.contains(&Event::Cast(Member::SanDoriaHealer, Spell::Cure));
            assert_eq!(events, accelerated);
            assert_eq!(old, next);
            assert_eq!(old_round, next_round);
            assert_eq!(old_hp, next_hp);
            assert_eq!(book.receipts().count(), 0);
        }
        assert!(saw_cure);
    }
    #[test]
    fn companion_tempo_actual_cure_matures_without_changing_pending_base_proof() {
        use crate::bard_tempo::{Book, Capture, Channel};
        let (c, mut state, _) = setup();
        let healer = Member::SanDoriaHealer;
        for actor in &mut state.actors {
            actor.mp = 0;
        }
        state.actors[index(healer)].mp = state.member_caps(healer).mp;
        let mut hp = 100;
        let mut book = Book::default();
        book.adopt();
        let capture = Capture {
            native: 0,
            march: 43,
        };
        let channel = Channel::CompanionSpell {
            member: healer,
            slot: 0,
        };
        let mp = state.actor(healer).mp;
        assert!(tempo_step(c, &mut state, None, &mut hp, &mut book, capture)
            .contains(&Event::Cast(healer, Spell::Cure)));
        assert_eq!(state.actor(healer).mp, mp - Spell::Cure.definition().mp);
        assert_eq!(state.spell_recast(healer, Spell::Cure), 300);
        assert_eq!(book.effective_remaining(channel), Some(171));
        for elapsed in 1..=120 {
            tempo_step(c, &mut state, None, &mut hp, &mut book, capture);
            assert_eq!(state.spell_recast(healer, Spell::Cure), 300 - elapsed);
            state.validate(c, None).unwrap();
        }
        assert!(state.tempo_pending_cast(healer).is_none());
        hp = 1000;
        for _ in 120..170 {
            tempo_step(c, &mut state, None, &mut hp, &mut book, capture);
        }
        assert_eq!(book.effective_remaining(channel), Some(1));
        assert_eq!(state.spell_recast(healer, Spell::Cure), 130);
        tempo_step(c, &mut state, None, &mut hp, &mut book, capture);
        assert_eq!(state.spell_recast(healer, Spell::Cure), 0);
        assert!(book.receipt(channel).is_none());
        hp = 100;
        assert!(tempo_step(
            c,
            &mut state,
            None,
            &mut hp,
            &mut book,
            Capture {
                native: 0,
                march: 0
            }
        )
        .contains(&Event::Cast(healer, Spell::Cure)));
        assert_eq!(state.spell_recast(healer, Spell::Cure), 300);
        assert!(book.receipt(channel).is_none());
    }
    #[test]
    fn companion_tempo_mature_receipt_waits_for_other_paid_cast_then_damage_cancels_without_refund()
    {
        use crate::bard_tempo::{Book, Capture, Channel};
        let (c, mut state, _) = tiered_setup();
        let healer = Member::SanDoriaHealer;
        for actor in &mut state.actors {
            actor.mp = 0;
        }
        state.actors[index(healer)].mp = state.member_caps(healer).mp;
        let mut hp = 400;
        let mut book = Book::default();
        book.adopt();
        let capture = Capture {
            native: 0,
            march: 43,
        };
        let first = Channel::CompanionSpell {
            member: healer,
            slot: 4,
        };
        let second = Channel::CompanionSpell {
            member: healer,
            slot: 3,
        };
        assert!(tempo_step(c, &mut state, None, &mut hp, &mut book, capture)
            .contains(&Event::Cast(healer, Spell::CureIV)));
        for _ in 0..150 {
            tempo_step(c, &mut state, None, &mut hp, &mut book, capture);
        }
        hp = 400;
        assert!(tempo_step(c, &mut state, None, &mut hp, &mut book, capture)
            .contains(&Event::Cast(healer, Spell::CureIII)));
        for _ in 0..122 {
            tempo_step(c, &mut state, None, &mut hp, &mut book, capture);
        }
        assert_eq!(book.effective_remaining(first), Some(0));
        assert_eq!(
            state.tempo_pending_cast(healer),
            Some((3, Spell::CureIII, 122))
        );
        assert_eq!(state.spell_recast(healer, Spell::CureIV), 207);
        let held = state;
        assert!(!state
            .tempo_clear_spell(healer, 4, Spell::CureIV, 207)
            .unwrap());
        assert_eq!(state, held);
        state.validate(c, None).unwrap();
        let paid_mp = state.actor(healer).mp;
        let second_clock = state.spell_recast(healer, Spell::CureIII);
        assert!(matches!(state.hurt(healer, 1), Event::Hurt(_, 1)));
        state.normalize_tempo_member(healer, &mut book).unwrap();
        assert_eq!(state.actor(healer).mp, paid_mp);
        assert_eq!(state.spell_recast(healer, Spell::CureIV), 0);
        assert!(book.receipt(first).is_none());
        assert_eq!(state.spell_recast(healer, Spell::CureIII), second_clock);
        assert!(book.receipt(second).is_some());
        state.validate(c, None).unwrap();
    }
    #[test]
    fn companion_tempo_actual_stone_restarts_at_maturity_through_legacy_readiness() {
        use crate::bard_tempo::{Book, Capture, Channel};
        fn step(
            c: Career,
            state: &mut State,
            round: &mut crate::practice::Round,
            hp: &mut u16,
            book: &mut Book,
        ) -> Vec<Event> {
            let mut reach = [false; 6];
            reach[index(Member::SanDoriaMage)] = true;
            state
                .tick_with_healing_tempo(
                    c.party(),
                    Some(round),
                    (reach, [[true; 7]; 6], [false; 7]),
                    ActionRules {
                        blocked: [false; 6],
                        legacy_payload: false,
                        fallback_cycle_percent: [100; 6],
                    },
                    hp,
                    1000,
                    None,
                    None,
                    None,
                    Some(TempoRules {
                        ward_haste: [0; 7],
                        receipts: book,
                        capture: [Capture {
                            native: 0,
                            march: 43,
                        }; 7],
                    }),
                )
                .unwrap()
        }
        let (c, mut state, mut round) = setup();
        let mage = Member::SanDoriaMage;
        for actor in &mut state.actors {
            actor.mp = 0;
        }
        state.actors[index(mage)].mp = state.member_caps(mage).mp;
        // Existing paid melee recovery isolates Stone readiness from a new pose.
        state.actors[index(mage)].melee_recast = 600;
        let mut hp = 1000;
        let mut book = Book::default();
        book.adopt();
        let mp = state.actor(mage).mp;
        let channel = Channel::CompanionSpell {
            member: mage,
            slot: 1,
        };
        assert!(step(c, &mut state, &mut round, &mut hp, &mut book)
            .contains(&Event::Cast(mage, Spell::Stone)));
        assert_eq!(state.actor(mage).mp, mp - Spell::Stone.definition().mp);
        assert_eq!(book.effective_remaining(channel), Some(68));
        for _ in 0..67 {
            assert!(!step(c, &mut state, &mut round, &mut hp, &mut book)
                .contains(&Event::Cast(mage, Spell::Stone)));
        }
        assert_eq!(state.actor(mage).stone_recast, 53);
        assert_eq!(book.effective_remaining(channel), Some(1));
        assert!(step(c, &mut state, &mut round, &mut hp, &mut book)
            .contains(&Event::Cast(mage, Spell::Stone)));
        assert_eq!(state.actor(mage).stone_recast, 120);
        assert_eq!(state.actor(mage).mp, mp - 2 * Spell::Stone.definition().mp);
        assert_eq!(book.receipt(channel).unwrap().observed_remaining, 120);
        state.validate(c, Some(round)).unwrap();
    }
    #[test]
    fn companion_tempo_paralyzed_spell_has_no_payment_but_melee_keeps_paid_recovery() {
        use crate::{
            bard_tempo::{Book, Capture, Channel},
            friendly_afflictions::{Action, Effect, Field},
        };
        fn force(rng: &mut crate::melee_skills::State) {
            loop {
                let mut probe = *rng;
                if probe.roll(crate::friendly_afflictions::CHANCE_PERCENT) {
                    break;
                }
                rng.roll(100);
            }
        }
        let (c, mut state, mut round) = tiered_setup();
        let healer = Member::SanDoriaHealer;
        for actor in &mut state.actors {
            actor.mp = 0;
        }
        state.actors[index(healer)].mp = state.member_caps(healer).mp;
        let mp = state.actor(healer).mp;
        let mut field = Field::default();
        field.adopt(c, true).unwrap();
        let mut rng = crate::melee_skills::State::default();
        rng.adopt(c, [0; 4]).unwrap();
        field.apply(healer as u8, Effect::Paralyze, 600);
        force(&mut rng);
        let mut book = Book::default();
        book.adopt();
        let mut hp = 400;
        let events = state
            .tick_with_healing_tempo(
                c.party(),
                Some(&mut round),
                ([false; 6], [[true; 7]; 6], [false; 7]),
                ActionRules {
                    blocked: [false; 6],
                    legacy_payload: false,
                    fallback_cycle_percent: [100; 6],
                },
                &mut hp,
                1000,
                None,
                Some((&mut field, &mut rng)),
                None,
                Some(TempoRules {
                    ward_haste: [0; 7],
                    receipts: &mut book,
                    capture: [Capture {
                        native: 0,
                        march: 43,
                    }; 7],
                }),
            )
            .unwrap();
        assert!(events.contains(&Event::Paralyzed(healer, Action::Spell)));
        assert_eq!(state.actor(healer).mp, mp);
        assert_eq!(state.spell_recast(healer, Spell::CureIV), 0);
        assert_eq!(book.receipts().count(), 0);

        let (c, mut state, mut round) = setup();
        let guardian = Member::SanDoriaGuardian;
        for actor in &mut state.actors {
            actor.mp = 0;
        }
        state.actors[index(guardian)].provoke_recast = 100;
        let mut reach = [false; 6];
        reach[index(guardian)] = true;
        let mut field = Field::default();
        field.adopt(c, true).unwrap();
        let mut rng = crate::melee_skills::State::default();
        rng.adopt(c, [0; 4]).unwrap();
        field.apply(guardian as u8, Effect::Paralyze, 600);
        force(&mut rng);
        let mut book = Book::default();
        book.adopt();
        hp = 1000;
        let events = state
            .tick_with_healing_tempo(
                c.party(),
                Some(&mut round),
                (reach, [[true; 7]; 6], [false; 7]),
                ActionRules {
                    blocked: [false; 6],
                    legacy_payload: false,
                    fallback_cycle_percent: [100; 6],
                },
                &mut hp,
                1000,
                None,
                Some((&mut field, &mut rng)),
                None,
                Some(TempoRules {
                    ward_haste: [0; 7],
                    receipts: &mut book,
                    capture: [Capture {
                        native: 0,
                        march: 43,
                    }; 7],
                }),
            )
            .unwrap();
        assert!(events.contains(&Event::Paralyzed(guardian, Action::Melee)));
        let receipt = book.receipt(Channel::CompanionMelee(guardian)).unwrap();
        assert_eq!(
            receipt.base_paid,
            u32::from(loadout(guardian, state.level).1)
        );
        assert_eq!(receipt.observed_remaining, receipt.base_paid);
        assert_eq!(state.tempo_melee_raw(guardian), receipt.base_paid as u16);
        assert_eq!(state.actor(guardian).swing, NONE);
        assert_eq!(
            receipt.companion_proof(),
            crate::bard_tempo::CompanionMeleeProof {
                level: 5,
                native_effect: 0,
                cycle_percent: 100,
            }
        );
        assert_eq!(
            state.actor(guardian).provoke_recast,
            99,
            "ability clock is unchanged"
        );
    }
    #[test]
    fn companion_tempo_melee_proof_reconstructs_historical_level_and_rejects_corruption() {
        use crate::bard_tempo::{Book, Capture, Channel, CompanionMeleeProof};
        let member = Member::SanDoriaVanguard;
        let proof = CompanionMeleeProof {
            level: 5,
            native_effect: 15,
            cycle_percent: 100,
        };
        let (base, hands) = tempo_melee_base(member, proof).unwrap();
        assert_eq!(hands, 2);
        let (_, historical_cycle, _) = loadout(member, 5);
        assert_eq!(
            base,
            crate::equipment_mods::hasted_cycle_value(historical_cycle, 15)
        );
        let later = CompanionMeleeProof { level: 50, ..proof };
        assert_ne!(tempo_melee_base(member, later).unwrap().0, base);
        for invalid in [
            CompanionMeleeProof { level: 0, ..proof },
            CompanionMeleeProof {
                level: 100,
                ..proof
            },
            CompanionMeleeProof {
                native_effect: 44,
                ..proof
            },
            CompanionMeleeProof {
                cycle_percent: 0,
                ..proof
            },
        ] {
            assert!(tempo_melee_base(member, invalid).is_none());
        }
        assert!(tempo_melee_base(Member::SanDoriaHealer, proof).is_none());
        let mut book = Book::default();
        book.adopt();
        let capture = Capture {
            native: 15,
            march: 20,
        };
        let empty = book;
        assert!(book
            .capture_companion_melee(member, u32::from(base) + 1, capture, 2, proof)
            .is_err());
        assert_eq!(book, empty);
        assert!(book
            .capture_companion_melee(member, u32::from(base), capture, 1, proof)
            .is_err());
        assert_eq!(book, empty);
        assert!(book
            .capture_companion_melee(member, u32::from(base), capture, 2, proof)
            .unwrap());
        let channel = Channel::CompanionMelee(member);
        assert_eq!(book.receipt(channel).unwrap().companion_proof(), proof);
        // An analytical historical paid clock is retained across a later level;
        // its receipt authenticates level5 rather than borrowing today's level50.
        let (_, mut state, _) = tiered_setup();
        assert_eq!(state.level(), 50);
        state.actors[index(member)].melee_recast = base;
        state.normalize_tempo_member(member, &mut book).unwrap();
        assert_eq!(book.receipt(channel).unwrap().base_paid, u32::from(base));
        assert_eq!(book.receipt(channel).unwrap().companion_proof(), proof);
    }
    #[test]
    fn companion_tempo_current_native_ward_bridge_matches_stable_legacy_rounding() {
        let member = Member::SanDoriaMage;
        let mut book = crate::bard_tempo::Book::default();
        for (native, ward, slow, expected_percent) in [
            (0, 15, 100, 85),
            (0, 15, 115, 97),
            (15, 25, 115, 101),
            (15, 15, 115, 115),
            (15, 10, 100, 100),
            (0, 43, 140, 79),
        ] {
            let mut ward_haste = [0; 7];
            ward_haste[member as usize] = ward;
            let rules = TempoRules {
                receipts: &mut book,
                capture: [crate::bard_tempo::Capture::default(); 7],
                ward_haste,
            };
            assert_eq!(
                rules.final_cycle_percent(member, native, slow),
                expected_percent
            );
            let proof = crate::bard_tempo::CompanionMeleeProof {
                level: 50,
                native_effect: native as u8,
                cycle_percent: expected_percent as u8,
            };
            let (_, raw_cycle, hands) = loadout(member, 50);
            let legacy = u32::from(crate::equipment_mods::hasted_cycle_value(raw_cycle, native))
                * u32::from(expected_percent)
                / 100;
            assert_eq!(
                tempo_melee_base(member, proof),
                Some((legacy as u16, hands))
            );
        }
    }
    #[test]
    fn companion_tempo_same_tick_haste_release_refreshes_later_spell_and_melee_payment() {
        use crate::bard_tempo::{Book, Capture, Channel};
        fn step(f: &mut SealFixture, book: &mut Book, reach: [bool; 6]) -> Vec<Event> {
            f.abilities.tick();
            let attributes = f.s.attributes.enabled();
            let mut capture = [Capture {
                native: 0,
                march: 20,
            }; 7];
            let mut ward_haste = [0; 7];
            // At frame start the later mage has only Ward10. The earlier healer
            // completes Haste15 during the actual producer loop below.
            capture[Member::SanDoriaMage as usize].native = 10;
            ward_haste[Member::SanDoriaMage as usize] = 10;
            f.s.tick_with_healing_tempo(
                f.c.party(),
                Some(&mut f.r),
                (reach, [[true; 7]; 6], [false; 7]),
                ActionRules {
                    blocked: [false; 6],
                    legacy_payload: false,
                    fallback_cycle_percent: [100; 6],
                },
                &mut f.hp,
                1000,
                None,
                Some((&mut f.field, &mut f.rng)),
                Some(HealingRules {
                    bard_attributes: [[0; 7]; 7],
                    career: f.c,
                    stoneskin: false,
                    attributes,
                    support_ai: true,
                    abilities: &mut f.abilities,
                    effects: &mut f.effects,
                    player_mp: &mut f.player_mp,
                    player_mp_cap: f.player_mp_cap,
                    area_reach: f.area,
                    summoner_magic_attack: [0; 7],
                }),
                Some(TempoRules {
                    receipts: book,
                    capture,
                    ward_haste,
                }),
            )
            .unwrap()
        }
        for spell_payment in [false, true] {
            let mut f = SealFixture::new();
            let caster = Member::SanDoriaHealer;
            let mage = Member::SanDoriaMage;
            f.hp = 1000;
            f.player_mp = 0;
            f.player_mp_cap = 0;
            for actor in &mut f.s.actors {
                actor.mp = 0;
            }
            f.s.actors[index(caster)].mp = f.s.member_caps(caster).mp;
            for slot in 0..=6 {
                f.effects.apply(slot, Spell::ProtectIII);
                f.effects.apply(slot, Spell::ShellIII);
                if slot < mage as u8 {
                    f.effects.apply(slot, Spell::Haste);
                }
            }
            let mut book = Book::default();
            book.adopt();
            assert!(
                step(&mut f, &mut book, [false; 6]).contains(&Event::Cast(caster, Spell::Haste))
            );
            assert_eq!(f.s.actor(caster).heal_target, mage as u8);
            for _ in 0..179 {
                step(&mut f, &mut book, [false; 6]);
            }
            assert_eq!(f.effects.haste_percent(mage as u8), 0);
            if spell_payment {
                f.s.actors[index(mage)].mp = f.s.member_caps(mage).mp;
            }
            let mut reach = [false; 6];
            reach[index(mage)] = true;
            let events = step(&mut f, &mut book, reach);
            assert!(events.contains(&Event::Support(caster, Spell::Haste, mage as u8)));
            assert_eq!(f.effects.haste_percent(mage as u8), 15);
            let channel = if spell_payment {
                let (slot, spell, elapsed) = f.s.tempo_pending_cast(mage).unwrap();
                assert_eq!(elapsed, 0);
                assert!(events.contains(&Event::Cast(mage, spell)));
                Channel::CompanionSpell { member: mage, slot }
            } else {
                assert_eq!(f.s.actor(mage).swing, 0);
                Channel::CompanionMelee(mage)
            };
            let receipt = book.receipt(channel).unwrap();
            assert_eq!((receipt.native, receipt.march), (15, 20));
            if !spell_payment {
                let proof = receipt.companion_proof();
                assert_eq!(
                    (proof.level, proof.native_effect, proof.cycle_percent),
                    (50, 15, 100)
                );
                assert_eq!(
                    tempo_melee_base(mage, proof),
                    Some((receipt.base_paid as u16, u16::from(receipt.hands)))
                );
            }
        }
    }
    struct SealFixture {
        stoneskin: bool,
        support_ai: bool,
        c: Career,
        s: State,
        r: crate::practice::Round,
        abilities: crate::job_abilities::State,
        effects: crate::support_magic::Effects,
        player_mp: u16,
        player_mp_cap: u16,
        field: crate::friendly_afflictions::Field,
        rng: crate::melee_skills::State,
        hp: u16,
        area: [[bool; 7]; 7],
        asleep: [bool; 7],
        /// re823: seat-to-enemy reach (the legacy fixtures keep none).
        reach: [bool; 6],
    }
    impl SealFixture {
        fn new() -> Self {
            let (c, mut s, r) = tiered_setup();
            s.adopt_additional().unwrap();
            s.actors[index(Member::SanDoriaHealer)].mp = 24;
            let mut abilities = crate::job_abilities::State::default();
            abilities.adopt(c, true).unwrap();
            let mut field = crate::friendly_afflictions::Field::default();
            field.adopt(c, true).unwrap();
            let mut rng = crate::melee_skills::State::default();
            rng.adopt(c, [0; 4]).unwrap();
            Self {
                stoneskin: false,
                support_ai: false,
                c,
                s,
                r,
                abilities,
                effects: crate::support_magic::Effects::default(),
                player_mp: 0,
                player_mp_cap: 0,
                field,
                rng,
                hp: 100,
                area: [[true; 7]; 7],
                asleep: [false; 7],
                reach: [false; 6],
            }
        }
        fn step(&mut self) -> Vec<Event> {
            self.abilities.tick();
            let e = self.s.tick_with_healing(
                self.c.party(),
                Some(&mut self.r),
                (self.reach, [[true; 7]; 6], self.asleep),
                &mut self.hp,
                1000,
                None,
                Some((&mut self.field, &mut self.rng)),
                Some(HealingRules {
                    bard_attributes: [[0; 7]; 7],
                    career: self.c,
                    stoneskin: self.stoneskin,
                    attributes: self.s.attributes.enabled(),
                    support_ai: self.support_ai,
                    abilities: &mut self.abilities,
                    effects: &mut self.effects,
                    player_mp: &mut self.player_mp,
                    player_mp_cap: self.player_mp_cap,
                    area_reach: self.area,
                    summoner_magic_attack: [0; 7],
                }),
            );
            self.abilities.reconcile(self.c, true, self.s);
            self.abilities
                .reconcile_casts(crate::real_magic::State::default(), self.s);
            e
        }
        fn force_paralysis(&mut self) {
            loop {
                let mut probe = self.rng;
                if probe.roll(crate::friendly_afflictions::CHANCE_PERCENT) {
                    break;
                }
                self.rng.roll(100);
            }
        }
    }
    #[test]
    fn companion_raise_ai_pays_recast_and_restores_fallen_member_after_cast() {
        let mut f = SealFixture::new();
        let healer = Member::SanDoriaHealer;
        let fallen = Member::SanDoriaGuardian;
        f.s.adopt_ai_recasts().unwrap();
        f.s.actors[index(healer)].mp = f.s.member_caps(healer).mp;
        f.s.actors[index(fallen)].hp = 0;
        f.hp = 1000;

        let started = f.step();
        assert!(
            started.contains(&Event::Cast(healer, Spell::Raise)),
            "{started:?}"
        );
        assert_eq!(f.s.spell_recast(healer, Spell::Raise), 3600);
        assert_eq!(f.s.actor(healer).mp, f.s.member_caps(healer).mp - 150);
        for _ in 0..crate::party_magic::definition(Spell::Raise).casting_ticks {
            f.step();
        }
        assert_eq!(f.s.actor(fallen).hp, 1);
        assert_eq!(f.s.actor(fallen).mp, 0);
        assert_eq!(
            f.s.weakness_ticks(fallen),
            crate::party_magic::WEAKNESS_TICKS
        );
        assert!(f.s.ai_recasts_used());
    }

    #[test]
    fn companion_curaga_ai_waits_for_multiple_wounded_targets_and_heals_area() {
        let mut f = SealFixture::new();
        let healer = Member::SanDoriaHealer;
        f.support_ai = true;
        f.s.actors[index(healer)].mp = f.s.member_caps(healer).mp;
        f.hp = 500;
        for member in f.c.party().members() {
            let cap = f.s.member_caps(member).hp;
            f.s.actors[index(member)].hp = cap / 2;
        }
        let started = f.step();
        assert!(
            started.iter().any(|event| matches!(
                event,
                Event::Cast(member, Spell::Cura | Spell::Curaga | Spell::CuragaII)
                    if *member == healer
            )),
            "events={started:?}"
        );
        assert!(f.s.ai_recasts_used());
        let casting = f.s.actor(healer);
        let spell = Spell::decode(casting.spell).unwrap();
        let before: Vec<_> =
            f.c.party()
                .members()
                .map(|member| f.s.actor(member).hp)
                .collect();
        let player_before = f.hp;
        let mut healed_targets = 0;
        for _ in 0..crate::party_magic::definition(spell).casting_ticks {
            healed_targets += f
                .step()
                .iter()
                .filter(|event| matches!(event, Event::SpellHeal(member, _, _, amount) if *member == healer && *amount > 0))
                .count();
        }
        assert!(healed_targets >= 2);
        assert!(f.hp > player_before);
        assert!(f
            .c
            .party()
            .members()
            .zip(before)
            .any(|(member, hp)| f.s.actor(member).hp > hp));
        assert!(f.s.spell_recast(healer, spell) > 0);
    }

    /// re823: a seat bound to an alter ego (Excenmille, PLD, in the
    /// Guardian's seat) takes its HP/MP from its own job, casts the cure its
    /// gambit chose (a spell the Warrior seat could never cast), uses
    /// Provoke and a weapon skill only when its gambits say so, and keeps a
    /// save-safe view (`persistable`).
    /// re833: alter egos called about 13 m from a monster behind a wall:
    /// they follow the player round the wall, Excenmille and Ayame (melee)
    /// close to melee range, Kupipi (no move) stops where she reaches the
    /// player and the monster, Joachim (mid range) holds 6 m off; when the
    /// monster moves the melee and ranged ones reposition and Kupipi stays
    /// while she still reaches; they follow the player again when the fight
    /// ends.
    #[test]
    fn alter_egos_engage_by_their_movement_types_around_a_wall() {
        use glam::Vec3;
        let (c, mut s, _) = tiered_setup();
        let melee = [Member::SanDoriaGuardian, Member::SanDoriaVanguard];
        let healer = Member::SanDoriaHealer;
        let singer = Member::SanDoriaMage;
        let mut seats = [Seat::default(); 6];
        for (m, spell) in [
            (melee[0], 899),
            (melee[1], 900),
            (healer, 898),
            (singer, 911),
        ] {
            let t = crate::trust::get(spell).unwrap();
            seats[index(m)] = Seat {
                job: Some(t.main),
                sub: t.sub,
                trust: Some(spell),
                role: crate::gambit::Role::default(),
            };
        }
        s.bind_seats(seats);
        let p = c.party();
        for m in [melee[0], melee[1], healer, singer] {
            assert!(p.is_active(m), "{m:?}");
        }
        // Floor 60 m square; a wall 4 m high along x = -3, z -5..5.
        let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| [[a, b, c], [a, c, d]];
        let mut tris = Vec::new();
        tris.extend(quad(
            [-30., 0., -30.],
            [-30., 0., 30.],
            [30., 0., 30.],
            [30., 0., -30.],
        ));
        tris.extend(quad(
            [-3., 0., -5.],
            [-3., 4., -5.],
            [-3., 4., 5.],
            [-3., 0., 5.],
        ));
        let world = std::sync::Arc::new(crate::collision::CollisionWorld::new(tris));
        let sees = |a: Vec3, b: Vec3| world.segment_hit(a + Vec3::Y, b + Vec3::Y).is_none();
        assert!(
            !sees(Vec3::new(-10., 0., 0.), Vec3::new(3., 0., 0.)),
            "the wall"
        );
        s.scene = 7;
        for a in &mut s.actors {
            *a = Actor {
                hp: a.hp,
                mp: a.mp,
                ..Actor::default()
            };
        }
        let mut nav = std::collections::BTreeMap::new();
        let mut owner = Vec3::new(-10., 0., 0.);
        let mut enemy_at = Vec3::new(3., 0., 0.);
        let mut tick = |s: &mut State, owner: Vec3, enemy: Option<Vec3>| {
            let before: Vec<_> = Member::ALL.iter().map(|m| s.actor(*m).position).collect();
            s.move_members(
                &world,
                p,
                Movement {
                    scene: 7,
                    owner,
                    enemy,
                    enemy_reach: crate::monster_size::DEFAULT_REACH,
                    asleep: [false; 6],
                    engaged: true,
                },
                &[],
                &mut nav,
            );
            // They walk, through the wall too: nobody is placed anywhere.
            for (i, m) in Member::ALL.iter().enumerate() {
                let a = s.actor(*m);
                assert!(
                    !a.placed || before[i] == Vec3::ZERO || before[i].distance(a.position) < 0.2,
                    "{m:?} jumped: {} -> {}",
                    before[i],
                    a.position
                );
            }
        };
        tick(&mut s, owner, None);
        let called = s.actor(healer).position;
        assert!(called.distance(owner) < 10., "{called}");
        // The player walks round the wall's south end to the monster; the
        // alter egos follow (no enemy yet).
        for waypoint in [Vec3::new(-6., 0., 7.), Vec3::new(1.5, 0., 0.)] {
            while owner.distance(waypoint) > 0.05 {
                owner += (waypoint - owner).clamp_length_max(5. / 60.);
                tick(&mut s, owner, None);
            }
        }
        for _ in 0..120 {
            tick(&mut s, owner, None);
        }
        // Engaged: twenty seconds.
        for _ in 0..1200 {
            tick(&mut s, owner, Some(enemy_at));
        }
        let at = |s: &State, m: Member| s.actor(m).position;
        for m in melee {
            assert!(
                at(&s, m).distance(enemy_at) <= 2.5,
                "{m:?} at {} not in melee range of {enemy_at}",
                at(&s, m)
            );
        }
        let k = at(&s, healer);
        assert!(
            k.distance(owner) <= crate::spellbook::STARTER_RANGE_METRES
                && k.distance(enemy_at) <= crate::trust_movement::CASTING_DISTANCE
                && sees(k, owner)
                && sees(k, enemy_at),
            "Kupipi at {k}: {} from the player, {} from the monster",
            k.distance(owner),
            k.distance(enemy_at)
        );
        assert!(
            k.distance(called) > 3.,
            "Kupipi left the call spot {called}"
        );
        let j = at(&s, singer);
        assert!(
            (j.distance(enemy_at) - 6.).abs() <= crate::trust_movement::RANGE_BAND
                && sees(j, enemy_at),
            "Joachim at {j}, {} from the monster",
            j.distance(enemy_at)
        );
        // Kupipi holds while she can reach; the monster steps 6 m away and
        // the melee alter egos go after it.
        enemy_at = Vec3::new(7., 0., 4.5);
        owner = Vec3::new(5.5, 0., 3.5);
        let reaches = |k: Vec3| {
            k.distance(owner) <= crate::spellbook::STARTER_RANGE_METRES
                && k.distance(enemy_at) <= crate::trust_movement::CASTING_DISTANCE
                && sees(k, owner)
                && sees(k, enemy_at)
        };
        let kept = reaches(k);
        for _ in 0..600 {
            tick(&mut s, owner, Some(enemy_at));
        }
        for m in melee {
            assert!(
                at(&s, m).distance(enemy_at) <= 2.5,
                "{m:?} at {}",
                at(&s, m)
            );
        }
        let k2 = at(&s, healer);
        assert!(reaches(k2), "{k2}");
        if kept {
            assert_eq!(k2, k, "Kupipi holds while she reaches");
        }
        let j = at(&s, singer);
        assert!(
            (j.distance(enemy_at) - 6.).abs() <= crate::trust_movement::RANGE_BAND,
            "Joachim at {j}, {} from the monster",
            j.distance(enemy_at)
        );
        // The fight ends: the player walks off and everyone follows.
        owner = Vec3::new(15., 0., -8.);
        for _ in 0..900 {
            tick(&mut s, owner, None);
        }
        // re834: in LandSandBoat's formation: the first alter ego (by seat)
        // close behind the player, each other one behind the one before it.
        let mut leader = owner;
        for (n, m) in Member::ALL
            .into_iter()
            .filter(|m| [melee[0], melee[1], healer, singer].contains(m))
            .enumerate()
        {
            let (_, far, _) = if n == 0 {
                crate::trust_movement::FIRST_FOLLOW
            } else {
                crate::trust_movement::FOLLOW
            };
            let d = at(&s, m).distance(leader);
            assert!(
                d <= far + 0.3,
                "{m:?} at {}, {d} from its leader",
                at(&s, m)
            );
            leader = at(&s, m);
        }
    }

    /// Testers' report: alter egos stuck on objects. They walk through a
    /// pillar, a fence and a thick wall, never stop inside one, and one
    /// that cannot cross a gap is placed beside the player.
    #[test]
    fn alter_egos_walk_through_objects_in_their_way() {
        use glam::Vec3;
        let (c, mut s, _) = tiered_setup();
        let ayame = Member::SanDoriaVanguard;
        let t = crate::trust::get(900).unwrap();
        let mut seats = [Seat::default(); 6];
        seats[index(ayame)] = Seat {
            job: Some(t.main),
            sub: t.sub,
            trust: Some(900),
            role: crate::gambit::Role::default(),
        };
        s.bind_seats(seats);
        let p = c.party();
        // Floor 80 m square and a box of `x`, `z` on it, 5 m high.
        let world = |x: [f32; 2], z: [f32; 2], open: bool| {
            let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| [[a, b, c], [a, c, d]];
            let mut tris = Vec::new();
            tris.extend(quad(
                [-40., 0., -40.],
                [-40., 0., 40.],
                [40., 0., 40.],
                [40., 0., -40.],
            ));
            let wall = |a: [f32; 2], b: [f32; 2]| {
                quad(
                    [a[0], 0., a[1]],
                    [a[0], 5., a[1]],
                    [b[0], 5., b[1]],
                    [b[0], 0., b[1]],
                )
            };
            tris.extend(wall([x[0], z[0]], [x[0], z[1]]));
            tris.extend(wall([x[1], z[0]], [x[1], z[1]]));
            if !open {
                tris.extend(wall([x[0], z[0]], [x[1], z[0]]));
                tris.extend(wall([x[0], z[1]], [x[1], z[1]]));
            }
            std::sync::Arc::new(crate::collision::CollisionWorld::new(tris))
        };
        s.scene = 7;
        for (x, z, open) in [
            ([4., 5.5], [-1., 1.], false),
            ([4., 4.2], [-30., 30.], true),
            ([3., 7.], [-30., 30.], true),
        ] {
            let world = world(x, z, open);
            let a = &mut s.actors[index(ayame)];
            *a = Actor {
                hp: a.hp,
                mp: a.mp,
                position: Vec3::ZERO,
                route_home: Vec3::ZERO,
                placed: true,
                ..Actor::default()
            };
            let owner = Vec3::new(12., 0., 0.);
            let mut nav = std::collections::BTreeMap::new();
            let mut arrived = None;
            for n in 0..600 {
                let before = s.actor(ayame).position;
                s.move_members(
                    &world,
                    p,
                    Movement {
                        scene: 7,
                        owner,
                        enemy: None,
                        enemy_reach: crate::monster_size::DEFAULT_REACH,
                        asleep: [false; 6],
                        engaged: false,
                    },
                    &[],
                    &mut nav,
                );
                let at = s.actor(ayame).position;
                assert!(before.distance(at) < 0.2, "{before} -> {at}");
                if at.distance(owner) < 2.5 {
                    arrived = arrived.or(Some(n));
                }
            }
            // Twelve yalms are two and a half seconds' run.
            assert!(arrived.is_some_and(|n| n < 300), "{x:?}: {arrived:?}");
            assert!(world.can_stand(s.actor(ayame).position, 0.3));
        }
        // Over a gap it cannot cross, it is placed beside the player.
        let floor = |x0: f32, x1: f32| {
            [
                [[x0, 0., -40.], [x0, 0., 40.], [x1, 0., 40.]],
                [[x0, 0., -40.], [x1, 0., 40.], [x1, 0., -40.]],
            ]
        };
        let shut = std::sync::Arc::new(crate::collision::CollisionWorld::new(
            floor(-40., 0.).into_iter().chain(floor(8., 40.)),
        ));
        let owner = Vec3::new(12., 0., 0.);
        let a = &mut s.actors[index(ayame)];
        a.position = Vec3::new(-3., 0., 0.);
        a.route_home = a.position;
        let mut nav = std::collections::BTreeMap::new();
        for _ in 0..600 {
            s.move_members(
                &shut,
                p,
                Movement {
                    scene: 7,
                    owner,
                    enemy: None,
                    enemy_reach: crate::monster_size::DEFAULT_REACH,
                    asleep: [false; 6],
                    engaged: false,
                },
                &[],
                &mut nav,
            );
        }
        assert!(s.actor(ayame).position.distance(owner) < 4.);
    }

    /// re833: a melee alter ego on a 6 m ledge above its target drops down
    /// to it (Jugner Forest's ridges, the in-game case); one below a ledge
    /// whose target and master stand on top, with no way up, is placed
    /// beside the master and closes from there.
    #[test]
    fn alter_egos_drop_from_a_ledge_and_rejoin_above_one() {
        use glam::Vec3;
        let (c, mut s, _) = tiered_setup();
        let ayame = Member::SanDoriaVanguard;
        let mut seats = [Seat::default(); 6];
        let t = crate::trust::get(900).unwrap();
        seats[index(ayame)] = Seat {
            job: Some(t.main),
            sub: t.sub,
            trust: Some(900),
            role: crate::gambit::Role::default(),
        };
        s.bind_seats(seats);
        let p = c.party();
        let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| [[a, b, c], [a, c, d]];
        let mut tris = Vec::new();
        // A plateau 6 m high for x < 0, the low ground for x > 0, the cliff.
        tris.extend(quad(
            [-30., 6., -30.],
            [-30., 6., 30.],
            [0., 6., 30.],
            [0., 6., -30.],
        ));
        tris.extend(quad(
            [0., 0., -30.],
            [0., 0., 30.],
            [30., 0., 30.],
            [30., 0., -30.],
        ));
        tris.extend(quad(
            [0., 0., -30.],
            [0., 6., -30.],
            [0., 6., 30.],
            [0., 0., 30.],
        ));
        let world = std::sync::Arc::new(crate::collision::CollisionWorld::new(tris));
        s.scene = 7;
        let run = |s: &mut State, at: Vec3, owner: Vec3, enemy: Vec3| {
            let a = &mut s.actors[index(ayame)];
            *a = Actor {
                hp: a.hp,
                mp: a.mp,
                position: at,
                route_home: at,
                placed: true,
                ..Actor::default()
            };
            let mut nav = std::collections::BTreeMap::new();
            for _ in 0..600 {
                s.move_members(
                    &world,
                    p,
                    Movement {
                        scene: 7,
                        owner,
                        enemy: Some(enemy),
                        enemy_reach: crate::monster_size::DEFAULT_REACH,
                        asleep: [false; 6],
                        engaged: true,
                    },
                    &[],
                    &mut nav,
                );
            }
            s.actor(ayame).position
        };
        let enemy = Vec3::new(5., 0., 0.);
        let got = run(
            &mut s,
            Vec3::new(-3., 6., 0.),
            Vec3::new(4., 0., 1.5),
            enemy,
        );
        assert!(got.distance(enemy) <= 2.5, "dropped to {got}");
        let enemy = Vec3::new(-5., 6., 0.);
        let got = run(
            &mut s,
            Vec3::new(4., 0., 0.),
            Vec3::new(-4., 6., 1.5),
            enemy,
        );
        assert!(got.distance(enemy) <= 2.5, "rejoined at {got}");
    }

    #[test]
    fn alter_ego_seat_follows_its_gambit_plan_not_the_authored_ai() {
        let mut f = SealFixture::new();
        let tank = Member::SanDoriaGuardian;
        for member in Member::ALL {
            if member != tank && f.c.party().is_active(member) {
                f.c.dismiss_companion(member).unwrap();
            }
        }
        if !f.c.party().is_active(tank) {
            f.c.invite_companion(tank).unwrap();
        }
        let warrior = f.s.member_caps(tank);
        assert_eq!(warrior.mp, 0);
        let mut seats = [Seat::default(); 6];
        seats[index(tank)] = Seat {
            job: Some(Job::Paladin),
            sub: None,
            trust: Some(899),
            role: crate::gambit::Role::Tank,
        };
        f.s.bind_seats(seats);
        let paladin = f.s.member_caps(tank);
        assert!(paladin.mp > 0, "a Paladin alter ego has MP");
        assert_eq!(f.s.seat_job(tank), Job::Paladin);
        f.s.actors[index(tank)].mp = paladin.mp;
        // No plan: the authored Guardian would Provoke; the alter ego does not.
        f.hp = 1000;
        let idle = f.step();
        assert!(
            !idle.iter().any(|e| matches!(e, Event::Provoke(_))),
            "{idle:?}"
        );
        // The gambit chose Cure II on the player.
        f.hp = 300;
        assert!(f.s.gambit_castable(tank, Spell::CureII as u16, true));
        f.s.set_plans({
            let mut p = [None; 6];
            p[index(tank)] = Some(crate::gambit::Choice::Cast {
                spell: Spell::CureII as u16,
                target: Some(0),
            });
            p
        });
        let first = f.step();
        assert!(
            first.contains(&Event::Cast(tank, Spell::CureII)),
            "{first:?}"
        );
        // Mid-cast, a save keeps the seat valid for the Warrior record.
        let saved = f.s.persistable();
        assert_eq!(saved.actor(tank).cast, NONE);
        assert!(saved.actor(tank).mp <= warrior.mp);
        let mut healed = Vec::new();
        for _ in 0..companion_spell(true, Spell::CureII).casting_ticks {
            healed.extend(f.step());
        }
        assert!(
            healed.iter().any(
                |e| matches!(e, Event::SpellHeal(m, Spell::CureII, 0, n) if *m == tank && *n > 0)
            ),
            "{healed:?}"
        );
        // Provoke because the gambit said so (the enemy in reach).
        f.reach = [true; 6];
        f.s.actors[index(tank)].provoke_recast = 0;
        f.s.set_plans({
            let mut p = [None; 6];
            p[index(tank)] = Some(crate::gambit::Choice::Ability {
                ability: PROVOKE,
                target: None,
            });
            p
        });
        let provoked = f.step();
        assert!(provoked.contains(&Event::Provoke(tank)), "{provoked:?}");
        // A weapon skill at 1000 TP spends the TP.
        f.s.actors[index(tank)].tp = 1000;
        f.s.actors[index(tank)].swing = NONE;
        f.s.set_plans({
            let mut p = [None; 6];
            p[index(tank)] = Some(crate::gambit::Choice::TpMove { skill: 112 });
            p
        });
        let ws = f.step();
        assert!(
            ws.iter()
                .any(|e| matches!(e, Event::WeaponSkill(m, 112, n) if *m == tank && *n > 0)),
            "{ws:?}"
        );
        assert_eq!(f.s.actor(tank).tp, 0);
        // Plans never outlive their tick.
        assert_eq!(f.s.plans, [None; 6]);
    }

    fn plan(f: &mut SealFixture, m: Member, c: crate::gambit::Choice) {
        let mut p = [None; 6];
        p[index(m)] = Some(c);
        f.s.set_plans(p);
    }

    /// re824: an alter ego's own actions (`crate::trust_combat`):
    /// Excenmille's Sentinel and Flash, Ayame's Hasso, Third Eye and
    /// Meditate, Volker's Retaliation, each with LandSandBoat's recast.
    #[test]
    fn alter_ego_uses_its_own_abilities_and_enfeebles() {
        use crate::trust_combat::{Action, Enfeeble};
        let mut f = SealFixture::new();
        let tank = Member::SanDoriaGuardian;
        for member in Member::ALL {
            if member != tank && f.c.party().is_active(member) {
                f.c.dismiss_companion(member).unwrap();
            }
        }
        if !f.c.party().is_active(tank) {
            f.c.invite_companion(tank).unwrap();
        }
        let bind = |f: &mut SealFixture, job: Job, trust: u16| {
            let mut seats = [Seat::default(); 6];
            seats[index(tank)] = Seat {
                job: Some(job),
                sub: None,
                trust: Some(trust),
                role: crate::gambit::Role::Tank,
            };
            f.s.bind_seats(seats);
            f.s.seat_joined(tank);
        };
        bind(&mut f, Job::Paladin, 899);
        f.reach = [true; 6];
        f.hp = 1000;
        // Sentinel: the event, its recast, -90 % physical damage.
        plan(
            &mut f,
            tank,
            crate::gambit::Choice::Ability {
                ability: 48,
                target: Some(index(tank) as u8 + 1),
            },
        );
        let used = f.step();
        assert!(
            used.contains(&Event::TrustAbility(tank, Action::Sentinel)),
            "{used:?}"
        );
        assert_eq!(f.s.trust_fx.recast(index(tank), Action::Sentinel), 300 * 60);
        let hp = f.s.actor(tank).hp;
        assert_eq!(f.s.hurt_physical(tank, 100, false), Event::Hurt(tank, 10));
        assert_eq!(f.s.actor(tank).hp, hp - 10);
        // Flash: a cast with its own casting time, MP paid at the end, then
        // the enfeeble for the authority to lay.
        let mp = f.s.actor(tank).mp;
        plan(
            &mut f,
            tank,
            crate::gambit::Choice::Cast {
                spell: Spell::Flash as u16,
                target: None,
            },
        );
        let started = f.step();
        assert!(
            started.contains(&Event::Cast(tank, Spell::Flash)),
            "{started:?}"
        );
        assert!(f.s.casting_pose(tank).is_some());
        let mut done = Vec::new();
        for _ in 0..Enfeeble::Flash.cast_ticks() {
            done.extend(f.step());
        }
        assert!(
            done.contains(&Event::Enfeeble(tank, Spell::Flash)),
            "{done:?}"
        );
        assert_eq!(f.s.actor(tank).mp, mp - 25);
        assert!(f.s.trust_fx.spell_recast(index(tank), Enfeeble::Flash) > 0);
        // Damage does not break a Trust's cast; a stop does.
        f.s.actors[index(tank)].mp = 100;
        plan(
            &mut f,
            tank,
            crate::gambit::Choice::Cast {
                spell: Spell::Paralyze as u16,
                target: None,
            },
        );
        f.step();
        assert!(f.s.trust_fx.casting(index(tank)).is_some());
        f.s.hurt(tank, 1);
        assert!(f.s.trust_fx.casting(index(tank)).is_some());
        f.s.trust_fx.interrupt(index(tank));
        assert!(f.s.trust_fx.casting(index(tank)).is_none());
        // Ayame (SAM): Third Eye anticipates, Meditate regains, Hasso hastens.
        bind(&mut f, Job::Samurai, 900);
        assert!(f.s.trust_fx.recast(index(tank), Action::Sentinel) == 0);
        for (id, action) in [
            (62, Action::ThirdEye),
            (63, Action::Meditate),
            (173, Action::Hasso),
        ] {
            plan(
                &mut f,
                tank,
                crate::gambit::Choice::Ability {
                    ability: id,
                    target: None,
                },
            );
            let e = f.step();
            assert!(e.contains(&Event::TrustAbility(tank, action)), "{e:?}");
        }
        assert_eq!(f.s.hurt_physical(tank, 80, false), Event::Anticipated(tank));
        assert!(!f.s.trust_fx.active(index(tank), Action::ThirdEye));
        f.s.actors[index(tank)].tp = 0;
        for _ in 0..crate::trust_combat::PULSE {
            f.step();
        }
        assert!(f.s.actor(tank).tp >= 200, "{}", f.s.actor(tank).tp);
        assert_eq!(f.s.trust_fx.haste(index(tank)), 1000);
        // Volker (WAR): Retaliation owes a counter after a landed hit.
        bind(&mut f, Job::Warrior, 903);
        plan(
            &mut f,
            tank,
            crate::gambit::Choice::Ability {
                ability: 226,
                target: None,
            },
        );
        assert!(f
            .step()
            .contains(&Event::TrustAbility(tank, Action::Retaliation)));
        let mut countered = false;
        for _ in 0..200 {
            f.s.actors[index(tank)].hp = f.s.member_caps(tank).hp;
            f.s.hurt_physical(tank, 5, false);
            if f.step()
                .iter()
                .any(|e| matches!(e, Event::Counter(m, _) if *m == tank))
            {
                countered = true;
                break;
            }
        }
        assert!(countered, "Retaliation answered no hit in 200");
    }

    #[test]
    fn companion_support_magic_uses_paid_cast_and_applies_to_player() {
        let mut f = SealFixture::new();
        f.support_ai = true;
        let healer = Member::SanDoriaHealer;
        for member in Member::ALL {
            if member != healer && f.c.party().is_active(member) {
                f.c.dismiss_companion(member).unwrap();
            }
        }
        f.hp = 1000;
        f.player_mp = 0;
        f.player_mp_cap = 0;
        f.s.actors[index(healer)].mp = f.s.member_caps(healer).mp;
        let mp = f.s.actor(healer).mp;
        let first = f.step();
        assert!(
            first.contains(&Event::Cast(healer, Spell::ProtectIII)),
            "events={first:?}, healer={:?}, policy={:?}",
            f.s.actor(healer),
            (f.s.shared_spells, f.s.tiered)
        );
        assert_eq!(
            f.s.actor(healer).mp,
            mp - crate::support_magic::definition(Spell::ProtectIII).mp
        );
        let mut completed = Vec::new();
        for _ in 0..crate::support_magic::definition(Spell::ProtectIII).casting_ticks {
            completed.extend(f.step());
        }
        assert!(completed.contains(&Event::Support(healer, Spell::ProtectIII, 0)));
        assert_eq!(
            f.effects.buff_for(0, Spell::Protect).spell,
            Some(Spell::ProtectIII)
        );
        assert_eq!(f.effects.power(0, 0), 40);
        let recast = f.s.spell_recast(healer, Spell::ProtectIII);
        let restored = State::decode_with_toolkit(
            &f.s.encode_prefix(),
            f.c,
            None,
            &f.s.encode_recovery(),
            &f.s.encode_toolkit(),
        )
        .unwrap();
        assert_eq!(restored.spell_recast(healer, Spell::ProtectIII), recast);
    }

    #[test]
    fn red_mage_companion_refreshes_a_spent_player_after_other_buffs_are_active() {
        let mut f = SealFixture::new();
        f.support_ai = true;
        let caster = Member::SanDoriaSupport;
        for member in Member::ALL {
            if member != caster && f.c.party().is_active(member) {
                f.c.dismiss_companion(member).unwrap();
            }
        }
        f.c.invite_companion(caster).unwrap();
        f.hp = 1000;
        f.player_mp = 0;
        f.player_mp_cap = 100;
        f.effects.apply(0, Spell::ProtectIII);
        f.effects.apply(0, Spell::ShellIII);
        f.s.actors[index(caster)].mp = f.s.member_caps(caster).mp;
        let mp = f.s.actor(caster).mp;
        let events = f.step();
        assert!(
            events.contains(&Event::Cast(caster, Spell::Refresh)),
            "events={events:?}, caster={:?}",
            f.s.actor(caster)
        );
        assert_eq!(
            f.s.actor(caster).mp,
            mp - crate::support_magic::definition(Spell::Refresh).mp
        );
        assert_eq!(f.s.actor(caster).cast, 0);
    }

    #[test]
    fn red_mage_companion_pays_for_haste_after_other_party_maintenance() {
        let mut f = SealFixture::new();
        f.support_ai = true;
        let caster = Member::SanDoriaSupport;
        for member in Member::ALL {
            if member != caster && f.c.party().is_active(member) {
                f.c.dismiss_companion(member).unwrap();
            }
        }
        f.c.invite_companion(caster).unwrap();
        f.hp = 1000;
        f.player_mp = 0;
        f.player_mp_cap = 0;
        f.effects.apply(0, Spell::ProtectIII);
        f.effects.apply(0, Spell::ShellIII);
        f.s.actors[index(caster)].mp = f.s.member_caps(caster).mp;
        let before_mp = f.s.actor(caster).mp;

        let started = f.step();
        assert!(
            started.contains(&Event::Cast(caster, Spell::Haste)),
            "events={started:?}, caster={:?}",
            f.s.actor(caster)
        );
        assert_eq!(f.s.actor(caster).heal_target, 0);
        assert_eq!(
            f.s.actor(caster).mp,
            before_mp - crate::support_magic::definition(Spell::Haste).mp
        );

        let mut completed = Vec::new();
        for _ in 0..crate::support_magic::definition(Spell::Haste).casting_ticks {
            completed.extend(f.step());
        }
        assert!(completed.contains(&Event::Support(caster, Spell::Haste, 0)));
        assert_eq!(f.effects.haste_percent(0), 15);
        assert!(f.s.spell_recast(caster, Spell::Haste) > 0);

        // The pre-Haste revision-2 identity keeps saved shared support recasts.
        let prefix = f.s.encode_prefix();
        let recovery = f.s.encode_recovery();
        let mut prior = f.s.encode_toolkit();
        prior[8..16].copy_from_slice(&crate::companion_magic::previous_identity().to_le_bytes());
        let resumed = State::decode_with_toolkit(&prefix, f.c, None, &recovery, &prior).unwrap();
        assert_eq!(
            resumed.spell_recast(caster, Spell::Haste),
            f.s.spell_recast(caster, Spell::Haste)
        );
    }

    #[test]
    fn white_mage_companion_pays_for_haste_after_other_party_maintenance() {
        let mut f = SealFixture::new();
        f.support_ai = true;
        let caster = Member::SanDoriaHealer;
        for member in Member::ALL {
            if member != caster && f.c.party().is_active(member) {
                f.c.dismiss_companion(member).unwrap();
            }
        }
        f.c.invite_companion(caster).unwrap();
        f.hp = 1000;
        f.player_mp = 0;
        f.player_mp_cap = 0;
        f.effects.apply(0, Spell::ProtectIII);
        f.effects.apply(0, Spell::ShellIII);
        f.s.actors[index(caster)].mp = f.s.member_caps(caster).mp;
        let before_mp = f.s.actor(caster).mp;

        let started = f.step();
        assert!(
            started.contains(&Event::Cast(caster, Spell::Haste)),
            "events={started:?}, caster={:?}",
            f.s.actor(caster)
        );
        assert_eq!(
            f.s.actor(caster).mp,
            before_mp - crate::support_magic::definition(Spell::Haste).mp
        );
        let mut completed = Vec::new();
        for _ in 0..crate::support_magic::definition(Spell::Haste).casting_ticks {
            completed.extend(f.step());
        }
        assert!(completed.contains(&Event::Support(caster, Spell::Haste, 0)));
        assert_eq!(f.effects.haste_percent(0), 15);
        assert!(f.s.spell_recast(caster, Spell::Haste) > 0);
    }

    #[test]
    fn companion_support_recast_record_reads_npc1_and_round_trips_npc2() {
        let (c, mut state, _) = tiered_setup();
        let healer = Member::SanDoriaHealer;
        state.support_recasts[index(healer)] = 900;
        let prefix = state.encode_prefix();
        let toolkit = state.encode_toolkit();
        assert_eq!(&toolkit[..4], b"NPC1");
        assert_eq!(u32::from_le_bytes(toolkit[4..8].try_into().unwrap()), 2);
        let resumed =
            State::decode_with_toolkit(&prefix, c, None, &state.encode_recovery(), &toolkit)
                .unwrap();
        assert_eq!(resumed, state);
        assert_eq!(resumed.spell_recast(healer, Spell::ProtectIII), 900);

        let mut pre_haste = toolkit;
        pre_haste[8..16]
            .copy_from_slice(&crate::companion_magic::previous_identity().to_le_bytes());
        let upgraded =
            State::decode_with_toolkit(&prefix, c, None, &state.encode_recovery(), &pre_haste)
                .unwrap();
        assert_eq!(upgraded.support_recasts[index(healer)], 900);

        let mut legacy = toolkit;
        legacy[4..8].copy_from_slice(&1u32.to_le_bytes());
        legacy[8..16].copy_from_slice(&crate::companion_magic::legacy_identity().to_le_bytes());
        legacy[340..].fill(0);
        let old = State::decode_with_toolkit(&prefix, c, None, &state.encode_recovery(), &legacy)
            .unwrap();
        assert_eq!(old.support_recasts, [0; 6]);
        assert_eq!(old.spell_recast(healer, Spell::ProtectIII), 0);
    }

    #[test]
    fn companion_ai_recast_sidecar_round_trips_without_changing_npc1() {
        let (c, mut state, _) = setup();
        state.adopt_tiered_magic().unwrap();
        state.adopt_ai_recasts().unwrap();
        state.ai_recasts[index(Member::SanDoriaHealer)][3] = 600;
        state.ai_recasts[index(Member::SanDoriaSupport)][1] = 3600;
        let sidecar = state.encode_ai_recasts();
        assert_eq!(sidecar.len(), AI_RECASTS_SIZE);
        assert_eq!(&sidecar[..4], b"NAR1");
        let toolkit = state.encode_toolkit();
        let mut resumed = State::decode_with_toolkit(
            &state.encode_prefix(),
            c,
            None,
            &state.encode_recovery(),
            &toolkit,
        )
        .unwrap();
        resumed.restore_ai_recasts(&sidecar).unwrap();
        assert_eq!(
            resumed.spell_recast(Member::SanDoriaHealer, Spell::Curaga),
            600
        );
        assert_eq!(
            resumed.spell_recast(Member::SanDoriaSupport, Spell::RaiseII),
            3600
        );
        assert_eq!(resumed.encode_toolkit(), toolkit);

        let mut bad_identity = sidecar;
        bad_identity[8] ^= 1;
        assert!(resumed.restore_ai_recasts(&bad_identity).is_err());
        let mut bad_bound = sidecar;
        bad_bound[16 + 3 * 2..18 + 3 * 2].copy_from_slice(&601u16.to_le_bytes());
        assert!(resumed.restore_ai_recasts(&bad_bound).is_ok());
        assert!(resumed.validate(c, None).is_err());
    }
    #[test]
    fn stoneskin_companion_paid_self_channel_continue_and_strict_enhancing_codec() {
        let mut f = SealFixture::new();
        f.stoneskin = true;
        f.hp = 1000;
        let healer = Member::SanDoriaHealer;
        // No free resources: supply an ordinary unspent companion MP fixture.
        f.s.actors[index(healer)].mp = f.s.member_caps(healer).mp;
        let mp = f.s.actor(healer).mp;
        let events = f.step();
        assert!(events.contains(&Event::Cast(healer, Spell::Stoneskin)));
        assert_eq!(f.s.actor(healer).mp, mp - 29);
        assert_eq!(f.s.spell_recast(healer, Spell::Stoneskin), 1800);
        for _ in 0..37 {
            f.step();
        }
        let record = f.s.encode_enhancing().unwrap();
        let mut continued = State::decode_with_toolkit(
            &f.s.encode_prefix(),
            f.c,
            Some(f.r),
            &f.s.encode_recovery(),
            &f.s.encode_toolkit(),
        )
        .unwrap();
        continued
            .restore_additional(&f.s.encode_additional(), f.c, Some(f.r))
            .unwrap();
        continued.absorption = f.s.absorption;
        let before = continued;
        for offset in [0, 4, 8, 18, 63, 70, 207, 208, 255] {
            let mut bad = record;
            bad[offset] ^= 1;
            assert!(continued.restore_enhancing(&bad, f.c, Some(f.r)).is_err());
            assert_eq!(continued, before);
        }
        continued
            .restore_enhancing(&record, f.c, Some(f.r))
            .unwrap();
        assert_eq!(continued, f.s);
        assert!(continued
            .restore_enhancing(&record, f.c, Some(f.r))
            .is_err());
        let power = crate::stoneskin::potency(0, crate::stoneskin::mind(Job::WhiteMage, f.s.level));
        for _ in 37..420 {
            f.step();
        }
        assert_eq!(f.s.absorption.at(healer as u8).capacity, power);
        assert_eq!(f.s.enhancing.member_skill(healer, f.s.level), 1);
        assert_eq!(f.s.actor(healer).mp, mp - 29);
        assert_eq!(f.s.spell_recast(healer, Spell::Stoneskin), 1380);
        let before = f.s.actor(healer).mp;
        f.s.hurt(healer, power);
        assert_eq!(f.s.absorption.at(healer as u8).capacity, 0);
        f.step();
        assert_eq!(f.s.actor(healer).mp, before); // Recast cannot be bypassed by depletion.
    }
    #[test]
    fn attributes_companion_stoneskin_uses_shared_derived_mind() {
        let mut f = SealFixture::new();
        f.stoneskin = true;
        f.hp = 1000;
        let m = Member::SanDoriaHealer;
        let mut bag = crate::inventory::Bag::default();
        bag.enable_loadout(f.c, crate::journey::Journey::Available)
            .unwrap();
        f.s.attributes.adopt(f.c, bag, true).unwrap();
        f.s.actors[index(m)].mp = f.s.member_caps(m).mp;
        assert!(f.step().contains(&Event::Cast(m, Spell::Stoneskin)));
        for _ in 0..420 {
            f.step();
        }
        assert_eq!(
            f.s.absorption.at(m as u8).capacity,
            crate::stoneskin::potency(
                0,
                crate::attributes::companion(m, f.s.level).get(crate::attributes::Attribute::Mind)
            )
        );
    }
    #[test]
    fn stoneskin_red_mage_companion_uses_own_paid_self_channel() {
        let mut f = SealFixture::new();
        f.stoneskin = true;
        f.hp = 1000;
        f.c.dismiss_companion(Member::SanDoriaVanguard).unwrap();
        f.c.invite_companion(Member::SanDoriaSupport).unwrap();
        f.s.actors[index(Member::SanDoriaVanguard)].placed = false;
        f.s.actors[index(Member::SanDoriaHealer)].mp = 0;
        let member = Member::SanDoriaSupport;
        let mp = f.s.actor(member).mp;
        assert!(f.step().contains(&Event::Cast(member, Spell::Stoneskin)));
        assert_eq!(f.s.actor(member).mp, mp - 29);
        assert_eq!(f.s.actor(member).heal_target, member as u8);
        f.s.validate(f.c, Some(f.r)).unwrap();
    }
    #[test]
    fn stoneskin_companion_critical_cure_status_and_reserve_take_priority() {
        let healer = Member::SanDoriaHealer;
        let mut f = SealFixture::new();
        f.stoneskin = true;
        f.s.actors[index(healer)].mp = f.s.member_caps(healer).mp;
        let mut healing = false;
        for _ in 0..60 {
            for e in f.step() {
                assert!(!matches!(e,Event::Cast(m,Spell::Stoneskin) if m==healer));
                healing |= matches!(e,Event::Cast(m,s) if m==healer && s.healing());
            }
        }
        assert!(healing);
        let mut f = SealFixture::new();
        f.stoneskin = true;
        f.hp = 1000;
        f.field
            .apply(0, crate::friendly_afflictions::Effect::Poison, 900);
        f.s.actors[index(healer)].mp = f.s.member_caps(healer).mp;
        assert!(f.step().contains(&Event::Cast(healer, Spell::Poisona)));
        let mut f = SealFixture::new();
        f.stoneskin = true;
        f.hp = 1000;
        f.s.actors[index(healer)].mp = 28;
        assert!(!f.step().contains(&Event::Cast(healer, Spell::Stoneskin)));
        assert_eq!(f.s.actor(healer).mp, 28);
    }
    #[test]
    fn npc_revision_two_keeps_both_old_timers_and_new_paid_casts_through_continue() {
        let mut f = SealFixture::new();
        let healer = Member::SanDoriaHealer;
        f.hp = 1000;
        let legacy = f.s.encode_additional();
        assert_eq!(legacy[4..8], 1u32.to_le_bytes());
        f.field
            .apply(0, crate::friendly_afflictions::Effect::Poison, 900);
        f.field
            .apply(0, crate::friendly_afflictions::Effect::Blind, 900);
        assert_eq!(f.step(), vec![Event::Cast(healer, Spell::Poisona)]);
        assert_eq!(f.s.recovery_revision(), 2);
        assert_eq!(f.s.actor(healer).mp, 16);
        assert_eq!(f.s.spell_recast(healer, Spell::Poisona), 300);
        for _ in 0..31 {
            f.step();
        }
        let saved = f.s.encode_additional();
        assert_eq!(saved.len(), legacy.len());
        let mut restored = State::decode_with_toolkit(
            &f.s.encode_prefix(),
            f.c,
            Some(f.r),
            &f.s.encode_recovery(),
            &f.s.encode_toolkit(),
        )
        .unwrap();
        restored.restore_additional(&saved, f.c, Some(f.r)).unwrap();
        assert_eq!(restored, f.s);
        let mut continued = SealFixture { s: restored, ..f };
        for _ in 31..60 {
            assert_eq!(f.step(), continued.step());
        }
        assert_eq!(
            f.field
                .remaining(0, crate::friendly_afflictions::Effect::Poison),
            0
        );
        assert!(
            f.field
                .remaining(0, crate::friendly_afflictions::Effect::Blind)
                > 0
        );
        assert_eq!(f.step(), vec![Event::Cast(healer, Spell::Blindna)]);
        assert_eq!(f.s.actor(healer).mp, 0);
        assert_eq!(f.s.spell_recast(healer, Spell::Blindna), 600);
        assert!(f.s.spell_recast(healer, Spell::Poisona) > 0);
        for _ in 0..180 {
            f.step();
        }
        assert_eq!(f.field.label(0), None);
        assert_eq!(f.hp, 1000);
        assert_eq!(f.s.actor(healer).mp, 0);
        assert_eq!(f.s.recovery_revision(), 2);
        for at in [4, 8, 27, 87, 95] {
            let mut bad = saved;
            bad[at] ^= 128;
            let mut empty = State::decode_with_toolkit(
                &f.s.encode_prefix(),
                f.c,
                Some(f.r),
                &f.s.encode_recovery(),
                &f.s.encode_toolkit(),
            )
            .unwrap();
            let before = empty;
            assert!(
                empty.restore_additional(&bad, f.c, Some(f.r)).is_err(),
                "{at}"
            );
            assert_eq!(empty, before);
        }
    }
    #[test]
    fn new_npc_recovery_respects_level_mp_paralysis_and_status_veil() {
        use crate::{
            friendly_afflictions::{Action, Effect},
            job_abilities::Ability,
        };
        let healer = Member::SanDoriaHealer;
        let mut failed = SealFixture::new();
        failed.hp = 1000;
        failed.s.actors[index(healer)].mp = 8; //Cannot select Paralyna on itself.
        failed.field.apply(0, Effect::Poison, 900);
        failed.field.apply(healer as u8, Effect::Paralyze, 900);
        failed.force_paralysis();
        assert_eq!(failed.step(), vec![Event::Paralyzed(healer, Action::Spell)]);
        assert_eq!(failed.s.recovery_revision(), 2);
        assert_eq!(failed.s.actor(healer).mp, 8);
        assert_eq!(failed.s.spell_recast(healer, Spell::Poisona), 0);
        assert_eq!(failed.field.retry(healer as u8, Action::Spell), 120);
        for level in [5, 6, 49, 50] {
            let mut f = SealFixture::new();
            f.hp = 1000;
            f.s.level = level;
            f.field.apply(0, Effect::Poison, 900);
            f.field
                .apply(Member::SanDoriaGuardian as u8, Effect::Poison, 900);
            let first = f.step();
            if level == 5 {
                assert_eq!(f.s.recovery_revision(), 1);
                assert!(!first.contains(&Event::Cast(healer, Spell::Poisona)));
                continue;
            }
            if level == 50 {
                assert_eq!(first, vec![Event::Ability(healer, Ability::DivineSeal)]);
                assert_eq!(f.step(), vec![Event::Cast(healer, Spell::Poisona)]);
            } else {
                assert_eq!(first, vec![Event::Cast(healer, Spell::Poisona)]);
            }
            for _ in 0..60 {
                f.step();
            }
            assert_eq!(f.field.remaining(0, Effect::Poison), 0);
            assert_eq!(
                f.field
                    .remaining(Member::SanDoriaGuardian as u8, Effect::Poison)
                    == 0,
                level == 50
            );
            assert_eq!(f.s.actor(healer).mp, 16);
        }
    }
    #[test]
    fn companion_seal_pays_one_action_then_one_spell_and_restores_the_exact_paid_cast() {
        use crate::job_abilities::Ability;
        let mut f = SealFixture::new();
        let healer = Member::SanDoriaHealer;
        assert_eq!(f.step(), vec![Event::Ability(healer, Ability::DivineSeal)]);
        assert_eq!(f.s.actor(healer).mp, 24);
        assert_eq!(f.s.actor(healer).cast, NONE);
        assert_eq!(f.abilities.healing_revision(), 2);
        assert_eq!(
            f.abilities.recast(healer as u8, Ability::DivineSeal),
            36_000
        );
        assert_eq!(f.step(), vec![Event::Cast(healer, Spell::CureII)]);
        assert_eq!(f.s.actor(healer).mp, 0);
        assert_eq!(f.abilities.sealed_spell(healer as u8), Some(Spell::CureII));
        for _ in 0..37 {
            f.step();
        }
        let mut resumed = State::decode_with_toolkit(
            &f.s.encode_prefix(),
            f.c,
            Some(f.r),
            &f.s.encode_recovery(),
            &f.s.encode_toolkit(),
        )
        .unwrap();
        resumed
            .restore_additional(&f.s.encode_additional(), f.c, Some(f.r))
            .unwrap();
        let mut restored_abilities =
            crate::job_abilities::State::decode(&f.abilities.encode()).unwrap();
        restored_abilities
            .decode_healing(&f.abilities.encode_healing())
            .unwrap();
        restored_abilities
            .validate_casts(crate::real_magic::State::default(), resumed)
            .unwrap();
        let mut continued = SealFixture {
            s: resumed,
            abilities: restored_abilities,
            ..f
        };
        let mut heals = Vec::new();
        for _ in 37..180 {
            let events = f.step();
            assert_eq!(events, continued.step());
            heals.extend(
                events
                    .into_iter()
                    .filter(|e| matches!(e, Event::SpellHeal(..))),
            );
            assert_eq!(f.s, continued.s);
            assert_eq!(f.abilities, continued.abilities);
        }
        assert_eq!(heals, vec![Event::SpellHeal(healer, Spell::CureII, 0, 180)]);
        assert_eq!(f.hp, 280);
        assert_eq!(f.s.actor(healer).mp, 0);
        assert_eq!(f.abilities.sealed_spell(healer as u8), None);
        assert!(f.abilities.healing_enabled());
    }
    #[test]
    fn companion_veil_requires_whm50_and_uses_selected_center_not_caster_range() {
        use crate::{friendly_afflictions::Effect, job_abilities::Ability};
        let healer = Member::SanDoriaHealer;
        let guardian = Member::SanDoriaGuardian;
        let far = Member::SanDoriaMage;
        for level in [49, 50] {
            let mut f = SealFixture::new();
            f.s.level = level;
            f.hp = 1000;
            for actor in [0, guardian as u8, far as u8] {
                f.field.apply(actor, Effect::Paralyze, 900);
            }
            f.field.apply(guardian as u8, Effect::Silence, 900);
            // Caster can reach everyone; the far recipient is outside the primary's area/LOS.
            f.area[0][far as usize] = false;
            let first = f.step();
            if level == 50 {
                assert_eq!(first, vec![Event::Ability(healer, Ability::DivineSeal)]);
                assert_eq!(f.step(), vec![Event::Cast(healer, Spell::Paralyna)]);
            } else {
                assert_eq!(first, vec![Event::Cast(healer, Spell::Paralyna)]);
                assert_eq!(f.abilities.healing_revision(), 0);
            }
            let mut removed = Vec::new();
            for _ in 0..60 {
                removed.extend(
                    f.step()
                        .into_iter()
                        .filter(|e| matches!(e, Event::StatusRemoved(..))),
                );
            }
            assert_eq!(f.field.remaining(0, Effect::Paralyze), 0);
            assert_eq!(
                f.field.remaining(guardian as u8, Effect::Paralyze) == 0,
                level == 50
            );
            assert!(f.field.remaining(guardian as u8, Effect::Silence) > 0);
            assert!(f.field.remaining(far as u8, Effect::Paralyze) > 0);
            assert_eq!(removed.len(), if level == 50 { 2 } else { 1 });
            assert_eq!(f.s.actor(healer).mp, 12);
            assert_eq!(f.abilities.sealed_spell(healer as u8), None);
        }
    }
    #[test]
    fn companion_seal_selection_obeys_orders_level_placement_and_opportunity() {
        use crate::job_abilities::Ability;
        let healer = Member::SanDoriaHealer;
        for case in 0..11 {
            let mut f = SealFixture::new();
            match case {
                0 => {
                    f.s.set_order(Order::Hold);
                }
                1 => {
                    f.s.set_order(Order::Follow);
                }
                2 => {
                    f.s.set_order(Order::Retreat);
                }
                3 => f.s.actors[index(healer)].placed = false,
                4 => f.s.actors[index(healer)].moving = true,
                5 => f.s.actors[index(healer)].swing = 0,
                6 => f.asleep[healer as usize] = true,
                7 => {
                    f.field.apply(
                        healer as u8,
                        crate::friendly_afflictions::Effect::Silence,
                        600,
                    );
                }
                8 => f.s.level = 14,
                9 => f.r.finish(crate::practice::Outcome::Stopped),
                10 => f.s.actors[index(healer)].hp = 0,
                _ => unreachable!(),
            }
            let events = f.step();
            assert!(
                !events.contains(&Event::Ability(healer, Ability::DivineSeal)),
                "case {case}"
            );
            assert_eq!(f.abilities.healing_revision(), 0, "case {case}");
        }
        let mut f = SealFixture::new();
        f.hp = 650;
        f.step();
        assert_eq!(
            f.abilities.healing_revision(),
            0,
            "ordinary noncritical cure conserves the seal"
        );
    }
    #[test]
    fn companion_sealed_cure_selects_the_cheapest_sufficient_spell_without_extra_mp() {
        let mut f = SealFixture::new();
        let healer = Member::SanDoriaHealer;
        f.hp = 650; //350 missing: ordinary Cure IV costs88, sealed Cure III costs46.
        f.s.actors[index(healer)].mp = 100;
        f.abilities.begin(
            healer as u8,
            crate::job_abilities::Ability::DivineSeal,
            true,
        );
        assert_eq!(f.step(), vec![Event::Cast(healer, Spell::CureIII)]);
        assert_eq!(f.s.actor(healer).mp, 54);
        for _ in 0..150 {
            f.step();
        }
        assert_eq!(f.hp, 1000);
        assert_eq!(f.s.actor(healer).mp, 54);
    }
    #[test]
    fn companion_level_loss_clears_seal_effect_without_refunding_the_paid_spell() {
        use crate::{friendly_afflictions::Effect, job_abilities::Ability};
        let healer = Member::SanDoriaHealer;
        let mut f = SealFixture::new();
        f.step();
        f.step();
        let paid = f.s.actor(healer).mp;
        let recast = f.abilities.recast(healer as u8, Ability::DivineSeal);
        f.s.level = 14; //Cure II stays eligible; Divine Seal does not.
        f.abilities.reconcile(f.c, true, f.s);
        assert_eq!(f.abilities.sealed_spell(healer as u8), None);
        assert!(f.s.casting_pose(healer).is_some());
        assert_eq!(f.s.actor(healer).mp, paid);
        assert_eq!(
            f.abilities.recast(healer as u8, Ability::DivineSeal),
            recast
        );
        for _ in 0..135 {
            f.step();
        }
        assert_eq!(f.hp, 190); //The ordinary paid spell resolves once at base potency.
        let mut veil = SealFixture::new();
        veil.hp = 1000;
        veil.field.apply(0, Effect::Paralyze, 900);
        veil.field
            .apply(Member::SanDoriaGuardian as u8, Effect::Paralyze, 900);
        veil.step();
        veil.step();
        assert!(veil.abilities.veiled_cast(healer as u8, Spell::Paralyna));
        veil.s.level = 49;
        veil.abilities.reconcile(veil.c, true, veil.s);
        assert_eq!(veil.abilities.sealed_spell(healer as u8), None);
        for _ in 0..60 {
            veil.step();
        }
        assert_eq!(veil.field.remaining(0, Effect::Paralyze), 0);
        assert!(
            veil.field
                .remaining(Member::SanDoriaGuardian as u8, Effect::Paralyze)
                > 0
        );
        assert_eq!(veil.s.actor(healer).mp, 12);
    }
    #[test]
    fn companion_seal_paralysis_and_interruption_keep_the_cooldown_and_return_mp() {
        use crate::{
            friendly_afflictions::{Action, Effect},
            job_abilities::Ability,
        };
        let healer = Member::SanDoriaHealer;
        let actor = healer as u8;
        let mut failed_activation = SealFixture::new();
        failed_activation.field.apply(actor, Effect::Paralyze, 600);
        failed_activation.force_paralysis();
        assert_eq!(
            failed_activation.step(),
            vec![Event::Paralyzed(healer, Action::Ability)]
        );
        assert_eq!(failed_activation.abilities.healing_revision(), 2);
        assert_eq!(
            failed_activation
                .abilities
                .remaining(actor, Ability::DivineSeal),
            0
        );
        assert_eq!(
            failed_activation
                .abilities
                .recast(actor, Ability::DivineSeal),
            36_000
        );
        assert_eq!(failed_activation.s.actor(healer).mp, 24);
        let mut failed_cast = SealFixture::new();
        failed_cast.step();
        failed_cast.field.apply(actor, Effect::Paralyze, 600);
        failed_cast.force_paralysis();
        assert_eq!(
            failed_cast.step(),
            vec![Event::Paralyzed(healer, Action::Spell)]
        );
        assert_eq!(failed_cast.s.actor(healer).mp, 24);
        assert_eq!(failed_cast.s.spell_recast(healer, Spell::CureII), 0);
        assert_eq!(
            failed_cast.abilities.remaining(actor, Ability::DivineSeal),
            0
        );
        assert_eq!(failed_cast.abilities.sealed_spell(actor), None);
        let mut interrupted = SealFixture::new();
        interrupted.step();
        interrupted.step();
        interrupted.field.apply(actor, Effect::Silence, 600);
        interrupted.step();
        assert_eq!(interrupted.s.actor(healer).mp, 24, "the MP comes back");
        assert!(interrupted.s.spell_recast(healer, Spell::CureII) > 0);
        assert_eq!(interrupted.hp, 100);
        assert_eq!(interrupted.abilities.sealed_spell(actor), None);
        assert_eq!(
            interrupted.abilities.remaining(actor, Ability::DivineSeal),
            0
        );
        assert!(interrupted.abilities.recast(actor, Ability::DivineSeal) > 0);
    }
    #[test]
    fn friendly_silence_stops_companion_casts_and_returns_mp_and_paralysis_spends_no_spell_cost() {
        use crate::friendly_afflictions::{Action, Effect, Field};
        let (c, mut state, mut round) = tiered_setup();
        let healer = Member::SanDoriaHealer;
        let i = index(healer);
        let asleep = std::array::from_fn(|n| n != 0 && n != healer as usize);
        let mut field = Field::default();
        field.adopt(c, true).unwrap();
        let mut rng = crate::melee_skills::State::default();
        rng.adopt(c, [0; 4]).unwrap();
        let mut hp = 1;
        let mp = state.actor(healer).mp;
        field.apply(healer as u8, Effect::Silence, 600);
        state.tick_with_afflictions(
            c.party(),
            Some(&mut round),
            ([true; 6], [[true; 7]; 6], asleep),
            &mut hp,
            1000,
            None,
            Some((&mut field, &mut rng)),
        );
        assert_eq!(state.actor(healer).mp, mp);
        assert!(state.casting_pose(healer).is_none());
        field.remove(healer as u8, Effect::Silence);
        state.tick_with_afflictions(
            c.party(),
            Some(&mut round),
            ([true; 6], [[true; 7]; 6], asleep),
            &mut hp,
            1000,
            None,
            Some((&mut field, &mut rng)),
        );
        let cast = Spell::decode(state.actor(healer).spell).unwrap();
        assert!(state.actor(healer).mp < mp);
        assert_eq!(state.member_mana(healer), mp, "shown until it completes");
        let paid_recast = state.spell_recast(healer, cast);
        field.apply(healer as u8, Effect::Silence, 600);
        state.tick_with_afflictions(
            c.party(),
            Some(&mut round),
            ([true; 6], [[true; 7]; 6], asleep),
            &mut hp,
            1000,
            None,
            Some((&mut field, &mut rng)),
        );
        assert!(state.casting_pose(healer).is_none());
        assert_eq!(state.actor(healer).mp, mp);
        assert_eq!(state.spell_recast(healer, cast), paid_recast - 1);
        assert_eq!(hp, 1);
        // Private ready-action fixture: only this healer can attempt an action.
        field.remove(healer as u8, Effect::Silence);
        field.apply(healer as u8, Effect::Paralyze, 600);
        state.actors[i].cure_recast = 0;
        state.spell_recasts[i].fill(0);
        for _ in 0..128 {
            let mut probe = rng;
            if probe.roll(crate::friendly_afflictions::CHANCE_PERCENT) {
                break;
            }
            rng.roll(100);
        }
        let before = state;
        let events = state.tick_with_afflictions(
            c.party(),
            Some(&mut round),
            ([true; 6], [[true; 7]; 6], asleep),
            &mut hp,
            1000,
            None,
            Some((&mut field, &mut rng)),
        );
        assert!(events.contains(&Event::Paralyzed(healer, Action::Spell)));
        assert_eq!(state.actor(healer).mp, before.actor(healer).mp);
        assert_eq!(state.spell_recast(healer, cast), 0);
        assert!(state.casting_pose(healer).is_none());
        assert!(field.retry(healer as u8, Action::Spell) > 0);
    }
    #[test]
    fn defenses_companion_actual_parried_impact_keeps_tp_and_player_progress() {
        use crate::melee_skills::Skill;
        let (c, mut state, mut round) = setup();
        state.set_order(Order::Assist);
        let m = Member::SanDoriaGuardian;
        state.actors[index(m)].swing = 14;
        state.actors[index(m)].provoke_recast = 100;
        let mut rng = crate::melee_skills::State::default();
        rng.adopt(c, [0; 4]).unwrap();
        rng.adopt_extension(c, true).unwrap();
        rng.adopt_defense(c, true).unwrap();
        let f = crate::physical::Fighter {
            level: 5,
            stats: crate::attributes::Values([30; 7]),
            damage: 98,
            rank: 10,
            attack: 100,
            defense: 100,
            accuracy: 100,
            evasion: 100,
            staff: false,
            critical: false,
            critical_bonus: 0,
            critical_evasion: 0,
            critical_damage: 0,
            critical_defense: 0,
            damage_limit: 0,
            immune: false,
        };
        let p = crate::physical::DefenseProfile {
            recipient: round.opponent.npc_id(),
            skills: [200; 3],
            eligible: [false, false, true],
            shield: None,
            parry_bonus: 0,
            shield_bonus: 0,
            block_bonus: 0,
        };
        let physics = crate::physical::CompanionResolution {
            attackers: [f; 6],
            target: f,
            defenses: [p; 6],
        };
        let mut expected = None;
        for _ in 0..256 {
            let mut probe = rng;
            if probe.roll(crate::defensive_skills::chance(200, 100, None)) {
                expected = Some(probe);
                break;
            }
            rng.roll(100);
        }
        let expected = expected.unwrap();
        let mut field = crate::friendly_afflictions::Field::default();
        field.adopt(c, true).unwrap();
        let mut hp = round.player_hp;
        let cap = hp;
        let before = round.enemy_hp;
        let tp = state.actor(m).tp;
        let events = state.tick_with_afflictions(
            c.party(),
            Some(&mut round),
            (
                [false, true, false, false, false, false],
                [[false; 7]; 6],
                [false; 7],
            ),
            &mut hp,
            cap,
            Some(MeleeRules {
                physical: Some(physics),
                physical_percent: [100; 6],
                cycle_percent: [100; 6],
                hits: [true; 6],
                tp: [61; 6],
            }),
            Some((&mut field, &mut rng)),
        );
        assert!(events.contains(&Event::Defended(m, Skill::Parry)));
        assert!(events.contains(&Event::Hit(m, 0)));
        assert_eq!(round.enemy_hp, before);
        assert_eq!(state.actor(m).tp, tp);
        assert_eq!(rng, expected);
        assert!(Skill::DEFENSIVE.into_iter().all(|s| rng.raw(s) == 0));
    }
    #[test]
    fn puppetmaster_circuits_legacy_flash_miss_has_no_tp_but_zero_damage_contact_retains_tp() {
        let (career, mut state, mut round) = setup();
        let member = Member::SanDoriaGuardian;
        state.set_order(Order::Assist);
        let mut hp = round.player_hp;
        let cap = hp;
        let before = round.enemy_hp;
        for hit in [false, true] {
            state.actors[index(member)].swing = 14;
            state.tick_with_healing_blocked(
                career.party(),
                Some(&mut round),
                (
                    [false, true, false, false, false, false],
                    [[false; 7]; 6],
                    [false; 7],
                ),
                ActionRules {
                    blocked: [false; 6],
                    fallback_cycle_percent: [100; 6],
                    legacy_payload: true,
                },
                &mut hp,
                cap,
                Some(MeleeRules {
                    physical: None,
                    physical_percent: [0; 6],
                    cycle_percent: [100; 6],
                    hits: [hit; 6],
                    tp: [100; 6],
                }),
                None,
                None,
            );
            assert_eq!(round.enemy_hp, before);
            assert_eq!(state.actor(member).tp, if hit { 100 } else { 0 });
        }
    }
    #[test]
    fn physical_companion_actual_damage_rng_tp_and_lethal_suppression() {
        let (c, mut state, mut round) = setup();
        round.enemy_hp = 1000;
        state.set_order(Order::Assist);
        let m = Member::SanDoriaGuardian;
        state.actors[index(m)].swing = 14;
        state.actors[index(m)].provoke_recast = 100;
        let mut rng = crate::melee_skills::State::default();
        rng.adopt(c, [0; 4]).unwrap();
        let mut field = crate::friendly_afflictions::Field::default();
        field.adopt(c, true).unwrap();
        let fighter = crate::physical::Fighter {
            level: 5,
            stats: crate::attributes::Values([30; 7]),
            damage: 98,
            rank: 10,
            attack: 100,
            defense: 100,
            accuracy: 100,
            evasion: 100,
            staff: false,
            critical: false,
            critical_bonus: 0,
            critical_evasion: 0,
            critical_damage: 0,
            critical_defense: 0,
            damage_limit: 0,
            immune: false,
        };
        let physics = crate::physical::CompanionResolution {
            defenses: [Default::default(); 6],
            attackers: [fighter; 6],
            target: fighter,
        };
        let rules = || MeleeRules {
            physical: Some(physics),
            // Obsolete damage multipliers must not run after shared resolution.
            physical_percent: [999; 6],
            cycle_percent: [100; 6],
            hits: [true; 6],
            tp: [61; 6],
        };
        let mut hp = round.player_hp;
        let cap = hp;
        let reach = [false, true, false, false, false, false];
        let initial_state = state;
        let initial_round = round;
        let initial_rng = rng;
        let mut predicted = rng;
        let damage = physics.resolve(m, &mut predicted);
        assert!(damage > 0 && damage < round.enemy_hp);
        let before = round.enemy_hp;
        let events = state.tick_with_afflictions(
            c.party(),
            Some(&mut round),
            (reach, [[false; 7]; 6], [false; 7]),
            &mut hp,
            cap,
            Some(rules()),
            Some((&mut field, &mut rng)),
        );
        assert!(events.contains(&Event::Hit(m, damage)));
        assert_eq!(round.enemy_hp, before - damage);
        assert_eq!(rng, predicted);
        assert_eq!(state.actor(m).tp, 61);
        assert_eq!(state.actor(m).threat, damage);

        // Every cancelled opportunity retains exactly the saved damage stream.
        for mode in 0..5 {
            let mut s = initial_state;
            let mut r = initial_round;
            let mut rng = initial_rng;
            let mut rules = rules();
            let mut reach = reach;
            match mode {
                0 => rules.hits[index(m)] = false,
                1 => reach[index(m)] = false,
                2 => r.set_barrier(crate::shadow_battle::Barrier::Physical),
                3 => rules.physical.as_mut().unwrap().target.immune = true,
                _ => {
                    s.actors[index(m)].hp = 0;
                }
            }
            let old_hp = r.enemy_hp;
            s.tick_with_afflictions(
                c.party(),
                Some(&mut r),
                (reach, [[false; 7]; 6], [false; 7]),
                &mut hp,
                cap,
                Some(rules),
                Some((&mut field, &mut rng)),
            );
            assert_eq!(r.enemy_hp, old_hp, "blocked opportunity {mode}");
            assert_eq!(
                rng, initial_rng,
                "blocked opportunity {mode} sampled damage"
            );
            assert_eq!(s.actor(m).tp, 0);
        }
        let mut s = initial_state;
        let mut r = initial_round;
        let mut rng = initial_rng;
        r.enemy_hp = 1;
        // A second queued companion cannot sample damage after the lethal hit.
        let next = Member::SanDoriaRanger;
        s.actors[index(next)].swing = 14;
        let mut reach = reach;
        reach[index(next)] = true;
        let events = s.tick_with_afflictions(
            c.party(),
            Some(&mut r),
            (reach, [[false; 7]; 6], [false; 7]),
            &mut hp,
            cap,
            Some(rules()),
            Some((&mut field, &mut rng)),
        );
        assert!(events.contains(&Event::Hit(m, 1)));
        assert_eq!(r.outcome, crate::practice::Outcome::Won);
        assert_eq!(rng, predicted);
        assert_eq!(s.actor(m).tp, 61);
        assert_eq!(s.actor(next).tp, 0);
    }
    #[test]
    fn adopted_companion_normal_misses_tp_and_defeat_preserve_legacy_policy() {
        let (c, mut state, mut r) = setup();
        state.set_order(Order::Assist);
        let m = Member::SanDoriaGuardian;
        state.actors[index(m)].swing = 14;
        let mut hp = r.player_hp;
        let cap = hp;
        let before = r.enemy_hp;
        let reach = [false, true, false, false, false, false];
        state.tick_with_melee(
            c.party(),
            Some(&mut r),
            (reach, [[true; 7]; 6], [false; 7]),
            &mut hp,
            cap,
            Some(MeleeRules {
                physical: None,
                physical_percent: [100; 6],
                cycle_percent: [100; 6],
                hits: [false; 6],
                tp: [61; 6],
            }),
        );
        assert_eq!(r.enemy_hp, before);
        assert_eq!(state.actor(m).tp, 0);
        state.actors[index(m)].swing = 14;
        state.tick_with_melee(
            c.party(),
            Some(&mut r),
            (reach, [[true; 7]; 6], [false; 7]),
            &mut hp,
            cap,
            Some(MeleeRules {
                physical: None,
                physical_percent: [100; 6],
                cycle_percent: [100; 6],
                hits: [true; 6],
                tp: [61; 6],
            }),
        );
        assert!(r.enemy_hp < before);
        assert_eq!(state.actor(m).tp, 61);
        state.hurt_physical(m, 1, true);
        assert_eq!(state.actor(m).tp, 82);
        let mut legacy = state;
        state.hurt_physical(m, u16::MAX, true);
        assert_eq!(state.actor(m).tp, 0);
        legacy.hurt_physical(m, u16::MAX, false);
        assert_eq!(legacy.actor(m).tp, 82);
    }
    #[test]
    fn tiered_cure_has_independent_paid_recast_and_exact_midcast_resume() {
        let (c, mut s, _) = tiered_setup();
        let healer = Member::SanDoriaHealer;
        let cap = crate::resources::caps(c).hp;
        let mut hp = cap - 300;
        let mp = s.actor(healer).mp;
        let e = s.tick(c.party(), None, [false; 6], [[true; 7]; 6], &mut hp, cap);
        assert!(e.contains(&Event::Cast(healer, Spell::CureIV)));
        assert_eq!(s.actor(healer).mp, mp - 88);
        assert_eq!(s.spell_recast(healer, Spell::CureIV), 480);
        assert_eq!(s.spell_recast(healer, Spell::CureII), 0);
        for _ in 0..75 {
            s.tick(c.party(), None, [false; 6], [[true; 7]; 6], &mut hp, cap);
        }
        assert_eq!(s.casting_pose(healer), Some(15));
        let prefix = s.encode_prefix();
        assert!(State::decode_with_recovery(&prefix, c, None, &s.encode_recovery()).is_err());
        assert_eq!(
            State::decode_with_toolkit(&prefix, c, None, &s.encode_recovery(), &s.encode_toolkit())
                .unwrap(),
            s
        );
        for at in [0, 4, 8] {
            let mut bad = s.encode_toolkit();
            bad[at] ^= 128;
            assert!(
                State::decode_with_toolkit(&prefix, c, None, &s.encode_recovery(), &bad).is_err()
            );
        }
        let mut bad = s.encode_toolkit();
        bad[16..18].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(State::decode_with_toolkit(&prefix, c, None, &s.encode_recovery(), &bad).is_err());
        let mut bad = s.encode_toolkit();
        bad[340..342].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(State::decode_with_toolkit(&prefix, c, None, &s.encode_recovery(), &bad).is_err());
        for _ in 75..150 {
            s.tick(c.party(), None, [false; 6], [[true; 7]; 6], &mut hp, cap);
        }
        assert_eq!(hp, cap);
        assert_eq!(s.actor(healer).mp, mp - 88);
        assert_eq!(s.spell_recast(healer, Spell::CureIV), 330);
        // Next heal uses another ready spell without sharing Cure IV's cooldown.
        // The deficit is a fraction of the live cap because the earned Max HP Boost
        // trait raises the cap, and the 65% heal threshold scales with it.
        hp = cap - (u32::from(cap) * 37 / 100) as u16;
        let e = s.tick(c.party(), None, [false; 6], [[true; 7]; 6], &mut hp, cap);
        assert!(e.contains(&Event::Cast(healer, Spell::CureIII)));
        let paid = s.actor(healer).mp;
        s.hurt(healer, 1);
        assert_eq!(s.actor(healer).cast, NONE);
        assert_eq!(s.actor(healer).mp, paid);
        assert!(s.spell_recast(healer, Spell::CureIII) > 0);
    }

    #[test]
    fn stona_viruna_recovery_record_restores_bounded_independent_cooldowns() {
        let (c, mut s, _) = tiered_setup();
        assert!(s.adopt_status_recovery().unwrap());
        let healer = Member::SanDoriaHealer;
        s.start_recast(healer, Spell::Stona, 123);
        s.start_recast(healer, Spell::Viruna, 234);
        assert_eq!(s.spell_recast(healer, Spell::Stona), 123);
        assert_eq!(s.spell_recast(healer, Spell::Viruna), 234);

        let restored = State::decode_with_status_recovery(
            &s.encode_prefix(),
            c,
            None,
            &s.encode_recovery(),
            &s.encode_toolkit(),
            &s.encode_status_recovery(),
        )
        .unwrap();
        assert_eq!(restored, s);
        let mut bad = s.encode_status_recovery();
        bad[16..18].copy_from_slice(&u16::MAX.to_le_bytes());
        assert!(State::decode_with_status_recovery(
            &s.encode_prefix(),
            c,
            None,
            &s.encode_recovery(),
            &s.encode_toolkit(),
            &bad,
        )
        .is_err());
    }

    #[test]
    fn companion_stona_and_viruna_remove_only_their_matching_party_status() {
        let (c, mut s, round) = tiered_setup();
        let healer = Member::SanDoriaHealer;
        assert!(c.party().is_active(healer));
        s.adopt_status_recovery().unwrap();
        s.traits.adopt(c, true).unwrap();
        s.traits_extra.adopt(c, true).unwrap();
        s.traits_extra.apply_petrify(0, 900);
        s.traits.apply_virus(0, 900);
        let cap = crate::resources::caps(c).hp;
        let mut hp = cap;
        let healer_mp = s.actor(healer).mp;
        let first = s.tick(c.party(), None, [false; 6], [[true; 7]; 6], &mut hp, cap);
        assert!(first.contains(&Event::Cast(healer, Spell::Stona)));
        assert_eq!(s.actor(healer).mp, healer_mp - 40);
        assert_eq!(s.spell_recast(healer, Spell::Stona), 300);
        for _ in 0..60 {
            let events = s.tick(c.party(), None, [false; 6], [[true; 7]; 6], &mut hp, cap);
            if events.contains(&Event::StatusRemoved(healer, Spell::Stona, 0)) {
                break;
            }
        }
        assert!(!s.traits_extra.petrified(0));
        assert!(s.traits.virus(0) > 0);

        let first = s.tick(c.party(), None, [false; 6], [[true; 7]; 6], &mut hp, cap);
        assert!(first.contains(&Event::Cast(healer, Spell::Viruna)));
        assert_eq!(s.actor(healer).mp, healer_mp - 88);
        for _ in 0..60 {
            let events = s.tick(c.party(), None, [false; 6], [[true; 7]; 6], &mut hp, cap);
            if events.contains(&Event::StatusRemoved(healer, Spell::Viruna, 0)) {
                break;
            }
        }
        assert_eq!(s.traits.virus(0), 0);
        assert_eq!(s.traits_extra.petrify(0), 0);
        s.adopt_cursna().unwrap();
        let companion = Member::SanDoriaGuardian;
        s.apply_combat_curse(0);
        s.apply_combat_curse(companion as u8);
        let first = s.tick(c.party(), None, [false; 6], [[true; 7]; 6], &mut hp, cap);
        assert!(first.contains(&Event::Cast(healer, Spell::Cursna)));
        assert_eq!(s.actor(healer).mp, healer_mp - 118);
        let mut removed_player = false;
        for _ in 0..180 {
            let events = s.tick(c.party(), None, [false; 6], [[true; 7]; 6], &mut hp, cap);
            removed_player |= events.contains(&Event::StatusRemoved(healer, Spell::Cursna, 0));
        }
        assert!(removed_player);
        assert_eq!(s.combat_curse().remaining(0), 0);
        assert!(s.combat_curse().remaining(companion as u8) > 0);
        let mut second_cast = false;
        for _ in 0..421 {
            let events = s.tick(c.party(), None, [false; 6], [[true; 7]; 6], &mut hp, cap);
            if events.contains(&Event::Cast(healer, Spell::Cursna)) {
                second_cast = true;
                break;
            }
        }
        assert!(second_cast);
        for _ in 0..180 {
            s.tick(c.party(), None, [false; 6], [[true; 7]; 6], &mut hp, cap);
        }
        assert_eq!(s.combat_curse().remaining(companion as u8), 0);
        s.validate(c, Some(round)).unwrap();
    }
    #[test]
    fn tiered_damage_uses_real_spell_cost_potency_and_does_not_revive_or_ignore_order() {
        let (c, mut s, mut r) = tiered_setup();
        let mage = Member::SanDoriaMage;
        let mp = s.actor(mage).mp;
        let mut hp = r.player_hp;
        let cap = hp;
        let reach = [false, false, false, true, false, false];
        let e = s.tick(c.party(), Some(&mut r), reach, [[true; 7]; 6], &mut hp, cap);
        // Davoi scout460HP: Thunder II155 is the strongest affordable eligible spell.
        assert!(e.contains(&Event::Cast(mage, Spell::ThunderII)));
        assert_eq!(s.actor(mage).mp, mp - 37);
        for _ in 0..Spell::ThunderII.definition().casting_ticks {
            s.tick(c.party(), Some(&mut r), reach, [[true; 7]; 6], &mut hp, cap);
        }
        assert_eq!(r.enemy_hp, 460 - 155);
        assert_eq!(s.actor(mage).mp, mp - 37);
        s.hurt(Member::SanDoriaGuardian, u16::MAX);
        s.set_order(Order::Hold);
        let paid = s.actor(Member::SanDoriaHealer).mp;
        for _ in 0..200 {
            s.tick(c.party(), None, reach, [[true; 7]; 6], &mut hp, cap);
        }
        assert_eq!(s.actor(Member::SanDoriaGuardian).hp, 0);
        assert_eq!(s.actor(Member::SanDoriaHealer).mp, paid);
    }
    #[test]
    fn support_caster_prioritizes_healing_and_reserves_mp_before_offense() {
        let (mut c, mut base, mut r) = tiered_setup();
        for m in Member::ALL {
            if c.party().is_active(m) {
                c.dismiss_companion(m).unwrap();
            }
        }
        let support = Member::SanDoriaSupport;
        c.invite_companion(support).unwrap();
        let mp = base.member_caps(support).mp;
        base.actors[index(support)].mp = mp;
        let cap = crate::resources::caps(c).hp;
        let mut hp = cap;
        let mut nuke = base;
        let e = nuke.tick(
            c.party(),
            Some(&mut r),
            [true; 6],
            [[true; 7]; 6],
            &mut hp,
            cap,
        );
        assert!(e.contains(&Event::Cast(support, Spell::FireII)));
        assert!(nuke.actor(support).mp >= crate::companion_magic::reserve(Job::RedMage, 50, mp));
        let mut heal = base;
        hp = cap - 300;
        let e = heal.tick(
            c.party(),
            Some(&mut r),
            [true; 6],
            [[true; 7]; 6],
            &mut hp,
            cap,
        );
        assert!(e.contains(&Event::Cast(support, Spell::CureIV)));
        let mut empty = base;
        empty.actors[index(support)].mp = 7;
        empty.tick(
            c.party(),
            Some(&mut r),
            [true; 6],
            [[true; 7]; 6],
            &mut hp,
            cap,
        );
        assert_eq!(empty.actor(support).cast, NONE);
        assert_eq!(empty.actor(support).mp, 7);
    }
    #[test]
    fn job_level_drop_interrupts_ineligible_companion_cast_without_cooldown_refund() {
        let (c, mut s, _) = tiered_setup();
        let healer = Member::SanDoriaHealer;
        let cap = crate::resources::caps(c).hp;
        let mut hp = cap - 300;
        s.tick(c.party(), None, [false; 6], [[true; 7]; 6], &mut hp, cap);
        assert_eq!(s.actor(healer).spell, Spell::CureIV as u16);
        let paid = s.actor(healer).mp;
        let mut low =
            Career::start_campaign_encounters(Job::Warrior, crate::campaign::Campaign::SanDoria)
                .unwrap();
        low.recruit_companion(healer).unwrap();
        low.invite_companion(healer).unwrap();
        s.reconcile_level(low);
        s.validate(low, None).unwrap();
        assert_eq!(s.actor(healer).cast, NONE);
        assert!(s.actor(healer).mp <= paid);
        assert_eq!(s.spell_recast(healer, Spell::CureIV), 480);
    }
    #[test]
    fn shared_spell_policy_charges_baseline_stone_and_resumes_after_legacy_cast_bound() {
        let (c, mut s, mut r) = setup();
        s.adopt_shared_spells().unwrap();
        let mage = Member::SanDoriaMage;
        let mp = s.actor(mage).mp;
        let mut hp = r.player_hp;
        let cap = hp;
        let reach = [false, false, false, true, false, false];
        s.tick(c.party(), Some(&mut r), reach, [[true; 7]; 6], &mut hp, cap);
        assert_eq!(s.actor(mage).mp, mp - 4);
        assert_eq!(s.actor(mage).stone_recast, 144);
        // A cast saved under the older, longer cast time is past today's.
        s.actors[index(mage)].stone_recast = 390;
        s.actors[index(mage)].cast = 40;
        let prefix = s.encode_prefix();
        let resumed =
            State::decode_with_recovery(&prefix, c, Some(r), &s.encode_recovery()).unwrap();
        assert_eq!(resumed, s);
        s.tick(c.party(), Some(&mut r), reach, [[true; 7]; 6], &mut hp, cap);
        assert_eq!(s.actor(mage).cast, NONE);
        assert_eq!(s.actor(mage).mp, mp - 4);
        let (c, mut old, mut r) = setup();
        let mut hp = r.player_hp;
        old.tick(c.party(), Some(&mut r), reach, [[true; 7]; 6], &mut hp, cap);
        let before = old;
        assert!(old.adopt_shared_spells().is_err());
        assert_eq!(old, before);
    }
    #[test]
    fn sleeping_members_stop_and_healer_cure_wakes_full_hp_only_in_range() {
        let (c, mut s, mut r) = setup();
        s.set_order(Order::Assist);
        let healer = Member::SanDoriaHealer;
        let mut hp = r.player_hp;
        let cap = hp;
        let asleep = std::array::from_fn(|i| i != usize::from(healer as u8));
        let mp = s.actor(healer).mp;
        let first = s.tick_with_sleep(
            c.party(),
            Some(&mut r),
            ([true; 6], [[true; 7]; 6], asleep),
            &mut hp,
            cap,
        );
        assert!(first.contains(&Event::Cast(healer, Spell::Cure)));
        assert_eq!(s.actor(healer).heal_target, 0);
        assert_eq!(s.actor(healer).mp, mp - 8);
        let mut events = Vec::new();
        for _ in 0..120 {
            events.extend(s.tick_with_sleep(
                c.party(),
                Some(&mut r),
                ([true; 6], [[true; 7]; 6], asleep),
                &mut hp,
                cap,
            ));
        }
        assert!(events.contains(&Event::Heal(healer, 0, 0)));
        assert!(events.contains(&Event::Wake(healer, 0)));
        assert_eq!(hp, cap);
        for m in c.party().members().filter(|m| *m != healer) {
            assert_eq!(s.actor(m).cast, NONE);
            assert_eq!(s.actor(m).swing, NONE);
        }
        let (c, mut s, mut r) = setup();
        s.set_order(Order::Assist);
        let mut hp = r.player_hp;
        let cap = hp;
        s.tick_with_sleep(
            c.party(),
            Some(&mut r),
            ([true; 6], [[true; 7]; 6], asleep),
            &mut hp,
            cap,
        );
        let mut reach = [[true; 7]; 6];
        reach[index(healer)][0] = false;
        let mut events = Vec::new();
        for _ in 0..120 {
            events.extend(s.tick_with_sleep(
                c.party(),
                Some(&mut r),
                ([true; 6], reach, asleep),
                &mut hp,
                cap,
            ));
        }
        assert!(!events.iter().any(|e| matches!(e, Event::Wake(_, 0))));
        let before = s.actor(healer).mp;
        assert!(s
            .tick_with_sleep(
                c.party(),
                Some(&mut r),
                ([true; 6], [[true; 7]; 6], [true; 7]),
                &mut hp,
                cap
            )
            .is_empty());
        assert_eq!(s.actor(healer).mp, before);
    }
    #[test]
    fn roles_use_shared_delay_spell_timing_resources_and_exact_restart() {
        validate_definition().unwrap();
        let (c, mut s, mut r) = setup();
        let mut hp = r.player_hp;
        let cap = hp;
        s.reset_encounter(r.opponent.npc_id());
        let events = s.tick(
            c.party(),
            Some(&mut r),
            [true; 6],
            [[true; 7]; 6],
            &mut hp,
            cap,
        );
        assert!(events.contains(&Event::Provoke(Member::SanDoriaGuardian)));
        assert!(events.contains(&Event::Cast(Member::SanDoriaMage, Spell::Stone)));
        assert_eq!(
            s.actor(Member::SanDoriaMage).stone_recast,
            Spell::Stone.definition().recast_ticks
        );
        assert_eq!(
            s.actor(Member::SanDoriaGuardian).melee_recast,
            crate::equipment::definition(crate::inventory::Item::OnionSword)
                .unwrap()
                .client_delay
        );
        assert_eq!(s.defender(c.party()), Some(Member::SanDoriaGuardian));
        for _ in 0..14 {
            s.tick(
                c.party(),
                Some(&mut r),
                [true; 6],
                [[true; 7]; 6],
                &mut hp,
                cap,
            );
        }
        let bytes = s.encode();
        let mut restored = State::decode(&bytes, c, Some(r)).unwrap();
        let mut other = r;
        let mut hp2 = hp;
        for _ in 0..120 {
            assert_eq!(
                s.tick(
                    c.party(),
                    Some(&mut r),
                    [true; 6],
                    [[true; 7]; 6],
                    &mut hp,
                    cap
                ),
                restored.tick(
                    c.party(),
                    Some(&mut other),
                    [true; 6],
                    [[true; 7]; 6],
                    &mut hp2,
                    cap
                )
            );
            assert_eq!(s, restored);
            assert_eq!(r, other);
        }
        assert!(r.enemy_hp < r.max_hp());
        let mut bad = bytes;
        bad[16] ^= 1;
        assert!(State::decode(&bad, c, Some(other)).is_err());
    }
    #[test]
    fn guardian_takes_real_damage_healer_targets_it_and_orders_return_only_mp() {
        let (c, mut s, mut r) = setup();
        let mut hp = r.player_hp;
        let cap = hp;
        s.tick(
            c.party(),
            Some(&mut r),
            [true; 6],
            [[true; 7]; 6],
            &mut hp,
            cap,
        );
        let g = Member::SanDoriaGuardian;
        let before = s.actor(g).hp;
        s.hurt(g, before / 2);
        let events = s.tick(
            c.party(),
            Some(&mut r),
            [true; 6],
            [[true; 7]; 6],
            &mut hp,
            cap,
        );
        assert!(events.contains(&Event::Cast(Member::SanDoriaHealer, Spell::Cure)));
        assert_eq!(s.actor(Member::SanDoriaHealer).heal_target, g as u8);
        let mp = s.member_mana(Member::SanDoriaHealer);
        assert!(mp > s.actor(Member::SanDoriaHealer).mp);
        let recast = s.actor(Member::SanDoriaHealer).cure_recast;
        assert!(s.set_order(Order::Hold));
        assert_eq!(s.actor(Member::SanDoriaHealer).mp, mp);
        assert_eq!(s.actor(Member::SanDoriaHealer).cast, NONE);
        for _ in 0..10 {
            assert!(s
                .tick(
                    c.party(),
                    Some(&mut r),
                    [true; 6],
                    [[true; 7]; 6],
                    &mut hp,
                    cap
                )
                .is_empty());
        }
        assert_eq!(s.actor(Member::SanDoriaHealer).cure_recast, recast - 10);
        assert_eq!(s.defender(c.party()), Some(Member::SanDoriaGuardian));
        s.set_order(Order::Assist);
        s.hurt(g, u16::MAX);
        assert_eq!(s.actor(g).hp, 0);
        s.recover(c.party());
        assert_eq!(s.actor(g).hp, 0);
        s.revive_at_home(c.party());
        assert_eq!(s.actor(g).hp, caps(g, s.level()).hp);
    }
    #[test]
    fn a_rest_out_of_combat_brings_every_alter_ego_back_at_its_own_scale() {
        let (c, mut s, mut r) = setup();
        let mut hp = r.player_hp;
        let cap = hp;
        s.tick(
            c.party(),
            Some(&mut r),
            [true; 6],
            [[true; 7]; 6],
            &mut hp,
            cap,
        );
        assert!(s.used());
        for m in c.party().members() {
            s.hurt(m, s.actor(m).hp - 1);
            s.actors[index(m)].mp = 0;
        }
        // The pace is the player's or a thirtieth of the maximum, and so
        // everyone is whole within thirty pulses.
        for pulse in 1..=30 {
            assert!(s.need_rest(c.party()), "{pulse}");
            let before = s;
            s.recover_without(c.party(), [false; 6], Some(6));
            for m in c.party().members() {
                let caps = s.member_caps(m);
                let want = (before.actor(m).hp + caps.hp.div_ceil(30).max(6)).min(caps.hp);
                assert_eq!(s.actor(m).hp, want);
                assert!(s.actor(m).mp >= 6.min(caps.mp));
            }
            if !s.need_rest(c.party()) {
                return;
            }
        }
        panic!("not whole after thirty pulses");
    }
    #[test]
    fn adoption_preserves_healer_exhaustion_and_corrupt_duplicates_are_rejected() {
        let (mut c, _, _) = setup();
        assert!(c.begin_healer_companion_cure());
        let s = State::adopt(c).unwrap();
        assert_eq!(s.actor(Member::SanDoriaHealer).mp, 16);
        assert_eq!(s.actor(Member::SanDoriaHealer).cure_recast, 300);
        let mut b = c.party().encode().unwrap();
        b[2..5].copy_from_slice(&[1, 2, 1]);
        assert!(Party::decode(&b).is_err());
    }
    #[test]
    fn recovery_npc_single_channel_cost_target_restart_and_interruption() {
        use crate::friendly_afflictions::{Effect, Field};
        let (c, mut s, _) = tiered_setup();
        s.adopt_additional().unwrap();
        let healer = Member::SanDoriaHealer;
        let target = Member::SanDoriaMage;
        let asleep = std::array::from_fn(|n| n != 0 && n != healer as usize);
        let context = ([true; 6], [[true; 7]; 6], asleep);
        let mut hp = 1000;
        let mut f = Field::default();
        f.adopt(c, true).unwrap();
        f.apply(target as u8, Effect::Silence, 600);
        f.apply(target as u8, Effect::Paralyze, 900);
        let mut rng = crate::melee_skills::State::default();
        rng.adopt(c, [0; 4]).unwrap();
        let mp = s.actor(healer).mp;
        let e = s.tick_with_afflictions(
            c.party(),
            None,
            context,
            &mut hp,
            1000,
            None,
            Some((&mut f, &mut rng)),
        );
        assert!(e.contains(&Event::Cast(healer, Spell::Silena)));
        assert_eq!(s.actor(healer).mp, mp - 24);
        for _ in 0..27 {
            s.tick_with_afflictions(
                c.party(),
                None,
                context,
                &mut hp,
                1000,
                None,
                Some((&mut f, &mut rng)),
            );
        }
        let mut resumed = State::decode_with_toolkit(
            &s.encode_prefix(),
            c,
            None,
            &s.encode_recovery(),
            &s.encode_toolkit(),
        )
        .unwrap();
        assert!(
            resumed.casting_pose(healer).is_none(),
            "frozen prefix must not own a second cast"
        );
        resumed
            .restore_additional(&s.encode_additional(), c, None)
            .unwrap();
        assert_eq!(resumed, s);
        let mut other_f = f;
        let mut other_rng = rng;
        let mut other_hp = hp;
        for _ in 27..60 {
            s.tick_with_afflictions(
                c.party(),
                None,
                context,
                &mut hp,
                1000,
                None,
                Some((&mut f, &mut rng)),
            );
            resumed.tick_with_afflictions(
                c.party(),
                None,
                context,
                &mut other_hp,
                1000,
                None,
                Some((&mut other_f, &mut other_rng)),
            );
        }
        assert_eq!(resumed, s);
        assert_eq!(other_f, f);
        assert!(!f.silenced(target as u8));
        assert!(f.remaining(target as u8, Effect::Paralyze) > 0);
        assert_eq!(s.spell_recast(healer, Spell::Silena), 240);
        let e = s.tick_with_afflictions(
            c.party(),
            None,
            context,
            &mut hp,
            1000,
            None,
            Some((&mut f, &mut rng)),
        );
        assert!(e.contains(&Event::Cast(healer, Spell::Paralyna)));
        assert_eq!(s.actor(healer).mp, mp - 36);
        f.apply(healer as u8, Effect::Silence, 600);
        s.tick_with_afflictions(
            c.party(),
            None,
            context,
            &mut hp,
            1000,
            None,
            Some((&mut f, &mut rng)),
        );
        assert!(s.casting_pose(healer).is_none());
        assert_eq!(s.actor(healer).mp, mp - 24);
        assert_eq!(s.spell_recast(healer, Spell::Paralyna), 299);
        assert!(f.remaining(target as u8, Effect::Paralyze) > 0);
        let before = s;
        let mut bad = s.encode_additional();
        bad[16 + 9] = 1;
        let mut blank = State::decode_with_toolkit(
            &s.encode_prefix(),
            c,
            None,
            &s.encode_recovery(),
            &s.encode_toolkit(),
        )
        .unwrap();
        let empty = blank;
        assert!(blank.restore_additional(&bad, c, None).is_err());
        assert_eq!(blank, empty);
        assert_eq!(s, before);
    }

    /// Level-75 companion party with every pack up to Esuna/Erase/Sacrifice.
    /// Recovery runs through tick_with_afflictions so the friendly-ailment field
    /// is visible to the authored cleanse priority.
    struct CleanseFixture {
        c: Career,
        s: State,
        field: crate::friendly_afflictions::Field,
        rng: crate::melee_skills::State,
        hp: u16,
        cap: u16,
    }
    impl CleanseFixture {
        fn new() -> Self {
            let mut c = career(Member::SanDoriaGuardian, 75);
            for member in Member::ALL {
                // Recruit then invite: only invited members take a combat slot.
                // The roster caps at five, so the last invite is tolerated.
                c.recruit_companion(member).unwrap();
                let _ = c.invite_companion(member);
            }
            let mut s = State::adopt(c).unwrap();
            s.adopt_tiered_magic().unwrap();
            s.adopt_status_recovery().unwrap();
            s.adopt_cursna().unwrap();
            s.adopt_status_cleanse().unwrap();
            // The authored spell path only runs while the party is on Assist.
            s.set_order(Order::Assist);
            // A healthy party: a fallen member would legitimately preempt the
            // cleanse pack with Raise.
            for member in Member::ALL {
                let caps = s.member_caps(member);
                let actor = &mut s.actors[index(member)];
                actor.placed = true;
                actor.hp = caps.hp;
                actor.mp = caps.mp;
            }
            let mut field = crate::friendly_afflictions::Field::default();
            field.adopt(c, true).unwrap();
            let mut rng = crate::melee_skills::State::default();
            rng.adopt(c, [0; 4]).unwrap();
            let cap = crate::resources::caps(c).hp;
            Self {
                c,
                s,
                field,
                rng,
                hp: cap,
                cap,
            }
        }
        fn step(&mut self) -> Vec<Event> {
            let mut hp = self.hp;
            let events = self.s.tick_with_afflictions(
                self.c.party(),
                None,
                ([false; 6], [[true; 7]; 6], [false; 7]),
                &mut hp,
                self.cap,
                None,
                Some((&mut self.field, &mut self.rng)),
            );
            self.hp = hp;
            events
        }
        /// Advance until the pending cast resolves, returning whether it did.
        fn resolve(&mut self, seek: Event) -> bool {
            for _ in 0..240 {
                if self.step().contains(&seek) {
                    return true;
                }
            }
            false
        }
    }

    #[test]
    fn companion_cleanse_requires_the_prior_packs_and_roundtrips_bounded_cooldowns() {
        let (c, mut s, round) = tiered_setup();
        // Ordered adoption: Esuna/Erase/Sacrifice build on Stona/Viruna and Cursna.
        assert!(s.adopt_status_cleanse().is_err());
        assert!(s.adopt_status_recovery().unwrap());
        assert!(s.adopt_status_cleanse().is_err());
        assert!(s.adopt_cursna().unwrap());
        assert!(s.adopt_status_cleanse().unwrap());
        assert!(!s.adopt_status_cleanse().unwrap());
        assert!(s.status_cleanse_used());

        let healer = Member::SanDoriaHealer;
        s.start_recast(healer, Spell::Esuna, 1800);
        s.start_recast(healer, Spell::Erase, 900);
        s.start_recast(healer, Spell::Sacrifice, 1740);
        // Independent saved cooldowns sharing no slot.
        assert_eq!(s.spell_recast(healer, Spell::Esuna), 1800);
        assert_eq!(s.cleanse_recast(healer, Spell::Erase), 900);
        assert_eq!(s.spell_recast(healer, Spell::Sacrifice), 1740);

        let bytes = s.encode_status_cleanse();
        assert_eq!(&bytes[..4], b"NCL1");
        assert!(bytes[52..].iter().all(|v| *v == 0));

        let mut restored = State::decode_with_status_recovery(
            &s.encode_prefix(),
            c,
            None,
            &s.encode_recovery(),
            &s.encode_toolkit(),
            &s.encode_status_recovery(),
        )
        .unwrap();
        restored
            .restore_curse_cursna(&s.encode_curse_cursna())
            .unwrap();
        restored.restore_status_cleanse(&bytes).unwrap();
        assert_eq!(restored.status_cleanse_recasts, s.status_cleanse_recasts);
        assert!(restored.status_cleanse_enabled());

        // A cooldown beyond the owned recast bound is rejected, not clamped.
        let mut bad = bytes;
        bad[16..18].copy_from_slice(&u16::MAX.to_le_bytes());
        let mut blank = State::decode_with_status_recovery(
            &s.encode_prefix(),
            c,
            None,
            &s.encode_recovery(),
            &s.encode_toolkit(),
            &s.encode_status_recovery(),
        )
        .unwrap();
        blank
            .restore_curse_cursna(&s.encode_curse_cursna())
            .unwrap();
        assert!(blank.restore_status_cleanse(&bad).is_err());
        assert!(!blank.status_cleanse_enabled());
        s.validate(c, Some(round)).unwrap();
    }

    #[test]
    fn companion_erase_removes_one_ailment_in_the_authored_priority_order() {
        let mut f = CleanseFixture::new();
        let healer = Member::SanDoriaHealer;
        // Silence outranks Poison, so Erase must clear silence first and leave
        // the lower-priority ailment for a later cast.
        f.field
            .apply(0, crate::friendly_afflictions::Effect::Silence, 600);
        f.field
            .apply(0, crate::friendly_afflictions::Effect::Poison, 600);
        let first = f.step();
        assert!(first.contains(&Event::Cast(healer, Spell::Erase)));
        let mp = f.s.actor(healer).mp;
        assert!(f.resolve(Event::StatusRemoved(healer, Spell::Erase, 0)));
        assert_eq!(
            f.field
                .remaining(0, crate::friendly_afflictions::Effect::Silence),
            0
        );
        assert!(
            f.field
                .remaining(0, crate::friendly_afflictions::Effect::Poison)
                > 0
        );
        assert_eq!(f.s.actor(healer).mp, mp);
    }

    #[test]
    fn companion_sacrifice_moves_the_ailment_onto_the_caster_only_when_it_is_new() {
        let mut f = CleanseFixture::new();
        let healer = Member::SanDoriaHealer;
        f.field
            .apply(0, crate::friendly_afflictions::Effect::Silence, 600);
        // Erase stays on cooldown so the authored order reaches Sacrifice.
        f.s.start_recast(healer, Spell::Erase, 900);
        let first = f.step();
        assert!(first.contains(&Event::Cast(healer, Spell::Sacrifice)));
        assert!(f.resolve(Event::StatusRemoved(healer, Spell::Sacrifice, 0)));
        assert_eq!(
            f.field
                .remaining(0, crate::friendly_afflictions::Effect::Silence),
            0
        );
        assert!(
            f.field
                .remaining(healer as u8, crate::friendly_afflictions::Effect::Silence)
                > 0
        );
        // With the caster already carrying it, Sacrifice is not a net gain and is
        // never selected again for the same ailment.
        for _ in 0..240 {
            f.s.start_recast(healer, Spell::Erase, 0);
            f.s.start_recast(healer, Spell::Sacrifice, 0);
            if f.step().contains(&Event::Cast(healer, Spell::Sacrifice)) {
                panic!("Sacrifice repeated an ailment the caster already carries");
            }
        }
    }

    #[test]
    fn companion_esuna_requires_the_caster_to_carry_the_shared_ailment() {
        let healer = Member::SanDoriaHealer;
        // Only the player is afflicted: the caster must carry it too, so the
        // authored order falls through to Erase instead.
        let mut f = CleanseFixture::new();
        f.field
            .apply(0, crate::friendly_afflictions::Effect::Poison, 600);
        let first = f.step();
        assert!(!first.contains(&Event::Cast(healer, Spell::Esuna)));
        assert!(first.contains(&Event::Cast(healer, Spell::Erase)));

        // Now the caster also carries poison, so Esuna cleans every reachable slot.
        let mut f = CleanseFixture::new();
        f.field
            .apply(0, crate::friendly_afflictions::Effect::Poison, 600);
        f.field.apply(
            healer as u8,
            crate::friendly_afflictions::Effect::Poison,
            600,
        );
        let first = f.step();
        assert!(first.contains(&Event::Cast(healer, Spell::Esuna)));
        // One cast cleans every reachable slot, so both removals land together.
        let (mut player, mut caster) = (false, false);
        for _ in 0..240 {
            let events = f.step();
            player |= events.contains(&Event::StatusRemoved(healer, Spell::Esuna, 0));
            caster |= events.contains(&Event::StatusRemoved(healer, Spell::Esuna, healer as u8));
            if player && caster {
                break;
            }
        }
        assert!(player && caster);
        assert_eq!(
            f.field
                .remaining(0, crate::friendly_afflictions::Effect::Poison),
            0
        );
        assert_eq!(
            f.field
                .remaining(healer as u8, crate::friendly_afflictions::Effect::Poison),
            0
        );
    }
}
#[cfg(test)]
mod re875_seat_gear_tests {
    use super::*;
    use crate::{inventory::Item, loadout::Slot};

    fn warrior_bag(level: u8) -> (Career, crate::inventory::Bag) {
        let c = career_for(Job::Warrior, level).unwrap();
        let mut b = crate::inventory::Bag::default();
        b.enable_loadout(c, crate::journey::Journey::Available)
            .unwrap();
        for i in [Item::BronzeHarness, Item::LeatherVest, Item::BronzeCap] {
            assert!(b.add(i, 1));
        }
        (c, b)
    }

    /// The companion's own armor at the party level (Level Sync): its DEF
    /// counts only for pieces the seat's job wears at that level.
    #[test]
    fn seat_gear_counts_armor_the_seat_wears_at_the_party_level() {
        let (c, mut b) = warrior_bag(10);
        assert!(b.equip_slot(Slot::Body, Some(Item::LeatherVest), c));
        assert!(b.equip_slot(Slot::Head, Some(Item::BronzeCap), c));
        let vest = crate::loadout::definition(Item::LeatherVest).unwrap();
        let cap = crate::loadout::definition(Item::BronzeCap).unwrap();
        let at10 = seat_gear(Job::Warrior, 10, &b).unwrap();
        assert_eq!(at10.defense, vest.defense + cap.defense);
        // Synced below the vest's level 7: only the cap counts.
        let at5 = seat_gear(Job::Warrior, 5, &b).unwrap();
        assert_eq!(at5.defense, cap.defense);
        // A White Mage seat cannot wear the Warrior's vest at all.
        let whm = seat_gear(Job::WhiteMage, 10, &b).unwrap();
        assert!(whm.defense < at10.defense);
        // The same job, unarmored, swings the same as the engine's profile.
        let bare = seat_gear(Job::Warrior, 10, &crate::inventory::Bag::default()).unwrap();
        assert_eq!(bare.defense, 0);
        let starter = crate::equipment::campaign_starter(Job::Warrior);
        assert_eq!(bare.weapon, starter);
        assert!(bare.damage > 0 && bare.cycle > 0 && bare.hands >= 1);
    }

    /// A seat bound to a character companion takes its gear; a Trust seat
    /// and an empty seat never do; armor reduces the physical hits it
    /// takes; a release drops it.
    #[test]
    fn only_character_companion_seats_wear_gear_and_it_softens_hits() {
        let (_, mut s, _) = tests_setup();
        let (m, t) = (Member::SanDoriaGuardian, Member::SanDoriaHealer);
        let mut seats = [Seat::default(); 6];
        seats[index(m)] = Seat {
            job: Some(Job::Warrior),
            sub: None,
            trust: None,
            role: crate::gambit::Role::default(),
        };
        seats[index(t)] = Seat {
            job: Some(Job::WhiteMage),
            sub: None,
            trust: Some(898),
            role: crate::gambit::Role::default(),
        };
        s.bind_seats(seats);
        let gear = SeatGear {
            weapon: None,
            damage: 30,
            cycle: 200,
            hands: 1,
            defense: 50,
        };
        s.set_seat_gear(t, Some(gear));
        s.set_seat_gear(Member::SanDoriaMage, Some(gear));
        assert_eq!(s.seat_gear(t), None, "a Trust keeps its own equipment");
        assert_eq!(s.seat_gear(Member::SanDoriaMage), None, "an empty seat");
        let mut bare = s;
        s.set_seat_gear(m, Some(gear));
        assert_eq!(s.seat_gear(m), Some(gear));
        assert_eq!(s.seat_loadout(m), (30, 200, 1));
        assert_ne!(bare.seat_loadout(m), (30, 200, 1));
        for st in [&mut s, &mut bare] {
            st.actors[index(m)].hp = 500;
            st.actors[index(m)].placed = true;
        }
        s.hurt_physical(m, 100, false);
        bare.hurt_physical(m, 100, false);
        let (worn, plain) = (500 - s.actor(m).hp, 500 - bare.actor(m).hp);
        assert_eq!(plain, 100);
        assert_eq!(worn, crate::loadout::physical_damage(100, 50));
        assert!(worn < plain);
        // Released: the gear leaves with the companion.
        s.bind_seats([Seat::default(); 6]);
        assert_eq!(s.seat_gear(m), None);
    }

    fn tests_setup() -> (Career, State, ()) {
        let (c, mut s, _) = super::tests::setup();
        for a in &mut s.actors {
            a.placed = true;
        }
        (c, s, ())
    }
}
#[cfg(test)]
mod n4_companion_weapon_tests {
    use super::*;
    #[test]
    fn companions_carry_a_level_weapon_of_their_starter_skill() {
        use crate::inventory::Item;
        let dmg = |i: Option<Item>| {
            i.and_then(crate::equipment::definition)
                .map_or(0, |w| w.damage)
        };
        for m in Member::ALL {
            let starter = crate::equipment::campaign_starter(job(m));
            assert!(
                companion_weapon(m, 1).is_some() == starter.is_some(),
                "{m:?}"
            );
            assert!(dmg(companion_weapon(m, 1)) >= dmg(starter), "{m:?} at 1");
            assert!(
                dmg(companion_weapon(m, 55)) >= dmg(companion_weapon(m, 1)),
                "{m:?}"
            );
        }
        // The Guardian no longer swings the Onion Sword at level 55.
        assert!(
            dmg(companion_weapon(Member::SanDoriaGuardian, 55))
                > dmg(crate::equipment::campaign_starter(Job::Warrior))
        );
    }
}
