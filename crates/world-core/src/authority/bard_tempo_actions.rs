//! Captured master recovery, preserving each legacy producer's pending proof.
use super::*;
use crate::bard_tempo::{Book, Capture, Channel, Receipt};
use crate::pets::Recipient;
use crate::spellbook::Spell;

pub(super) fn capture(s: &State, actor: u8) -> Capture {
    let recipient = if actor == 0 {
        Recipient::Player
    } else {
        Recipient::Companion(crate::party::Member::decode(actor).expect("bounded tempo actor"))
    };
    Capture {
        native: s
            .real_magic
            .effects
            .haste_percent(actor)
            .max(s.summoner_wards.haste_percent(actor))
            .min(43) as u8,
        march: s.bard_modifiers(recipient).haste.min(43),
    }
}
struct Producers<'a> {
    real: &'a crate::real_magic::State,
    party: &'a crate::party_battle::State,
    dark: &'a crate::dark_magic::State,
    paladin: &'a crate::paladin::State,
    summoner: &'a crate::summoner::State,
    round: Option<&'a crate::practice::Round>,
    members: crate::party::Party,
}
impl Producers<'_> {
    fn probe(&self, channel: Channel, r: Receipt) -> Result<(u32, bool), String> {
        let (raw, pending, base) = match channel {
            Channel::PlayerSpell(spell) => {
                let base = u32::from(self.real.definition(spell).recast_ticks);
                let older = crate::spell_power::older_cost(spell as u16);
                if r.base_paid != base
                    && older.is_none_or(|c| r.base_paid != u32::from(c.recast))
                    && crate::spell_power::table_recast(spell as u16)
                        .is_none_or(|c| r.base_paid != u32::from(c))
                    && !(spell.legacy()
                        && r.base_paid == u32::from(spell.definition().recast_ticks))
                {
                    return Err("Tempo receipt differs from the selected paid real spell".into());
                }
                (
                    u32::from(self.real.remaining(spell)),
                    self.real.cast().is_some(),
                    r.base_paid,
                )
            }
            Channel::CompanionSpell { member, slot } => {
                if !self.party.used() || !self.members.is_recruited(member) {
                    return Err("Tempo companion payment has no recruited producer".into());
                }
                let subject = Spell::decode(r.subject)?;
                if let Some((pending_slot, pending_subject, _)) =
                    self.party.tempo_pending_cast(member)
                {
                    if pending_slot == slot && pending_subject != subject {
                        return Err(
                            "Tempo shared-channel subject differs from its pending payment".into(),
                        );
                    }
                }
                let base = self
                    .party
                    .tempo_spell_base(subject)
                    .ok_or("Tempo companion spell policy unavailable")?;
                let older = crate::spell_power::older_cost(r.subject);
                if r.base_paid != u32::from(base)
                    && older.is_none_or(|c| r.base_paid != u32::from(c.recast))
                    && crate::spell_power::table_recast(r.subject)
                        .is_none_or(|c| r.base_paid != u32::from(c))
                    && r.base_paid != u32::from(subject.definition().recast_ticks)
                {
                    return Err("Tempo receipt differs from paid companion spell timing".into());
                }
                (
                    u32::from(
                        self.party
                            .tempo_spell_raw(member, slot)
                            .ok_or("Unknown companion tempo clock")?,
                    ),
                    self.party.tempo_actor_busy(member),
                    r.base_paid,
                )
            }
            Channel::Dark(spell) => (
                u32::from(self.dark.recast(spell)),
                self.dark.cast().is_some_and(|c| c.spell == spell),
                u32::from(spell.definition().recast_ticks),
            ),
            Channel::Reprisal => (
                self.paladin.reprisal_recast(),
                self.paladin.reprisal_cast_ticks() > 0 || self.paladin.reprisal_remaining() > 0,
                crate::paladin::REPRISAL_RECAST,
            ),
            Channel::Summon(summon) => (
                self.summoner.summon_recast(summon),
                self.summoner.summon().is_some_and(|p| p.summon == summon),
                summon.recast_ticks(),
            ),
            Channel::PlayerMelee => {
                let round = self
                    .round
                    .filter(|round| round.active())
                    .ok_or("Tempo ordinary recovery has no live round")?;
                if round.hands() != u16::from(r.hands) {
                    return Err("Tempo recovery hands disagree with actual swing".into());
                }
                (
                    u32::from(round.cooldown),
                    round.player_swing.is_some(),
                    u32::from(round.cycle_ticks),
                )
            }
            Channel::CompanionMelee(member) => {
                if !self.party.used() || !self.members.is_recruited(member) {
                    return Err("Tempo melee payment has no recruited companion producer".into());
                }
                let proof = crate::bard_tempo::CompanionMeleeProof {
                    level: r.companion_level,
                    native_effect: r.companion_native,
                    cycle_percent: r.companion_cycle_percent,
                };
                let (base, hands) = crate::party_battle::tempo_melee_base(member, proof)
                    .ok_or("Tempo companion melee has an impossible historical profile")?;
                if hands != u16::from(r.hands) {
                    return Err("Tempo companion hands disagree with the paid profile".into());
                }
                (
                    u32::from(self.party.tempo_melee_raw(member)),
                    self.party.tempo_actor_busy(member),
                    u32::from(base),
                )
            }
        };
        if base != r.base_paid || raw > base {
            return Err("Tempo payment differs from actual producer clock".into());
        }
        Ok((raw, pending))
    }
}
/// Host record validation has no session capability and never changes progress.
pub fn validate_bard_tempo_checkpoint(cp: &Checkpoint, scene: u64) -> Result<(), String> {
    cp.bard_tempo.validate()?;
    let march = cp
        .bard_effects
        .expanded(&cp.mixed.bard)
        .beneficial_songs()
        .any(|(_, song)| {
            crate::bard_catalog::definition(song).family == crate::bard_catalog::Family::March
        })
        || cp
            .bard_runtime
            .pending(crate::bard_music::Source::Player)
            .is_some_and(|p| {
                crate::bard_catalog::definition(p.quote.song).family
                    == crate::bard_catalog::Family::March
            });
    if !cp.bard_tempo.adopted() {
        return if march {
            Err("Saved March requires adopted master tempo".into())
        } else {
            Ok(())
        };
    }
    if !(cp.bard_knowledge.adopted() && cp.bard_runtime.adopted() && cp.bard_effects.adopted())
        || !crate::campaign::nation_play(cp.career.campaign())
        || !cp.career.encounters_enabled()
        || scene == 0
        || cp.area_identity == 0
    {
        return Err("Master tempo requires the adopted Bard encounter context".into());
    }
    let producers = Producers {
        real: &cp.real_magic,
        party: &cp.party_battle,
        dark: &cp.dark_magic,
        paladin: &cp.paladin,
        summoner: &cp.summoner,
        round: cp.practice.as_ref(),
        members: cp.career.party(),
    };
    for (channel, row) in cp.bard_tempo.receipts() {
        let (raw, _) = producers.probe(channel, row)?;
        if raw != row.observed_remaining {
            return Err("Saved tempo observation differs from actual paid clock".into());
        }
    }
    Ok(())
}
/// Derive from real producer clocks; never advance a separate receipt timer.
pub(super) fn normalize(s: &mut State) -> Result<(), String> {
    if !s.bard_tempo.adopted() {
        return Ok(());
    }
    let rows: Vec<_> = s.bard_tempo.receipts().collect();
    for (channel, row) in rows {
        if channel == Channel::PlayerMelee
            && s.practice
                .is_none_or(|r| !r.active() || r.cooldown == 0 && r.player_swing.is_none())
        {
            s.bard_tempo.retire(channel);
            continue;
        }
        let (raw, pending) = Producers {
            real: &s.real_magic,
            party: &s.party_battle,
            dark: &s.dark_magic,
            paladin: &s.paladin,
            summoner: &s.summoner,
            round: s.practice.as_ref(),
            members: s.career.party(),
        }
        .probe(channel, row)?;
        s.bard_tempo.observe(channel, row.subject, raw)?;
        let Some(maturity) = s.bard_tempo.maturity(channel, pending) else {
            continue;
        };
        let cleared = match channel {
            Channel::PlayerSpell(spell) => s.real_magic.tempo_clear_recast(spell, raw as u16)?,
            Channel::CompanionSpell { member, slot } => s.party_battle.tempo_clear_spell(
                member,
                slot,
                Spell::decode(row.subject)?,
                raw as u16,
            )?,
            Channel::Dark(spell) => s.dark_magic.tempo_clear_recast(spell, raw as u16)?,
            Channel::Reprisal => s.paladin.tempo_clear_reprisal(raw)?,
            Channel::Summon(summon) => s.summoner.tempo_clear_summon(summon, raw)?,
            Channel::PlayerMelee => s.practice.as_mut().is_some_and(|r| {
                r.tempo_finish_recovery(row.base_paid as u16, raw as u16, u16::from(row.hands))
            }),
            Channel::CompanionMelee(member) => s.party_battle.tempo_clear_melee(member, raw as u16),
        };
        if cleared {
            s.bard_tempo.consume_matured(maturity)?;
        }
    }
    Ok(())
}
/// Quote the sidecar on a caller-owned candidate before actual payment. A
/// refused legacy admission publishes neither this quote nor its old-row cleanup.
pub(super) fn prepare_spell(
    s: &State,
    channel: Channel,
    base: u32,
    subject: u16,
) -> Result<Option<Book>, String> {
    // A spell added after the saved record's slots were fixed has none there:
    // it is paid like any spell without the record, at its own recast.
    if !s.bard_tempo.adopted() || channel.index().is_none() {
        return Ok(None);
    }
    let mut next = s.bard_tempo;
    if next
        .receipt(channel)
        .is_some_and(|r| r.observed_remaining == 0)
    {
        next.retire(channel);
    }
    next.capture(channel, base, subject, capture(s, 0), 0)?;
    Ok(Some(next))
}
/// Other master books already stage their complete State transaction.
pub(super) fn paid_spell(
    s: &mut State,
    channel: Channel,
    base: u32,
    subject: u16,
) -> Result<(), String> {
    if let Some(next) = prepare_spell(s, channel, base, subject)? {
        s.bard_tempo = next;
    }
    Ok(())
}
/// Fast Cast moved the clock just paid for on: its receipt follows.
pub(super) fn hurried(
    s: &mut State,
    channel: Channel,
    subject: u16,
    remaining: u32,
) -> Result<(), String> {
    if s.bard_tempo.receipt(channel).is_none() {
        return Ok(());
    }
    s.bard_tempo.observe(channel, subject, remaining)
}
/// One atomic ordinary admission for both native and independently bound pets.
pub(super) fn begin_melee(s: &mut State) -> Result<bool, String> {
    let Some(mut round) = s.practice else {
        return Ok(false);
    };
    let mut receipts = s.bard_tempo;
    let mut pets = s.pets;
    let cycle = s.attack_cycle();
    let hands = s.weapon_hands();
    if !round.attack_with_hands(s.support_strike_damage(), cycle, hands) {
        return Ok(false);
    }
    concealment_actions::shed(s, concealment_actions::Shed::Detectable);
    if s.selected_hostile_pet.is_some() {
        let target =
            pet_offense::selected(s).ok_or("Selected pet no longer owns the paid swing")?;
        pets.bind_cast(
            pet_actions::PLAYER_MELEE,
            pet_actions::PLAYER_MELEE_SPELL,
            0,
            target,
        )?;
    }
    if receipts.adopted() {
        if receipts
            .receipt(Channel::PlayerMelee)
            .is_some_and(|r| r.observed_remaining == 0)
        {
            receipts.retire(Channel::PlayerMelee);
        }
        receipts.capture(
            Channel::PlayerMelee,
            u32::from(cycle),
            0,
            capture(s, 0),
            hands as u8,
        )?;
    }
    s.practice = Some(round);
    s.pets = pets;
    s.bard_tempo = receipts;
    Ok(true)
}
impl State {
    pub fn bard_tempo_adoption_blocker(&self) -> Option<&'static str> {
        if !self.bard_tempo_available {
            return Some("Master tempo training is unavailable here");
        }
        if !self.bard_knowledge.adopted() {
            return Some("Complete Bard music training first");
        }
        if self.bard_tempo.adopted() {
            return Some("Master tempo training already completed");
        }
        bard_actions::station_blocker(self)
    }
    /// The recast left of a spell of the book, as it is shown: one being cast
    /// shows what it will have.
    pub fn effective_spell_recast(&self, spell: Spell) -> u16 {
        if self.real_magic.cast().is_some_and(|c| c.spell == spell) {
            return self.spell_times(spell).1;
        }
        self.bard_tempo
            .effective_remaining(Channel::PlayerSpell(spell))
            .unwrap_or(u32::from(self.real_magic.remaining(spell))) as u16
    }
    pub fn effective_master_recast(&self, channel: Channel, raw: u32) -> u32 {
        self.bard_tempo.effective_remaining(channel).unwrap_or(raw)
    }
    pub fn effective_melee_remaining(&self) -> u16 {
        self.bard_tempo
            .effective_remaining(Channel::PlayerMelee)
            .unwrap_or_else(|| self.practice.map_or(0, |r| u32::from(r.cooldown))) as u16
    }
    /// Total recovery of the retained payment, independent of today's buffs.
    /// An idle round retains its last paid base timing for the existing HUD.
    pub fn effective_melee_paid(&self) -> u16 {
        self.bard_tempo
            .receipt(Channel::PlayerMelee)
            .and_then(|r| r.effective_paid(Channel::PlayerMelee).ok())
            .unwrap_or_else(|| self.practice.map_or(0, |r| u32::from(r.cycle_ticks))) as u16
    }
    pub fn effective_melee_cycle(&self) -> u16 {
        let base = self.attack_cycle();
        if self.bard_tempo.adopted() {
            capture(self, 0)
                .melee_paid(u32::from(base))
                .unwrap_or(u32::from(base)) as u16
        } else {
            base
        }
    }
}
impl Authority {
    pub fn with_bard_tempo_content(mut self, available: bool) -> Result<Self, String> {
        if self.state.career.main().is_some() {
            return Err("Configure master tempo before creation or restore".into());
        }
        if available {
            if !self.state.bard_available {
                return Err("Master tempo requires all Bard primitive policies".into());
            }
            crate::bard_tempo::validate_definition()?;
        }
        self.state.bard_tempo_available = available;
        Ok(self)
    }
    pub fn bard_tempo_adoption_blocker(&self) -> Option<&'static str> {
        if self.movement != Vec2::ZERO {
            Some("Stop moving first")
        } else {
            self.state.bard_tempo_adoption_blocker()
        }
    }
    pub(super) fn adopt_bard_tempo(&mut self) -> Result<bool, String> {
        if self.bard_tempo_adoption_blocker().is_some() {
            return Ok(false);
        }
        let mut next = self.state.clone();
        next.bard_tempo.adopt();
        self.state = next;
        Ok(true)
    }
}
