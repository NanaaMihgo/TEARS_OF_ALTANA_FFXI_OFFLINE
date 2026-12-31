//! Shared friendly support effects. Costs/timing are owned observations; prices,
//! no-stat strengths, downlevel behavior and threat remain explicit offline policy.
use crate::{
    campaign_magic::Entry,
    spellbook::{Definition, Effect, Spell},
};
pub const SOURCE: &str = include_str!("../content/campaign/support-magic.txt");
pub const HASTE_SOURCE: &str = include_str!("../content/campaign/haste-magic.txt");
pub const BLINK_SOURCE: &str = include_str!("../content/campaign/blink-magic.txt");
pub const AQUAVEIL_SOURCE: &str = include_str!("../content/campaign/aquaveil-magic.txt");
pub const ENSPELL_SOURCE: &str = include_str!("../content/campaign/enspell-magic.txt");
pub const ENSPELL_II_SOURCE: &str = include_str!("../content/campaign/enspell-ii-magic.txt");
pub const ENSPELL_II_MAX_ACTIVATIONS: u8 = 5;
pub const ENSPELL_II_BASE_DAMAGE: u16 = 8;
pub const ENSPELL_II_DAMAGE_PER_ACTIVATION: u16 = 2;
pub const BOOK_SIZE: usize = 576;
pub const EFFECT_SIZE: usize = 512;
pub const MHAURA: u64 = 0x4b6046c4af630ef5;
pub const SUPPLIER: u32 = 0x010f900c; // Existing Celestina; offline supply service.
pub fn catalog() -> &'static [Entry] {
    static C: std::sync::OnceLock<Vec<Entry>> = std::sync::OnceLock::new();
    C.get_or_init(|| {
        let mut entries = crate::campaign_magic::parse_source(SOURCE, &Spell::SUPPORT_NEW[..12])
            .expect("immutable support catalog");
        entries.extend(
            crate::campaign_magic::parse_source(HASTE_SOURCE, &[Spell::Haste])
                .expect("immutable Haste catalog"),
        );
        entries.extend(
            crate::campaign_magic::parse_source(BLINK_SOURCE, &[Spell::Blink])
                .expect("immutable Blink catalog"),
        );
        entries.extend(
            crate::campaign_magic::parse_source(AQUAVEIL_SOURCE, &[Spell::Aquaveil])
                .expect("immutable Aquaveil catalog"),
        );
        entries.extend(
            crate::campaign_magic::parse_source(ENSPELL_SOURCE, &Spell::ENSPELL_NEW[..6])
                .expect("immutable Enspell I catalog"),
        );
        entries.extend(
            crate::campaign_magic::parse_source(ENSPELL_II_SOURCE, &Spell::ENSPELL_NEW[6..])
                .expect("immutable Enspell II catalog"),
        );
        entries
    })
}
pub fn definition(s: Spell) -> &'static Definition {
    if crate::complete_magic::contains(s) {
        return &crate::complete_magic::entry(s).definition;
    }
    if s.support() {
        &catalog()
            .iter()
            .find(|e| e.definition.spell == s)
            .expect("support spell")
            .definition
    } else {
        crate::party_magic::definition(s)
    }
}
pub fn entry(s: Spell) -> &'static Entry {
    if crate::complete_magic::contains(s) {
        return crate::complete_magic::entry(s);
    }
    catalog()
        .iter()
        .find(|e| e.definition.spell == s)
        .expect("support spell")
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
pub fn identity() -> u64 {
    crate::area::fingerprint(&[b"own-support-magic-v2:keyed44:paid-start:range20:haste-player-party-melee-cadence:duration180s:protect-shell1800s:regen-refresh:death-dismiss-jobchange-clear:travel-retain:no-resource-grants".as_slice(),SOURCE.as_bytes(),HASTE_SOURCE.as_bytes(),&crate::party_magic::identity().to_le_bytes()].concat())
}
pub(crate) fn enspell_book_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"own-support-spellbook-v4:enspell-ii-learning-and-eligibility".as_slice(),
            &identity().to_le_bytes(),
            ENSPELL_SOURCE.as_bytes(),
            ENSPELL_II_SOURCE.as_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn blink_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"own-support-magic-v3:keyed45:blink-two-melee-images-eff3:duration300s:retain-eff2-identity"
                .as_slice(),
            &identity().to_le_bytes(),
            BLINK_SOURCE.as_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn aquaveil_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"own-support-magic-v4:keyed46:aquaveil-pre2010-interruption-reduction:retain-eff3-identity"
                .as_slice(),
            &blink_identity().to_le_bytes(),
            AQUAVEIL_SOURCE.as_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn enspell_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"own-support-magic-v7:keyed47:enspell-ii-activation-stacks-first-strike:retain-eff6-identity"
                .as_slice(),
            &previous_resistance_identity().to_le_bytes(),
            &ENSPELL_II_MAX_ACTIVATIONS.to_le_bytes(),
            &ENSPELL_II_BASE_DAMAGE.to_le_bytes(),
            &ENSPELL_II_DAMAGE_PER_ACTIVATION.to_le_bytes(),
            ENSPELL_SOURCE.as_bytes(),
            ENSPELL_II_SOURCE.as_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn previous_resistance_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"own-support-magic-v6:keyed47:enspell-elemental-melee-resistance-tier-v1:retain-eff5-identity"
                .as_slice(),
            &previous_enspell_identity().to_le_bytes(),
            ENSPELL_SOURCE.as_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn previous_enspell_identity() -> u64 {
    crate::area::fingerprint(
        &[
            b"own-support-magic-v5:keyed47:enspell-elemental-melee-bonus:retain-eff4-identity"
                .as_slice(),
            &aquaveil_identity().to_le_bytes(),
            ENSPELL_SOURCE.as_bytes(),
        ]
        .concat(),
    )
}
pub(crate) fn legacy_identity() -> u64 {
    crate::area::fingerprint(&[b"own-support-magic-v1:keyed43:paid-start:range20:stronger-overwrites:same-refreshes:weaker-reject:global180tick:protect-shell1800s:regen75-60-60s:refresh150s:death-dismiss-jobchange-clear:travel-retain:no-wake:no-hot-hate:no-composure-or-downlevel:mp-regen-during-paid-cast:spell-only-shell:physical-melee-protect:no-resource-grants".as_slice(),SOURCE.as_bytes(),&crate::party_magic::legacy_identity().to_le_bytes()].concat())
}
pub(crate) fn previous_identity() -> u64 {
    crate::area::fingerprint(&[b"own-support-magic-v1:keyed43:paid-start:range20:stronger-overwrites:same-refreshes:weaker-reject:global180tick:protect-shell1800s:regen75-60-60s:refresh150s:death-dismiss-jobchange-clear:travel-retain:no-wake:no-hot-hate:no-composure-or-downlevel:mp-regen-during-paid-cast:spell-only-shell:physical-melee-protect:no-resource-grants".as_slice(),SOURCE.as_bytes(),&crate::party_magic::previous_identity().to_le_bytes()].concat())
}
pub(crate) fn older_identity() -> u64 {
    crate::area::fingerprint(&[b"own-support-magic-v1:keyed43:paid-start:range20:stronger-overwrites:same-refreshes:weaker-reject:global180tick:protect-shell1800s:regen75-60-60s:refresh150s:death-dismiss-jobchange-clear:travel-retain:no-wake:no-hot-hate:no-composure-or-downlevel:mp-regen-during-paid-cast:spell-only-shell:physical-melee-protect:no-resource-grants".as_slice(),SOURCE.as_bytes(),&crate::party_magic::older_identity().to_le_bytes()].concat())
}
pub fn duration(s: Spell) -> u32 {
    match s {
        Spell::Haste => 10_800,
        Spell::Blink => 18_000,
        Spell::Aquaveil => 36_000,
        Spell::Enfire
        | Spell::Enblizzard
        | Spell::Enaero
        | Spell::Enstone
        | Spell::Enthunder
        | Spell::Enwater => 10_800,
        Spell::EnfireII
        | Spell::EnblizzardII
        | Spell::EnaeroII
        | Spell::EnstoneII
        | Spell::EnthunderII
        | Spell::EnwaterII => 10_800,
        Spell::Regen => 4500,
        Spell::RegenII | Spell::RegenIII => 3600,
        Spell::Refresh => 9000,
        _ if s.support() => 108000,
        _ => 0,
    }
}
fn kind(s: Spell) -> usize {
    match definition(s).effect {
        Effect::Defense => 0,
        Effect::MagicDefense => 1,
        Effect::Regeneration => 2,
        Effect::Refresh => 3,
        Effect::AttackSpeed => 4,
        Effect::Blink => 5,
        Effect::Aquaveil => 6,
        Effect::Enspell => 7,
        _ => panic!("not a support effect"),
    }
}
pub(crate) fn is_enspell(s: Spell) -> bool {
    matches!(
        s,
        Spell::Enfire
            | Spell::Enblizzard
            | Spell::Enaero
            | Spell::Enstone
            | Spell::Enthunder
            | Spell::Enwater
            | Spell::EnfireII
            | Spell::EnblizzardII
            | Spell::EnaeroII
            | Spell::EnstoneII
            | Spell::EnthunderII
            | Spell::EnwaterII
    )
}
pub(crate) fn is_enspell_ii(s: Spell) -> bool {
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buff {
    pub spell: Option<Spell>,
    pub remaining: u32,
    pub shadows: u8,
    pub enspell_activations: u8,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Effects {
    buffs: [[Buff; 8]; 7],
    /// re801: the expansion spells' timers per party actor (Shell V, Regen IV,
    /// Crusade, Baramnesia/Baramnesra; `expansion_magic::overlay`). Saved in
    /// the expansion spell record, never in the support book, so the frozen
    /// support layout and its identities do not move.
    overlay: [[u32; crate::expansion_magic::OVERLAY]; 7],
}
impl Effects {
    pub fn at(self, target: u8) -> [Buff; 8] {
        self.buffs[usize::from(target)]
    }
    pub fn buff_for(self, target: u8, s: Spell) -> Buff {
        self.at(target)[kind(s)]
    }
    pub fn power(self, target: u8, slot: usize) -> u16 {
        let base = self.buffs[usize::from(target)][slot]
            .spell
            .map_or(0, |s| entry(s).potency);
        // The strongest of one effect counts: Shell V, Regen IV/V, Protect V
        // and Refresh II beside the support book's Shell / Regen / Protect /
        // Refresh.
        let overlay = self.overlay[usize::from(target)];
        let tier = |slot: usize, spell: Spell| {
            if overlay[slot] > 0 {
                crate::expansion_magic::entry(spell).potency
            } else {
                0
            }
        };
        match slot {
            0 => base.max(tier(4, Spell::ProtectV)),
            1 if overlay[0] > 0 => base.max(crate::expansion_magic::SHELL_V_POWER),
            2 => base
                .max(if overlay[1] > 0 {
                    crate::expansion_magic::REGEN_IV_POWER
                } else {
                    0
                })
                .max(tier(5, Spell::RegenV)),
            3 => base.max(tier(6, Spell::RefreshII)),
            _ => base,
        }
    }
    /// The remaining ticks of an expansion spell's effect on a party actor.
    pub fn expansion_remaining(self, target: u8, spell: Spell) -> u32 {
        crate::expansion_magic::overlay(spell)
            .and_then(|slot| self.overlay.get(usize::from(target)).map(|row| row[slot]))
            .unwrap_or(0)
    }
    /// Applies (or refreshes) an expansion spell's effect on a party actor.
    pub fn apply_expansion(&mut self, target: u8, spell: Spell) -> bool {
        let Some(slot) = crate::expansion_magic::overlay(spell) else {
            return false;
        };
        let Some(row) = self.overlay.get_mut(usize::from(target)) else {
            return false;
        };
        row[slot] = crate::expansion_magic::duration(spell);
        true
    }
    pub fn overlay_used(self) -> bool {
        self.overlay.iter().flatten().any(|t| *t != 0)
    }
    pub(crate) fn overlay_rows(self) -> [[u32; crate::expansion_magic::OVERLAY]; 7] {
        self.overlay
    }
    pub(crate) fn set_overlay_rows(&mut self, rows: [[u32; crate::expansion_magic::OVERLAY]; 7]) {
        self.overlay = rows;
    }
    pub fn haste_percent(self, target: u8) -> u16 {
        self.power(target, 4)
    }
    /// Authored Enspell potency before the shared elemental resistance roll.
    pub fn enspell_damage(self, target: u8) -> u16 {
        self.enspell_spell(target).map_or(0, |spell| {
            if is_enspell_ii(spell) {
                let activations = self.buffs[usize::from(target)][7]
                    .enspell_activations
                    .clamp(1, ENSPELL_II_MAX_ACTIVATIONS);
                ENSPELL_II_BASE_DAMAGE.saturating_add(
                    u16::from(activations.saturating_sub(1))
                        .saturating_mul(ENSPELL_II_DAMAGE_PER_ACTIVATION),
                )
            } else {
                entry(spell).potency
            }
        })
    }
    pub fn enspell_spell(self, target: u8) -> Option<Spell> {
        self.buffs
            .get(usize::from(target))
            .and_then(|row| row.get(7))
            .and_then(|buff| buff.spell)
            .filter(|spell| is_enspell(*spell))
    }
    pub fn can_apply(self, target: u8, s: Spell) -> bool {
        target <= 6
            && s.support()
            && (!is_enspell(s) || target == 0)
            && (target == 0 || !matches!(s, Spell::Blink | Spell::Aquaveil))
            && self.power(target, kind(s)) <= entry(s).potency
    }
    pub fn apply(&mut self, target: u8, s: Spell) -> bool {
        if !self.can_apply(target, s) {
            return false;
        }
        let previous = self.buffs[usize::from(target)][kind(s)];
        let enspell_activations = if is_enspell_ii(s) && previous.spell == Some(s) {
            previous
                .enspell_activations
                .saturating_add(1)
                .min(ENSPELL_II_MAX_ACTIVATIONS)
        } else if is_enspell_ii(s) {
            1
        } else {
            0
        };
        self.buffs[usize::from(target)][kind(s)] = Buff {
            spell: Some(s),
            remaining: duration(s),
            shadows: if s == Spell::Blink { 2 } else { 0 },
            enspell_activations,
        };
        true
    }
    /// Consume one Blink shadow after a landed incoming melee attack. Blink is
    /// an authored two-image offline policy; its remaining duration still runs.
    pub fn consume_blink_shadow(&mut self, target: u8) -> Option<u8> {
        let buff = self.buffs.get_mut(usize::from(target))?.get_mut(5)?;
        if buff.spell != Some(Spell::Blink) || buff.shadows == 0 {
            return None;
        }
        buff.shadows -= 1;
        let remaining = buff.shadows;
        if remaining == 0 {
            *buff = Buff::default();
        }
        Some(remaining)
    }
    /// End one effect: Sublimation takes Refresh off.
    pub fn end(&mut self, target: u8, s: Spell) {
        self.buffs[usize::from(target)][kind(s)] = Buff::default();
        if s == Spell::Refresh {
            if let Some(slot) = crate::expansion_magic::overlay(Spell::RefreshII) {
                self.overlay[usize::from(target)][slot] = 0;
            }
        }
    }
    pub fn clear(&mut self, target: u8) {
        self.buffs[usize::from(target)] = [Buff::default(); 8];
        self.overlay[usize::from(target)] = [0; crate::expansion_magic::OVERLAY];
    }
    /// Called only on accepted unpaused host ticks. A pulse at expiry still applies.
    pub fn tick(&mut self, tick: u64) -> [(u16, u16); 7] {
        let mut pulses = [(0, 0); 7];
        for (t, buffs) in self.buffs.iter_mut().enumerate() {
            for (slot, b) in buffs.iter_mut().enumerate() {
                let Some(s) = b.spell else {
                    continue;
                };
                if tick.is_multiple_of(180) {
                    match slot {
                        2 => pulses[t].0 = entry(s).potency,
                        3 => pulses[t].1 = entry(s).potency,
                        _ => {}
                    }
                }
                b.remaining -= 1;
                if b.remaining == 0 {
                    *b = Buff::default();
                }
            }
        }
        for (t, row) in self.overlay.iter_mut().enumerate() {
            if row[1] > 0 && tick.is_multiple_of(180) {
                pulses[t].0 = pulses[t].0.max(crate::expansion_magic::REGEN_IV_POWER);
            }
            if row[5] > 0 && tick.is_multiple_of(180) {
                pulses[t].0 = pulses[t]
                    .0
                    .max(crate::expansion_magic::entry(Spell::RegenV).potency);
            }
            if row[6] > 0 && tick.is_multiple_of(180) {
                pulses[t].1 = pulses[t]
                    .1
                    .max(crate::expansion_magic::entry(Spell::RefreshII).potency);
            }
            for timer in row.iter_mut() {
                *timer = timer.saturating_sub(1);
            }
        }
        pulses
    }
    /// `more` ticks on top of an effect's own duration, given back a tick at a
    /// time (`crate::ability_wait::held`), so a record holds ordinary values.
    /// `more` works it out from the actor and the effect's own duration.
    pub(crate) fn lengthen(&mut self, more: impl Fn(usize, u32) -> u32, now: u64) {
        for (actor, row) in self.buffs.iter_mut().enumerate() {
            for b in row {
                if let Some(s) = b.spell {
                    let own = duration(s);
                    crate::ability_wait::hold(&mut b.remaining, own, more(actor, own), now);
                }
            }
        }
        for spell in crate::expansion_magic::SPELLS {
            let own = crate::expansion_magic::duration(spell);
            let Some(slot) = crate::expansion_magic::overlay(spell).filter(|_| own > 0) else {
                continue;
            };
            for (actor, row) in self.overlay.iter_mut().enumerate() {
                let left = &mut row[slot];
                if *left <= own {
                    crate::ability_wait::hold(left, own, more(actor, own), now);
                }
            }
        }
    }
    /// What is left of `spell` on `target`: its own buff or the overlay's.
    pub(crate) fn left(&self, target: u8, spell: Spell) -> Option<u32> {
        let row = self.buffs.get(usize::from(target))?;
        let own = row.iter().find(|b| b.spell == Some(spell));
        own.map(|b| b.remaining)
            .or_else(|| {
                let slot = crate::expansion_magic::overlay(spell)?;
                Some(self.overlay[usize::from(target)][slot])
            })
            .filter(|n| *n > 0)
    }
    /// Give `spell` on `target` one tick back, never above its full time.
    pub(crate) fn give_back(&mut self, target: u8, spell: Spell) {
        let t = usize::from(target);
        if let Some(b) = self
            .buffs
            .get_mut(t)
            .and_then(|r| r.iter_mut().find(|b| b.spell == Some(spell)))
        {
            b.remaining = (b.remaining + 1).min(duration(spell));
        } else if let Some(slot) = crate::expansion_magic::overlay(spell) {
            if let Some(n) = self.overlay.get_mut(t).map(|r| &mut r[slot]) {
                if *n > 0 {
                    *n = (*n + 1).min(crate::expansion_magic::duration(spell));
                }
            }
        }
    }
    pub fn magical(self, target: u8, amount: u16) -> u16 {
        ((u32::from(amount) * (1024 - u32::from(self.power(target, 1)))) / 1024) as u16
    }
    pub fn validate(self) -> Result<(), String> {
        for (t, row) in self.overlay.into_iter().enumerate() {
            // Crusade is the caster's alone (the record keeps no companion's).
            if t != 0 && row[crate::expansion_magic::SELF_SLOT] != 0 {
                return Err("Crusade belongs to the caster alone".into());
            }
            for (slot, timer) in row.into_iter().enumerate() {
                let bound = crate::expansion_magic::SPELLS
                    .into_iter()
                    .filter(|s| crate::expansion_magic::overlay(*s) == Some(slot))
                    .map(crate::expansion_magic::duration)
                    .max()
                    .unwrap_or(0);
                if timer > bound {
                    return Err("Expansion spell effect exceeds its duration".into());
                }
            }
        }
        for b in self.buffs.into_iter().flatten() {
            match b.spell {
                None if b.remaining == 0 && b.shadows == 0 && b.enspell_activations == 0 => {}
                Some(s)
                    if s.support()
                        && (1..=duration(s)).contains(&b.remaining)
                        && (if s == Spell::Blink {
                            (1..=2).contains(&b.shadows)
                        } else {
                            b.shadows == 0
                        })
                        && (if is_enspell_ii(s) {
                            (1..=ENSPELL_II_MAX_ACTIVATIONS).contains(&b.enspell_activations)
                        } else {
                            b.enspell_activations == 0
                        }) => {}
                _ => return Err("Invalid support effect duration or source".into()),
            }
        }
        Ok(())
    }
    pub fn validate_context(
        self,
        alive: bool,
        party: crate::party::Party,
        actors: crate::party_battle::State,
    ) -> Result<(), String> {
        self.validate()?;
        for t in 0..7u8 {
            let valid = if t == 0 {
                alive
            } else {
                let m = crate::party::Member::decode(t)?;
                party.is_active(m) && actors.used() && actors.actor(m).hp > 0
            };
            if !valid
                && (self.at(t) != [Buff::default(); 8]
                    || self.overlay[usize::from(t)] != [0; crate::expansion_magic::OVERLAY])
            {
                return Err("Support effect belongs to an absent or defeated combatant".into());
            }
            if t != 0
                && self
                    .at(t)
                    .iter()
                    .any(|buff| matches!(buff.spell, Some(Spell::Blink | Spell::Aquaveil)))
            {
                return Err("Player-only support effect belongs to a companion".into());
            }
        }
        Ok(())
    }
    pub fn reconcile(
        &mut self,
        alive: bool,
        party: crate::party::Party,
        actors: crate::party_battle::State,
    ) {
        if !alive {
            self.clear(0);
        }
        for m in crate::party::Member::ALL {
            if !party.is_active(m) || !actors.used() || actors.actor(m).hp == 0 {
                self.clear(m as u8);
            }
        }
    }
    pub fn encode(self, enabled: bool) -> Result<[u8; EFFECT_SIZE], String> {
        self.validate()?;
        let mut b = [0; EFFECT_SIZE];
        if !enabled {
            if self != Self::default() {
                return Err("Effects without support policy".into());
            }
            return Ok(b);
        }
        // EFF1 used 16-byte entries; EFF2 packs ordinary support into eight
        // bytes. EFF3 adds one shadow-charge byte and remains within the same
        // 512-byte enclosing save extent. Ordinary EFF2 bytes stay unchanged.
        let enspell = self
            .buffs
            .iter()
            .flatten()
            .any(|buff| buff.spell.is_some_and(is_enspell));
        let enspell_ii = self
            .buffs
            .iter()
            .flatten()
            .any(|buff| buff.spell.is_some_and(is_enspell_ii));
        let aquaveil = self
            .buffs
            .iter()
            .flatten()
            .any(|buff| buff.spell == Some(Spell::Aquaveil));
        let has_blink = self
            .buffs
            .iter()
            .flatten()
            .any(|buff| buff.spell == Some(Spell::Blink));
        let row_size = if has_blink || aquaveil || enspell {
            10
        } else {
            8
        };
        b[..4].copy_from_slice(if enspell_ii {
            b"EFF7"
        } else if enspell {
            b"EFF5"
        } else if aquaveil {
            b"EFF4"
        } else if has_blink {
            b"EFF3"
        } else {
            b"EFF2"
        });
        b[4..8].copy_from_slice(
            &(if enspell_ii {
                7u32
            } else if enspell {
                5u32
            } else if aquaveil {
                4u32
            } else if has_blink {
                3u32
            } else {
                2u32
            })
            .to_le_bytes(),
        );
        b[8..16].copy_from_slice(
            &(if enspell_ii {
                enspell_identity()
            } else if enspell {
                previous_resistance_identity()
            } else if aquaveil {
                aquaveil_identity()
            } else if has_blink {
                blink_identity()
            } else {
                identity()
            })
            .to_le_bytes(),
        );
        let mut count = 0usize;
        for t in 0..7u8 {
            for (slot, e) in self.at(t).into_iter().enumerate() {
                let Some(s) = e.spell else {
                    continue;
                };
                if count >= (EFFECT_SIZE - 32) / row_size {
                    return Err("Support effect count exceeds the fixed effect record".into());
                }
                let at = 32 + count * row_size;
                b[at] = t;
                b[at + 1] = slot as u8;
                b[at + 2..at + 4].copy_from_slice(&(s as u16).to_le_bytes());
                b[at + 4..at + 8].copy_from_slice(&e.remaining.to_le_bytes());
                if has_blink {
                    b[at + 8] = e.shadows;
                }
                if enspell_ii {
                    b[at + 9] = e.enspell_activations;
                }
                count += 1;
            }
        }
        b[16..18].copy_from_slice(&(count as u16).to_le_bytes());
        Ok(b)
    }
    pub fn decode(b: &[u8], enabled: bool) -> Result<Self, String> {
        if b.len() != EFFECT_SIZE {
            return Err("Invalid support effect extent".into());
        }
        if b.iter().all(|v| *v == 0) {
            return if enabled {
                Err("Missing adopted effect record".into())
            } else {
                Ok(Self::default())
            };
        }
        let count = usize::from(u16::from_le_bytes(b[16..18].try_into().unwrap()));
        let legacy = &b[..4] == b"EFF1" && b[4..8] == 1u32.to_le_bytes();
        let compact = &b[..4] == b"EFF2" && b[4..8] == 2u32.to_le_bytes();
        let blink = &b[..4] == b"EFF3" && b[4..8] == 3u32.to_le_bytes();
        let aquaveil = &b[..4] == b"EFF4" && b[4..8] == 4u32.to_le_bytes();
        let enspell = &b[..4] == b"EFF5" && b[4..8] == 5u32.to_le_bytes();
        let enspell_ii = &b[..4] == b"EFF7" && b[4..8] == 7u32.to_le_bytes();
        let valid_identity = if legacy {
            b[8..16] == legacy_identity().to_le_bytes()
                || b[8..16] == previous_identity().to_le_bytes()
                || b[8..16] == older_identity().to_le_bytes()
        } else if compact {
            b[8..16] == identity().to_le_bytes()
        } else if enspell_ii {
            b[8..16] == enspell_identity().to_le_bytes()
        } else if enspell {
            b[8..16] == previous_resistance_identity().to_le_bytes()
                || b[8..16] == previous_enspell_identity().to_le_bytes()
        } else if aquaveil {
            b[8..16] == aquaveil_identity().to_le_bytes()
        } else {
            b[8..16] == blink_identity().to_le_bytes()
        };
        let row_size = if legacy {
            16
        } else if blink || aquaveil || enspell || enspell_ii {
            10
        } else {
            8
        };
        if !enabled
            || (!legacy && !compact && !blink && !aquaveil && !enspell && !enspell_ii)
            || !valid_identity
            || count
                > if legacy {
                    28
                } else if aquaveil || enspell || enspell_ii {
                    48
                } else if blink {
                    42
                } else {
                    35
                }
            || b[18..32].iter().any(|v| *v != 0)
            || b[32 + count * row_size..].iter().any(|v| *v != 0)
        {
            return Err("Unknown effect revision or malformed entries".into());
        }
        let mut result = Self::default();
        let mut prior = None;
        for i in 0..count {
            let at = 32 + i * row_size;
            let t = b[at];
            let slot = b[at + 1];
            let key = u16::from(t)
                * if legacy {
                    4
                } else if enspell || enspell_ii {
                    8
                } else if aquaveil {
                    7
                } else if blink {
                    6
                } else {
                    5
                }
                + u16::from(slot);
            let s = Spell::decode(u16::from_le_bytes(b[at + 2..at + 4].try_into().unwrap()))?;
            if t > 6
                || slot
                    > if legacy {
                        3
                    } else if enspell || enspell_ii {
                        7
                    } else if aquaveil {
                        6
                    } else if blink {
                        5
                    } else {
                        4
                    }
                || !s.support()
                || kind(s) != usize::from(slot)
                || prior.is_some_and(|p| key <= p)
                || (legacy && b[at + 8..at + 16].iter().any(|v| *v != 0))
                || (row_size == 10 && !enspell_ii && b[at + 9] != 0)
            {
                return Err("Unknown/unsorted/duplicate support effect".into());
            }
            prior = Some(key);
            result.buffs[usize::from(t)][usize::from(slot)] = Buff {
                spell: Some(s),
                remaining: u32::from_le_bytes(b[at + 4..at + 8].try_into().unwrap()),
                shadows: if blink || aquaveil || enspell {
                    b[at + 8]
                } else {
                    0
                },
                enspell_activations: if enspell_ii { b[at + 9] } else { 0 },
            };
        }
        result.validate()?;
        Ok(result)
    }
}
pub fn describe(s: Spell) -> String {
    let e = entry(s);
    let secs = duration(s) / 60;
    match e.definition.effect {
        Effect::Defense => format!("DEF +{} | {secs}s", e.potency),
        Effect::MagicDefense => format!(
            "Magic damage -{:.1}% | {secs}s",
            f32::from(e.potency) * 100. / 1024.
        ),
        Effect::Regeneration => format!("HP +{}/3s | {secs}s", e.potency),
        Effect::Refresh => format!("MP +{}/3s | {secs}s", e.potency),
        Effect::AttackSpeed => format!("Attack delay -{}% | {secs}s", e.potency),
        Effect::Blink => format!("{} melee shadows | {secs}s", entry(s).potency),
        Effect::Aquaveil => format!(
            "{}% melee interruption reduction | {secs}s",
            entry(s).potency
        ),
        Effect::Enspell if is_enspell_ii(s) => format!(
            "+{} elemental melee damage | {secs}s, stacks to +{}",
            entry(s).potency,
            ENSPELL_II_BASE_DAMAGE.saturating_add(
                u16::from(ENSPELL_II_MAX_ACTIVATIONS.saturating_sub(1))
                    .saturating_mul(ENSPELL_II_DAMAGE_PER_ACTIVATION)
            )
        ),
        Effect::Enspell => format!("+{} elemental melee damage | {secs}s", entry(s).potency),
        _ => unreachable!(),
    }
}
pub fn validate_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    if !shops.iter().any(|s| {
        s.offers()
            .iter()
            .any(|o| o.item.real_scroll().is_some_and(|s| s.spell().support()))
    }) {
        return Ok(false);
    }
    let legacy_pre_aquaveil = shops.iter().all(|shop| {
        shop.offer(Spell::Aquaveil.definition().scroll.item())
            .is_none()
    });
    // v38 is the immutable pre-Enspell candidate. Keep its supplier usable
    // under the current validator; v39 explicitly appends and verifies them.
    let legacy_pre_enspell = shops.iter().all(|shop| {
        let bytes = shop.encode();
        u32::from_le_bytes(bytes[8..12].try_into().unwrap()) < 39
    });
    let legacy_pre_enspell_ii = shops.iter().all(|shop| {
        let bytes = shop.encode();
        u32::from_le_bytes(bytes[8..12].try_into().unwrap()) < 40
    });
    for e in catalog() {
        if legacy_pre_aquaveil && e.definition.spell == Spell::Aquaveil {
            continue;
        }
        if legacy_pre_enspell && e.definition.effect == Effect::Enspell {
            continue;
        }
        if legacy_pre_enspell_ii && is_enspell_ii(e.definition.spell) {
            continue;
        }
        if !shops.iter().any(|s| {
            s.offer(e.definition.scroll.item())
                .is_some_and(|o| o.buy > 0)
        }) {
            return Err(format!(
                "Missing support scroll source: {}",
                e.definition.label
            ));
        }
    }
    Ok(true)
}
pub fn validate_aquaveil_sources(shops: &[&crate::area_shop::Definition]) -> Result<bool, String> {
    let source = entry(Spell::Aquaveil);
    let Some(offer) = shops
        .iter()
        .find_map(|shop| shop.offer(source.definition.scroll.item()))
    else {
        return Ok(false);
    };
    if offer.buy != source.buy || offer.sell != 0 {
        return Err("Aquaveil scroll source differs from its authored offer".into());
    }
    Ok(true)
}

pub fn validate_character(
    magic: crate::real_magic::State,
    tp: crate::tactical::Tactical,
    bag: crate::inventory::Bag,
    storage: crate::storage::Storage,
) -> Result<(), String> {
    if magic.support_enabled() && !tp.skills.enabled() {
        return Err("Support magic requires numeric melee checkpoint".into());
    }
    if !magic.support_enabled()
        && bag.stacks.iter().chain(storage.slots()).any(|s| {
            s.item
                .is_some_and(|i| i.real_scroll().is_some_and(|s| s.spell().support()))
        })
    {
        return Err("Support scrolls require explicit support adoption".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn support_effect_stacking_global_pulses_damage_and_keyed_codec() {
        assert_eq!(catalog().len(), 27);
        let mut e = Effects::default();
        assert!(e.apply(0, Spell::ProtectIV));
        assert!(!e.apply(0, Spell::Protect));
        assert_eq!(e.power(0, 0), 55);
        assert!(e.apply(0, Spell::ShellIV));
        assert_eq!(e.magical(0, 1024), 800);
        assert!(e.apply(0, Spell::Regen));
        assert!(e.apply(0, Spell::Refresh));
        assert_eq!(e.tick(179)[0], (0, 0));
        assert_eq!(e.tick(180)[0], (5, 3));
        let bytes = e.encode(true).unwrap();
        assert_eq!(Effects::decode(&bytes, true).unwrap(), e);
        assert!(Effects::decode(&bytes, false).is_err());
        for at in [0, 4, 8, 18, 32, 33, 34, 40, 511] {
            let mut bad = bytes;
            bad[at] ^= 128;
            assert!(Effects::decode(&bad, true).is_err(), "{at}");
        }
        assert!(e.encode(false).is_err());
        e.clear(0);
        assert_eq!(e, Effects::default());
        let mut e = Effects::default();
        e.apply(0, Spell::RegenII);
        let mut total = 0;
        for tick in 1..=3600 {
            total += u32::from(e.tick(tick)[0].0);
        }
        assert_eq!(total, 240);
        assert_eq!(e, Effects::default());
    }

    #[test]
    fn enspell_catalog_and_owned_effect_slot_apply_authored_melee_damage() {
        assert_eq!(
            Spell::Enfire
                .definition()
                .required_level(crate::jobs::Job::RedMage),
            Some(24)
        );
        assert_eq!(Spell::Enwater.definition().scroll.item() as u32, 4713);
        let mut effects = Effects::default();
        assert!(effects.apply(0, Spell::Enfire));
        assert_eq!(effects.enspell_damage(0), 5);
        assert!(!effects.apply(1, Spell::Enfire));
        assert!(effects.apply(0, Spell::Enblizzard));
        assert_eq!(effects.enspell_damage(0), 5);
        let bytes = effects.encode(true).unwrap();
        assert_eq!(&bytes[..4], b"EFF5");
        assert_eq!(Effects::decode(&bytes, true).unwrap(), effects);
        let mut previous = bytes;
        previous[8..16].copy_from_slice(&previous_enspell_identity().to_le_bytes());
        assert_eq!(Effects::decode(&previous, true).unwrap(), effects);
        effects.tick(1);
        assert_eq!(effects.enspell_damage(0), 5);
    }

    #[test]
    fn enspell_ii_activation_strength_caps_and_survives_eff7_resume() {
        let levels = [58, 56, 54, 52, 50, 60];
        for (spell, level) in Spell::ENSPELL_NEW[6..].iter().zip(levels) {
            assert_eq!(
                spell.definition().required_level(crate::jobs::Job::RedMage),
                Some(level)
            );
            assert_eq!(spell.definition().mp, 24);
            assert_eq!(spell.definition().casting_ticks, 180);
            assert_eq!(spell.definition().recast_ticks, 1800);
            assert_eq!(duration(*spell), 10_800);
        }
        let mut effects = Effects::default();
        assert!(effects.apply(0, Spell::EnfireII));
        assert_eq!(effects.enspell_damage(0), ENSPELL_II_BASE_DAMAGE);
        for expected in [10, 12, 14, 16, 16] {
            assert!(effects.apply(0, Spell::EnfireII));
            assert_eq!(effects.enspell_damage(0), expected);
        }
        assert_eq!(
            effects.buff_for(0, Spell::EnfireII).enspell_activations,
            ENSPELL_II_MAX_ACTIVATIONS
        );
        assert!(!effects.apply(0, Spell::Enfire));
        let bytes = effects.encode(true).unwrap();
        assert_eq!(&bytes[..4], b"EFF7");
        assert_eq!(Effects::decode(&bytes, true).unwrap(), effects);
        let mut malformed = bytes;
        malformed[41] = ENSPELL_II_MAX_ACTIVATIONS + 1;
        assert!(Effects::decode(&malformed, true).is_err());
    }

    #[test]
    fn haste_uses_compact_effect_record_and_preserves_legacy_effect_records() {
        let mut effects = Effects::default();
        for target in 0..7 {
            for spell in [
                Spell::ProtectIV,
                Spell::ShellIV,
                Spell::RegenIII,
                Spell::Refresh,
                Spell::Haste,
            ] {
                assert!(effects.apply(target, spell));
            }
        }
        let bytes = effects.encode(true).unwrap();
        assert_eq!(&bytes[..4], b"EFF2");
        assert_eq!(u16::from_le_bytes(bytes[16..18].try_into().unwrap()), 35);
        assert_eq!(Effects::decode(&bytes, true).unwrap(), effects);
        assert_eq!(duration(Spell::Haste), 10_800);
        assert_eq!(effects.haste_percent(6), 15);

        // A predecessor fixed-width EFF1 record still decodes with its old
        // four-slot ordering and one of the retained pre-Haste identities.
        let mut old = [0; EFFECT_SIZE];
        old[..4].copy_from_slice(b"EFF1");
        old[4..8].copy_from_slice(&1u32.to_le_bytes());
        old[8..16].copy_from_slice(&legacy_identity().to_le_bytes());
        old[16..18].copy_from_slice(&1u16.to_le_bytes());
        old[32] = 0;
        old[33] = 0;
        old[34..36].copy_from_slice(&(Spell::ProtectIV as u16).to_le_bytes());
        old[36..40].copy_from_slice(&90u32.to_le_bytes());
        let decoded = Effects::decode(&old, true).unwrap();
        assert_eq!(decoded.buff_for(0, Spell::ProtectIV).remaining, 90);
    }

    #[test]
    fn blink_shadows_absorb_two_melee_hits_and_round_trip_only_in_eff3() {
        let mut effects = Effects::default();
        assert_eq!(duration(Spell::Blink), 18_000);
        assert!(effects.apply(0, Spell::Blink));
        assert_eq!(effects.buff_for(0, Spell::Blink).shadows, 2);
        assert_eq!(effects.consume_blink_shadow(0), Some(1));
        let encoded = effects.encode(true).unwrap();
        assert_eq!(&encoded[..4], b"EFF3");
        let mut restored = Effects::decode(&encoded, true).unwrap();
        assert_eq!(restored.buff_for(0, Spell::Blink).shadows, 1);
        assert_eq!(restored.consume_blink_shadow(0), Some(0));
        assert_eq!(restored.buff_for(0, Spell::Blink), Buff::default());
        assert_eq!(restored.consume_blink_shadow(0), None);

        // Ordinary support saves keep the exact EFF2 shape after the internal
        // slot array grows, preserving prior identities and bytes.
        let mut ordinary = Effects::default();
        ordinary.apply(0, Spell::Haste);
        assert_eq!(&ordinary.encode(true).unwrap()[..4], b"EFF2");
    }

    #[test]
    fn aquaveil_pre_2010_interruption_effect_round_trips_in_eff4() {
        assert_eq!(duration(Spell::Aquaveil), 36_000);
        let entry = entry(Spell::Aquaveil);
        assert_eq!(entry.definition.scroll as u32, 4663);
        assert_eq!(entry.definition.mp, 12);
        assert_eq!(entry.definition.casting_ticks, 300);
        assert_eq!(entry.definition.recast_ticks, 600);
        assert_eq!(entry.definition.initial_job_levels[0..3], [10, 0, 12]);
        assert_eq!(entry.potency, 25);

        let mut effects = Effects::default();
        assert!(effects.apply(0, Spell::Aquaveil));
        assert!(!effects.apply(1, Spell::Aquaveil));
        let encoded = effects.encode(true).unwrap();
        assert_eq!(&encoded[..4], b"EFF4");
        let restored = Effects::decode(&encoded, true).unwrap();
        assert_eq!(restored, effects);
        assert_eq!(restored.buff_for(0, Spell::Aquaveil).remaining, 36_000);
    }
    #[test]
    fn support_book_keeps_prior_cast_and_encodes_numeric_spell_keys() {
        use crate::{
            jobs::{Career, Job},
            real_magic::State,
            spellbook::Scroll,
        };
        let mut c =
            Career::start_campaign(Job::RedMage, crate::campaign::Campaign::SanDoria).unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(50)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        let mut s = State::default();
        s.adopt(c).unwrap();
        s.adopt_party(c).unwrap();
        let mut bag = crate::inventory::Bag::default();
        bag.expand(c, Default::default()).unwrap();
        bag.add(Scroll::CureII.item(), 1);
        s.learn_scroll(&mut c, &mut bag, Scroll::CureII, Default::default())
            .unwrap();
        let mut mp = crate::resources::caps(c).mp;
        assert!(s.begin(Spell::CureII, None, c, &mut mp).unwrap());
        for _ in 0..37 {
            s.advance_tick().unwrap();
        }
        let old = s.encode_party().unwrap();
        let prior = s;
        s.adopt_support(c).unwrap();
        assert_eq!(s.cast(), prior.cast());
        let bytes = s.encode_support().unwrap();
        let mut next = State::decode_support(Default::default(), &bytes).unwrap();
        assert_eq!(next, s);
        assert_eq!(
            s.encode_party().unwrap(),
            [0; crate::party_magic::RECORD_SIZE]
        );
        assert_eq!(
            State::decode_party(Default::default(), &old).unwrap(),
            prior
        );
        assert!(!next.adopt_support(c).unwrap());
        for at in [0, 4, 8, 27, 32, 64, 66, 70, 575] {
            let mut bad = bytes;
            bad[at] ^= 128;
            assert!(
                State::decode_support(Default::default(), &bad).is_err(),
                "{at}"
            );
        }
        assert!(State::decode_support(prior, &bytes).is_err());
        // Refresh may regenerate MP while a paid cast is pending. The payment
        // transaction, rather than a later balance estimate, proves its cost.
        mp = crate::resources::caps(c).mp;
        assert!(next.validate_context(c, mp, true, None).is_ok());
    }
}
