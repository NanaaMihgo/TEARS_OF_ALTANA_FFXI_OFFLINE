//! The helpful statuses on the player for the status strip: every ability,
//! song, roll, spell and other effect the rules hold open, by the client's
//! status number, with the ticks it has left (`None`: until used or ended).
use super::super::PlayState;
use world_core::status_icons;

/// The letters drawn when the baked HUD holds no icon for `id`.
pub(super) fn mark(id: u16) -> String {
    status_icons::label(id)
        .map(|l| {
            l.split([' ', '-'])
                .filter_map(|w| w.chars().next())
                .take(3)
                .collect()
        })
        .unwrap_or_default()
}

impl PlayState {
    pub(super) fn buffs(&self, push: &mut dyn FnMut(u16, Option<u32>)) {
        let now = self.clock.ticks();
        let left = |t: u64| Some(u32::try_from(t).unwrap_or(u32::MAX));
        let mut held = |on: bool, id: u16| {
            if on {
                push(id, None);
            }
        };
        // Until used.
        held(self.support_abilities.retaliating(), 405);
        held(self.support_abilities.composed(), 419);
        held(self.support_abilities.seal_armed(), 79);
        for (ability, id) in [
            (world_core::post75_abilities::Ability::Manawell, 229),
            (world_core::post75_abilities::Ability::Spontaneity, 230),
            (world_core::post75_abilities::Ability::NetherVoid, 439),
        ] {
            held(self.post75_abilities.active(ability), id);
        }
        {
            use world_core::merits::Group2::*;
            for (row, id) in [
                (WarriorsCharge, 340),
                (FormlessStrikes, 341),
                (AssassinsCharge, 342),
                (Feint, 343),
            ] {
                let window = self.merits.window(row);
                if window > 0 {
                    push(id, Some(u32::from(window)));
                } else if self.merits.armed(row) {
                    push(id, None);
                }
            }
        }
        // Signet, a meal, a mount, a held barrier.
        push(253, Some(self.conquest.signet_left()));
        push(251, Some(self.meal.remaining()));
        if let Some(ride) = self.ride {
            push(252, left(ride.remaining(now)));
        }
        // What used items gave (a spell's effect shows with the spells).
        for h in self.item_uses.held() {
            if h.status() != 0 {
                push(h.status(), Some(h.left));
            }
        }
        push(
            world_core::item_uses::MEDICATED,
            Some(self.item_uses.medicated()),
        );
        if let Some(left) = self.stoneskin_left() {
            push(37, Some(left));
        }
        // The one-hour abilities.
        if let Some(a) = self.special.actor(0).active() {
            use world_core::special_abilities::Ability::*;
            let id = match a {
                MightyStrikes => Some(44),
                HundredFists => Some(46),
                Manafont => Some(47),
                Chainspell => Some(48),
                PerfectDodge => Some(49),
                Benediction => None,
            };
            if let Some(id) = id {
                push(id, Some(u32::from(self.special.actor(0).remaining())));
            }
        }
        // Job abilities.
        for a in world_core::job_abilities::Ability::EVERY {
            if let Some(id) = crate::battle_log::ability_status_id(a) {
                push(id, Some(u32::from(self.tactical.abilities.remaining(0, a))));
            }
        }
        push(68, Some(u32::from(self.party_abilities.remaining(0))));
        for (ticks, id) in self.thf.windows().into_iter().zip([65, 87, 32]) {
            push(id, Some(u32::from(ticks)));
        }
        push(406, Some(u32::from(self.mnk_toolkit.footwork_ticks())));
        {
            use world_core::support_abilities::Stance;
            let ticks = Some(self.support_abilities.stance_ticks());
            match self.support_abilities.stance() {
                Some(Stance::Solace) => push(417, ticks),
                Some(Stance::Misery) => push(418, ticks),
                None => {}
            }
        }
        {
            use world_core::paladin::Ability::*;
            for (a, id) in [
                (HolyCircle, 74),
                (Sentinel, 62),
                (Cover, 114),
                (Invincible, 50),
                (Fealty, 344),
            ] {
                push(id, Some(u32::from(self.paladin.remaining(a))));
            }
            push(403, Some(u32::from(self.paladin.reprisal_remaining())));
        }
        {
            use world_core::dark_knight::Ability::*;
            for (a, id) in [
                (LastResort, 64),
                (Souleater, 63),
                (ArcaneCircle, 75),
                (BloodWeapon, 51),
                (DarkSeal, 345),
                (DiabolicEye, 346),
            ] {
                push(id, Some(u32::from(self.dark_knight.remaining(a))));
            }
        }
        {
            use world_core::ranger::Ability::*;
            for (a, id) in [
                (EagleEyeShot, 53),
                (Sharpshot, 72),
                (Camouflage, 77),
                (Barrage, 73),
                (UnlimitedShot, 115),
                (VelocityShot, 371),
                (FlashyShot, 351),
                (StealthShot, 350),
            ] {
                push(id, Some(self.ranger.remaining(a)));
            }
        }
        {
            use world_core::samurai::Ability::*;
            for (a, id) in [
                (MeikyoShisui, 54),
                (WardingCircle, 117),
                (ThirdEye, 67),
                (Hasso, 353),
                (Seigan, 354),
                (Sekkanoki, 408),
            ] {
                push(id, Some(self.samurai.remaining(a)));
            }
        }
        push(
            349,
            Some(
                self.beastmaster
                    .remaining(world_core::beastmaster::Ability::KillerInstinct),
            ),
        );
        push(118, Some(self.dragoon.circle_remaining()));
        push(126, Some(self.dragoon.surge_remaining()));
        push(55, Some(self.summoner.astral_remaining()));
        push(431, Some(self.summoner.favor_remaining()));
        for (a, id) in [
            (world_core::post75_abilities::Ability::BloodRage, 460),
            (world_core::post75_abilities::Ability::BrazenRush, 490),
        ] {
            push(id, Some(self.post75_abilities.effect(a)));
        }
        match self.ninja_runtime.stance() {
            Some(world_core::ninja_runtime::Stance::Yonin) => push(420, None),
            Some(world_core::ninja_runtime::Stance::Innin) => push(421, None),
            None => {}
        }
        // Rolls, dances, arts and blue magic.
        if let Some((roll, _)) = self.corsair_roll.active() {
            if let Some(id) = status_icons::roll(roll.name) {
                push(id, Some(u32::from(self.corsair_roll.remaining())));
            }
        }
        let dancer = &self.dancer_state;
        if let Some(samba) = dancer.samba() {
            use world_core::dancer::Samba;
            let id = match samba {
                Samba::AspirSambaII => 369,
                _ => 368,
            };
            push(id, Some(u32::from(dancer.samba_remaining())));
        }
        // Chocobo Jig is Quickening.
        push(176, Some(u32::from(dancer.jig_remaining())));
        for (effect, held) in self.job_kit.on(0) {
            push(effect.status().1, Some(held.left));
        }
        push(376, Some(u32::from(dancer.trance_remaining())));
        match dancer.finishing_moves() {
            0 => {}
            n => push(380 + u16::from(n.min(5)), None),
        }
        let scholar = &self.scholar_state;
        match scholar.arts() {
            Some(world_core::scholar::Arts::Light) => push(358, None),
            Some(world_core::scholar::Arts::Dark) => push(359, None),
            None => {}
        }
        if let Some(armed) = scholar.armed() {
            use world_core::scholar::Stratagem::*;
            push(
                match armed {
                    Penury => 360,
                    Parsimony => 361,
                    Rapture => 364,
                    Ebullience => 365,
                },
                None,
            );
        }
        push(377, Some(u32::from(scholar.tabula_remaining())));
        {
            use world_core::blue_set::Buff::*;
            for (buff, id) in [
                (Cocoon, 93),
                (FeatherBarrier, 92),
                (WarmUp, 90),
                (TriumphantRoar, 91),
                (ReactorCool, 35),
                (MementoMori, 190),
                (Amplification, 190),
                (SalineCoat, 191),
            ] {
                push(id, Some(u32::from(self.blue_book.buff_remaining(buff))));
            }
        }
        // Bard abilities and the songs on the player.
        {
            use world_core::bard_music::{Ability::*, Source};
            for (a, id) in [(SoulVoice, 52), (Nightingale, 347), (Troubadour, 348)] {
                let ticks = self.bard_runtime.ability_remaining(Source::Player, a);
                push(id, Some(u32::from(ticks)));
            }
        }
        for (song, ticks) in self.bard_effects.player_songs() {
            if let Some(id) = song_status(song) {
                push(id, Some(ticks));
            }
        }
        // Timed spells (the bar-spells, spikes, Phalanx, Reraise ...).
        for (spell, left) in self.timed_left() {
            if let Some(id) = spell_status(spell) {
                push(id, Some(left));
            }
        }
        // The tiers above level 75, kept beside the others.
        for (spell, left) in self.expansion_left() {
            use world_core::spellbook::Spell::*;
            let id = match spell {
                ProtectV => 40,
                ShellV => 41,
                RegenIV | RegenV => 42,
                RefreshII => 43,
                Crusade => 289,
                Baramnesia => 286,
                _ => continue,
            };
            push(id, Some(left));
        }
        // Rune Fencer and Geomancer.
        {
            use world_core::expansion_runtime::Timer::*;
            for (t, id) in [
                (Bolster, 513),
                (BlazeOfGlory, 569),
                (TheurgicFocus, 519),
                (WidenedCompass, 508),
                (Entrust, 584),
                (Swordplay, 532),
                (Vallation, 531),
                (Valiance, 535),
                (Pflug, 533),
                (Battuta, 570),
                (Liement, 537),
                (Embolden, 534),
                (OneForAll, 538),
                (ElementalSforzo, 522),
                (Foil, 568),
            ] {
                push(id, left(self.expansion.remaining(t, now)));
            }
            for held in self.expansion.runes(now) {
                push(523 + held.rune as u16, left(held.until.saturating_sub(now)));
            }
            if let Some(indi) = self.expansion.indi {
                push(612, left(indi.until.saturating_sub(now)));
            }
        }
    }
}

