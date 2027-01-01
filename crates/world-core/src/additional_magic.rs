//! Stable-reference knowledge/recasts for spells beyond the frozen 62-spell
//! book. RealMagic still owns the sole cast channel, costs and interruption.
use crate::{
    jobs::Career,
    spellbook::{Definition, Effect, Scroll, Spell, TimingSource},
};
pub const SOURCE: &str = include_str!("../content/campaign/additional-magic.txt");
pub const RECOVERY_SOURCE: &str = include_str!("../content/campaign/recovery-magic.txt");
pub const DAMAGE_SOURCE: &str = include_str!("../content/campaign/damage-recovery-magic.txt");
pub const DAMAGE_SUPPLY_SOURCE: &str =
    include_str!("../content/campaign/damage-recovery-supply.txt");
pub const BANISH_SOURCE: &str = include_str!("../content/campaign/banish-magic.txt");
pub const HOLY_SOURCE: &str = include_str!("../content/campaign/holy-magic.txt");
pub const HOLY_SUPPLY_SOURCE: &str = include_str!("../content/campaign/holy-supply.txt");
pub const STATUS_RECOVERY_SOURCE: &str =
    include_str!("../content/campaign/status-recovery-magic.txt");
const PRE_ERASE_STATUS_RECOVERY_SOURCE: &str = "# Stona/Viruna spell and scroll identities link to owned local client records.\n# Numeric MP/timing/eligibility observations are in LEVEL75_MAGIC_LEDGER.md.\n# Seller and prices below are authored offline policy, not retail stock claims.\nspell.stona|1|18|4626|Stona|40|60|300|0,0,39,0,0,0|RemovePetrify|1|4000\nspell.viruna|1|19|4627|Viruna|48|60|300|0,0,34,0,0,0|RemoveVirus|1|4800\n";
pub const STATUS_RECOVERY_SUPPLY_SOURCE: &str =
    include_str!("../content/campaign/status-recovery-supply.txt");
