//! Independently authored control magic. Documented costs/timing and base status
//! behavior; no-stat potency, resistance rolls and break chances are approximations.
use crate::{
    campaign_magic::Entry,
    practice::Round,
    spellbook::{Definition, Spell},
};
pub mod expanded;

pub const SOURCE: &str = include_str!("../content/campaign/control-magic.txt");
pub const BOOK_SIZE: usize = 576;
pub const FIELD_SIZE: usize = 1344;
pub const MAX_ENEMIES: usize = 8;
pub const KINDS: usize = 16;
pub const POLICY: &str = "control-v5:66spells:actor-keyed8x9:60Hz:global180pulse:range20:aoe10-engaged-los:sleep60-90;repose90-light-undead-valid;bind60;gravity120;slow-paralyze-blind180;silence120;dia60-120;bio120;poison90:dispel-one-saved-maat-protect-shell-effect:resist95-minus2-level-min5:half-quarter-one-roll:bind-hit-break50:sleep-positive-hp-wake:dot-break-sleep:dia-bio-tier-exclusive:blind-10:gravity-eva-10-move50:slow20:para20:bio-atk5-10:dia-physical-output10-15:drain100-aspir30:actual-existing-mp-pools:aspir-room-clamped-conserved:no-element-racial-skill-merit-stat-formulas:wasp120-vs-poison180-rate-priority-single-slot:finite-ruby500-priest700-pools:undead-dark-sleep-drains-immune:diaiii-earned-rdm-merit-only-no-scroll:poisonga-area-poison-shares-poison-tier-and-pulse";
pub const ENSPELL_II_RESISTANCE_BONUS: u8 = 15;
pub const ENSPELL_II_RESISTANCE_DURATION: u16 = 10_800;
fn is_enspell_ii(s: Spell) -> bool {
    matches!(
        s,
        Spell::EnfireII
            | Spell::EnblizzardII
            | Spell::EnaeroII
            | Spell::EnstoneII
            | Spell::EnthunderII
            | Spell::EnwaterII
    )
}
const POISONGA_ROW: &str = "spell.poisonga|1|225|4833|Poisonga|44|120|600|0,0,0,24,0,0|Enfeeble|1|5000|windower-resource\n";
pub(crate) const STUN_ROW: &str =
    "spell.stun|1|252|4860|Stun|25|30|2700|0,0,0,45,0,0|Enfeeble|1|8000|windower-resource\n";
pub(crate) const STUN_POLICY: &str = "stun120-interrupts-current-cast-and-pauses-enemy-actions";
pub(crate) const FLASH_ROW: &str =
    "spell.flash|1|112|4720|Flash|25|30|2700|0,0,45,0,0,0|Enfeeble|1|7000|windower-resource\n";
pub(crate) const FLASH_POLICY: &str = "flash720-shares-blind-family-accuracy-down20-authored";
pub(crate) const SLOWII_ROW: &str =
    "spell.slowii|1|79|6569|Slow II|45|180|1200|0,0,0,0,75,0|Enfeeble|2|0|windower-resource\n";
pub(crate) const PARALYZEII_ROW: &str =
    "spell.paralyzeii|1|80|6570|Paralyze II|36|180|1200|0,0,0,0,75,0|Enfeeble|30|0|windower-resource\n";
pub(crate) const PARALYZEII_POLICY: &str =
    "paralyze-ii-earned-rdm-group2-only-no-scroll-120s-30-percent-action-interruption-authored";
pub(crate) fn slowii_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"control-v11:append-earned-rdm-group2-slow-ii-stronger-slow-window-no-scroll"
                .as_slice(),
            &flash_identity().to_le_bytes(),
            SLOWII_ROW.as_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn paralyzeii_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"control-v12:append-earned-rdm-group2-paralyze-ii-stronger-paralyze-no-scroll"
                .as_slice(),
            &slowii_identity().to_le_bytes(),
            PARALYZEII_ROW.as_bytes(),
            PARALYZEII_POLICY.as_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn enspell_ii_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"control-v10:append-paid-enspell-ii-catalog-and-support-effects".as_slice(),
            &flash_identity().to_le_bytes(),
            crate::support_magic::ENSPELL_II_SOURCE.as_bytes(),
            &crate::support_magic::ENSPELL_II_MAX_ACTIVATIONS.to_le_bytes(),
            &crate::support_magic::ENSPELL_II_BASE_DAMAGE.to_le_bytes(),
            &crate::support_magic::ENSPELL_II_DAMAGE_PER_ACTIVATION.to_le_bytes(),
        ]
        .concat(),
    )
}
const REPOSE_ROW: &str =
    "spell.repose|1|98|4721|Repose|26|180|1800|0,0,48,0,0,0|Enfeeble|1|29700|windower-resource\n";