/// The status a timed spell gives (spell number, `complete_magic::duration`).
fn spell_status(spell: u16) -> Option<u16> {
    Some(match spell {
        // Bar-element, single then party, in the client's order.
        60..=65 => 100 + spell - 60,
        66..=71 => 100 + spell - 66,
        72..=78 => 106 + spell - 72,
        86..=92 => 106 + spell - 86,
        96 => 275,
        106 | 107 => 116,
        135 | 141 | 142 => 113,
        136 => 69,
        137 => 71,
        138 => 70,
        249 => 34,
        250 => 35,
        251 => 38,
        _ => return None,
    })
}
fn song_status(song: world_core::bard_catalog::SongId) -> Option<u16> {
    use world_core::bard_catalog::{definition, Ailment, Family::*};
    let d = definition(song);
    Some(match d.family {
        Paeon => 195,
        Ballad => 196,
        Minne => 197,
        Minuet => 198,
        Madrigal => 199,
        Prelude => 200,
        Mambo => 201,
        AilmentResistance => match d.ailment? {
            Ailment::Sleep => 202,
            Ailment::Poison => 203,
            Ailment::Blind => 205,
            Ailment::Silence => 206,
            Ailment::Petrify => 207,
            Ailment::Curse => 209,
            Ailment::Bind => 210,
        },
        March => 214,
        Etude => 215,
        Carol => 216,
        Hymnus => 218,
        Mazurka => 219,
        Sirvente => 220,
        Dirge => 221,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use world_core::jobs::Job;

    #[test]
    fn a_running_ability_shows_with_its_countdown() {
        let mut play = super::super::super::tests::campaign_play(Job::Warrior, |cp| {
            // What job abilities need.
            let cp = cp.data_mut();
            cp.real_magic.adopt(cp.career).unwrap();
            cp.real_magic.adopt_party(cp.career).unwrap();
            cp.real_magic.adopt_support(cp.career).unwrap();
            cp.real_magic.adopt_control(cp.career, true).unwrap();
            cp.party_battle.adopt_tiered_magic().unwrap();
            cp.tactical = world_core::tactical::Tactical::start(cp.career).unwrap();
            cp.tactical.adopt_melee(cp.career, [0; 4]).unwrap();
            cp.sword_study = world_core::sword_study::Study::from_skill_projection(0);
            cp.staff_study = world_core::staff_study::Study::from_skill_projection(0);
            cp.dagger_study = world_core::dagger_study::Study::from_skill_projection(0);
            cp.hand_study = world_core::hand_study::Study::from_skill_projection(0);
            cp.tactical.abilities.adopt(cp.career, true).unwrap();
        });
        let shown = |p: &PlayState| {
            p.field_statuses()
                .into_iter()
                .map(|s| (s.id, s.seconds, s.mark))
                .collect::<Vec<_>>()
        };
        assert!(shown(&play).iter().all(|s| s.0 != 56));
        let mut saved = play.snapshot(42);
        assert!(saved.tactical.abilities.begin(
            0,
            world_core::job_abilities::Ability::Berserk,
            true
        ));
        play.restore(saved, 42).unwrap();
        let rows = shown(&play);
        let berserk = rows.iter().find(|s| s.0 == 56).expect("Berserk's icon");
        assert!(berserk.1.is_some_and(|s| s > 100));
        assert_eq!(berserk.2, "B");
    }
    #[test]
    fn every_status_drawn_has_a_label_for_its_missing_icon() {
        for spell in 0..400 {
            if let Some(id) = spell_status(spell) {
                assert!(status_icons::label(id).is_some(), "{id}");
            }
        }
        for song in world_core::bard_catalog::SongId::ALL {
            if let Some(id) = song_status(song) {
                assert!(status_icons::label(id).is_some(), "{id}");
            }
        }
        assert_eq!(mark(253), "S");
        assert_eq!(mark(317), "CR");
    }
}