pub const CURSNA_SOURCE: &str = include_str!("../content/campaign/cursna-magic.txt");
pub const CURSNA_SUPPLY_SOURCE: &str = include_str!("../content/campaign/cursna-supply.txt");
pub const ESUNA_SOURCE: &str = include_str!("../content/campaign/esuna-magic.txt");
pub const ESUNA_SUPPLY_SOURCE: &str = include_str!("../content/campaign/esuna-supply.txt");
pub const SACRIFICE_SOURCE: &str = include_str!("../content/campaign/sacrifice-magic.txt");
pub const SACRIFICE_SUPPLY_SOURCE: &str = include_str!("../content/campaign/sacrifice-supply.txt");
const BANISHGA_ROW: &str = "spell.banishga|1|38|4646|Banishga|41|165|900|0,0,15,0,0,0|LightDamage|60|4000|windower-resource\n";
const BANISHGA_II_ROW: &str = "spell.banishgaii|1|39|4647|Banishga II|120|270|1800|0,0,40,0,0,0|LightDamage|180|12000|windower-resource\n";
fn banish_source_before_banishga() -> String {
    BANISH_SOURCE
        .replace(BANISHGA_ROW, "")
        .replace(BANISHGA_II_ROW, "")
}
pub const MAX_ENTRIES: usize = 192;
pub const RECORD_SIZE: usize = 64 + MAX_ENTRIES * 16;
pub const SPELLS: [Spell; 2] = [Spell::Paralyna, Spell::Silena];
pub const DAMAGE_SPELLS: [Spell; 2] = [Spell::Poisona, Spell::Blindna];
pub const EVERY: [Spell; 4] = [
    Spell::Paralyna,
    Spell::Silena,
    Spell::Poisona,
    Spell::Blindna,
];
pub const STATUS_RECOVERY: [Spell; 2] = [Spell::Stona, Spell::Viruna];
pub const STATUS_RECOVERY_ALL: [Spell; 3] = [Spell::Stona, Spell::Viruna, Spell::Erase];
pub const CURSNA: Spell = Spell::Cursna;
pub const BANISH_SPELLS: [Spell; 5] = [
    Spell::Banish,
    Spell::BanishII,
    Spell::BanishIII,
    Spell::Banishga,
    Spell::BanishgaII,
];
pub const ALL: [Spell; 119] = [
    Spell::Barfire,
    Spell::Barblizzard,
    Spell::Baraero,
    Spell::Barstone,
    Spell::Barthunder,
    Spell::Barwater,
    Spell::Barfira,
    Spell::Barblizzara,
    Spell::Baraera,
    Spell::Barstonra,
    Spell::Barthundra,
    Spell::Barwatera,
    Spell::Barsleep,
    Spell::Barpoison,
    Spell::Barparalyze,
    Spell::Barblind,
    Spell::Barsilence,
    Spell::Barpetrify,
    Spell::Barvirus,
    Spell::RecallJugner,
    Spell::RecallPashh,
    Spell::RecallMeriph,
    Spell::Barsleepra,
    Spell::Barpoisonra,
    Spell::Barparalyzra,
    Spell::Barblindra,
    Spell::Barsilencera,
    Spell::Barpetra,
    Spell::Barvira,
    Spell::Auspice,
    Spell::Phalanx,
    Spell::PhalanxII,
    Spell::TeleportYhoat,
    Spell::TeleportAltep,
    Spell::TeleportHolla,
    Spell::TeleportDem,
    Spell::TeleportMea,
    Spell::Protectra,
    Spell::ProtectraII,
    Spell::ProtectraIII,
    Spell::ProtectraIV,
    Spell::ProtectraV,
    Spell::Shellra,
    Spell::ShellraII,
    Spell::ShellraIII,
    Spell::ShellraIV,
    Spell::ShellraV,
    Spell::Reraise,
    Spell::Invisible,
    Spell::Sneak,
    Spell::Deodorize,
    Spell::TeleportVahzl,
    Spell::RaiseIII,
    Spell::ReraiseII,
    Spell::ReraiseIII,
    Spell::Flare,
    Spell::FlareII,
    Spell::Freeze,
    Spell::FreezeII,
    Spell::Tornado,
    Spell::TornadoII,
    Spell::Quake,
    Spell::QuakeII,
    Spell::Burst,
    Spell::BurstII,
    Spell::Flood,
    Spell::FloodII,
    Spell::BioIII,
    Spell::Burn,
    Spell::Frost,
    Spell::Choke,
    Spell::Rasp,
    Spell::Shock,
    Spell::Drown,
    Spell::Retrace,
    Spell::BlazeSpikes,
    Spell::IceSpikes,
    Spell::ShockSpikes,
    Spell::Warp,
    Spell::WarpII,
    Spell::Escape,
    Spell::Tractor,
    Spell::BlindII,
    Spell::Paralyna,
    Spell::Silena,
    Spell::Poisona,
    Spell::Blindna,
    Spell::Stoneskin,
    Spell::Dispel,
    Spell::Banish,
    Spell::BanishII,
    Spell::BanishIII,
    Spell::Stona,
    Spell::Viruna,
    Spell::Cursna,
    Spell::Holy,
    Spell::Esuna,
    Spell::Banishga,
    Spell::BanishgaII,
    Spell::Sacrifice,
    Spell::Erase,
    Spell::Firaga,
    Spell::FiragaII,
    Spell::FiragaIII,
    Spell::Blizzaga,
    Spell::BlizzagaII,
    Spell::BlizzagaIII,
    Spell::Aeroga,
    Spell::AerogaII,
    Spell::AerogaIII,
    Spell::Stonega,
    Spell::StonegaII,
    Spell::StonegaIII,
    Spell::Thundaga,
    Spell::ThundagaII,
    Spell::ThundagaIII,
    Spell::Waterga,
    Spell::WatergaII,
    Spell::WatergaIII,
];
const DEFINITIONS: [Definition; 4] = [
    Definition {
        spell: Spell::Paralyna,
        scroll: Scroll::Paralyna,
        label: "Paralyna",
        mp: 12,
        casting_ticks: 60,
        recast_ticks: 300,
        initial_job_levels: [0, 0, 9, 0, 0, 0],
        roster_job_levels: [0; crate::jobs::ROSTER_EXTRA],
        effect: Effect::RemoveParalyze,
        timing_source: TimingSource::OwnedClient,
    },
    Definition {
        spell: Spell::Silena,
        scroll: Scroll::Silena,
        label: "Silena",
        mp: 24,
        casting_ticks: 60,
        recast_ticks: 300,
        initial_job_levels: [0, 0, 19, 0, 0, 0],
        roster_job_levels: [0; crate::jobs::ROSTER_EXTRA],
        effect: Effect::RemoveSilence,
        timing_source: TimingSource::OwnedClient,
    },
    Definition {
        spell: Spell::Poisona,
        scroll: Scroll::Poisona,
        label: "Poisona",
        mp: 8,
        casting_ticks: 60,
        recast_ticks: 300,
        initial_job_levels: [0, 0, 6, 0, 0, 0],
        roster_job_levels: [0; crate::jobs::ROSTER_EXTRA],
        effect: Effect::RemovePoison,
        timing_source: TimingSource::OwnedClient,
    },
    Definition {
        spell: Spell::Blindna,
        scroll: Scroll::Blindna,
        label: "Blindna",
        mp: 16,
        casting_ticks: 180,
        recast_ticks: 600,
        initial_job_levels: [0, 0, 14, 0, 0, 0],
        roster_job_levels: [0; crate::jobs::ROSTER_EXTRA],
        effect: Effect::RemoveBlind,
        timing_source: TimingSource::OwnedClient,
    },
];
pub fn validate_definition() -> Result<(), String> {
    if !SOURCE
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .eq([
            "FFXI_ADDITIONAL_MAGIC 1",
            "policy legacy62-knowledge-and-recasts-retained extension-owns-single-cast-channel",
            "policy host60 paid-start interrupt-retains-cost pause-freeze no-offline-recharge",
            "record XMB1 entries192 stable-spell-id revision fingerprint learned recast",
        ])
        || !RECOVERY_SOURCE
            .lines()
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
            .eq([
                "spell.paralyna|1|15|4623|Paralyna|12|60|300|0,0,9,0,0,0|RemoveParalyze|1|1200",
                "spell.silena|1|17|4625|Silena|24|60|300|0,0,19,0,0,0|RemoveSilence|1|2400",
            ])
    {
        return Err("Unknown additional-magic policy/definition; preserve save".into());
    }
    if !DAMAGE_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "spell.poisona|1|14|4622|Poisona|8|60|300|0,0,6,0,0,0|RemovePoison|1|800",
            "spell.blindna|1|16|4624|Blindna|16|180|600|0,0,14,0,0,0|RemoveBlind|1|1600",
        ])
    {
        return Err("Unknown damage recovery definitions; preserve save".into());
    }
    let banish = [
        "spell.banish|1|28|4636|Banish|15|120|900|0,0,5,0,0,0|LightDamage|30|600",
        "spell.banishii|1|29|4637|Banish II|57|150|1800|0,0,30,0,0,0|LightDamage|110|4200",
        "spell.banishiii|1|30|4638|Banish III|96|180|2700|0,0,65,0,0,0|LightDamage|230|12600",
        BANISHGA_ROW.trim_end(),
        BANISHGA_II_ROW.trim_end(),
    ];
    if !BANISH_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq(banish)
    {
        return Err("Unknown Banish definitions; preserve save".into());
    }
    crate::campaign_magic::parse_source(
        BANISH_SOURCE,
        &[
            Spell::Banish,
            Spell::BanishII,
            Spell::BanishIII,
            Spell::Banishga,
            Spell::BanishgaII,
        ],
    )?;
    if !HOLY_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq(["spell.holy|1|21|4629|Holy|100|45|3600|0,0,50,0,0,0|LightDamage|260|18000"])
    {
        return Err("Unknown Holy source identity or authored potency/price approximation".into());
    }
    crate::campaign_magic::parse_source(HOLY_SOURCE, &[Spell::Holy])?;
    let status = [
        "spell.stona|1|18|4626|Stona|40|60|300|0,0,39,0,0,0|RemovePetrify|1|4000",
        "spell.viruna|1|19|4627|Viruna|48|60|300|0,0,34,0,0,0|RemoveVirus|1|4800",
        "spell.erase|1|143|4751|Erase|18|150|900|0,0,32,0,0,0|Erase|1|16000|windower-resource",
    ];
    if !STATUS_RECOVERY_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq(status)
    {
        return Err("Unknown Stona/Viruna source identity or offline acquisition policy".into());
    }
    crate::campaign_magic::parse_source(STATUS_RECOVERY_SOURCE, &STATUS_RECOVERY_ALL)?;
    if !CURSNA_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq(["spell.cursna|1|20|4628|Cursna|30|180|600|0,0,29,0,0,0|RemoveCurse|1|3000"])
    {
        return Err("Unknown Cursna identity or authored offline supply policy".into());
    }
    crate::campaign_magic::parse_source(CURSNA_SOURCE, &[Spell::Cursna])?;
    if !ESUNA_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq(["spell.esuna|1|95|4703|Esuna|24|60|1800|0,0,61,0,0,0|Esuna|1|12000|windower-resource"])
    {
        return Err("Unknown Esuna timing/eligibility or authored supply policy".into());
    }
    crate::campaign_magic::parse_source(ESUNA_SOURCE, &[Spell::Esuna])?;
    if !ESUNA_SUPPLY_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_ESUNA_SUPPLY 1",
            "source 1 spell.esuna.mhaura 230 17719424 4703 gil 12000 no-resale authored-offline-price",
            "policy caster-must-carry-ailment remove-same-ailment-from-self-and-nearby-party one-per-cast fixed-priority-silence-paralyze-poison-blind radius10 line-of-sight",
        ])
    {
        return Err("Unknown Esuna target and acquisition policy".into());
    }
    if !SACRIFICE_SUPPLY_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_SACRIFICE_SUPPLY 1",
            "source 1 spell.sacrifice.mhaura 230 17719424 4702 gil 18000 no-resale authored-offline-price",
            "policy transfer-one-supported-ailment-to-player solace-transfers-up-to-two-distinct-supported-ailments priority-silence-paralyze-poison-blind-petrify-virus-curse keep-stronger-recipient-effect-preserve-duration",
        ])
        || !SACRIFICE_SOURCE
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .eq(["spell.sacrifice|1|94|4702|Sacrifice|18|60|1800|0,0,65,0,0,0|Sacrifice|1|18000|windower-resource"])
    {
        return Err("Unknown Sacrifice definition or acquisition policy".into());
    }
    crate::campaign_magic::parse_source(SACRIFICE_SOURCE, &[Spell::Sacrifice])?;
    crate::combat_curse::validate_definition()?;
    Ok(())
}
pub const SUPPLY_SOURCE: &str = include_str!("../content/campaign/recovery-supply.txt");
pub const SUPPLIER: u32 = 17719424;
pub fn offer(s: Spell) -> crate::area_shop::Offer {
    crate::area_shop::Offer {
        item: definition(s).scroll.item(),
        buy: match s {
            Spell::Paralyna => 1200,
            Spell::Silena => 2400,
            Spell::Poisona => 800,
            Spell::Blindna => 1600,
            _ => unreachable!(),
        },
        sell: 0,
    }
}
pub fn status_recovery_offer(s: Spell) -> crate::area_shop::Offer {
    crate::area_shop::Offer {
        item: definition(s).scroll.item(),
        buy: status_recovery_entry(s).buy,
        sell: 0,
    }
}
pub fn erase_offer() -> crate::area_shop::Offer {
    crate::area_shop::Offer {
        item: definition(Spell::Erase).scroll.item(),
        buy: status_recovery_entry(Spell::Erase).buy,
        sell: 0,
    }
}
pub fn cursna_offer() -> crate::area_shop::Offer {
    crate::area_shop::Offer {
        item: definition(Spell::Cursna).scroll.item(),
        buy: cursna_entry().buy,
        sell: 0,
    }
}
pub fn validate_cursna_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    validate_definition()?;
    if !CURSNA_SUPPLY_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_CURSNA_SUPPLY 1",
            "source 1 spell.cursna.southern 230 17719424 4628 gil 3000 no-resale",
        ])
    {
        return Err("Unknown authored Cursna supplier policy".into());
    }
    let item = definition(Spell::Cursna).scroll.item();
    let any = shops.iter().any(|shop| shop.offer(item).is_some());
    if !any {
        return Ok(false);
    }
    let suppliers = shops
        .iter()
        .filter(|shop| shop.actor() == SUPPLIER)
        .collect::<Vec<_>>();
    if suppliers.len() != 1
        || suppliers[0].offer(item) != Some(cursna_offer())
        || shops
            .iter()
            .filter(|shop| shop.offer(item).is_some())
            .count()
            != 1
    {
        return Err("Missing/conflicting authored Cursna supplier stock".into());
    }
    Ok(true)
}
pub fn validate_status_recovery_sources(
    shops: &[&crate::area_shop::Definition],
) -> Result<bool, String> {
    validate_definition()?;
    if !STATUS_RECOVERY_SUPPLY_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_STATUS_RECOVERY_SUPPLY 1",
            "source 1 spell.stona.southern 230 17719424 4626 gil 4000 no-resale",
            "source 1 spell.viruna.southern 230 17719424 4627 gil 4800 no-resale",
            "source 1 spell.erase.mhaura 230 17797132 4751 gil 16000 no-resale authored-offline-price",
            "policy erase-single-target priority-silence-paralyze-poison-blind-petrify-virus-curse",
        ])
    {
        return Err("Unknown Stona/Viruna acquisition policy".into());
    }
    let any = shops.iter().any(|shop| {
        STATUS_RECOVERY_ALL
            .iter()
            .any(|spell| shop.offer(definition(*spell).scroll.item()).is_some())
    });
    if !any {
        return Ok(false);
    }
    for spell in STATUS_RECOVERY_ALL {
        let item = definition(spell).scroll.item();
        let found = shops
            .iter()
            .filter_map(|shop| shop.offer(item).map(|offer| (*shop, offer)))
            .collect::<Vec<_>>();
        if found.len() > 1 {
            return Err("Conflicting status-recovery supplier stock".into());
        }
        if let Some((_, offer)) = found.first() {
            if *offer != status_recovery_offer(spell) {
                return Err("Status-recovery scroll has a conflicting price".into());
            }
        }
    }
    Ok(true)
}