pub fn identity() -> u64 {
    crate::area::fingerprint(
        &[
            POLICY.as_bytes(),
            SOURCE.as_bytes(),
            STUN_POLICY.as_bytes(),
            FLASH_POLICY.as_bytes(),
            &crate::support_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
fn predecessor_identity() -> u64 {
    let previous_source = SOURCE
        .replace(STUN_ROW, "")
        .replace(FLASH_ROW, "")
        .replace(SLOWII_ROW, "")
        .replace(PARALYZEII_ROW, "");
    crate::area::fingerprint(
        &[
            POLICY.as_bytes(),
            previous_source.as_bytes(),
            &crate::support_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn blink_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"control-v6:67spells:append-blink-eff3-shadows".as_slice(),
            &predecessor_identity().to_le_bytes(),
            crate::support_magic::BLINK_SOURCE.as_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn aquaveil_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"control-v7:68spells:append-aquaveil-pre2010-interruption-effect".as_slice(),
            &blink_identity().to_le_bytes(),
            crate::support_magic::AQUAVEIL_SOURCE.as_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn stun_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"control-v8:69spells:append-stun-ctl2-compact-row-migration".as_slice(),
            &aquaveil_identity().to_le_bytes(),
            STUN_POLICY.as_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn flash_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"control-v9:70spells:append-flash-cob6-shared-blind-family".as_slice(),
            &stun_identity().to_le_bytes(),
            FLASH_POLICY.as_bytes(),
            FLASH_ROW.as_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn previous_field_identity() -> u64 {
    predecessor_identity()
}
fn field_stun_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"own-control-field-v2:compact-stun-rows".as_slice(),
            &stun_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
fn field_flash_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"own-control-field-v3:flash-cob6-compact-rows".as_slice(),
            &flash_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
fn field_enspell_ii_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"own-control-field-v4:enspell-ii-element-resistance-down-compact-rows".as_slice(),
            &field_flash_identity().to_le_bytes(),
            &enspell_ii_identity().to_le_bytes(),
            &[ENSPELL_II_RESISTANCE_BONUS],
            &ENSPELL_II_RESISTANCE_DURATION.to_le_bytes(),
        ]
        .concat(),
    )
}
/// The v42 control catalog remains loadable; its fixed COB2 rows and spell
/// indices are unchanged. Poisonga is appended in both catalogs.
pub(crate) fn previous_poisonga_identity() -> u64 {
    let previous_source = SOURCE
        .replace(STUN_ROW, "")
        .replace(FLASH_ROW, "")
        .replace(SLOWII_ROW, "")
        .replace(PARALYZEII_ROW, "")
        .replace(POISONGA_ROW, "");
    let previous_policy = POLICY
        .replace("control-v5:66spells:", "control-v4:65spells:")
        .replace(":poisonga-area-poison-shares-poison-tier-and-pulse", "");
    crate::area::fingerprint(
        &[
            previous_policy.as_bytes(),
            previous_source.as_bytes(),
            &crate::support_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn previous_identity() -> u64 {
    let previous_source = SOURCE
        .replace(STUN_ROW, "")
        .replace(FLASH_ROW, "")
        .replace(SLOWII_ROW, "")
        .replace(PARALYZEII_ROW, "")
        .replace(POISONGA_ROW, "")
        .replace("spell.diaiii|1|25|4633|Dia III|45|120|420|0,0,0,0,75,0|Enfeeble|5|0|windower-resource\n", "")
        .replace(REPOSE_ROW, "");
    let previous_policy = POLICY
        .replace("control-v5:66spells:", "control-v4:65spells:")
        .replace(":poisonga-area-poison-shares-poison-tier-and-pulse", "")
        .replace("control-v4:65spells:", "control-v3:64spells:")
        .replace(":diaiii-earned-rdm-merit-only-no-scroll", "")
        .replace("control-v3:64spells:actor-keyed8x9:60Hz:global180pulse:range20:aoe10-engaged-los:sleep60-90;repose90-light-undead-valid;", "control-v2:63spells:actor-keyed8x9:60Hz:global180pulse:range20:aoe10-engaged-los:sleep60-90;");
    crate::area::fingerprint(
        &[
            previous_policy.as_bytes(),
            previous_source.as_bytes(),
            &crate::support_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn prior_diaiii_identity() -> u64 {
    let old_source = SOURCE.replace(STUN_ROW, "").replace(FLASH_ROW, "").replace(SLOWII_ROW, "").replace(PARALYZEII_ROW, "").replace(
        "spell.diaiii|1|25|4633|Dia III|45|120|420|0,0,0,0,75,0|Enfeeble|5|0|windower-resource\n",
        "",
    ).replace(POISONGA_ROW, "");
    let old_policy = POLICY
        .replace("control-v5:66spells:", "control-v4:65spells:")
        .replace(":poisonga-area-poison-shares-poison-tier-and-pulse", "")
        .replace("control-v4:65spells:", "control-v3:64spells:")
        .replace(":diaiii-earned-rdm-merit-only-no-scroll", "");
    crate::area::fingerprint(
        &[
            old_policy.as_bytes(),
            old_source.as_bytes(),
            &crate::support_magic::identity().to_le_bytes(),
        ]
        .concat(),
    )
}
/// COB1 identity used by the Repose candidate before Cura's party-magic
/// dependency advanced; its catalog and 64-entry payload are unchanged.
pub(crate) fn previous_cura_identity() -> u64 {
    let previous_source = SOURCE.replace(STUN_ROW, "").replace(FLASH_ROW, "").replace(SLOWII_ROW, "").replace(PARALYZEII_ROW, "").replace(
        "spell.diaiii|1|25|4633|Dia III|45|120|420|0,0,0,0,75,0|Enfeeble|5|0|windower-resource\n",
        "",
    ).replace(POISONGA_ROW, "");
    let previous_policy = POLICY
        .replace("control-v5:66spells:", "control-v4:65spells:")
        .replace(":poisonga-area-poison-shares-poison-tier-and-pulse", "")
        .replace("control-v4:65spells:", "control-v3:64spells:")
        .replace(":diaiii-earned-rdm-merit-only-no-scroll", "");
    crate::area::fingerprint(
        &[
            previous_policy.as_bytes(),
            previous_source.as_bytes(),
            &crate::support_magic::previous_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn older_cura_identity() -> u64 {
    let previous_source = SOURCE.replace(STUN_ROW, "").replace(FLASH_ROW, "").replace(SLOWII_ROW, "").replace(PARALYZEII_ROW, "").replace(
        "spell.diaiii|1|25|4633|Dia III|45|120|420|0,0,0,0,75,0|Enfeeble|5|0|windower-resource\n",
        "",
    ).replace(POISONGA_ROW, "");
    let previous_policy = POLICY
        .replace("control-v5:66spells:", "control-v4:65spells:")
        .replace(":poisonga-area-poison-shares-poison-tier-and-pulse", "")
        .replace("control-v4:65spells:", "control-v3:64spells:")
        .replace(":diaiii-earned-rdm-merit-only-no-scroll", "");
    crate::area::fingerprint(
        &[
            previous_policy.as_bytes(),
            previous_source.as_bytes(),
            &crate::support_magic::older_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn legacy_identity() -> u64 {
    const NEW_ROW: &str =
        "spell.dispel|1|260|4868|Dispel|25|180|600|0,0,0,0,32,0|Enfeeble|1|6000\n";
    let without_repose = SOURCE
        .replace(STUN_ROW, "")
        .replace(FLASH_ROW, "")
        .replace(SLOWII_ROW, "")
        .replace(PARALYZEII_ROW, "")
        .replace(POISONGA_ROW, "")
        .replace("spell.diaiii|1|25|4633|Dia III|45|120|420|0,0,0,0,75,0|Enfeeble|5|0|windower-resource\n", "")
        .replace(REPOSE_ROW, "");
    let old_source = without_repose
        .strip_suffix(NEW_ROW)
        .expect("Dispel row is append-only");
    crate::area::fingerprint(
        &[
            b"control-v1:62spells:actor-keyed8x9:60Hz:global180pulse:range20:aoe10-engaged-los:sleep60-90;bind60;gravity120;slow-paralyze-blind180;silence120;dia60-120;bio120;poison90:resist95-minus2-level-min5:half-quarter-one-roll:bind-hit-break50:sleep-positive-hp-wake:dot-break-sleep:dia-bio-tier-exclusive:blind-10:gravity-eva-10-move50:slow20:para20:bio-atk5-10:dia-physical-output10-15:drain100-aspir30:actual-existing-mp-pools:aspir-room-clamped-conserved:no-element-racial-skill-merit-stat-formulas:wasp120-vs-poison180-rate-priority-single-slot:finite-ruby500-priest700-pools:undead-dark-sleep-drains-immune".as_slice(),
            old_source.as_bytes(),
            &crate::support_magic::legacy_identity().to_le_bytes(),
        ]
        .concat(),
    )
}
pub fn catalog() -> &'static [Entry] {
    static C: std::sync::OnceLock<Vec<Entry>> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        crate::campaign_magic::parse_source(SOURCE, &Spell::CONTROL_CATALOG)
            .expect("immutable control catalog")
    })
}
pub fn definition(s: Spell) -> &'static Definition {
    if s.control() {
        &catalog()
            .iter()
            .find(|e| e.definition.spell == s)
            .expect("control definition")
            .definition
    } else {
        crate::support_magic::definition(s)
    }
}
pub fn entry(s: Spell) -> &'static Entry {
    catalog()
        .iter()
        .find(|e| e.definition.spell == s)
        .expect("control entry")
}
pub fn eligible(c: crate::jobs::Career, s: Spell, sub: bool) -> bool {
    let Ok(r) = crate::job_content::rules_for(c) else {
        return false;
    };
    let d = definition(s);
    c.main()
        .is_some_and(|j| c.progress(j, r).is_ok_and(|p| d.eligible(j, p.level)))
        || sub
            && c.support_level_for_selected(r)
                .is_ok_and(|v| v.is_some_and(|(j, l)| d.eligible(j, l)))
}
pub fn validate_definition() -> Result<(), String> {
    crate::campaign_magic::parse_source(SOURCE, &Spell::CONTROL_CATALOG).map(|_| ())
}
pub fn area_spell(s: Spell) -> bool {
    matches!(
        s,
        Spell::Diaga | Spell::Sleepga | Spell::SleepgaII | Spell::Poisonga
    )
}
pub fn duration(s: Spell) -> u16 {
    match s {
        Spell::Sleep | Spell::Sleepga => 3600,
        Spell::Repose => 5400,
        Spell::SleepII | Spell::SleepgaII => 5400,
        Spell::Bind => 3600,
        Spell::Gravity
        | Spell::Silence
        | Spell::DiaII
        | Spell::DiaIII
        | Spell::Bio
        | Spell::BioII => 7200,
        Spell::Slow | Spell::SlowII | Spell::Paralyze | Spell::Blind => 10800,
        Spell::ParalyzeII => 7200,
        Spell::Dia | Spell::Diaga => 3600,
        Spell::Poison | Spell::PoisonII | Spell::Poisonga => 5400,
        Spell::Stun => 120,
        // Duration and accuracy penalty are authored offline policy.
        Spell::Flash => 720,
        Spell::EnfireII
        | Spell::EnblizzardII
        | Spell::EnaeroII
        | Spell::EnstoneII
        | Spell::EnthunderII
        | Spell::EnwaterII => ENSPELL_II_RESISTANCE_DURATION,
        _ => 0,
    }
}
fn kind(s: Spell) -> Option<usize> {
    match s {
        Spell::Dia | Spell::DiaII | Spell::DiaIII | Spell::Diaga | Spell::Bio | Spell::BioII => {
            Some(0)
        }
        Spell::Poison | Spell::PoisonII | Spell::Poisonga => Some(1),
        Spell::Sleep | Spell::SleepII | Spell::Sleepga | Spell::SleepgaII | Spell::Repose => {
            Some(2)
        }
        Spell::Bind => Some(3),
        Spell::Gravity => Some(4),
        Spell::Slow | Spell::SlowII => Some(5),
        Spell::Paralyze | Spell::ParalyzeII => Some(6),
        Spell::Silence => Some(7),
        Spell::Blind | Spell::Flash => Some(8),
        Spell::Stun => Some(9),
        Spell::EnfireII => Some(10),
        Spell::EnblizzardII => Some(11),
        Spell::EnaeroII => Some(12),
        Spell::EnstoneII => Some(13),
        Spell::EnthunderII => Some(14),
        Spell::EnwaterII => Some(15),
        _ => None,
    }
}
fn rank(s: Spell) -> u8 {
    match s {
        Spell::Dia | Spell::Diaga => 1,
        Spell::Bio => 2,
        Spell::DiaII => 3,
        Spell::DiaIII => 5,
        Spell::SlowII => 2,
        Spell::ParalyzeII => 2,
        Spell::BioII => 4,
        Spell::SleepII | Spell::SleepgaII | Spell::PoisonII => 2,
        Spell::Flash => 2,
        _ => 1,
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buff {
    pub spell: Option<Spell>,
    pub remaining: u16,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Enemy {
    id: u32,
    buffs: [Buff; KINDS],
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pool {
    id: u32,
    mp: u16,
}
pub fn pool_cap(r: Round) -> Option<u16> {
    match r.enemy_reference().map(|r| (r.id, r.revision)) {
        Some((110, 1 | 2)) => Some(500),
        Some((112, 1 | 2)) => Some(700),
        _ => None,
    }
}
pub fn undead(r: Round) -> bool {
    matches!(
        r.enemy_reference().map(|r| r.id),
        Some(31 | 80 | 81 | 82 | 91 | 92 | 97 | 98 | 105 | 117 | 118 | 119)
    )
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    pools: [Pool; MAX_ENEMIES],
    enemies: [Enemy; MAX_ENEMIES],
}
impl Field {
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }
    fn is_enspell_ii_only(self) -> bool {
        self.pools.iter().all(|pool| pool.id == 0)
            && self.enemies.iter().all(|enemy| {
                enemy.id == 0
                    || enemy.buffs.iter().all(|buff| {
                        buff.spell.is_none_or(is_enspell_ii)
                            && (buff.spell.is_some() || buff.remaining == 0)
                    })
            })
    }
    pub fn buffs(self, id: u32) -> [Buff; KINDS] {
        self.enemies
            .iter()
            .find(|e| e.id == id)
            .map_or([Buff::default(); KINDS], |e| e.buffs)
    }
    pub fn buff_for(self, id: u32, s: Spell) -> Buff {
        kind(s).map_or(Buff::default(), |k| self.buffs(id)[k])
    }
    pub(crate) fn clear_ailments(&mut self, id: u32) {
        if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
            e.buffs = [Buff::default(); KINDS];
        }
    }
    pub(crate) fn clear_family(&mut self, id: u32, s: Spell) {
        if let Some(k) = kind(s) {
            if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
                e.buffs[k] = Buff::default();
            }
        }
        self.compact();
    }
    pub fn clear_poison(&mut self, id: u32) {
        if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
            e.buffs[1] = Buff::default();
        }
        self.compact();
    }
    pub fn asleep(self, id: u32) -> bool {
        self.buffs(id)[2].remaining > 0
    }
    pub fn bound(self, id: u32) -> bool {
        self.buffs(id)[3].remaining > 0
    }
    pub fn silenced(self, id: u32) -> bool {
        self.buffs(id)[7].remaining > 0
    }
    pub fn stunned(self, id: u32) -> bool {
        self.buffs(id)[9].remaining > 0
    }
    pub fn paralyzed(self, id: u32) -> bool {
        self.buffs(id)[6].remaining > 0
    }
    /// Authored stronger action-interruption rate for the earned Paralyze II
    /// merit spell. The original Paralyze retains its 20% policy.
    pub fn paralyze_chance_percent(self, id: u32) -> u8 {
        match self.buffs(id)[6].spell {
            Some(Spell::ParalyzeII) => 30,
            Some(Spell::Paralyze) => 20,
            _ => 0,
        }
    }
    pub fn movement(self, id: u32) -> u16 {
        if self.asleep(id) || self.bound(id) || self.stunned(id) {
            0
        } else if self.buffs(id)[4].remaining > 0 {
            50
        } else {
            100
        }
    }
    pub fn accuracy(self, id: u32, base: u16) -> u16 {
        base.saturating_sub(match self.buffs(id)[8].spell {
            Some(Spell::Blind) => 10,
            Some(Spell::Flash) => 20,
            _ => 0,
        })
    }
    pub fn evasion(self, id: u32, base: u16) -> u16 {
        base.saturating_sub(if self.buffs(id)[4].remaining > 0 {
            10
        } else {
            0
        })
    }
    pub fn outgoing(self, id: u32, base: u16) -> u16 {
        let reduce = match self.buffs(id)[0].spell {
            Some(Spell::Bio) => 5,
            Some(Spell::BioII) => 10,
            _ => 0,
        };
        (u32::from(base) * (100 - reduce) / 100) as u16
    }
    pub fn incoming(self, id: u32, base: u16) -> u16 {
        let add = match self.buffs(id)[0].spell {
            Some(Spell::Dia | Spell::Diaga) => 10,
            Some(Spell::DiaII | Spell::DiaIII) => 15,
            _ => 0,
        };
        (u32::from(base) * (100 + add) / 100).min(u32::from(u16::MAX)) as u16
    }
    /// Authored elemental-resistance reduction from an Enspell II that has
    /// landed on this enemy. Only the opposing element mapping confirmed for
    /// Enfire II is source-bound; the other five mappings follow the classic
    /// six-element cycle. The +15 threshold bonus is offline policy.
    pub fn elemental_resistance_bonus(self, id: u32, spell: Spell) -> u8 {
        let Some(element) = crate::skillchains::spell_element(spell) else {
            return 0;
        };
        let weakens = |enspell| match enspell {
            Spell::EnfireII => Some(crate::skillchains::Element::Water),
            Spell::EnblizzardII => Some(crate::skillchains::Element::Fire),
            Spell::EnaeroII => Some(crate::skillchains::Element::Ice),
            Spell::EnstoneII => Some(crate::skillchains::Element::Wind),
            Spell::EnthunderII => Some(crate::skillchains::Element::Earth),
            Spell::EnwaterII => Some(crate::skillchains::Element::Lightning),
            _ => None,
        };
        if self.buffs(id).iter().any(|buff| {
            buff.remaining > 0
                && buff
                    .spell
                    .is_some_and(|enspell| weakens(enspell) == Some(element))
        }) {
            ENSPELL_II_RESISTANCE_BONUS
        } else {
            0
        }
    }
    pub fn apply(&mut self, id: u32, s: Spell, divisor: u16) -> bool {
        if kind(s).is_none() {
            return false;
        }
        if id == 0 || !matches!(divisor, 1 | 2 | 4 | 8) {
            return false;
        }
        self.apply_duration(id, s, duration(s) / divisor)
    }
    /// Explicit bounded duration for independently admitted weapon effects.
    /// Existing spell/rank/storage policies remain authoritative.
    pub fn apply_duration(&mut self, id: u32, s: Spell, ticks: u16) -> bool {
        let Some(k) = kind(s) else { return false };
        if id == 0 || ticks == 0 || ticks > duration(s) {
            return false;
        }
        let old = self.buffs(id)[k];
        if old.spell.is_some_and(|v| rank(v) > rank(s)) {
            return false;
        }
        if !self.enemies.iter().any(|e| e.id == id) {
            let Some(slot) = self.enemies.iter_mut().find(|e| e.id == 0) else {
                return false;
            };
            slot.id = id;
            self.enemies
                .sort_by_key(|e| if e.id == 0 { u32::MAX } else { e.id });
        }
        let e = self.enemies.iter_mut().find(|e| e.id == id).unwrap();
        e.buffs[k] = Buff {
            spell: Some(s),
            remaining: ticks,
        };
        true
    }
    pub fn hurt(&mut self, id: u32, positive: bool, break_bind: bool) {
        if !positive {
            return;
        }
        if let Some(e) = self.enemies.iter_mut().find(|e| e.id == id) {
            e.buffs[2] = Buff::default();
            if break_bind {
                e.buffs[3] = Buff::default();
            }
        }
        self.compact();
    }
    fn compact(&mut self) {
        for e in &mut self.enemies {
            if e.buffs.iter().all(|b| b.remaining == 0) {
                *e = Enemy::default();
            }
        }
        self.enemies
            .sort_by_key(|e| if e.id == 0 { u32::MAX } else { e.id });
    }
    pub fn reconcile(&mut self, rounds: &[Option<Round>]) {
        for e in &mut self.enemies {
            if !rounds
                .iter()
                .flatten()
                .any(|r| r.active() && r.opponent.npc_id() == e.id)
            {
                *e = Enemy::default();
            }
        }
        for p in &mut self.pools {
            if !rounds
                .iter()
                .flatten()
                .any(|r| r.active() && r.opponent.npc_id() == p.id)
            {
                *p = Pool::default();
            }
        }
        self.pools
            .sort_by_key(|p| if p.id == 0 { u32::MAX } else { p.id });
        self.compact();
    }
    pub fn prepare_pools(&mut self, rounds: &[Option<Round>]) {
        self.reconcile(rounds);
        for r in rounds.iter().flatten().filter(|r| r.active()) {
            let Some(cap) = pool_cap(*r) else { continue };
            let id = r.opponent.npc_id();
            if !self.pools.iter().any(|p| p.id == id) {
                if let Some(p) = self.pools.iter_mut().find(|p| p.id == 0) {
                    *p = Pool { id, mp: cap };
                }
            }
        }
        self.pools
            .sort_by_key(|p| if p.id == 0 { u32::MAX } else { p.id });
    }
    pub fn mp(self, id: u32) -> Option<u16> {
        self.pools
            .into_iter()
            .find(|p| p.id == id && id != 0)
            .map(|p| p.mp)
    }
    pub fn drain_mp(&mut self, id: u32, n: u16) -> u16 {
        let Some(p) = self.pools.iter_mut().find(|p| p.id == id && id != 0) else {
            return 0;
        };
        let taken = n.min(p.mp);
        p.mp -= taken;
        taken
    }
    /// Pulses are tied to the saved world clock. Expiration wins the same-tick tie.
    pub fn advance_tick(&mut self) {
        for e in &mut self.enemies {
            for b in &mut e.buffs {
                b.remaining = b.remaining.saturating_sub(1);
                if b.remaining == 0 {
                    *b = Buff::default();
                }
            }
        }
        self.compact();
    }
    /// `more` ticks on top of the enfeebling effects' own durations
    /// (`crate::ability_wait::held`).
    pub(crate) fn lengthen(&mut self, more: u32, now: u64) {
        for b in self.enemies.iter_mut().flat_map(|e| &mut e.buffs) {
            if let Some(s) = b.spell.filter(|s| {
                crate::magic_skills::Skill::of(*s as u16)
                    == Some(crate::magic_skills::Skill::Enfeebling)
            }) {
                crate::ability_wait::hold(&mut b.remaining, duration(s).into(), more, now);
            }
        }
    }
    /// What is left of `spell` on enemy `id`.
    pub(crate) fn left(&self, id: u32, spell: Spell) -> Option<u32> {
        let e = self.enemies.iter().find(|e| e.id == id && id != 0)?;
        e.buffs
            .iter()
            .find(|b| b.spell == Some(spell) && b.remaining > 0)
            .map(|b| b.remaining.into())
    }
    /// Give `spell` on enemy `id` one tick back, never above its full time.
    pub(crate) fn give_back(&mut self, id: u32, spell: Spell) {
        for e in self.enemies.iter_mut().filter(|e| e.id == id && id != 0) {
            for b in e.buffs.iter_mut().filter(|b| b.spell == Some(spell)) {
                b.remaining = (b.remaining + 1).min(duration(spell).max(b.remaining));
            }
        }
    }
    pub fn pulses(self, tick: u64) -> Vec<(u32, Spell, u16)> {
        let mut pulses = Vec::new();
        if tick.is_multiple_of(180) {
            for e in self.enemies {
                for b in e.buffs[..2].iter().filter(|b| b.remaining > 0) {
                    let s = b.spell.unwrap();
                    pulses.push((e.id, s, entry(s).potency));
                }
            }
        }
        pulses
    }
    pub fn slow_pause(self, id: u32, tick: u64) -> bool {
        let buff = self.buffs(id)[5];
        buff.remaining > 0
            && if buff.spell == Some(Spell::SlowII) {
                tick.is_multiple_of(3)
            } else {
                tick.is_multiple_of(6)
            }
    }
    pub fn validate(self, enabled: bool, rounds: &[Option<Round>]) -> Result<(), String> {
        if !enabled && !self.is_empty() && !self.is_enspell_ii_only() {
            return Err("Control effects require their spell policy".into());
        }
        let mut next = self;
        if enabled {
            next.prepare_pools(rounds);
        } else {
            next.reconcile(rounds);
        }
        if next != self {
            return Err("Control effects retain an inactive or duplicate combatant".into());
        }
        for p in self.pools.into_iter().filter(|p| p.id != 0) {
            if !rounds
                .iter()
                .flatten()
                .find(|r| r.opponent.npc_id() == p.id)
                .and_then(|r| pool_cap(*r))
                .is_some_and(|cap| p.mp <= cap)
            {
                return Err("Invalid enemy MP pool/cap".into());
            }
        }
        for e in self.enemies {
            for (k, b) in e.buffs.into_iter().enumerate() {
                if let Some(s) = b.spell {
                    if kind(s) != Some(k) || b.remaining == 0 || b.remaining > duration(s) {
                        return Err("Invalid control effect timer/source".into());
                    }
                } else if b.remaining != 0 {
                    return Err("Empty control effect has a timer".into());
                }
            }
        }
        Ok(())
    }
    pub fn encode(self, enabled: bool) -> Result<[u8; FIELD_SIZE], String> {
        if !enabled {
            return if self.is_empty() {
                Ok([0; FIELD_SIZE])
            } else if self.is_enspell_ii_only() {
                self.encode_enspell_field()
            } else {
                Err("Cannot drop control field".into())
            };
        }
        self.encode_enspell_field()
    }
    fn encode_enspell_field(self) -> Result<[u8; FIELD_SIZE], String> {
        let mut b = [0; FIELD_SIZE];
        b[..4].copy_from_slice(b"CTL3");
        b[4..8].copy_from_slice(&3u32.to_le_bytes());
        b[8..16].copy_from_slice(&field_enspell_ii_identity().to_le_bytes());
        let mut count = 0;
        for e in self.enemies {
            if e.id == 0 {
                continue;
            }
            for buff in e.buffs {
                let Some(s) = buff.spell else { continue };
                let at = 32 + count * 9;
                b[at..at + 4].copy_from_slice(&e.id.to_le_bytes());
                b[at + 4..at + 6].copy_from_slice(&(s as u16).to_le_bytes());
                b[at + 6..at + 8].copy_from_slice(&buff.remaining.to_le_bytes());
                count += 1;
            }
        }
        b[16..18].copy_from_slice(&(count as u16).to_le_bytes());
        let mut count = 0;
        for pool in self.pools.into_iter().filter(|p| p.id != 0) {
            let at = 1184 + count * 16;
            b[at..at + 4].copy_from_slice(&pool.id.to_le_bytes());
            b[at + 4..at + 6].copy_from_slice(&pool.mp.to_le_bytes());
            count += 1;
        }
        b[18..20].copy_from_slice(&(count as u16).to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8], enabled: bool) -> Result<Self, String> {
        if b.len() != FIELD_SIZE {
            return Err("Invalid control field size".into());
        }
        if b == [0; FIELD_SIZE] {
            return if enabled {
                Err("Missing control field".into())
            } else {
                Ok(Self::default())
            };
        }
        let count = u16::from_le_bytes(b[16..18].try_into().unwrap()) as usize;
        let pool_count = u16::from_le_bytes(b[18..20].try_into().unwrap()) as usize;
        let legacy = &b[..4] == b"CTL1" && b[4..8] == 1u32.to_le_bytes();
        let compact = &b[..4] == b"CTL2" && b[4..8] == 2u32.to_le_bytes();
        let enspell_ii = &b[..4] == b"CTL3" && b[4..8] == 3u32.to_le_bytes();
        let row_size = if enspell_ii {
            9
        } else if compact {
            14
        } else {
            16
        };
        let encoded_identity = u64::from_le_bytes(b[8..16].try_into().unwrap());
        let identity_ok = if enspell_ii {
            encoded_identity == field_enspell_ii_identity()
        } else if compact {
            encoded_identity == field_flash_identity() || encoded_identity == field_stun_identity()
        } else {
            [
                identity(),
                previous_field_identity(),
                previous_poisonga_identity(),
                previous_identity(),
                previous_cura_identity(),
                older_cura_identity(),
                legacy_identity(),
            ]
            .contains(&encoded_identity)
        };
        if pool_count > 8
            || (!legacy && !compact && !enspell_ii)
            || !identity_ok
            || count
                > if enspell_ii {
                    MAX_ENEMIES * KINDS
                } else if compact {
                    MAX_ENEMIES * 10
                } else {
                    MAX_ENEMIES * 9
                }
            || b[20..32].iter().any(|v| *v != 0)
            || b[32 + count * row_size..1184].iter().any(|v| *v != 0)
        {
            return Err("Unknown control field revision/header".into());
        }
        let mut field = Self::default();
        let mut previous = None;
        for e in b[32..32 + count * row_size].chunks_exact(row_size) {
            let id = u32::from_le_bytes(e[..4].try_into().unwrap());
            let s = Spell::decode(u16::from_le_bytes(e[4..6].try_into().unwrap()))?;
            let Some(k) = kind(s) else {
                return Err("Control entry has no status".into());
            };
            let remaining = u16::from_le_bytes(e[6..8].try_into().unwrap());
            let key = (id, k);
            if id == 0
                || remaining == 0
                || remaining > duration(s)
                || (!compact && !enspell_ii && s == Spell::Stun)
                || (!enspell_ii && kind(s).is_some_and(|k| k >= 10))
                || e[8..].iter().any(|v| *v != 0)
                || previous.is_some_and(|p| p >= key)
            {
                return Err("Invalid control field entry".into());
            }
            previous = Some(key);
            if !field.apply(id, s, 1) {
                return Err("Too many control targets or invalid stack".into());
            }
            field.enemies.iter_mut().find(|e| e.id == id).unwrap().buffs[k].remaining = remaining;
        }
        if !enabled && !field.is_enspell_ii_only() {
            return Err("Control effects require their spell policy".into());
        }
        let mut prior = 0;
        for e in b[1184..1184 + pool_count * 16].as_chunks::<16>().0 {
            let id = u32::from_le_bytes(e[..4].try_into().unwrap());
            let mp = u16::from_le_bytes(e[4..6].try_into().unwrap());
            if id <= prior || mp > 700 || e[6..].iter().any(|v| *v != 0) {
                return Err("Invalid control MP pool entry".into());
            }
            let i = field.pools.iter().position(|p| p.id == 0).unwrap();
            field.pools[i] = Pool { id, mp };
            prior = id;
        }
        if b[1184 + pool_count * 16..].iter().any(|v| *v != 0) {
            return Err("Nonzero control MP pool tail".into());
        }
        Ok(field)
    }
}
/// Explicit offline resistance approximation until magic skills/INT/MND and
/// elemental resistance tables are implemented. One saved RNG roll determines tier.
pub fn resist_threshold(caster: u8, target: u8) -> u8 {
    (95 - 2 * (i16::from(target) - i16::from(caster)).max(0)).clamp(5, 95) as u8
}
/// Applies earned Group-1 Enfeebling Magic merits to player enfeebling spells.
/// The percent-point conversion is an authored offline policy; Drain/Aspir and
/// enemy casts do not receive this bonus. Call only for a player-initiated cast.
pub fn player_resist_threshold(spell: Spell, threshold: u8, bonus: u8) -> u8 {
    if spell.enfeebling_control() {
        threshold.saturating_add(bonus).min(95)
    } else {
        threshold.min(95)
    }
}
/// Shared full/half/quarter/resist tier table for authored magic checks.
pub fn resist_divisor(roll: u8, threshold: u8) -> u8 {
    let chance = u16::from(threshold.min(95));
    let roll = u16::from(roll.min(99));
    if roll < chance {
        1
    } else if roll < chance + (100 - chance) / 2 {
        2
    } else if roll < chance + (100 - chance) * 3 / 4 {
        4
    } else {
        0
    }
}
pub fn describe(s: Spell) -> String {
    match s {
        Spell::Drain => "Absorbs up to 100 HP (approx); heals actual damage only".into(),
        Spell::Aspir => "Absorbs up to 30 MP from implemented enemy MP pools (approx)".into(),
        _ => format!(
            "{}s base | resistance/strength approximate",
            duration(s) / 60
        ),
    }
}
pub fn validate_character(
    m: crate::real_magic::State,
    t: crate::tactical::Tactical,
    b: crate::inventory::Bag,
    s: crate::storage::Storage,
) -> Result<(), String> {
    if m.control_enabled() && !t.abilities.enabled() {
        return Err("Control magic requires job ability rules".into());
    }
    if !m.control_enabled()
        && b.stacks.iter().chain(s.slots()).any(|v| {
            v.item
                .is_some_and(|i| i.real_scroll().is_some_and(|s| s.spell().control()))
        })
    {
        return Err("Control scrolls require explicit control adoption".into());
    }
    Ok(())
}
pub fn validate_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    if !shops.iter().any(|s| {
        s.offers()
            .iter()
            .any(|o| o.item.real_scroll().is_some_and(|s| s.spell().control()))
    }) {
        return Ok(false);
    }
    for e in catalog() {
        if matches!(
            e.definition.spell,
            Spell::DiaIII | Spell::SlowII | Spell::ParalyzeII
        ) {
            continue;
        }
        if !shops.iter().any(|s| {
            s.offer(e.definition.scroll.item())
                .is_some_and(|o| o.buy > 0)
        }) {
            return Err(format!(
                "Missing control scroll source: {}",
                e.definition.label
            ));
        }
    }
    Ok(true)
}
pub fn validate_supplier(shop: &crate::area_shop::Definition) -> Result<(), String> {
    let legacy_pre_cura = shop
        .offer(crate::spellbook::Scroll::Repose.item())
        .is_some()
        && shop.offer(crate::spellbook::Scroll::Cura.item()).is_none();
    let legacy_pre_raise2 = shop
        .offer(crate::spellbook::Scroll::Repose.item())
        .is_some()
        && shop
            .offer(crate::spellbook::Scroll::RaiseII.item())
            .is_none();
    let legacy_pre_haste = shop.offer(crate::spellbook::Scroll::Haste.item()).is_none();
    let legacy_pre_aquaveil = shop
        .offer(crate::spellbook::Scroll::Aquaveil.item())
        .is_none();
    let legacy_pre_stun = shop.offer(crate::spellbook::Scroll::Stun.item()).is_none();
    let legacy_pre_flash = shop.offer(crate::spellbook::Scroll::Flash.item()).is_none();
    // v38 was the verified pre-Enspell Mhaura sidecar. Its offers remain
    // readable; v39 must carry every Enspell scroll at its authored price.
    let legacy_pre_enspell = shop
        .encode()
        .get(8..12)
        .is_some_and(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()) < 39);
    let legacy_pre_enspell_ii = shop
        .encode()
        .get(8..12)
        .is_some_and(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()) < 40);
    let has_erase = shop.offer(crate::spellbook::Scroll::Erase.item()).is_some();
    let maximum_offers = if has_erase {
        67
    } else if legacy_pre_enspell_ii {
        60
    } else {
        66
    };
    let banish_spells = if shop
        .offer(
            crate::additional_magic::definition(Spell::Banishga)
                .scroll
                .item(),
        )
        .is_some()
    {
        crate::additional_magic::BANISH_SPELLS.as_slice()
    } else {
        &crate::additional_magic::BANISH_SPELLS[..3]
    };
    if shop.actor() != crate::support_magic::SUPPLIER
        || !(38..=maximum_offers).contains(&shop.offers().len())
        || catalog()
            .iter()
            .chain(crate::support_magic::catalog())
            .chain(crate::party_magic::catalog())
            .filter(|e| {
                !matches!(
                    e.definition.spell,
                    Spell::DiaIII | Spell::SlowII | Spell::ParalyzeII
                ) && !(legacy_pre_cura && e.definition.spell == Spell::Cura)
                    && !(legacy_pre_raise2 && e.definition.spell == Spell::RaiseII)
                    && !(legacy_pre_haste && e.definition.spell == Spell::Haste)
                    && !(legacy_pre_aquaveil && e.definition.spell == Spell::Aquaveil)
                    && !(legacy_pre_stun && e.definition.spell == Spell::Stun)
                    && !(legacy_pre_flash && e.definition.spell == Spell::Flash)
                    && !(legacy_pre_enspell
                        && e.definition.effect == crate::spellbook::Effect::Enspell)
                    && !(legacy_pre_enspell_ii
                        && crate::spellbook::Spell::ENSPELL_NEW[6..].contains(&e.definition.spell))
            })
            .any(|e| {
                shop.offer(e.definition.scroll.item())
                    != Some(crate::area_shop::Offer {
                        item: e.definition.scroll.item(),
                        buy: e.buy,
                        sell: 0,
                    })
            })
        || shop
            .offer(crate::spellbook::Scroll::Banish.item())
            .is_some()
            && banish_spells.iter().any(|s| {
                shop.offer(crate::additional_magic::definition(*s).scroll.item())
                    != Some(crate::additional_magic::banish_offer(*s))
            })
        || shop.offer(crate::spellbook::Scroll::Holy.item()).is_some()
            && (banish_spells.iter().any(|s| {
                shop.offer(crate::additional_magic::definition(*s).scroll.item())
                    != Some(crate::additional_magic::banish_offer(*s))
            }) || shop.offer(
                crate::additional_magic::definition(Spell::Holy)
                    .scroll
                    .item(),
            ) != Some(crate::additional_magic::holy_offer()))
        || shop.offer(crate::spellbook::Scroll::Esuna.item()).is_some()
            && shop.offer(crate::spellbook::Scroll::Esuna.item())
                != Some(crate::additional_magic::esuna_offer())
        || shop
            .offer(crate::spellbook::Scroll::Sacrifice.item())
            .is_some()
            && shop.offer(crate::spellbook::Scroll::Sacrifice.item())
                != Some(crate::additional_magic::sacrifice_offer())
    {
        return Err(
            "Combined Mhaura stock requires an exact38- through54-offer authored spell set".into(),
        );
    }
    Ok(())
}

pub fn validate_poison(field: Field, poison: crate::poison::Poison) -> Result<(), String> {
    if poison
        .effect()
        .is_some_and(|e| field.buff_for(e.target.npc_id(), Spell::Poison).remaining > 0)
    {
        return Err("Wasp Sting and poison magic cannot stack".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn career() -> crate::jobs::Career {
        crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::BlackMage,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap()
    }
    #[test]
    fn status_families_stacking_wake_bind_and_independent_global_pulses() {
        validate_definition().unwrap();
        assert_eq!(catalog().len(), 27);
        let mut f = Field::default();
        let id = 0x01064007;
        assert!(f.apply(id, Spell::Repose, 1));
        assert!(f.asleep(id));
        assert_eq!(f.buff_for(id, Spell::Repose).remaining, 5400);
        f.hurt(id, true, false);
        assert!(!f.asleep(id));
        assert!(f.apply(id, Spell::Sleep, 1));
        assert!(f.asleep(id));
        assert_eq!(f.movement(id), 0);
        assert!(f.apply(id, Spell::SleepII, 2));
        assert!(!f.apply(id, Spell::Sleep, 1));
        assert_eq!(f.buffs(id)[2].remaining, 2700);
        assert!(f.apply(id, Spell::Bind, 1));
        f.hurt(id, true, false);
        assert!(!f.asleep(id));
        assert!(f.bound(id));
        f.hurt(id, false, true);
        assert!(f.bound(id));
        f.hurt(id, true, true);
        assert!(!f.bound(id));
        assert!(f.apply(id, Spell::Gravity, 1));
        assert_eq!(f.movement(id), 50);
        assert_eq!(f.evasion(id, 100), 90);
        assert!(f.apply(id, Spell::Blind, 1));
        assert_eq!(f.accuracy(id, 100), 90);
        assert!(f.apply(id, Spell::Slow, 1));
        assert!(f.slow_pause(id, 6));
        assert!(!f.slow_pause(id, 7));
        assert!(f.apply(id, Spell::Dia, 1));
        assert_eq!(f.incoming(id, 100), 110);
        assert!(f.apply(id, Spell::Bio, 1));
        assert_eq!(f.incoming(id, 100), 100);
        assert_eq!(f.outgoing(id, 100), 95);
        assert!(f.apply(id, Spell::DiaII, 1));
        assert!(!f.apply(id, Spell::Bio, 1));
        assert!(f.apply(id, Spell::BioII, 1));
        assert_eq!(f.outgoing(id, 100), 90);
        let mut dia3 = Field::default();
        let dia_id = id + 1;
        assert!(dia3.apply(dia_id, Spell::DiaII, 1));
        assert!(dia3.apply(dia_id, Spell::DiaIII, 1));
        assert_eq!(dia3.incoming(dia_id, 100), 115);
        assert!(!dia3.apply(dia_id, Spell::DiaII, 1));
        assert!(f.apply(id, Spell::PoisonII, 1));
        assert_eq!(f.pulses(179), vec![]);
        assert_eq!(
            f.pulses(180),
            vec![(id, Spell::BioII, 3), (id, Spell::PoisonII, 5)]
        );
        let round = Round::for_career(crate::practice::Opponent::Area(id), 100, career()).unwrap();
        f.validate(true, &[Some(round)]).unwrap();
        assert!(f.validate(false, &[Some(round)]).is_err());
        f.reconcile(&[]);
        assert!(f.is_empty());
    }

    #[test]
    fn slow_ii_overwrites_slow_and_uses_the_stronger_saved_attack_pause() {
        let id = 0x01064007;
        let mut field = Field::default();
        assert!(field.apply(id, Spell::Slow, 1));
        assert!(field.apply(id, Spell::SlowII, 1));
        assert_eq!(field.buff_for(id, Spell::SlowII).spell, Some(Spell::SlowII));
        assert!(!field.apply(id, Spell::Slow, 1));
        assert!(field.slow_pause(id, 3));
        assert!(!field.slow_pause(id, 4));
        assert!(field.slow_pause(id, 6));
        assert_eq!(entry(Spell::SlowII).definition.mp, 45);
        assert_eq!(entry(Spell::SlowII).definition.casting_ticks, 180);
        assert_eq!(entry(Spell::SlowII).definition.recast_ticks, 1200);
        assert_eq!(duration(Spell::SlowII), 10_800);
    }

    #[test]
    fn paralyze_ii_overwrites_paralyze_and_uses_its_earned_stronger_rate() {
        let id = 0x01064007;
        let mut field = Field::default();
        assert!(field.apply(id, Spell::Paralyze, 1));
        assert!(field.apply(id, Spell::ParalyzeII, 1));
        assert_eq!(
            field.buff_for(id, Spell::ParalyzeII).spell,
            Some(Spell::ParalyzeII)
        );
        assert!(!field.apply(id, Spell::Paralyze, 1));
        assert_eq!(field.paralyze_chance_percent(id), 30);
        let mut base = Field::default();
        assert!(base.apply(id, Spell::Paralyze, 1));
        assert_eq!(base.paralyze_chance_percent(id), 20);
        base.reconcile(&[]);
        assert_eq!(base.paralyze_chance_percent(id), 0);
        assert_eq!(duration(Spell::ParalyzeII), 7_200);
        assert_eq!(entry(Spell::ParalyzeII).definition.mp, 36);
        assert_eq!(entry(Spell::ParalyzeII).definition.casting_ticks, 180);
        assert_eq!(entry(Spell::ParalyzeII).definition.recast_ticks, 1_200);
    }

    #[test]
    fn poisonga_uses_paid_area_cast_metadata_and_saved_poison_control_slot() {
        validate_definition().unwrap();
        let spell = Spell::Poisonga;
        let definition = definition(spell);
        assert_eq!(definition.scroll, crate::spellbook::Scroll::Poisonga);
        assert_eq!(definition.mp, 44);
        assert_eq!(definition.casting_ticks, 120);
        assert_eq!(definition.recast_ticks, 600);
        assert_eq!(definition.initial_job_levels[3], 24);
        assert_eq!(
            definition.timing_source,
            crate::spellbook::TimingSource::WindowerResource
        );
        assert!(spell.control());
        assert!(spell.enfeebling_control());
        assert!(area_spell(spell));
        assert_eq!(kind(spell), kind(Spell::Poison));
        assert_eq!(duration(spell), duration(Spell::Poison));

        let id = 0x01064007;
        let mut field = Field::default();
        assert!(field.apply(id, spell, 1));
        assert_eq!(field.buff_for(id, Spell::Poison), field.buff_for(id, spell));
        assert_eq!(field.pulses(180), vec![(id, spell, 1)]);
        assert!(field.apply(id, Spell::PoisonII, 1));
        assert!(!field.apply(id, spell, 1));
        let saved = field.encode(true).unwrap();
        assert_eq!(Field::decode(&saved, true).unwrap(), field);
        assert_ne!(identity(), previous_poisonga_identity());
    }
    #[test]
    fn prior_control_field_identity_remains_decodable_after_appending_dispel() {
        let current = Field::default().encode(true).unwrap();
        let mut prior = current;
        prior[..4].copy_from_slice(b"CTL1");
        prior[4..8].copy_from_slice(&1u32.to_le_bytes());
        prior[8..16].copy_from_slice(&legacy_identity().to_le_bytes());
        assert_eq!(Field::decode(&prior, true).unwrap(), Field::default());
    }
    #[test]
    fn control_field_migrates_v2_identity_and_keeps_repose_as_light_sleep() {
        let mut field = Field::default();
        assert!(field.apply(0x01064007, Spell::Repose, 1));
        let mut bytes = field.encode(true).unwrap();
        // Recreate the old 16-byte CTL1 row envelope around the same entry.
        bytes[..4].copy_from_slice(b"CTL1");
        bytes[4..8].copy_from_slice(&1u32.to_le_bytes());
        bytes[8..16].copy_from_slice(&previous_identity().to_le_bytes());
        let migrated = Field::decode(&bytes, true).unwrap();
        assert!(migrated.asleep(0x01064007));
        assert_eq!(migrated.buff_for(0x01064007, Spell::Repose).remaining, 5400);
        let upgraded = migrated.encode(true).unwrap();
        assert_eq!(&upgraded[..4], b"CTL3");
        assert_eq!(&upgraded[8..16], &field_enspell_ii_identity().to_le_bytes());
        assert_eq!(
            Spell::Repose.definition().timing_source,
            crate::spellbook::TimingSource::WindowerResource
        );
    }

    #[test]
    fn stun_is_a_single_target_two_second_control_effect_and_roundtrips_compactly() {
        let definition = definition(Spell::Stun);
        assert_eq!(definition.scroll, crate::spellbook::Scroll::Stun);
        assert_eq!(definition.mp, 25);
        assert_eq!(definition.casting_ticks, 30);
        assert_eq!(definition.recast_ticks, 2700);
        assert_eq!(definition.initial_job_levels[3], 45);
        assert_eq!(
            definition.timing_source,
            crate::spellbook::TimingSource::WindowerResource
        );
        assert_eq!(duration(Spell::Stun), 120);

        let mut field = Field::default();
        let target = 0x01064007;
        assert!(field.apply(target, Spell::Stun, 1));
        assert!(field.stunned(target));
        assert!(!field.asleep(target));
        assert_eq!(field.movement(target), 0);
        let encoded = field.encode(true).unwrap();
        assert_eq!(&encoded[..4], b"CTL3");
        assert_eq!(Field::decode(&encoded, true).unwrap(), field);
        field.advance_tick();
        assert_eq!(field.buff_for(target, Spell::Stun).remaining, 119);
        for _ in 1..120 {
            field.advance_tick();
        }
        assert!(!field.stunned(target));
        assert_eq!(field.movement(target), 100);
    }

    #[test]
    fn puppetmaster_auxiliary_explicit_control_duration_is_bounded_and_keeps_family_rules() {
        let id = 0x01064007;
        let mut field = Field::default();
        for (target, spell, ticks) in [
            (0, Spell::Bind, 900),
            (id, Spell::Cure, 60),
            (id, Spell::Bind, 0),
            (id, Spell::Bind, 3601),
            (id, Spell::Stun, 121),
            (id, Spell::PoisonII, 5401),
        ] {
            let before = field;
            assert!(!field.apply_duration(target, spell, ticks));
            assert_eq!(field, before);
        }
        assert!(field.apply_duration(id, Spell::Bind, 900));
        assert!(field.apply_duration(id, Spell::Stun, 120));
        assert!(field.apply_duration(id, Spell::PoisonII, 1800));
        assert!(field.bound(id));
        assert!(field.stunned(id));
        assert!(!field.asleep(id));
        assert_eq!(field.buff_for(id, Spell::PoisonII).remaining, 1800);
        let before = field;
        assert!(!field.apply_duration(id, Spell::Poison, 5400));
        assert_eq!(field, before);
        assert_eq!(
            Field::decode(&field.encode(true).unwrap(), true).unwrap(),
            field
        );
        field.hurt(id, false, true);
        assert!(field.bound(id));
        field.hurt(id, true, true);
        assert!(!field.bound(id));
        assert!(field.stunned(id));
    }

    #[test]
    fn flash_is_paid_whm_enfeebling_magic_and_overwrites_blind_with_stronger_saved_accuracy_down() {
        validate_definition().unwrap();
        let definition = definition(Spell::Flash);
        assert_eq!(definition.scroll, crate::spellbook::Scroll::Flash);
        assert_eq!(definition.mp, 25);
        assert_eq!(definition.casting_ticks, 30);
        assert_eq!(definition.recast_ticks, 2700);
        assert_eq!(definition.initial_job_levels[2], 45);
        assert_eq!(
            definition.timing_source,
            crate::spellbook::TimingSource::WindowerResource
        );
        assert!(Spell::Flash.control());
        assert!(Spell::Flash.enfeebling_control());
        assert_eq!(duration(Spell::Flash), 720);
        assert_eq!(kind(Spell::Flash), kind(Spell::Blind));

        let target = 0x01064007;
        let mut field = Field::default();
        assert!(field.apply(target, Spell::Blind, 1));
        assert_eq!(field.accuracy(target, 100), 90);
        assert!(field.apply(target, Spell::Flash, 1));
        assert_eq!(field.buff_for(target, Spell::Flash).remaining, 720);
        assert_eq!(field.accuracy(target, 100), 80);
        assert!(!field.apply(target, Spell::Blind, 1));
        let bytes = field.encode(true).unwrap();
        assert_eq!(&bytes[..4], b"CTL3");
        assert_eq!(Field::decode(&bytes, true).unwrap(), field);
        assert_ne!(identity(), stun_identity());
    }

    #[test]
    fn compact_control_field_fits_all_ten_effect_kinds_on_eight_enemies() {
        let kinds = [
            Spell::Dia,
            Spell::Poison,
            Spell::Sleep,
            Spell::Bind,
            Spell::Gravity,
            Spell::Slow,
            Spell::Paralyze,
            Spell::Silence,
            Spell::Blind,
            Spell::Stun,
        ];
        let mut field = Field::default();
        for enemy in 1..=MAX_ENEMIES as u32 {
            for spell in kinds {
                assert!(field.apply(0x0106_4000 + enemy, spell, 1));
            }
        }
        let encoded = field.encode(true).unwrap();
        assert_eq!(u16::from_le_bytes(encoded[16..18].try_into().unwrap()), 80);
        assert_eq!(Field::decode(&encoded, true).unwrap(), field);
    }
    #[test]
    fn enspell_ii_resistance_reduction_is_element_specific_saved_and_expires() {
        use crate::skillchains::Element;

        let target = 0x0106_4007u32;
        let mut field = Field::default();
        assert!(field.apply(target, Spell::EnfireII, 1));
        assert_eq!(duration(Spell::EnfireII), ENSPELL_II_RESISTANCE_DURATION);
        assert_eq!(field.elemental_resistance_bonus(target, Spell::Fire), 0);
        assert_eq!(
            field.elemental_resistance_bonus(target, Spell::WaterIII),
            ENSPELL_II_RESISTANCE_BONUS
        );
        assert_eq!(field.elemental_resistance_bonus(target, Spell::Fire), 0);
        assert_eq!(
            kind(Spell::EnfireII),
            Some(10),
            "Enspell II weaknesses occupy their own saved field slot"
        );
        let saved = field.encode(true).unwrap();
        assert_eq!(&saved[..4], b"CTL3");
        assert_eq!(Field::decode(&saved, true).unwrap(), field);
        assert_eq!(Field::decode(&saved, false).unwrap(), field);
        for spell in [
            Spell::EnfireII,
            Spell::EnblizzardII,
            Spell::EnaeroII,
            Spell::EnstoneII,
            Spell::EnthunderII,
            Spell::EnwaterII,
        ] {
            assert!(field.apply(target, spell, 1));
        }
        assert_eq!(
            field.elemental_resistance_bonus(target, Spell::Water),
            ENSPELL_II_RESISTANCE_BONUS,
            "Enfire II lowers water resistance (the official example)"
        );
        assert_eq!(
            field.elemental_resistance_bonus(target, Spell::Fire),
            ENSPELL_II_RESISTANCE_BONUS
        );
        assert_eq!(
            field.elemental_resistance_bonus(target, Spell::Blizzard),
            ENSPELL_II_RESISTANCE_BONUS
        );
        assert_eq!(
            Element::of_effect(crate::campaign_magic::definition(Spell::WaterIII).effect),
            Some(Element::Water)
        );
        let mut restored = Field::decode(&field.encode(true).unwrap(), true).unwrap();
        assert_eq!(restored, field);
        for _ in 0..ENSPELL_II_RESISTANCE_DURATION {
            restored.advance_tick();
        }
        assert_eq!(restored.elemental_resistance_bonus(target, Spell::Water), 0);
    }
    #[test]
    fn compact_enspell_field_fits_all_six_weaknesses_and_ten_statuses_on_eight_enemies() {
        let statuses = [
            Spell::Dia,
            Spell::Poison,
            Spell::Sleep,
            Spell::Bind,
            Spell::Gravity,
            Spell::Slow,
            Spell::Paralyze,
            Spell::Silence,
            Spell::Blind,
            Spell::Stun,
            Spell::EnfireII,
            Spell::EnblizzardII,
            Spell::EnaeroII,
            Spell::EnstoneII,
            Spell::EnthunderII,
            Spell::EnwaterII,
        ];
        let mut field = Field::default();
        for enemy in 1..=MAX_ENEMIES as u32 {
            for spell in statuses {
                assert!(field.apply(0x0106_4000 + enemy, spell, 1));
            }
        }
        let encoded = field.encode(true).unwrap();
        assert_eq!(u16::from_le_bytes(encoded[16..18].try_into().unwrap()), 128);
        assert_eq!(Field::decode(&encoded, true).unwrap(), field);
    }
    #[test]
    fn ctl2_field_layout_remains_readable_and_migrates_to_ctl3() {
        let target = 0x0106_4007u32;
        let mut bytes = [0; FIELD_SIZE];
        bytes[..4].copy_from_slice(b"CTL2");
        bytes[4..8].copy_from_slice(&2u32.to_le_bytes());
        bytes[8..16].copy_from_slice(&field_stun_identity().to_le_bytes());
        bytes[16..18].copy_from_slice(&1u16.to_le_bytes());
        bytes[32..36].copy_from_slice(&target.to_le_bytes());
        bytes[36..38].copy_from_slice(&(Spell::Stun as u16).to_le_bytes());
        bytes[38..40].copy_from_slice(&duration(Spell::Stun).to_le_bytes());
        let prior = Field::decode(&bytes, true).unwrap();
        assert!(prior.stunned(target));
        let migrated = prior.encode(true).unwrap();
        assert_eq!(&migrated[..4], b"CTL3");
        assert_eq!(Field::decode(&migrated, true).unwrap(), prior);

        bytes[36..38].copy_from_slice(&(Spell::EnfireII as u16).to_le_bytes());
        bytes[38..40].copy_from_slice(&duration(Spell::EnfireII).to_le_bytes());
        assert!(Field::decode(&bytes, true).is_err());
    }
    #[test]
    fn shared_resistance_tiers_cover_full_half_quarter_and_total_resist() {
        let tiers = (0..100).fold([0u8; 4], |mut counts, roll| {
            let index = match resist_divisor(roll, 80) {
                1 => 0,
                2 => 1,
                4 => 2,
                0 => 3,
                _ => unreachable!(),
            };
            counts[index] += 1;
            counts
        });
        assert_eq!(tiers, [80, 10, 5, 5]);
        assert_eq!(resist_threshold(75, 75), 95);
        assert_eq!(resist_threshold(1, 75), 5);
        assert_eq!(player_resist_threshold(Spell::Sleep, 40, 16), 56);
        assert_eq!(player_resist_threshold(Spell::Sleep, 90, 16), 95);
        assert_eq!(player_resist_threshold(Spell::Drain, 40, 16), 40);
    }
    #[test]
    fn keyed_field_and_finite_mp_are_saved_and_do_not_refill_when_reconciled() {
        let mut f = Field::default();
        let r =
            Round::for_career(crate::practice::Opponent::Area(0x01094009), 100, career()).unwrap();
        f.prepare_pools(&[Some(r)]);
        assert_eq!(f.mp(r.opponent.npc_id()), Some(500));
        assert_eq!(f.drain_mp(r.opponent.npc_id(), 30), 30);
        f.prepare_pools(&[Some(r)]);
        assert_eq!(f.mp(r.opponent.npc_id()), Some(470));
        f.apply(r.opponent.npc_id(), Spell::SleepII, 1);
        for _ in 0..37 {
            f.advance_tick();
        }
        let b = f.encode(true).unwrap();
        let mut restored = Field::decode(&b, true).unwrap();
        assert_eq!(restored, f);
        restored.validate(true, &[Some(r)]).unwrap();
        f.advance_tick();
        restored.advance_tick();
        assert_eq!(restored, f);
        for at in [0, 4, 8, 16, 18, 20, 31, 36, 39, 40, 1189, 1190, 1343] {
            let mut bad = b;
            bad[at] ^= 128;
            assert!(Field::decode(&bad, true).is_err(), "{at}");
        }
        let mut alien = b;
        alien[32] ^= 128;
        assert!(Field::decode(&alien, true)
            .unwrap()
            .validate(true, &[Some(r)])
            .is_err());
        assert!(Field::decode(&b, false).is_err());
        assert!(Field::decode(&b[..1343], true).is_err());
        assert!(f.encode(false).is_err());
        f.reconcile(&[]);
        assert_eq!(f.mp(r.opponent.npc_id()), None);
    }
    #[test]
    fn control_book_preserves_pending_support_cast_and_frozen_support_bytes() {
        use crate::{
            campaign::Campaign,
            jobs::{Career, Job},
        };
        let mut c = Career::start_campaign_encounters(Job::RedMage, Campaign::SanDoria).unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        let mut m = crate::real_magic::State::default();
        m.adopt(c).unwrap();
        m.adopt_party(c).unwrap();
        m.adopt_support(c).unwrap();
        let mut bag = crate::inventory::Bag::default();
        bag.expand(c, Default::default()).unwrap();
        let scroll = crate::spellbook::Scroll::Refresh;
        bag.add(scroll.item(), 1);
        m.learn_scroll(&mut c, &mut bag, scroll, Default::default())
            .unwrap();
        let mut mp = crate::resources::caps(c).mp;
        m.begin_friendly(Spell::Refresh, None, c, &mut mp).unwrap();
        for _ in 0..37 {
            m.advance_tick().unwrap();
        }
        let before = m;
        let old = m.encode_support().unwrap();
        assert!(!m.adopt_control(c, false).unwrap_or(false));
        m.adopt_control(c, true).unwrap();
        assert_eq!(m.cast(), before.cast());
        assert_eq!(
            m.encode_support().unwrap(),
            [0; crate::support_magic::BOOK_SIZE]
        );
        let b = m.encode_control().unwrap();
        assert_eq!(
            crate::real_magic::State::decode_control(Default::default(), &b).unwrap(),
            m
        );
        assert_eq!(
            crate::real_magic::State::decode_support(Default::default(), &old).unwrap(),
            before
        );
        for at in [0, 4, 8, 16, 19, 27, 32, 64, 66, 70, 575] {
            let mut bad = b;
            bad[at] ^= 128;
            assert!(
                crate::real_magic::State::decode_control(Default::default(), &bad).is_err(),
                "{at}"
            );
        }
        assert!(!before.can_learn(c, Spell::Sleep));
        assert!(m.can_learn(c, Spell::Sleep));
        assert!(!m.can_learn(c, Spell::Sleepga));
    }
}