/// Strict campaign-catalog check: Stona/Viruna remain with the Southern
/// supplier and Erase is present in Celestina's Mhaura shop.
pub fn validate_status_recovery_campaign_sources(
    shops: &[&crate::area_shop::Definition],
) -> Result<bool, String> {
    if !validate_status_recovery_sources(shops)? {
        return Ok(false);
    }
    for spell in STATUS_RECOVERY_ALL {
        let matches = shops
            .iter()
            .filter(|shop| shop.offer(definition(spell).scroll.item()).is_some())
            .collect::<Vec<_>>();
        let expected_actor = if spell == Spell::Erase {
            crate::support_magic::SUPPLIER
        } else {
            SUPPLIER
        };
        if matches.len() != 1 || matches[0].actor() != expected_actor {
            return Err(
                "Campaign status-recovery source is missing or bound to the wrong supplier".into(),
            );
        }
    }
    Ok(true)
}
pub fn validate_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    validate_definition()?;
    if !SUPPLY_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_RECOVERY_SUPPLY 1",
            "source 1 spell.paralyna.southern 230 17719424 4623 gil 1200 no-resale",
            "source 1 spell.silena.southern 230 17719424 4625 gil 2400 no-resale",
        ])
    {
        return Err("Unknown recovery supply revision; preserve save".into());
    }
    let any = shops.iter().any(|shop| {
        shop.offers()
            .iter()
            .any(|o| o.item.real_scroll().is_some_and(|s| s.spell().additional()))
    });
    if !any {
        return Ok(false);
    }
    let candidates = shops
        .iter()
        .filter(|s| s.actor() == SUPPLIER)
        .collect::<Vec<_>>();
    if candidates.len() != 1
        || SPELLS
            .iter()
            .any(|s| candidates[0].offer(definition(*s).scroll.item()) != Some(offer(*s)))
    {
        return Err("Missing or conflicting recovery spell acquisition source".into());
    }
    Ok(true)
}
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            SOURCE.as_bytes(),
            BANISH_SOURCE.as_bytes(),
            PRE_ERASE_STATUS_RECOVERY_SOURCE.as_bytes(),
            HOLY_SOURCE.as_bytes(),
            ESUNA_SOURCE.as_bytes(),
            SACRIFICE_SOURCE.as_bytes(),
            &crate::control_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn pre_erase_identity() -> u64 {
    crate::area::fingerprint(
        &[
            SOURCE.as_bytes(),
            BANISH_SOURCE.as_bytes(),
            PRE_ERASE_STATUS_RECOVERY_SOURCE.as_bytes(),
            HOLY_SOURCE.as_bytes(),
            ESUNA_SOURCE.as_bytes(),
            SACRIFICE_SOURCE.as_bytes(),
            &crate::control_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn pre_sacrifice_identity() -> u64 {
    crate::area::fingerprint(
        &[
            SOURCE.as_bytes(),
            BANISH_SOURCE.as_bytes(),
            PRE_ERASE_STATUS_RECOVERY_SOURCE.as_bytes(),
            HOLY_SOURCE.as_bytes(),
            ESUNA_SOURCE.as_bytes(),
            &crate::control_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn pre_banishga_identity() -> u64 {
    let old_banish = banish_source_before_banishga();
    crate::area::fingerprint(
        &[
            SOURCE.as_bytes(),
            old_banish.as_bytes(),
            PRE_ERASE_STATUS_RECOVERY_SOURCE.as_bytes(),
            HOLY_SOURCE.as_bytes(),
            ESUNA_SOURCE.as_bytes(),
            &crate::control_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn pre_esuna_identity() -> u64 {
    let old_banish = banish_source_before_banishga();
    crate::area::fingerprint(
        &[
            SOURCE.as_bytes(),
            old_banish.as_bytes(),
            PRE_ERASE_STATUS_RECOVERY_SOURCE.as_bytes(),
            HOLY_SOURCE.as_bytes(),
            &crate::control_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn legacy_identity() -> u64 {
    crate::area::fingerprint(
        &[
            SOURCE.as_bytes(),
            &crate::control_magic::legacy_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
fn banish_identity() -> u64 {
    let old_banish = banish_source_before_banishga();
    crate::area::fingerprint(
        &[
            SOURCE.as_bytes(),
            old_banish.as_bytes(),
            &crate::control_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
fn pre_holy_identity() -> u64 {
    let old_banish = banish_source_before_banishga();
    crate::area::fingerprint(
        &[
            SOURCE.as_bytes(),
            old_banish.as_bytes(),
            PRE_ERASE_STATUS_RECOVERY_SOURCE.as_bytes(),
            &crate::control_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn predecessor_identity() -> u64 {
    crate::area::fingerprint(
        &[
            SOURCE.as_bytes(),
            &crate::control_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn validate_damage_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    validate_definition()?;
    if !DAMAGE_SUPPLY_SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .eq([
            "FFXI_DAMAGE_RECOVERY_SUPPLY 1",
            "source 1 spell.poisona.southern 230 17719424 4622 gil 800 no-resale",
            "source 1 spell.blindna.southern 230 17719424 4624 gil 1600 no-resale",
        ])
    {
        return Err("Unknown damage recovery supply policy".into());
    }
    if !shops.iter().any(|s| {
        DAMAGE_SPELLS
            .iter()
            .any(|spell| s.offer(definition(*spell).scroll.item()).is_some())
    }) {
        return Ok(false);
    }
    if !validate_sources(shops)? || shops.iter().filter(|s| s.actor() == SUPPLIER).count() != 1 {
        return Err("Damage recovery requires the complete existing recovery supplier".into());
    }
    let supplier = shops.iter().find(|s| s.actor() == SUPPLIER).unwrap();
    if DAMAGE_SPELLS
        .iter()
        .any(|s| supplier.offer(definition(*s).scroll.item()) != Some(offer(*s)))
    {
        return Err("Missing/conflicting Poisona or Blindna acquisition".into());
    }
    Ok(true)
}
pub fn definition(s: Spell) -> &'static Definition {
    if crate::complete_magic::contains(s) {
        return &crate::complete_magic::entry(s).definition;
    }
    if s.elemental_area() {
        return &crate::elemental_area_magic::entry(s).definition;
    }
    if s == Spell::Erase {
        return &status_recovery_entry(s).definition;
    }
    if s == Spell::Esuna {
        return &esuna_entry().definition;
    }
    if s == Spell::Sacrifice {
        return &sacrifice_entry().definition;
    }
    if s == Spell::Holy {
        return &holy_entry().definition;
    }
    if s == Spell::Cursna {
        return &cursna_entry().definition;
    }
    if STATUS_RECOVERY.contains(&s) || s == Spell::Erase {
        return &status_recovery_entry(s).definition;
    }
    if matches!(
        s,
        Spell::Banish | Spell::BanishII | Spell::BanishIII | Spell::Banishga | Spell::BanishgaII
    ) {
        return crate::campaign_magic::definition(s);
    }
    if s == Spell::Dispel {
        return crate::control_magic::definition(s);
    }
    if s == Spell::Stoneskin {
        return &crate::stoneskin::DEFINITION;
    }
    DEFINITIONS
        .iter()
        .find(|d| d.spell == s)
        .expect("known additional spell")
}
pub fn fingerprint(s: Spell) -> u64 {
    if crate::complete_magic::contains(s) {
        return crate::complete_magic::fingerprint(s);
    }
    if s.elemental_area() {
        return crate::elemental_area_magic::fingerprint(s);
    }
    if s == Spell::Erase {
        let row = STATUS_RECOVERY_SOURCE
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .nth(2)
            .unwrap();
        return crate::area::fingerprint(row.rsplit_once('|').unwrap().0.as_bytes());
    }
    if s == Spell::Sacrifice {
        return crate::area::fingerprint(
            SACRIFICE_SOURCE
                .lines()
                .find(|l| l.starts_with("spell.sacrifice|"))
                .unwrap()
                .rsplit_once('|')
                .unwrap()
                .0
                .as_bytes(),
        );
    }
    if s == Spell::Esuna {
        return crate::area::fingerprint(
            ESUNA_SOURCE
                .lines()
                .find(|l| l.starts_with("spell.esuna|"))
                .unwrap()
                .rsplit_once('|')
                .unwrap()
                .0
                .as_bytes(),
        );
    }
    if s == Spell::Holy {
        return crate::area::fingerprint(
            HOLY_SOURCE
                .lines()
                .find(|l| l.starts_with("spell.holy|"))
                .unwrap()
                .rsplit_once('|')
                .unwrap()
                .0
                .as_bytes(),
        );
    }
    if s == Spell::Cursna {
        return crate::area::fingerprint(
            CURSNA_SOURCE
                .lines()
                .find(|l| l.starts_with("spell.cursna|"))
                .unwrap()
                .rsplit_once('|')
                .unwrap()
                .0
                .as_bytes(),
        );
    }
    if STATUS_RECOVERY.contains(&s) || s == Spell::Erase {
        let row = STATUS_RECOVERY_SOURCE
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .nth(STATUS_RECOVERY_ALL.iter().position(|v| *v == s).unwrap())
            .unwrap();
        return crate::area::fingerprint(row.rsplit_once('|').unwrap().0.as_bytes());
    }
    if matches!(
        s,
        Spell::Banish | Spell::BanishII | Spell::BanishIII | Spell::Banishga | Spell::BanishgaII
    ) {
        let i = [
            Spell::Banish,
            Spell::BanishII,
            Spell::BanishIII,
            Spell::Banishga,
            Spell::BanishgaII,
        ]
        .iter()
        .position(|v| *v == s)
        .unwrap();
        let row = BANISH_SOURCE
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .nth(i)
            .unwrap();
        return crate::area::fingerprint(row.rsplit_once('|').unwrap().0.as_bytes());
    }
    if s == Spell::Dispel {
        return crate::area::fingerprint(
            &[
                b"extended-spell-storage:dispel-v1".as_slice(),
                SOURCE.as_bytes(),
                crate::control_magic::SOURCE.as_bytes(),
            ]
            .concat(),
        );
    }
    if s == Spell::Stoneskin {
        return crate::stoneskin::fingerprint();
    }
    // Definition revisions are independent of the whole catalog's membership.
    // Future additions retain this contract and every earlier referenced row.
    let source = if DAMAGE_SPELLS.contains(&s) {
        DAMAGE_SOURCE
    } else {
        RECOVERY_SOURCE
    };
    let row = source
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
        .nth(
            if DAMAGE_SPELLS.contains(&s) {
                &DAMAGE_SPELLS
            } else {
                &SPELLS
            }
            .iter()
            .position(|v| *v == s)
            .expect("additional spell"),
        )
        .unwrap();
    crate::area::fingerprint(row.rsplit_once('|').expect("price column").0.as_bytes())
}
pub fn banish_entry(s: Spell) -> &'static crate::campaign_magic::Entry {
    static DATA: std::sync::OnceLock<Vec<crate::campaign_magic::Entry>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        crate::campaign_magic::parse_source(
            BANISH_SOURCE,
            &[
                Spell::Banish,
                Spell::BanishII,
                Spell::BanishIII,
                Spell::Banishga,
                Spell::BanishgaII,
            ],
        )
        .expect("immutable Banish catalog")
    })
    .iter()
    .find(|r| r.definition.spell == s)
    .expect("Banish definition")
}
pub fn holy_entry() -> &'static crate::campaign_magic::Entry {
    static DATA: std::sync::OnceLock<Vec<crate::campaign_magic::Entry>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        crate::campaign_magic::parse_source(HOLY_SOURCE, &[Spell::Holy])
            .expect("immutable Holy catalog")
    })
    .first()
    .expect("Holy definition")
}
pub fn holy_offer() -> crate::area_shop::Offer {
    crate::area_shop::Offer {
        item: definition(Spell::Holy).scroll.item(),
        buy: holy_entry().buy,
        sell: 0,
    }
}
pub fn validate_holy_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    validate_definition()?;
    if !HOLY_SUPPLY_SOURCE.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).eq([
        "FFXI_HOLY_SUPPLY 1",
        "source 1 spell.holy.mhaura 230 17719424 4629 gil 18000 no-resale authored-offline-price",
    ]) { return Err("Unknown authored Holy supplier policy".into()); }
    let item = definition(Spell::Holy).scroll.item();
    if !shops.iter().any(|s| s.offer(item).is_some()) {
        return Ok(false);
    }
    let suppliers = shops
        .iter()
        .filter(|s| s.actor() == crate::support_magic::SUPPLIER)
        .collect::<Vec<_>>();
    if suppliers.len() != 1
        || suppliers[0].offer(item) != Some(holy_offer())
        || shops.iter().filter(|s| s.offer(item).is_some()).count() != 1
    {
        return Err("Missing/conflicting authored Holy acquisition source".into());
    }
    Ok(true)
}
pub fn status_recovery_entry(s: Spell) -> &'static crate::campaign_magic::Entry {
    static DATA: std::sync::OnceLock<Vec<crate::campaign_magic::Entry>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        crate::campaign_magic::parse_source(STATUS_RECOVERY_SOURCE, &STATUS_RECOVERY_ALL)
            .expect("immutable Stona/Viruna catalog")
    })
    .iter()
    .find(|r| r.definition.spell == s)
    .expect("Stona/Viruna definition")
}
pub fn cursna_entry() -> &'static crate::campaign_magic::Entry {
    static DATA: std::sync::OnceLock<Vec<crate::campaign_magic::Entry>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        crate::campaign_magic::parse_source(CURSNA_SOURCE, &[Spell::Cursna])
            .expect("immutable Cursna catalog")
    })
    .first()
    .expect("Cursna definition")
}
pub fn banish_offer(s: Spell) -> crate::area_shop::Offer {
    let e = banish_entry(s);
    crate::area_shop::Offer {
        item: e.definition.scroll.item(),
        buy: e.buy,
        sell: 0,
    }
}
pub fn validate_banish_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    validate_definition()?;
    let has_ga = shops.iter().any(|shop| {
        shop.offer(definition(Spell::Banishga).scroll.item())
            .is_some()
    });
    let expected = if has_ga {
        BANISH_SPELLS.as_slice()
    } else {
        &BANISH_SPELLS[..3]
    };
    if !shops.iter().any(|shop| {
        expected
            .iter()
            .any(|s| shop.offer(definition(*s).scroll.item()).is_some())
    }) {
        return Ok(false);
    }
    let suppliers = shops
        .iter()
        .filter(|shop| shop.actor() == crate::support_magic::SUPPLIER)
        .collect::<Vec<_>>();
    if suppliers.len() != 1
        || expected
            .iter()
            .any(|s| suppliers[0].offer(definition(*s).scroll.item()) != Some(banish_offer(*s)))
        || shops
            .iter()
            .filter(|shop| {
                expected
                    .iter()
                    .any(|s| shop.offer(definition(*s).scroll.item()).is_some())
            })
            .count()
            != 1
    {
        return Err("Missing/conflicting Banish acquisition source".into());
    }
    Ok(true)
}
pub fn eligible(c: Career, s: Spell, support: bool) -> bool {
    if s == Spell::Dispel {
        return crate::control_magic::eligible(c, s, support);
    }
    let Ok(rules) = crate::job_content::rules_for(c) else {
        return false;
    };
    let d = definition(s);
    c.main()
        .is_some_and(|j| c.progress(j, rules).is_ok_and(|p| d.eligible(j, p.level)))
        || support
            && c.support_level_for_selected(rules)
                .is_ok_and(|s| s.is_some_and(|(j, l)| d.eligible(j, l)))
}
pub fn ailment(s: Spell) -> Option<crate::friendly_afflictions::Effect> {
    match s {
        Spell::Paralyna => Some(crate::friendly_afflictions::Effect::Paralyze),
        Spell::Silena => Some(crate::friendly_afflictions::Effect::Silence),
        Spell::Poisona => Some(crate::friendly_afflictions::Effect::Poison),
        Spell::Blindna => Some(crate::friendly_afflictions::Effect::Blind),
        _ => None,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryEffect {
    Friendly(crate::friendly_afflictions::Effect),
    Petrify,
    Virus,
    Curse,
    Esuna,
    Sacrifice,
    Erase,
}

/// Ailments Sacrifice can move from a companion onto the player. This is the
/// authored offline model; it covers statuses implemented by the campaign.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SacrificeAilment {
    Friendly(crate::friendly_afflictions::Effect),
    Petrify,
    Virus,
    Curse,
}

impl SacrificeAilment {
    pub fn label(self) -> &'static str {
        match self {
            Self::Friendly(effect) => effect.label(),
            Self::Petrify => "Petrify",
            Self::Virus => "Virus",
            Self::Curse => "Curse",
        }
    }
}
pub fn recovery_effect(s: Spell) -> Option<RecoveryEffect> {
    match s {
        Spell::Esuna => Some(RecoveryEffect::Esuna),
        Spell::Sacrifice => Some(RecoveryEffect::Sacrifice),
        Spell::Erase => Some(RecoveryEffect::Erase),
        Spell::Stona => Some(RecoveryEffect::Petrify),
        Spell::Viruna => Some(RecoveryEffect::Virus),
        Spell::Cursna => Some(RecoveryEffect::Curse),
        _ => ailment(s).map(RecoveryEffect::Friendly),
    }
}
pub fn esuna_entry() -> &'static crate::campaign_magic::Entry {
    static DATA: std::sync::OnceLock<Vec<crate::campaign_magic::Entry>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        crate::campaign_magic::parse_source(ESUNA_SOURCE, &[Spell::Esuna])
            .expect("immutable Esuna catalog")
    })
    .first()
    .expect("Esuna definition")
}
pub fn sacrifice_entry() -> &'static crate::campaign_magic::Entry {
    static DATA: std::sync::OnceLock<Vec<crate::campaign_magic::Entry>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        crate::campaign_magic::parse_source(SACRIFICE_SOURCE, &[Spell::Sacrifice])
            .expect("immutable Sacrifice catalog")
    })
    .first()
    .expect("Sacrifice definition")
}
pub fn esuna_offer() -> crate::area_shop::Offer {
    crate::area_shop::Offer {
        item: definition(Spell::Esuna).scroll.item(),
        buy: esuna_entry().buy,
        sell: 0,
    }
}
pub fn sacrifice_offer() -> crate::area_shop::Offer {
    crate::area_shop::Offer {
        item: definition(Spell::Sacrifice).scroll.item(),
        buy: sacrifice_entry().buy,
        sell: 0,
    }
}
pub fn validate_sacrifice_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    validate_definition()?;
    let item = definition(Spell::Sacrifice).scroll.item();
    if !shops.iter().any(|shop| shop.offer(item).is_some()) {
        return Ok(false);
    }
    let suppliers = shops
        .iter()
        .filter(|shop| shop.actor() == crate::support_magic::SUPPLIER)
        .collect::<Vec<_>>();
    if suppliers.len() != 1
        || suppliers[0].offer(item) != Some(sacrifice_offer())
        || shops
            .iter()
            .filter(|shop| shop.offer(item).is_some())
            .count()
            != 1
    {
        return Err("Missing or conflicting authored Sacrifice acquisition source".into());
    }
    Ok(true)
}
pub fn validate_esuna_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    validate_definition()?;
    let item = definition(Spell::Esuna).scroll.item();
    if !shops.iter().any(|shop| shop.offer(item).is_some()) {
        return Ok(false);
    }
    let suppliers = shops
        .iter()
        .filter(|shop| shop.actor() == crate::support_magic::SUPPLIER)
        .collect::<Vec<_>>();
    if suppliers.len() != 1
        || suppliers[0].offer(item) != Some(esuna_offer())
        || shops
            .iter()
            .filter(|shop| shop.offer(item).is_some())
            .count()
            != 1
    {
        return Err("Missing or conflicting authored Esuna acquisition source".into());
    }
    Ok(true)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Entry {
    id: u16,
    revision: u16,
    fingerprint: u64,
    recast: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Book {
    enabled: bool,
    count: usize,
    entries: [Entry; MAX_ENTRIES],
    pub effects: crate::complete_magic::Effects,
    pub travel: Option<Spell>,
    pub weakness: u16,
    pub anchors: u16,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            enabled: false,
            count: 0,
            entries: [Entry::default(); MAX_ENTRIES],
            effects: Default::default(),
            travel: None,
            weakness: 0,
            anchors: 0,
        }
    }
}
impl Book {
    pub fn enabled(self) -> bool {
        self.enabled
    }
    pub fn adopt(&mut self) -> bool {
        let changed = !self.enabled;
        self.enabled = true;
        changed
    }
    fn find(self, s: Spell) -> Option<usize> {
        self.entries[..self.count]
            .binary_search_by_key(&(s as u16), |e| e.id)
            .ok()
    }
    pub fn knows(self, s: Spell) -> bool {
        self.find(s).is_some()
    }
    pub fn remaining(self, s: Spell) -> u16 {
        self.find(s).map_or(0, |i| self.entries[i].recast)
    }
    pub fn learn(&mut self, s: Spell) -> bool {
        if !self.enabled || !ALL.contains(&s) || self.knows(s) || self.count == MAX_ENTRIES {
            return false;
        }
        self.entries[self.count] = Entry {
            id: s as u16,
            revision: 1,
            fingerprint: fingerprint(s),
            recast: 0,
        };
        self.count += 1;
        self.entries[..self.count].sort_unstable_by_key(|e| e.id);
        true
    }
    pub fn forget(&mut self, s: Spell) -> bool {
        let Some(i) = self.find(s) else {
            return false;
        };
        self.entries.copy_within(i + 1..self.count, i);
        self.count -= 1;
        self.entries[self.count] = Entry::default();
        true
    }
    pub fn set_recast(&mut self, s: Spell, ticks: u16) {
        self.entries[self.find(s).expect("learned additional spell")].recast = ticks;
    }
    /// Worn haste and Fast Cast (`crate::ability_wait::tick_spells`).
    pub(crate) fn hasten(&mut self, extra: u32, casting: Option<Spell>) {
        let casting = casting.and_then(|s| self.find(s));
        for (i, e) in self.entries[..self.count].iter_mut().enumerate() {
            if casting != Some(i) {
                crate::ability_wait::cut(&mut e.recast, extra);
            }
        }
    }
    /// One tick of the effects that are up and of weakness alone: what slows a
    /// recast (Hasso, Seigan, Composure) does not slow these.
    pub(crate) fn tick_effects(&mut self) {
        self.effects.tick();
        self.weakness = self.weakness.saturating_sub(1);
    }
    pub fn tick(&mut self) {
        self.tick_effects();
        for e in &mut self.entries[..self.count] {
            e.recast = e.recast.saturating_sub(1);
        }
    }
    pub fn validate(self) -> Result<(), String> {
        validate_definition()?;
        self.effects.validate()?;
        if self.weakness > 18000 || self.anchors >> 10 != 0 {
            return Err("Invalid revival weakness".into());
        }
        if self
            .travel
            .is_some_and(|s| !crate::complete_magic::travel(s))
        {
            return Err("Invalid saved spell travel request".into());
        }
        if self.count > MAX_ENTRIES
            || !self.enabled && self != Self::default()
            || self.entries[self.count..]
                .iter()
                .any(|e| *e != Entry::default())
        {
            return Err("Invalid additional spell extent/state; preserve save".into());
        }
        if self.travel.is_some_and(|s| !self.knows(s)) {
            return Err("Travel request requires learned spell".into());
        }
        let mut prior = 0;
        for e in &self.entries[..self.count] {
            let s = Spell::decode(e.id)?;
            if !ALL.contains(&s)
                || e.id <= prior
                || e.revision != 1
                || e.fingerprint != fingerprint(s)
                || e.recast > definition(s).recast_bound()
            {
                return Err("Unknown additional spell reference/cooldown; preserve save".into());
            }
            prior = e.id;
        }
        Ok(())
    }
    /// Header18..32 is the sole cast envelope, written/decoded by RealMagic.
    pub(crate) fn encode(self) -> Result<[u8; RECORD_SIZE], String> {
        self.validate()?;
        let mut b = [0; RECORD_SIZE];
        if !self.enabled {
            return Ok(b);
        }
        if self.anchors != 0
            || self.weakness > 0
            || self.effects.used()
            || self.travel.is_some()
            || self.entries[..self.count]
                .iter()
                .any(|e| crate::complete_magic::contains(Spell::decode(e.id).unwrap()))
        {
            if self.count > 128 {
                return Err("Complete spell knowledge capacity exceeded".into());
            }
            b[..4].copy_from_slice(b"XMB2");
            b[4..8].copy_from_slice(&2u32.to_le_bytes());
            b[8..16].copy_from_slice(&identity().to_le_bytes());
            b[16..18].copy_from_slice(&(self.count as u16).to_le_bytes());
            b[32..40].copy_from_slice(&crate::complete_magic::identity().to_le_bytes());
            b[40..42].copy_from_slice(&self.travel.map_or(0, |s| s as u16).to_le_bytes());
            b[42..44].copy_from_slice(&self.weakness.to_le_bytes());
            b[44..46].copy_from_slice(&self.anchors.to_le_bytes());
            for (i, e) in self.entries[..self.count].iter().enumerate() {
                let at = 64 + i * 12;
                b[at..at + 2].copy_from_slice(&e.id.to_le_bytes());
                b[at + 2..at + 10].copy_from_slice(&e.fingerprint.to_le_bytes());
                b[at + 10..at + 12].copy_from_slice(&e.recast.to_le_bytes());
            }
            b[1600..].copy_from_slice(&self.effects.encode()?);
            return Ok(b);
        }
        b[..4].copy_from_slice(b"XMB1");
        b[4..8].copy_from_slice(&1u32.to_le_bytes());
        b[8..16].copy_from_slice(&identity().to_le_bytes());
        b[16..18].copy_from_slice(&(self.count as u16).to_le_bytes());
        for (i, e) in self.entries[..self.count].iter().enumerate() {
            let at = 64 + i * 16;
            b[at..at + 2].copy_from_slice(&e.id.to_le_bytes());
            b[at + 2..at + 4].copy_from_slice(&e.revision.to_le_bytes());
            b[at + 4..at + 12].copy_from_slice(&e.fingerprint.to_le_bytes());
            b[at + 12..at + 14].copy_from_slice(&1u16.to_le_bytes());
            b[at + 14..at + 16].copy_from_slice(&e.recast.to_le_bytes());
        }
        Ok(b)
    }
    pub(crate) fn decode(b: &[u8]) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Unknown additional magic extent; preserve save".into());
        }
        if b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        let count = usize::from(u16::from_le_bytes(b[16..18].try_into().unwrap()));
        if &b[..4] == b"XMB2" {
            if b[4..8] != 2u32.to_le_bytes()
                || b[8..16] != identity().to_le_bytes()
                || b[32..40] != crate::complete_magic::identity().to_le_bytes()
                || count > 128
                || b[46..64].iter().any(|v| *v != 0)
                || b[64 + count * 12..1600].iter().any(|v| *v != 0)
            {
                return Err("Invalid complete spellbook revision or padding; preserve save".into());
            }
            let mut out = Self {
                enabled: true,
                count,
                effects: crate::complete_magic::Effects::decode(&b[1600..])?,
                ..Self::default()
            };
            out.weakness = u16::from_le_bytes(b[42..44].try_into().unwrap());
            out.anchors = u16::from_le_bytes(b[44..46].try_into().unwrap());
            let travel = u16::from_le_bytes(b[40..42].try_into().unwrap());
            out.travel = if travel == 0 {
                None
            } else {
                Some(Spell::decode(travel)?)
            };
            for (i, e) in out.entries[..count].iter_mut().enumerate() {
                let at = 64 + i * 12;
                *e = Entry {
                    id: u16::from_le_bytes(b[at..at + 2].try_into().unwrap()),
                    revision: 1,
                    fingerprint: u64::from_le_bytes(b[at + 2..at + 10].try_into().unwrap()),
                    recast: u16::from_le_bytes(b[at + 10..at + 12].try_into().unwrap()),
                };
            }
            out.validate()?;
            return Ok(out);
        }

        if &b[..4] != b"XMB1"
            || b[4..8] != 1u32.to_le_bytes()
            || ![
                identity(),
                pre_erase_identity(),
                pre_banishga_identity(),
                pre_holy_identity(),
                banish_identity(),
                predecessor_identity(),
                legacy_identity(),
                pre_esuna_identity(),
                pre_sacrifice_identity(),
            ]
            .contains(&u64::from_le_bytes(b[8..16].try_into().unwrap()))
            || count > MAX_ENTRIES
            || b[32..64] != [0; 32]
            || b[64 + count * 16..].iter().any(|v| *v != 0)
        {
            return Err("Unknown additional magic revision/padding; preserve save".into());
        }
        let mut out = Self {
            enabled: true,
            count,
            ..Self::default()
        };
        for (i, e) in out.entries[..count].iter_mut().enumerate() {
            let at = 64 + i * 16;
            if b[at + 12..at + 14] != 1u16.to_le_bytes() {
                return Err("Unknown additional magic learned marker; preserve save".into());
            }
            *e = Entry {
                id: u16::from_le_bytes(b[at..at + 2].try_into().unwrap()),
                revision: u16::from_le_bytes(b[at + 2..at + 4].try_into().unwrap()),
                fingerprint: u64::from_le_bytes(b[at + 4..at + 12].try_into().unwrap()),
                recast: u16::from_le_bytes(b[at + 14..at + 16].try_into().unwrap()),
            };
        }
        out.validate()?;
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stona_viruna_are_learnable_scroll_linked_and_persisted() {
        validate_definition().unwrap();
        let mut book = Book::default();
        book.adopt();
        for (spell, item, level, mp) in
            [(Spell::Stona, 4626, 39, 40), (Spell::Viruna, 4627, 34, 48)]
        {
            let def = definition(spell);
            assert_eq!(def.scroll as u32, item);
            assert_eq!(def.required_level(crate::jobs::Job::WhiteMage), Some(level));
            assert_eq!(def.mp, mp);
            assert!(book.learn(spell));
            book.set_recast(spell, 120);
        }
        let bytes = book.encode().unwrap();
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        assert_eq!(Book::decode(&bytes).unwrap().remaining(Spell::Stona), 120);
        assert_eq!(Book::decode(&bytes).unwrap().remaining(Spell::Viruna), 120);
    }

    #[test]
    fn erase_uses_provisional_scroll_and_preserves_old_and_new_book_records() {
        validate_definition().unwrap();
        let erase = definition(Spell::Erase);
        assert_eq!(erase.spell, Spell::Erase);
        assert_eq!(erase.scroll, Scroll::Erase);
        assert_eq!(erase.scroll.item() as u32, 4751);
        assert_eq!(erase.mp, 18);
        assert_eq!(erase.required_level(crate::jobs::Job::WhiteMage), Some(32));

        let mut old = Book::default();
        old.adopt();
        assert!(old.learn(Spell::Stona));
        old.set_recast(Spell::Stona, 127);
        let mut old_bytes = old.encode().unwrap();
        old_bytes[8..16].copy_from_slice(&pre_erase_identity().to_le_bytes());
        assert_eq!(Book::decode(&old_bytes).unwrap(), old);
        assert_eq!(identity(), pre_erase_identity());

        assert!(old.learn(Spell::Erase));
        old.set_recast(Spell::Erase, 900);
        assert_eq!(Book::decode(&old.encode().unwrap()).unwrap(), old);
        assert_eq!(old.remaining(Spell::Stona), 127);
        assert_eq!(old.remaining(Spell::Erase), 900);
    }

    #[test]
    fn new_reference_rows_preserve_old_book_bytes_and_independent_recasts() {
        validate_definition().unwrap();
        let mut old = Book::default();
        old.adopt();
        old.learn(Spell::Paralyna);
        old.learn(Spell::Silena);
        old.set_recast(Spell::Paralyna, 193);
        old.set_recast(Spell::Silena, 207);
        let bytes = old.encode().unwrap();
        assert_eq!(Book::decode(&bytes).unwrap().encode().unwrap(), bytes);
        let mut added = old;
        assert!(added.learn(Spell::Poisona));
        assert!(added.learn(Spell::Blindna));
        added.set_recast(Spell::Poisona, 300);
        added.set_recast(Spell::Blindna, 600);
        assert_eq!(Book::decode(&added.encode().unwrap()).unwrap(), added);
        assert_eq!(added.remaining(Spell::Paralyna), 193);
        assert_eq!(added.remaining(Spell::Silena), 207);
        for _ in 0..37 {
            added.tick();
        }
        assert_eq!(added.remaining(Spell::Poisona), 263);
        assert_eq!(added.remaining(Spell::Blindna), 563);
        let mut bad = added.encode().unwrap();
        bad[64 + 4..64 + 12].fill(0);
        assert!(Book::decode(&bad).is_err());
        for (spell, level, mp, cast, recast) in [
            (Spell::Poisona, 6, 8, 60, 300),
            (Spell::Blindna, 14, 16, 180, 600),
        ] {
            let d = definition(spell);
            assert_eq!(
                (
                    d.required_level(crate::jobs::Job::WhiteMage),
                    d.mp,
                    d.casting_ticks,
                    d.recast_ticks
                ),
                (Some(level), mp, cast, recast)
            );
            assert!(!d.eligible(crate::jobs::Job::WhiteMage, level - 1));
            assert!(d.eligible(crate::jobs::Job::WhiteMage, level));
            assert!(!d.eligible(crate::jobs::Job::RedMage, 75));
            assert_eq!(Spell::decode(spell as u16).unwrap(), spell);
            assert_eq!(Scroll::decode(d.scroll as u32).unwrap().spell(), spell);
        }
        assert_eq!(old.encode().unwrap(), bytes);
    }

    #[test]
    fn dispel_uses_the_extended_saved_spell_channel_and_red_mage_eligibility() {
        let d = definition(Spell::Dispel);
        assert_eq!(
            (
                d.mp,
                d.casting_ticks,
                d.recast_ticks,
                d.required_level(crate::jobs::Job::RedMage)
            ),
            (25, 180, 600, Some(32))
        );
        assert_eq!(Scroll::decode(4868).unwrap().spell(), Spell::Dispel);
        let career = Career::start_real(crate::jobs::Job::RedMage).unwrap();
        assert!(!eligible(career, Spell::Dispel, false));
        assert!(d.eligible(crate::jobs::Job::RedMage, 32));
        assert!(!d.eligible(crate::jobs::Job::RedMage, 31));
        let mut book = Book::default();
        book.adopt();
        assert!(book.learn(Spell::Dispel));
        book.set_recast(Spell::Dispel, 317);
        assert_eq!(Book::decode(&book.encode().unwrap()).unwrap(), book);
    }

    #[test]
    fn banish_line_is_learned_paid_and_saved_as_additional_magic() {
        validate_definition().unwrap();
        let rows = BANISH_SPELLS;
        for (spell, level, mp, cast, recast) in [
            (Spell::Banish, 5, 15, 120, 900),
            (Spell::BanishII, 30, 57, 150, 1800),
            (Spell::BanishIII, 65, 96, 180, 2700),
        ] {
            let d = definition(spell);
            assert_eq!(
                (
                    d.required_level(crate::jobs::Job::WhiteMage),
                    d.mp,
                    d.casting_ticks,
                    d.recast_ticks,
                    d.effect,
                ),
                (
                    Some(level),
                    mp,
                    cast,
                    recast,
                    crate::spellbook::Effect::LightDamage
                )
            );
            assert!(!d.eligible(crate::jobs::Job::WhiteMage, level - 1));
            assert!(d.eligible(crate::jobs::Job::WhiteMage, level));
            assert!(!d.eligible(crate::jobs::Job::RedMage, 75));
            assert!(!spell.friendly());
            assert_eq!(Scroll::decode(d.scroll as u32).unwrap().spell(), spell);
            assert_eq!(Spell::decode(spell as u16).unwrap(), spell);
        }
        for (spell, level, mp, cast, recast, item) in [
            (Spell::Banishga, 15, 41, 165, 900, 4646),
            (Spell::BanishgaII, 40, 120, 270, 1800, 4647),
        ] {
            let d = definition(spell);
            assert_eq!(d.required_level(crate::jobs::Job::WhiteMage), Some(level));
            assert_eq!((d.mp, d.casting_ticks, d.recast_ticks), (mp, cast, recast));
            assert_eq!(
                d.timing_source,
                crate::spellbook::TimingSource::WindowerResource
            );
            assert_eq!(d.scroll as u32, item);
            assert_eq!(d.effect, crate::spellbook::Effect::LightDamage);
            assert!(Spell::EXTENDED.contains(&spell));
            assert!(!spell.friendly());
        }
        let mut book = Book::default();
        book.adopt();
        for s in rows {
            assert!(book.learn(s));
            book.set_recast(s, definition(s).recast_ticks / 2);
        }
        let bytes = book.encode().unwrap();
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        for s in rows {
            assert_eq!(book.remaining(s), definition(s).recast_ticks / 2);
        }
    }

    #[test]
    fn holy_is_a_hostile_paid_light_spell_with_stable_scroll_and_saved_recast() {
        validate_definition().unwrap();
        let d = definition(Spell::Holy);
        assert_eq!(Spell::decode(21).unwrap(), Spell::Holy);
        assert_eq!(Scroll::decode(4629).unwrap(), Scroll::Holy);
        assert_eq!(Scroll::Holy.spell(), Spell::Holy);
        assert_eq!(Scroll::Holy.item(), crate::inventory::Item::HolyScroll);
        assert_eq!(
            (
                d.label,
                d.required_level(crate::jobs::Job::WhiteMage),
                d.mp,
                d.casting_ticks,
                d.recast_ticks,
                d.effect
            ),
            (
                "Holy",
                Some(50),
                100,
                45,
                3600,
                crate::spellbook::Effect::LightDamage
            )
        );
        assert!(!d.eligible(crate::jobs::Job::WhiteMage, 49));
        assert!(d.eligible(crate::jobs::Job::WhiteMage, 50));
        assert!(!d.eligible(crate::jobs::Job::RedMage, 75));
        assert!(!Spell::Holy.friendly());
        assert!(Spell::EXTENDED.contains(&Spell::Holy));
        assert_eq!(holy_entry().potency, 260);
        assert_eq!(holy_entry().buy, 18_000);
        let mut book = Book::default();
        book.adopt();
        assert!(book.learn(Spell::Holy));
        book.set_recast(Spell::Holy, 1800);
        assert_eq!(Book::decode(&book.encode().unwrap()).unwrap(), book);
        assert_eq!(book.remaining(Spell::Holy), 1800);
        // A pre-Holy save may contain the other learned additional spells but
        // cannot have a Holy record; validate migration with that old content.
        let mut old_book = Book::default();
        old_book.adopt();
        assert!(old_book.learn(Spell::Banish));
        let mut prior = old_book.encode().unwrap();
        prior[8..16].copy_from_slice(&pre_holy_identity().to_le_bytes());
        assert_eq!(Book::decode(&prior).unwrap(), old_book);
    }

    #[test]
    fn esuna_keeps_its_extended_slot_and_preserves_predecessor_book_identity() {
        validate_definition().unwrap();
        let d = definition(Spell::Esuna);
        assert_eq!(Spell::decode(95).unwrap(), Spell::Esuna);
        assert_eq!(Scroll::decode(4703).unwrap(), Scroll::Esuna);
        assert_eq!(Scroll::Esuna.spell(), Spell::Esuna);
        assert_eq!(Scroll::Esuna.item(), crate::inventory::Item::EsunaScroll);
        assert_eq!(
            (
                d.label,
                d.required_level(crate::jobs::Job::WhiteMage),
                d.mp,
                d.casting_ticks,
                d.recast_ticks,
                d.effect,
                d.timing_source,
            ),
            (
                "Esuna",
                Some(61),
                24,
                60,
                1800,
                crate::spellbook::Effect::Esuna,
                crate::spellbook::TimingSource::WindowerResource,
            )
        );
        assert!(Spell::Esuna.friendly());
        assert!(Spell::EXTENDED.contains(&Spell::Esuna));
        let mut book = Book::default();
        book.adopt();
        assert!(book.learn(Spell::Esuna));
        book.set_recast(Spell::Esuna, 900);
        assert_eq!(Book::decode(&book.encode().unwrap()).unwrap(), book);

        let mut old_book = Book::default();
        old_book.adopt();
        assert!(old_book.learn(Spell::Holy));
        let mut prior = old_book.encode().unwrap();
        prior[8..16].copy_from_slice(&pre_esuna_identity().to_le_bytes());
        assert_eq!(Book::decode(&prior).unwrap(), old_book);
    }

    #[test]
    fn sacrifice_metadata_and_scroll_are_source_bound_and_append_only() {
        validate_definition().unwrap();
        let d = definition(Spell::Sacrifice);
        assert_eq!(Spell::decode(94).unwrap(), Spell::Sacrifice);
        assert_eq!(Scroll::decode(4702).unwrap(), Scroll::Sacrifice);
        assert_eq!(Scroll::Sacrifice.spell(), Spell::Sacrifice);
        assert_eq!(
            Scroll::Sacrifice.item(),
            crate::inventory::Item::SacrificeScroll
        );
        assert_eq!(d.label, "Sacrifice");
        assert_eq!(d.required_level(crate::jobs::Job::WhiteMage), Some(65));
        assert!(!d.eligible(crate::jobs::Job::WhiteMage, 64));
        assert!(d.eligible(crate::jobs::Job::WhiteMage, 65));
        assert!(!d.eligible(crate::jobs::Job::RedMage, 75));
        assert_eq!((d.mp, d.casting_ticks, d.recast_ticks), (18, 60, 1800));
        assert_eq!(d.effect, crate::spellbook::Effect::Sacrifice);
        assert_eq!(
            d.timing_source,
            crate::spellbook::TimingSource::WindowerResource
        );
        assert!(Spell::Sacrifice.friendly());
        assert_eq!(Spell::Sacrifice.index(), 87);
        assert_eq!(Spell::BanishgaII.index(), 86);
        assert!(definition(Spell::Sacrifice)
            .scroll
            .item()
            .real_scroll()
            .is_some());
        let mut book = Book::default();
        book.adopt();
        assert!(book.learn(Spell::Sacrifice));
        book.set_recast(Spell::Sacrifice, 900);
        assert_eq!(Book::decode(&book.encode().unwrap()).unwrap(), book);
        assert_eq!(book.remaining(Spell::Sacrifice), 900);
        let mut prior = book.encode().unwrap();
        prior[8..16].copy_from_slice(&pre_sacrifice_identity().to_le_bytes());
        assert_eq!(Book::decode(&prior).unwrap(), book);
    }

    #[test]
    fn v44_additional_book_identity_migrates_without_shifting_saved_slots() {
        let mut book = Book::default();
        book.adopt();
        assert!(book.learn(Spell::Esuna));
        book.set_recast(Spell::Esuna, 450);
        let mut bytes = book.encode().unwrap();
        bytes[8..16].copy_from_slice(&pre_banishga_identity().to_le_bytes());
        assert_eq!(Book::decode(&bytes).unwrap(), book);
        assert_eq!(Spell::Esuna.index(), 84);
        assert_eq!(Spell::Banishga.index(), 85);
        assert_eq!(Spell::BanishgaII.index(), 86);
    }

    #[test]
    fn pre_banish_additional_magic_record_identity_still_decodes_exactly() {
        let mut book = Book::default();
        book.adopt();
        assert!(book.learn(Spell::Paralyna));
        let mut bytes = book.encode().unwrap();
        bytes[8..16].copy_from_slice(&predecessor_identity().to_le_bytes());
        assert_eq!(Book::decode(&bytes).unwrap(), book);
    }
    #[test]
    fn prior_additional_book_identity_remains_decodable() {
        let mut book = Book::default();
        book.adopt();
        assert!(book.learn(Spell::Paralyna));
        let mut bytes = book.encode().unwrap();
        bytes[8..16].copy_from_slice(&legacy_identity().to_le_bytes());
        assert_eq!(Book::decode(&bytes).unwrap(), book);
    }
}
