//! Authored Scout sparring and Rival encounters, not retail battle rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u16)]
pub enum Opponent {
    #[default]
    Scout = 0,
    Rival = 1,
    /// Actual selected identity with the explicitly authored first-area policy.
    Area(u32),
}
impl Opponent {
    pub fn npc_id(self) -> u32 {
        match self {
            Self::Scout => crate::journey::SCOUT,
            Self::Rival => crate::rival::ID,
            Self::Area(id) => id,
        }
    }
    pub fn tag(self) -> u16 {
        match self {
            Self::Scout => 0,
            Self::Rival => 1,
            Self::Area(_) => 2,
        }
    }
    pub fn area_id(self) -> u32 {
        if let Self::Area(id) = self {
            id
        } else {
            0
        }
    }
    pub fn decode_target(tag: u16, id: u32, allow_area: bool) -> Result<Self, String> {
        match (tag, id) {
            (0, 0) => Ok(Self::Scout),
            (1, 0) => Ok(Self::Rival),
            (2, id) if allow_area && id > 3 => Ok(Self::Area(id)),
            _ => Err("Invalid encounter target tag/identity.".into()),
        }
    }
    pub fn label(self) -> std::borrow::Cow<'static, str> {
        if let Self::Area(id) = self {
            return format!("Enemy {id:08x}").into();
        }
        crate::content::builtin()
            .expect("validated bundled story")
            .name(self.npc_id())
            .into()
    }
    pub fn max_hp(self) -> u16 {
        match self {
            Self::Scout => 60,
            Self::Rival => 80,
            Self::Area(_) => crate::area_combat::HP,
        }
    }
    fn damage(self) -> u16 {
        match self {
            Self::Scout => 12,
            Self::Rival => 14,
            Self::Area(_) => crate::area_combat::DAMAGE,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Active,
    Won,
    Lost,
    Stopped,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Strike {
    pub outgoing: bool,
    pub amount: u16,
    pub braced: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Round {
    pub opponent: Opponent,
    pub outcome: Outcome,
    pub player_hp: u16,
    pub enemy_hp: u16,
    barrier: crate::shadow_battle::Barrier,
    pub player_swing: Option<u16>,
    pub enemy_swing: Option<u16>,
    pub cooldown: u16,
    pub cycle_ticks: u16,
    counter: u16,
    player_damage: u16,
    player_hands: u16,
    pub notice: &'static str,
    enemy_definition: Option<crate::enemies::Reference>,
    encounter_level: u8,
    surge_tier: u8,
    companion_cure_elapsed: Option<u16>,
    /// re757: the session's enemy HP percent this encounter adopted
    /// ([`Round::adopt_hp_percent`]; 0 = not adopted yet, read as 100).
    /// Transient: never saved, never compared.
    hp_percent: u16,
    /// re757: created in this session (not decoded): at adoption its full
    /// base HP becomes the full scaled HP. Transient.
    hp_fresh: bool,
    /// Ticks until the player may use the next weapon skill
    /// ([`WEAPON_SKILL_RECOVERY`]). Transient: never saved, never compared.
    skill_recovery: u16,
}
/// ENGINE-AUTHORED: ticks between one weapon skill and the next. The
/// automatic swing's own animation and recovery hold none back.
pub const WEAPON_SKILL_RECOVERY: u16 = 60;
/// re757: the HP scale is transient presentation of the session rules: two
/// rounds are the same encounter whatever scale either adopted.
impl PartialEq for Round {
    fn eq(&self, o: &Self) -> bool {
        self.opponent == o.opponent
            && self.outcome == o.outcome
            && self.player_hp == o.player_hp
            && self.enemy_hp == o.enemy_hp
            && self.barrier == o.barrier
            && self.player_swing == o.player_swing
            && self.enemy_swing == o.enemy_swing
            && self.cooldown == o.cooldown
            && self.cycle_ticks == o.cycle_ticks
            && self.counter == o.counter
            && self.player_damage == o.player_damage
            && self.player_hands == o.player_hands
            && self.notice == o.notice
            && self.enemy_definition == o.enemy_definition
            && self.encounter_level == o.encounter_level
            && self.surge_tier == o.surge_tier
            && self.companion_cure_elapsed == o.companion_cure_elapsed
    }
}
impl Eq for Round {}
pub const COMPANION_BATTLE_RECORD_SIZE: usize = 8;
const COMPANION_CURE_THRESHOLD_PERCENT: u16 = 65;
const NOTICES: [&str; 45] = [
    "Sparring started. Space strikes; move to dodge; F stops.",
    "Your strike hits for 20.",
    "Training blade hits for 25.",
    "Your strike misses: target out of reach.",
    "Practice won. F starts again with current HP.",
    "Scout's strike hits for 12.",
    "You dodged Scout's strike.",
    "Scout winds up a strike. Move out of reach to dodge.",
    "Downed. R returns to spawn with full HP.",
    "Training salve restores HP (up to 30).",
    "Practice stopped. Injuries persist; H rests.",
    "Dialogue stopped practice.",
    "Your trained strike hits.",
    "Practice won. Training progress recorded.",
    "Practice won. Training level increased!",
    "Rival engages. Space strikes; flee beyond its home to escape.",
    "Rival's strike hits for 14.",
    "Rival winds up a strike. Move out of reach to dodge.",
    "Rival defeated. Training progress recorded.",
    "Rival defeated. Training level increased!",
    "Rival disengaged and is returning home.",
    "You dodged Rival's strike.",
    "Brace blocks Scout: 6 damage.",
    "Brace blocks Rival: 7 damage.",
    "Spark hits for 35.",
    "Ember hits for 25.",
    "Practice won. Job EXP recorded.",
    "Practice won. Job level increased!",
    "Rival defeated. Job EXP recorded.",
    "Rival defeated. Job level increased!",
    "Stone hits for 15.",
    "Poison damages the target.",
    "Enemy engaged. Move beyond its home to escape.",
    "Enemy strike hits for 8.",
    "Enemy winds up a strike. Move out of reach to dodge.",
    "You dodged the enemy strike.",
    "Brace blocks enemy: 4 damage.",
    "Enemy defeated. Job EXP recorded.",
    "Enemy defeated. Job level increased!",
    "Enemy defeated. Training progress recorded.",
    "Enemy defeated. Training level increased!",
    "Enemy encounter stopped; recovering at home.",
    "Enemy strike hits.",
    "Brace reduces the enemy strike.",
    "Enemy attacks a companion.",
];
impl Default for Round {
    fn default() -> Self {
        Self {
            opponent: Opponent::Scout,
            outcome: Outcome::Active,
            player_hp: 100,
            enemy_hp: 60,
            barrier: Default::default(),
            player_swing: None,
            enemy_swing: None,
            cooldown: 0,
            cycle_ticks: 60,
            counter: 60,
            player_damage: 20,
            player_hands: 1,
            notice: "Sparring started. Space strikes; move to dodge; F stops.",
            enemy_definition: None,
            encounter_level: 0,
            surge_tier: 0,
            companion_cure_elapsed: None,
            hp_percent: 0,
            hp_fresh: true,
            skill_recovery: 0,
        }
    }
}
impl Round {
    pub fn for_opponent(opponent: Opponent, player_hp: u16) -> Self {
        let mut r = Self {
            opponent,
            enemy_hp: opponent.max_hp(),
            player_hp,
            ..Self::default()
        };
        if opponent == Opponent::Rival {
            r.notice = NOTICES[15];
        }
        if matches!(opponent, Opponent::Area(_)) {
            r.notice = NOTICES[32];
        }
        r
    }
    pub fn for_career(
        opponent: Opponent,
        player_hp: u16,
        career: crate::jobs::Career,
    ) -> Result<Self, String> {
        let mut round = Self::for_opponent(opponent, player_hp);
        if career.encounters_enabled() {
            let Opponent::Area(id) = opponent else {
                return Err("Campaign encounter requires an area actor.".into());
            };
            let def = crate::enemies::builtin()?.actor(id)?;
            round.enemy_definition = Some(def.reference);
            if def.reference.id == 89 {
                round.barrier = crate::shadow_battle::Barrier::Magic;
            }
            round.enemy_hp = crate::shadow_battle::scaled_hp(id, def.hp);
            if crate::campaign_timing::enabled(career) {
                round.counter = crate::campaign_timing::enemy_recovery(career);
            }
            round.encounter_level = career
                .progress(
                    career.main().ok_or("Missing campaign job")?,
                    crate::job_content::rules_for(career)?,
                )?
                .level;
            // re791: a restaged creature above 75 brings its scaled HP.
            round.enemy_hp = crate::post75::scaled_hp(
                round.enemy_hp,
                def.level,
                crate::post75::scaled_level(def.level, round.encounter_level),
            );
        }
        Ok(round)
    }
    /// re791: the player level this encounter was staged at (0: none).
    pub fn encounter_level(self) -> u8 {
        self.encounter_level
    }
    pub fn for_challenge(
        opponent: Opponent,
        player_hp: u16,
        career: crate::jobs::Career,
        tier: u8,
    ) -> Result<Self, String> {
        let mut round = Self::for_career(opponent, player_hp, career)?;
        let Opponent::Area(id) = opponent else {
            return Err("Challenge encounter requires a bound area actor.".into());
        };
        if !crate::castle_zvahl_challenge::DEMON_KNIGHTS.contains(&id) || !(1..=3).contains(&tier) {
            return Err("Invalid Castle Zvahl challenge actor or tier.".into());
        }
        round.surge_tier = tier;
        round.enemy_hp = round.max_hp();
        Ok(round)
    }
    pub fn surge_tier(self) -> u8 {
        self.surge_tier
    }
    pub fn barrier(self) -> crate::shadow_battle::Barrier {
        self.barrier
    }
    pub(crate) fn set_barrier(&mut self, barrier: crate::shadow_battle::Barrier) {
        self.barrier = barrier;
    }
    fn physical_damage(self, damage: u16) -> u16 {
        if self.barrier == crate::shadow_battle::Barrier::Physical {
            0
        } else {
            damage
        }
    }
    fn magic_damage(self, damage: u16) -> u16 {
        if self.barrier == crate::shadow_battle::Barrier::Magic {
            0
        } else {
            damage
        }
    }
    pub(crate) fn for_bound_enemy(
        opponent: Opponent,
        hp: u16,
        career: crate::jobs::Career,
        reference: crate::enemies::Reference,
    ) -> Result<Self, String> {
        let mut r = Self::for_career(opponent, hp, career)?;
        let def = crate::enemies::builtin()?.resolve(reference)?;
        if r.enemy_reference()
            .is_none_or(|expected| expected.id != reference.id)
        {
            return Err("Staged enemy identity changed; preserve save".into());
        }
        r.enemy_definition = Some(reference);
        r.enemy_hp = crate::post75::scaled_hp(
            crate::shadow_battle::scaled_hp(r.opponent.npc_id(), def.hp),
            def.level,
            crate::post75::scaled_level(def.level, r.encounter_level),
        );
        Ok(r)
    }
    pub fn enemy_reference(self) -> Option<crate::enemies::Reference> {
        self.enemy_definition
    }
    /// The enemy's maximum HP: [`Round::base_max_hp`] at the adopted
    /// session scale (re757; 100 % until adopted).
    pub fn max_hp(self) -> u16 {
        crate::session_rules::scale_hp(self.base_max_hp(), self.hp_percent)
    }
    /// re757: the largest HP a decoded encounter may hold before it adopts
    /// the session's scale (it was saved at some scale up to the largest).
    fn hp_bound(self) -> u16 {
        if self.hp_percent == 0 && self.scalable() {
            crate::session_rules::scale_hp(
                self.base_max_hp(),
                crate::session_rules::ENEMY_HP_RANGE.1,
            )
        } else {
            self.max_hp()
        }
    }
    /// re757: whether the session's enemy HP scale applies: a campaign
    /// encounter with its catalog definition, except the Puppetmaster
    /// trial's mentor and source, whose captured maximum HP is part of
    /// their own validated records.
    fn scalable(self) -> bool {
        self.enemy_definition.is_some()
            && !matches!(
                self.opponent.npc_id(),
                crate::puppetmaster_trial::MENTOR_ACTOR
                    | crate::puppetmaster_trial::acquisition::SOURCE_ACTOR
            )
    }
    /// re757: adopt the session's enemy HP percent once (the host calls it
    /// for every live encounter after each request and tick, and on
    /// restore). A round created in this session at its full base HP starts
    /// at its full scaled HP; any other keeps its HP, never above the new
    /// maximum. At 100 nothing changes.
    pub fn adopt_hp_percent(&mut self, percent: u16) {
        if self.hp_percent != 0 {
            return;
        }
        if !self.scalable() {
            self.hp_percent = 100;
            return;
        }
        let base = self.base_max_hp();
        self.hp_percent = percent.max(1);
        let max = self.max_hp();
        if self.hp_fresh && self.enemy_hp == base {
            self.enemy_hp = max;
        }
        self.enemy_hp = self.enemy_hp.min(max);
    }
    #[cfg(test)]
    fn with_enemy_hp(mut self, hp: u16) -> Self {
        self.enemy_hp = hp;
        self
    }
    /// re809: whether this encounter is against a notorious monster (its
    /// catalog definition is on the notorious profile,
    /// [`crate::enemies::Definition::notorious`]); it adopts the session's
    /// notorious monster HP rate instead of the enemy rate.
    pub fn notorious(self) -> bool {
        self.enemy_definition.is_some_and(|r| {
            crate::enemies::builtin()
                .ok()
                .and_then(|c| c.resolve(r).ok())
                .is_some_and(crate::enemies::Definition::notorious)
        })
    }
    /// re757: forget the adopted scale, as a decoded round has none (a
    /// restore adopts the session's scale again: its HP is kept, never above
    /// the new maximum).
    pub fn readopt_hp_percent(&mut self) {
        self.hp_percent = 0;
        self.hp_fresh = false;
    }
    /// re757: the adopted percent (0 = not adopted).
    pub fn hp_percent(self) -> u16 {
        self.hp_percent
    }
    /// The catalog's maximum HP (with a battlefield boss's share and a
    /// challenge tier), before the session's scale.
    pub fn base_max_hp(self) -> u16 {
        let base = self.enemy_definition.map_or_else(
            || self.opponent.max_hp(),
            |r| {
                let d = crate::enemies::builtin()
                    .expect("validated catalog")
                    .resolve(r)
                    .expect("validated enemy revision");
                // re791: identity at or below 75 (see `post75::scaled_hp`).
                crate::post75::scaled_hp(
                    d.hp,
                    d.level,
                    crate::post75::scaled_level(d.level, self.encounter_level),
                )
            },
        );
        // Gate N4: a battlefield boss's fighting HP share.
        let base = crate::shadow_battle::scaled_hp(self.opponent.npc_id(), base);
        if self.surge_tier == 0 {
            base
        } else {
            crate::castle_zvahl_challenge::scaled_hp(self.opponent.npc_id(), self.surge_tier, base)
                .unwrap_or(base)
        }
    }
    pub(crate) fn enemy_base_damage(self) -> u16 {
        self.enemy_damage()
    }
    fn enemy_damage(self) -> u16 {
        let base = self.enemy_definition.map_or_else(
            || self.opponent.damage(),
            |r| {
                crate::enemies::builtin()
                    .expect("validated catalog")
                    .resolve(r)
                    .expect("validated enemy revision")
                    .damage
            },
        );
        if self.surge_tier == 0 {
            base
        } else {
            crate::castle_zvahl_challenge::scaled_damage(
                self.opponent.npc_id(),
                self.surge_tier,
                base,
            )
            .unwrap_or(base)
        }
    }
    pub fn reward(self) -> u32 {
        self.enemy_definition.map_or_else(
            || crate::job_content::victory_xp(self.opponent),
            |r| {
                crate::enemies::builtin()
                    .expect("validated catalog")
                    .resolve(r)
                    .expect("validated enemy revision")
                    .reward(self.encounter_level)
            },
        )
    }
    /// The existing casting interruption, exposed for an actually landed sleep.
    /// Preserve paid player work and bound native recovery to this Round's policy.
    pub(crate) fn interrupt_enemy_swing(&mut self, recovery: u16) -> bool {
        if self.active() && self.enemy_swing.take().is_some() {
            self.counter = recovery.clamp(1, self.authored_recovery_ceiling());
            true
        } else {
            false
        }
    }
    fn authored_recovery_ceiling(&self) -> u16 {
        let legacy = crate::campaign_timing::STARTER_ENEMY_ATTACK_ROUND_TICKS - 30;
        if self.opponent.npc_id() == crate::puppetmaster_trial::MENTOR_ACTOR
            && self.enemy_reference().is_some_and(|reference| {
                Some(reference) == crate::puppetmaster_trial_runtime::owner_reference().ok()
            })
        {
            legacy.max(crate::puppetmaster_trial_runtime::OWNER_CYCLE.saturating_sub(30))
        } else {
            legacy
        }
    }
    pub fn validate_career(self, career: crate::jobs::Career) -> Result<(), String> {
        if self.enemy_definition.is_some() != career.encounters_enabled() {
            return Err("Encounter definition does not match saved career rules.".into());
        }
        // The new authored mentor has a separately versioned H2H cadence.
        // Earlier actors/references retain their exact campaign bound; the
        // enclosing137 validator also authenticates the actual paid instance.
        let recovery = if career.solo_trial()
            && career.main() == Some(crate::jobs::Job::Puppetmaster)
            && self.opponent.npc_id() == crate::puppetmaster_trial::MENTOR_ACTOR
            && self.enemy_reference() == Some(crate::puppetmaster_trial_runtime::owner_reference()?)
        {
            crate::campaign_timing::enemy_recovery(career)
                .max(crate::puppetmaster_trial_runtime::OWNER_CYCLE.saturating_sub(30))
        } else {
            crate::campaign_timing::enemy_recovery(career)
        };
        if self.counter > recovery {
            return Err("Enemy recovery exceeds the saved campaign cadence.".into());
        }
        if career.encounters_enabled() {
            let level = career
                .progress(
                    career.main().ok_or("Missing campaign job")?,
                    crate::job_content::rules_for(career)?,
                )?
                .level;
            if self.active() && self.encounter_level != level {
                return Err("Active encounter has a different character level.".into());
            }
        }
        Ok(())
    }
    pub fn validate(&self) -> Result<(), String> {
        self.validate_for_cap(100)
    }
    pub fn validate_for_cap(&self, cap: u16) -> Result<(), String> {
        if self.barrier != crate::shadow_battle::Barrier::None
            && self.enemy_definition.is_none_or(|r| r.id != 89)
        {
            return Err("Immunity without the Shadow Lord first form".into());
        }
        if let Some(reference) = self.enemy_definition {
            let definition = crate::enemies::builtin()?.resolve(reference)?;
            if !matches!(self.opponent, Opponent::Area(id) if crate::enemies::builtin()?.actor(id)?.reference.id == definition.reference.id)
                || !(1..=crate::campaign::EARNED_LEVEL_LIMIT).contains(&self.encounter_level)
            {
                return Err(
                    "Saved encounter differs from its actor binding or level range.".into(),
                );
            }
        } else if self.encounter_level != 0 {
            return Err("Legacy encounter has campaign level data.".into());
        }
        if self.surge_tier > 0
            && (self.enemy_definition.is_none()
                || !crate::castle_zvahl_challenge::DEMON_KNIGHTS.contains(&self.opponent.npc_id())
                || !(1..=3).contains(&self.surge_tier))
        {
            return Err("Invalid challenge-only enemy scaling.".into());
        }
        let counter_ceiling = self.authored_recovery_ceiling();
        if matches!(self.opponent, Opponent::Area(id) if id <= 3)
            || cap == 0
            || cap > crate::resources::MAX_RESOURCE
            || self.player_hp > cap
            || self.enemy_hp > self.hp_bound()
            || !(crate::weapon_timing::valid_cycle(self.cycle_ticks)
                || self.player_hands == 2
                    && crate::weapon_timing::puppetmaster_pair_cycle(self.cycle_ticks))
            || self.cooldown > self.cycle_ticks
            || self.counter > counter_ceiling
            // A campaign encounter's strike can be below 20 (a roster job's
            // low unarmed row at a low level: a level-5 Bard strikes for 10).
            || !(if self.enemy_definition.is_some() {
                1..=999
            } else {
                20..=39
            })
            .contains(&self.player_damage)
            || !matches!(self.player_hands, 1 | 2)
            || (self.player_hands == 2 && !crate::hand_to_hand::pair_cycle(self.cycle_ticks))
            || self.companion_cure_elapsed.is_some_and(|elapsed| {
                elapsed >= crate::spellbook::Spell::Cure.definition().casting_ticks
            })
            || self
                .player_swing
                .is_some_and(|n| n >= 30 || self.cooldown != self.cycle_ticks - n)
            || self
                .enemy_swing
                .is_some_and(|n| n >= 30 || self.counter != 0)
            || (self.enemy_definition.is_none() && NOTICES[42..].contains(&self.notice))
            || !NOTICES.contains(&self.notice)
        {
            return Err("Invalid saved practice timing/health/event.".into());
        }
        let valid = match self.outcome {
            Outcome::Active => {
                self.player_hp > 0
                    && self.enemy_hp > 0
                    && (self.counter == 0) == self.enemy_swing.is_some()
            }
            Outcome::Won => self.player_hp > 0 && self.enemy_hp == 0,
            Outcome::Lost => self.player_hp == 0 && self.enemy_hp > 0,
            Outcome::Stopped => self.player_hp > 0 && self.enemy_hp > 0,
        };
        if !valid
            || (!self.active() && (self.player_swing.is_some() || self.enemy_swing.is_some()))
            || (!self.active() && self.companion_cure_elapsed.is_some())
        {
            return Err("Invalid saved practice outcome.".into());
        }
        Ok(())
    }
    pub fn requires_real_cast_rules(&self) -> bool {
        self.notice == NOTICES[30]
    }
    pub fn requires_dagger_rules(&self) -> bool {
        self.notice == NOTICES[31]
    }
    pub fn requires_resource_rules(&self) -> bool {
        NOTICES[26..31].contains(&self.notice) || NOTICES[37..39].contains(&self.notice)
    }
    /// The round as a save holds it while a kept main weapon is held: the
    /// main file keeps the empty hand (`inventory::Bag::split_beside`), so
    /// no swing of the weapon is pending and the recovery is the empty
    /// hand's least (60 ticks). ENGINE-AUTHORED: after Continue the next
    /// swing comes within a second and takes the weapon's own cycle again.
    pub fn without_kept_weapon(self) -> Self {
        let mut r = self;
        r.player_swing = None;
        r.cycle_ticks = 60;
        r.cooldown = r.cooldown.min(60);
        r
    }
    pub fn validate_loadout(&self, damage: u16) -> Result<(), String> {
        self.validate_loadout_for_cap(damage, 100)
    }
    pub fn validate_loadout_for_cap(&self, damage: u16, cap: u16) -> Result<(), String> {
        self.validate_for_cap(cap)?;
        if self.player_swing.is_some() && self.player_damage != damage {
            return Err("Saved swing does not match equipped weapon.".into());
        }
        Ok(())
    }
    /// Own fixed-size persistence block. Zero block is no round, not a client intent.
    pub fn encode_saved(round: Option<Self>) -> [u8; 32] {
        let mut bytes = [0; 32];
        if let Some(r) = round {
            let values = [
                1,
                match r.outcome {
                    Outcome::Active => 0,
                    Outcome::Won => 1,
                    Outcome::Lost => 2,
                    Outcome::Stopped => 3,
                },
                r.player_hp,
                r.enemy_hp,
                r.player_swing.unwrap_or(u16::MAX),
                r.enemy_swing.unwrap_or(u16::MAX),
                r.cooldown,
                r.counter,
                r.player_damage,
                NOTICES
                    .iter()
                    .position(|s| *s == r.notice)
                    .unwrap_or(usize::MAX) as u16,
            ];
            bytes[20..22].copy_from_slice(&r.opponent.tag().to_le_bytes());
            bytes[26..30].copy_from_slice(&r.opponent.area_id().to_le_bytes());
            bytes[30..32].copy_from_slice(&u16::from(r.encounter_level).to_le_bytes());
            if r.cycle_ticks != 60 {
                bytes[22..24].copy_from_slice(&r.cycle_ticks.to_le_bytes());
            }
            if r.player_hands == 2 {
                bytes[24..26].copy_from_slice(&2u16.to_le_bytes());
            }
            bytes[24..26].copy_from_slice(
                &((u16::from(r.barrier as u8) * 4)
                    | if r.player_hands == 2 { 2 } else { 0 }
                    | (u16::from(r.surge_tier) << 6))
                    .to_le_bytes(),
            );
            for (i, v) in values.into_iter().enumerate() {
                bytes[i * 2..i * 2 + 2].copy_from_slice(&v.to_le_bytes());
            }
        }
        bytes
    }
    pub fn decode_saved(bytes: &[u8]) -> Result<Option<Self>, String> {
        Self::decode_saved_for_cap(bytes, 100)
    }
    pub fn decode_saved_for_cap(bytes: &[u8], cap: u16) -> Result<Option<Self>, String> {
        Self::decode_saved_with_timing(bytes, cap, false)
    }
    pub fn decode_saved_with_timing(
        bytes: &[u8],
        cap: u16,
        timing: bool,
    ) -> Result<Option<Self>, String> {
        Self::decode_saved_with_equipment(bytes, cap, timing, false)
    }
    pub fn decode_saved_with_equipment(
        bytes: &[u8],
        cap: u16,
        timing: bool,
        hand_to_hand: bool,
    ) -> Result<Option<Self>, String> {
        Self::decode_saved_with_area(bytes, cap, timing, hand_to_hand, false)
    }
    pub fn decode_saved_with_area(
        bytes: &[u8],
        cap: u16,
        timing: bool,
        hand_to_hand: bool,
        area: bool,
    ) -> Result<Option<Self>, String> {
        Self::decode_saved_with_definition(bytes, cap, timing, hand_to_hand, area, None)
    }
    pub fn decode_saved_with_definition(
        bytes: &[u8],
        cap: u16,
        timing: bool,
        hand_to_hand: bool,
        area: bool,
        enemy_definition: Option<crate::enemies::Reference>,
    ) -> Result<Option<Self>, String> {
        if bytes.len() != 32 {
            return Err("Invalid practice record size.".into());
        }
        if bytes == [0; 32] {
            if enemy_definition.is_some() {
                return Err("Enemy definition without a saved encounter.".into());
            }
            return Ok(None);
        }
        let v = |i: usize| u16::from_le_bytes(bytes[i * 2..i * 2 + 2].try_into().unwrap());
        if (hand_to_hand && !timing)
            || v(0) != 1
            || (if area {
                (!hand_to_hand && v(12) & 3 != 0)
                    || !(if enemy_definition.is_some_and(|r| r.id == 89) {
                        matches!(v(12) & 0x3f, 0 | 2 | 4 | 6 | 8 | 10)
                    } else {
                        matches!(v(12) & 0x3f, 0 | 2)
                    })
                    || (enemy_definition.is_none() && v(15) != 0)
                    || (enemy_definition.is_some()
                        && !(1..=u16::from(crate::campaign::EARNED_LEVEL_LIMIT)).contains(&v(15)))
            } else if hand_to_hand {
                !matches!(v(12), 0 | 2) || bytes[26..] != [0; 6]
            } else if timing {
                bytes[24..] != [0; 8]
            } else {
                bytes[22..] != [0; 10]
            })
        {
            return Err("Invalid practice flags/reserved bytes.".into());
        }
        let outcome = match v(1) {
            0 => Outcome::Active,
            1 => Outcome::Won,
            2 => Outcome::Lost,
            3 => Outcome::Stopped,
            _ => return Err("Unknown practice outcome.".into()),
        };
        let swing = |v| if v == u16::MAX { None } else { Some(v) };
        let round = Self {
            enemy_definition,
            surge_tier: (v(12) >> 6) as u8,
            encounter_level: v(15) as u8,
            companion_cure_elapsed: None,
            hp_percent: 0,
            hp_fresh: false,
            skill_recovery: 0,
            opponent: Opponent::decode_target(
                v(10),
                u32::from_le_bytes(bytes[26..30].try_into().unwrap()),
                area,
            )?,
            outcome,
            player_hp: v(2),
            enemy_hp: v(3),
            barrier: crate::shadow_battle::Barrier::decode((v(12) & 0x3f) >> 2)?,
            player_swing: swing(v(4)),
            enemy_swing: swing(v(5)),
            cooldown: v(6),
            cycle_ticks: if timing && v(11) != 0 { v(11) } else { 60 },
            counter: v(7),
            player_damage: v(8),
            player_hands: if hand_to_hand && v(12) & 0x3f == 2 {
                2
            } else {
                1
            },
            notice: *NOTICES
                .get(v(9) as usize)
                .ok_or("Unknown practice event.")?,
        };
        if (!area || !matches!(round.opponent, Opponent::Area(_))) && v(9) >= 32 {
            return Err("Area event requires area encounter format.".into());
        }
        round.validate_for_cap(cap)?;
        Ok(Some(round))
    }
    pub fn active(&self) -> bool {
        self.outcome == Outcome::Active
    }
    pub fn companion_cure_cast_elapsed(&self) -> Option<u16> {
        self.companion_cure_elapsed
    }
    /// Healer companion AI uses the same 60 Hz Cure cast/recast data as player
    /// Cure. The threshold and resource pool are explicit offline companion
    /// policy; they do not alter the player's spell timers or MP.
    pub fn tick_companion_cure(
        &mut self,
        active_healer: bool,
        healer_mp: u16,
        healer_cure_ready: bool,
        player_hp: u16,
        player_hp_cap: u16,
    ) -> [bool; 2] {
        let mut events = [false; 2];
        if !self.active() || !active_healer {
            return events;
        }
        if let Some(elapsed) = &mut self.companion_cure_elapsed {
            *elapsed += 1;
            if *elapsed == crate::spellbook::Spell::Cure.definition().casting_ticks {
                self.companion_cure_elapsed = None;
                events[1] = true;
            }
        } else if player_hp_cap > 0
            && u32::from(player_hp) * 100
                <= u32::from(player_hp_cap) * u32::from(COMPANION_CURE_THRESHOLD_PERCENT)
            && healer_mp >= crate::spellbook::Spell::Cure.definition().mp
            && healer_cure_ready
        {
            self.companion_cure_elapsed = Some(0);
            events[0] = true;
        }
        events
    }
    /// Version42 save extension. The base 32-byte encounter layout remains
    /// byte-for-byte stable for all existing saves.
    pub fn encode_companion_cast(self, active_healer: bool) -> [u8; COMPANION_BATTLE_RECORD_SIZE] {
        let mut bytes = [0; COMPANION_BATTLE_RECORD_SIZE];
        if active_healer && self.active() {
            bytes[0] = 2;
            bytes[1..3].copy_from_slice(
                &self
                    .companion_cure_elapsed
                    .unwrap_or(u16::MAX)
                    .to_le_bytes(),
            );
        }
        bytes
    }
    /// Writer for the short-lived Save41 layout, retained for explicit
    /// migration tests and old-save conversion.
    pub fn encode_legacy_companion_battle(
        self,
        active_healer: bool,
        healer_mp: u16,
        healer_cure_recast: u16,
    ) -> [u8; COMPANION_BATTLE_RECORD_SIZE] {
        let mut bytes = [0; COMPANION_BATTLE_RECORD_SIZE];
        if active_healer && self.active() {
            bytes[0] = 1;
            bytes[1..3].copy_from_slice(&healer_mp.to_le_bytes());
            bytes[3..5].copy_from_slice(&healer_cure_recast.to_le_bytes());
            bytes[5..7].copy_from_slice(
                &self
                    .companion_cure_elapsed
                    .unwrap_or(u16::MAX)
                    .to_le_bytes(),
            );
        }
        bytes
    }
    pub fn restore_legacy_companion_battle(
        &mut self,
        bytes: &[u8],
        active_healer: bool,
    ) -> Result<(u16, u16), String> {
        if bytes.len() != COMPANION_BATTLE_RECORD_SIZE {
            return Err("Invalid companion battle record size.".into());
        }
        if bytes == [0; COMPANION_BATTLE_RECORD_SIZE] {
            return Ok((crate::party::HEALER_MP_CAP, 0));
        }
        if !active_healer || !self.active() || bytes[0] != 1 || bytes[7] != 0 {
            return Err("Companion battle state has no active healer encounter.".into());
        }
        let mp = u16::from_le_bytes(bytes[1..3].try_into().unwrap());
        let recast = u16::from_le_bytes(bytes[3..5].try_into().unwrap());
        let elapsed = u16::from_le_bytes(bytes[5..7].try_into().unwrap());
        let elapsed = (elapsed != u16::MAX).then_some(elapsed);
        let cure = crate::spellbook::Spell::Cure.definition();
        if mp > crate::party::HEALER_MP_CAP
            || recast > cure.recast_ticks
            || elapsed.is_some_and(|n| n >= cure.casting_ticks)
            || (elapsed.is_some() && recast > cure.recast_ticks)
        {
            return Err("Invalid companion MP, cast phase or recast.".into());
        }
        self.companion_cure_elapsed = elapsed;
        Ok((mp, recast))
    }
    pub fn restore_companion_cast(
        &mut self,
        bytes: &[u8],
        active_healer: bool,
    ) -> Result<(), String> {
        if bytes.len() != COMPANION_BATTLE_RECORD_SIZE {
            return Err("Invalid companion battle record size.".into());
        }
        if bytes == [0; COMPANION_BATTLE_RECORD_SIZE] {
            return Ok(());
        }
        if !active_healer || !self.active() || bytes[0] != 2 || bytes[3..].iter().any(|b| *b != 0) {
            return Err("Companion cast state has no active healer encounter.".into());
        }
        let elapsed = u16::from_le_bytes(bytes[1..3].try_into().unwrap());
        let elapsed = (elapsed != u16::MAX).then_some(elapsed);
        if elapsed.is_some_and(|n| n >= crate::spellbook::Spell::Cure.definition().casting_ticks) {
            return Err("Invalid companion Cure cast phase.".into());
        }
        self.companion_cure_elapsed = elapsed;
        Ok(())
    }
    pub fn hands(&self) -> u16 {
        self.player_hands
    }
    /// The next player impact in this saved swing is its initial strike.
    /// Hand pairs land at elapsed ticks 15 and 21; only tick 15 is initial.
    pub(crate) fn next_player_strike_is_initial(&self) -> bool {
        self.player_swing == Some(14)
    }
    #[cfg(test)]
    pub fn attack(&mut self) -> bool {
        self.attack_with_damage(20)
    }
    /// Consume only completed ordinary recovery authenticated by the separate
    /// tempo receipt. Never reset pose, hands, damage, companion casts or TP.
    pub(crate) fn tempo_finish_recovery(&mut self, cycle: u16, remaining: u16, hands: u16) -> bool {
        if self.cycle_ticks != cycle
            || self.cooldown != remaining
            || self.player_hands != hands
            || self.player_swing.is_some()
        {
            return false;
        }
        self.cooldown = 0;
        true
    }
    pub fn attack_with_damage(&mut self, damage: u16) -> bool {
        self.attack_with_timing(damage, 60)
    }
    pub fn attack_with_timing(&mut self, damage: u16, cycle: u16) -> bool {
        self.attack_with_hands(damage, cycle, 1)
    }
    pub fn attack_with_hands(&mut self, damage: u16, cycle: u16, hands: u16) -> bool {
        if !self.active()
            || self.cooldown > 0
            || !(crate::weapon_timing::valid_cycle(cycle)
                || hands == 2 && crate::weapon_timing::puppetmaster_pair_cycle(cycle))
            || !matches!(hands, 1 | 2)
            || (hands == 2 && !crate::hand_to_hand::pair_cycle(cycle))
        {
            return false;
        }
        self.player_damage = damage;
        self.player_hands = hands;
        self.player_swing = Some(0);
        self.cycle_ticks = cycle;
        self.cooldown = cycle;
        true
    }
    /// Applies an extra ordinary player strike already resolved by the caller.
    /// Used by the earned Double Attack and Counter traits: the authority rolls
    /// the authored chance on the saved stream and hands the resolved damage in.
    /// Returns the damage actually dealt, or 0 once the round is not active.
    pub fn apply_extra_damage(&mut self, damage: u16) -> u16 {
        if !self.active() || damage == 0 {
            return 0;
        }
        let before = self.enemy_hp;
        self.enemy_hp = self.enemy_hp.saturating_sub(self.physical_damage(damage));
        if self.enemy_hp == 0 {
            self.finish(Outcome::Won);
        }
        before - self.enemy_hp
    }
    /// Companion impacts share terminal enemy state and victory attribution.
    pub(crate) fn support_damage(&mut self, damage: u16) -> u16 {
        if !self.active() {
            return 0;
        }
        let before = self.enemy_hp;
        self.enemy_hp = self.enemy_hp.saturating_sub(self.physical_damage(damage));
        if self.enemy_hp == 0 {
            self.finish(Outcome::Won);
        }
        before - self.enemy_hp
    }
    pub(crate) fn support_magic_damage(&mut self, damage: u16) -> u16 {
        if !self.active() {
            return 0;
        }
        let before = self.enemy_hp;
        self.enemy_hp = self.enemy_hp.saturating_sub(self.magic_damage(damage));
        if self.enemy_hp == 0 {
            self.finish(Outcome::Won)
        }
        before - self.enemy_hp
    }
    pub fn spark(&mut self) -> bool {
        if !self.active() {
            return false;
        }
        self.enemy_hp = self.enemy_hp.saturating_sub(self.magic_damage(35));
        self.notice = "Spark hits for 35.";
        if self.enemy_hp == 0 {
            self.finish(Outcome::Won);
        }
        true
    }
    pub fn ember(&mut self) -> bool {
        if !self.active() {
            return false;
        }
        self.enemy_hp = self.enemy_hp.saturating_sub(self.magic_damage(25));
        self.notice = "Ember hits for 25.";
        if self.enemy_hp == 0 {
            self.finish(Outcome::Won);
        }
        true
    }
    pub(crate) fn elemental_spell(&mut self, damage: u16) -> bool {
        if !self.active() {
            return false;
        }
        self.enemy_hp = self.enemy_hp.saturating_sub(self.magic_damage(damage));
        // Typed battle feed reports spell damage. Keep the existing canonical
        // notice instead of emitting text the immutable saved-notice table cannot decode.
        if self.enemy_hp == 0 {
            self.finish(Outcome::Won);
        }
        true
    }
    pub fn stone(&mut self) -> bool {
        if !self.active() {
            return false;
        }
        self.enemy_hp = self
            .enemy_hp
            .saturating_sub(self.magic_damage(crate::spellbook::STONE_STARTER_DAMAGE));
        self.notice = NOTICES[30];
        if self.enemy_hp == 0 {
            self.finish(Outcome::Won);
        }
        true
    }
    #[cfg(test)]
    pub(crate) fn combo_checked(&mut self, damage: u16, hits: [bool; 3]) -> [Option<u16>; 3] {
        self.weapon_skill::<3>(damage, hits)
    }
    #[cfg(test)]
    pub(crate) fn fast_blade_checked(&mut self, damage: u16, hits: [bool; 2]) -> [Option<u16>; 2] {
        self.weapon_skill::<2>(damage, hits)
    }
    /// Status damage shares terminal outcome handling, without resetting melee recovery.
    pub(crate) fn poison(&mut self, damage: u16) -> Option<u16> {
        if !self.active() {
            return None;
        }
        let before = self.enemy_hp;
        self.enemy_hp = self.enemy_hp.saturating_sub(self.magic_damage(damage));
        self.notice = NOTICES[31];
        if self.enemy_hp == 0 {
            self.finish(Outcome::Won);
        }
        Some(before - self.enemy_hp)
    }
    #[cfg(test)]
    fn weapon_skill<const N: usize>(
        &mut self,
        damage: u16,
        accuracy: [bool; N],
    ) -> [Option<u16>; N] {
        self.weapon_skill_resolved(|| None, damage, accuracy)
    }
    /// Resolve only a live, successful, unblocked hit. Historical callers keep
    /// their exact flat damage; the new context supplies the shared calculation.
    #[cfg(test)]
    pub(crate) fn weapon_skill_resolved<const N: usize>(
        &mut self,
        resolve: impl FnMut() -> Option<u16>,
        damage: u16,
        accuracy: [bool; N],
    ) -> [Option<u16>; N] {
        self.weapon_skill_resolved_with_impact(resolve, damage, accuracy, |_, _| {})
    }
    /// Runs a source-neutral callback once per actual, HP-clamped WS hit.
    pub(crate) fn weapon_skill_resolved_with_impact<const N: usize>(
        &mut self,
        mut resolve: impl FnMut() -> Option<u16>,
        damage: u16,
        accuracy: [bool; N],
        mut impact: impl FnMut(&mut Self, &mut u16),
    ) -> [Option<u16>; N] {
        let mut hits = [None; N];
        for (i, hit) in hits.iter_mut().enumerate() {
            if self.enemy_hp == 0 {
                break;
            }
            let before = self.enemy_hp;
            if accuracy[i] && self.barrier != crate::shadow_battle::Barrier::Physical {
                self.enemy_hp = self.enemy_hp.saturating_sub(resolve().unwrap_or(damage));
            }
            let mut amount = before - self.enemy_hp;
            impact(self, &mut amount);
            *hit = Some(amount);
        }
        self.skill_recovery = WEAPON_SKILL_RECOVERY;
        // A swing under way still lands and keeps its own cycle.
        if self.player_swing.is_none() {
            self.cycle_ticks = 60;
            self.player_hands = 1;
            self.cooldown = 60;
        }
        self.notice = "Your trained strike hits.";
        if self.enemy_hp == 0 {
            self.finish(Outcome::Won);
        }
        hits
    }
    /// Ticks until the player may use the next weapon skill.
    pub fn skill_recovery(self) -> u16 {
        self.skill_recovery
    }
    pub(crate) fn carry_player_from(&mut self, previous: Self) {
        self.skill_recovery = previous.skill_recovery;
        self.player_hp = previous.player_hp;
        self.player_damage = previous.player_damage;
        self.player_hands = previous.player_hands;
        self.cooldown = previous.cooldown;
        self.cycle_ticks = previous.cycle_ticks;
        self.companion_cure_elapsed = previous.companion_cure_elapsed;
    }
    pub(crate) fn park_player(&mut self) {
        self.skill_recovery = 0;
        self.player_swing = None;
        self.cooldown = 0;
        self.cycle_ticks = 60;
        self.player_damage = 20;
        self.player_hands = 1;
        self.companion_cure_elapsed = None;
    }
    /// The character's level as a battlefield's cap puts it on or takes it
    /// off, and their HP under it.
    pub(crate) fn hold_level(&mut self, career: crate::jobs::Career, hp: u16) {
        if self.active() {
            let hp = self.player_hp.min(hp);
            // A career without the level's rules keeps the round's own.
            let _ = self.sync_character(career, hp);
        }
    }
    pub fn sync_character(&mut self, career: crate::jobs::Career, hp: u16) -> Result<(), String> {
        self.player_hp = hp;
        if self.enemy_definition.is_some() {
            self.encounter_level = career
                .progress(
                    career.main().ok_or("Missing campaign job")?,
                    crate::job_content::rules_for(career)?,
                )?
                .level;
        }
        if hp == 0 && self.active() {
            self.finish(Outcome::Lost);
        }
        Ok(())
    }

    pub fn finish(&mut self, outcome: Outcome) {
        self.outcome = outcome;
        self.player_swing = None;
        self.enemy_swing = None;
        self.companion_cure_elapsed = None;
    }
    pub fn tick(&mut self, reachable: bool) {
        self.tick_braced(reachable, false);
    }
    pub fn tick_braced(&mut self, reachable: bool, braced: bool) {
        self.tick_events(reachable, braced);
    }
    /// Emits only impacts resolved on this tick; terminal rounds never replay them.
    pub fn tick_events(&mut self, reachable: bool, braced: bool) -> [Option<Strike>; 2] {
        self.tick_events_with_enemy_recovery(reachable, braced, 60)
    }
    pub(crate) fn tick_events_with_enemy_recovery(
        &mut self,
        reachable: bool,
        braced: bool,
        enemy_recovery: u16,
    ) -> [Option<Strike>; 2] {
        self.tick_events_with_target(reachable, braced, enemy_recovery, true)
    }
    pub(crate) fn tick_events_with_target(
        &mut self,
        reachable: bool,
        braced: bool,
        enemy_recovery: u16,
        incoming_to_player: bool,
    ) -> [Option<Strike>; 2] {
        self.tick_events_with_actor_targets(
            reachable,
            reachable,
            braced,
            enemy_recovery,
            incoming_to_player,
        )
    }
    pub(crate) fn tick_events_with_actor_targets(
        &mut self,
        reachable: bool,
        incoming_reachable: bool,
        braced: bool,
        enemy_recovery: u16,
        incoming_to_player: bool,
    ) -> [Option<Strike>; 2] {
        self.tick_events_with_casting(
            reachable,
            incoming_reachable,
            braced,
            enemy_recovery,
            incoming_to_player,
            false,
        )
    }
    pub(crate) fn tick_events_with_casting(
        &mut self,
        reachable: bool,
        incoming_reachable: bool,
        braced: bool,
        enemy_recovery: u16,
        incoming_to_player: bool,
        casting: bool,
    ) -> [Option<Strike>; 2] {
        self.tick_armored_events(
            reachable,
            incoming_reachable,
            braced,
            enemy_recovery,
            (incoming_to_player, 0),
            casting,
        )
    }
    pub(crate) fn tick_armored_events(
        &mut self,
        reachable: bool,
        incoming_reachable: bool,
        braced: bool,
        enemy_recovery: u16,
        incoming: (bool, u16),
        casting: bool,
    ) -> [Option<Strike>; 2] {
        self.tick_accuracy_events(
            reachable,
            incoming_reachable,
            braced,
            enemy_recovery,
            incoming,
            casting,
            ([true; 2], true),
        )
    }
    // Extend the immutable legacy tick contract with per-impact accuracy checks.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_accuracy_events(
        &mut self,
        reachable: bool,
        incoming_reachable: bool,
        braced: bool,
        enemy_recovery: u16,
        incoming: (bool, u16),
        casting: bool,
        accuracy: ([bool; 2], bool),
    ) -> [Option<Strike>; 2] {
        self.tick_job_events(
            reachable,
            incoming_reachable,
            braced,
            enemy_recovery,
            incoming,
            casting,
            accuracy,
            100,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_job_events(
        &mut self,
        reachable: bool,
        incoming_reachable: bool,
        braced: bool,
        enemy_recovery: u16,
        incoming: (bool, u16),
        casting: bool,
        accuracy: ([bool; 2], bool),
        physical_percent: u16,
    ) -> [Option<Strike>; 2] {
        self.tick_control_events(
            reachable,
            incoming_reachable,
            braced,
            enemy_recovery,
            incoming,
            casting,
            accuracy,
            physical_percent,
            100,
            false,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_control_events(
        &mut self,
        reachable: bool,
        incoming_reachable: bool,
        braced: bool,
        enemy_recovery: u16,
        incoming: (bool, u16),
        casting: bool,
        accuracy: ([bool; 2], bool),
        physical_percent: u16,
        enemy_percent: u16,
        enemy_paused: bool,
    ) -> [Option<Strike>; 2] {
        self.tick_duel_events(
            reachable,
            incoming_reachable,
            braced,
            enemy_recovery,
            incoming,
            casting,
            accuracy,
            physical_percent,
            enemy_percent,
            enemy_paused,
            1,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_duel_events(
        &mut self,
        reachable: bool,
        incoming_reachable: bool,
        braced: bool,
        enemy_recovery: u16,
        incoming: (bool, u16),
        casting: bool,
        accuracy: ([bool; 2], bool),
        physical_percent: u16,
        enemy_percent: u16,
        enemy_paused: bool,
        enemy_hands: u8,
    ) -> [Option<Strike>; 2] {
        self.tick_absorbing_events(
            reachable,
            incoming_reachable,
            braced,
            enemy_recovery,
            incoming,
            casting,
            accuracy,
            physical_percent,
            enemy_percent,
            enemy_paused,
            enemy_hands,
            |n| n,
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_absorbing_events(
        &mut self,
        reachable: bool,
        incoming_reachable: bool,
        braced: bool,
        enemy_recovery: u16,
        incoming: (bool, u16),
        casting: bool,
        accuracy: ([bool; 2], bool),
        physical_percent: u16,
        enemy_percent: u16,
        enemy_paused: bool,
        enemy_hands: u8,
        absorb: impl FnMut(u16) -> u16,
    ) -> [Option<Strike>; 2] {
        self.tick_resolved_events(
            reachable,
            incoming_reachable,
            braced,
            enemy_recovery,
            incoming,
            casting,
            accuracy,
            physical_percent,
            enemy_percent,
            enemy_paused,
            enemy_hands,
            |_, n| n,
            absorb,
        )
    }
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_resolved_events_paused(
        &mut self,
        reachable: bool,
        incoming_reachable: bool,
        braced: bool,
        enemy_recovery: u16,
        incoming: (bool, u16),
        casting: bool,
        accuracy: ([bool; 2], bool),
        physical_percent: u16,
        enemy_percent: u16,
        enemy_paused: bool,
        enemy_hands: u8,
        player_paused: bool,
        resolve: impl FnMut(bool, u16) -> u16,
        absorb: impl FnMut(u16) -> u16,
    ) -> [Option<Strike>; 2] {
        let cooldown = self.cooldown;
        let swing = if player_paused {
            self.player_swing.take()
        } else {
            None
        };
        let events = self.tick_resolved_events(
            reachable,
            incoming_reachable,
            braced,
            enemy_recovery,
            incoming,
            casting,
            accuracy,
            physical_percent,
            enemy_percent,
            enemy_paused,
            enemy_hands,
            resolve,
            absorb,
        );
        if player_paused && self.active() {
            self.player_swing = swing;
            self.cooldown = cooldown;
        }
        events
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_resolved_events_paused_with_impact(
        &mut self,
        reachable: bool,
        incoming_reachable: bool,
        braced: bool,
        enemy_recovery: u16,
        incoming: (bool, u16),
        casting: bool,
        accuracy: ([bool; 2], bool),
        physical_percent: u16,
        enemy_percent: u16,
        enemy_paused: bool,
        enemy_hands: u8,
        player_paused: bool,
        resolve: impl FnMut(bool, u16) -> u16,
        absorb: impl FnMut(u16) -> u16,
        impact: impl FnMut(&mut Self, &mut Strike),
    ) -> [Option<Strike>; 2] {
        let cooldown = self.cooldown;
        let swing = if player_paused {
            self.player_swing.take()
        } else {
            None
        };
        let events = self.tick_resolved_events_with_impact(
            reachable,
            incoming_reachable,
            braced,
            enemy_recovery,
            incoming,
            casting,
            accuracy,
            physical_percent,
            enemy_percent,
            enemy_paused,
            enemy_hands,
            resolve,
            absorb,
            impact,
        );
        if player_paused && self.active() {
            self.player_swing = swing;
            self.cooldown = cooldown;
        }
        events
    }
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_resolved_events(
        &mut self,
        reachable: bool,
        incoming_reachable: bool,
        braced: bool,
        enemy_recovery: u16,
        incoming: (bool, u16),
        casting: bool,
        accuracy: ([bool; 2], bool),
        physical_percent: u16,
        enemy_percent: u16,
        enemy_paused: bool,
        enemy_hands: u8,
        resolve: impl FnMut(bool, u16) -> u16,
        absorb: impl FnMut(u16) -> u16,
    ) -> [Option<Strike>; 2] {
        self.tick_resolved_events_with_impact(
            reachable,
            incoming_reachable,
            braced,
            enemy_recovery,
            incoming,
            casting,
            accuracy,
            physical_percent,
            enemy_percent,
            enemy_paused,
            enemy_hands,
            resolve,
            absorb,
            |_, _| {},
        )
    }
    /// Source-neutral impact hook: outgoing HP clamps before the hook, and the
    /// hook settles before incoming damage. Legacy callers keep a no-op hook.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn tick_resolved_events_with_impact(
        &mut self,
        reachable: bool,
        incoming_reachable: bool,
        braced: bool,
        enemy_recovery: u16,
        incoming: (bool, u16),
        casting: bool,
        accuracy: ([bool; 2], bool),
        physical_percent: u16,
        enemy_percent: u16,
        enemy_paused: bool,
        enemy_hands: u8,
        mut resolve: impl FnMut(bool, u16) -> u16,
        mut absorb: impl FnMut(u16) -> u16,
        mut impact: impl FnMut(&mut Self, &mut Strike),
    ) -> [Option<Strike>; 2] {
        let (incoming_to_player, defense) = incoming;
        let mut events = [None; 2];
        if !self.active() {
            return events;
        }
        self.cooldown = self.cooldown.saturating_sub(1);
        self.skill_recovery = self.skill_recovery.saturating_sub(1);
        let adjusted = (u32::from(self.player_damage) * u32::from(physical_percent) / 100)
            .min(u32::from(u16::MAX)) as u16;
        let blocked = self.barrier == crate::shadow_battle::Barrier::Physical;
        let player_damage = adjusted;
        if let Some(elapsed) = &mut self.player_swing {
            *elapsed += 1;
            if *elapsed == 15 || (self.player_hands == 2 && *elapsed == 21) {
                let before = self.enemy_hp;
                if reachable && accuracy.0[usize::from(*elapsed == 21)] {
                    self.enemy_hp = self.enemy_hp.saturating_sub(if blocked {
                        0
                    } else {
                        resolve(true, player_damage)
                    });
                    self.notice = if self.player_damage == 20 {
                        "Your strike hits for 20."
                    } else {
                        "Your trained strike hits."
                    };
                } else {
                    self.notice = "Your strike misses: target out of reach.";
                }
                events[0] = Some(Strike {
                    outgoing: true,
                    amount: before - self.enemy_hp,
                    braced: false,
                });
            }
            if *elapsed >= 30 {
                self.player_swing = None;
            }
        }
        if let Some(strike) = events[0].as_mut() {
            impact(self, strike);
        }
        if self.enemy_hp == 0 {
            self.finish(Outcome::Won);
            self.notice = "Practice won. F starts again with current HP.";
            return events;
        }
        if casting {
            if self.enemy_swing.take().is_some() && self.counter == 0 {
                self.counter = enemy_recovery.clamp(1, self.authored_recovery_ceiling());
            }
            return events;
        }
        if enemy_paused {
            return events;
        }
        let enemy_damage = crate::loadout::physical_damage(
            self.enemy_damage(),
            if incoming_to_player { defense } else { 0 },
        );
        let enemy_damage = (u32::from(enemy_damage) * u32::from(enemy_percent) / 100)
            .min(u32::from(u16::MAX)) as u16;
        if let Some(elapsed) = &mut self.enemy_swing {
            *elapsed += 1;
            if *elapsed == 15 || enemy_hands == 2 && *elapsed == 21 {
                let before = self.player_hp;
                let resolved = if incoming_reachable && accuracy.1 {
                    resolve(false, enemy_damage)
                } else {
                    0
                };
                if incoming_reachable && incoming_to_player && accuracy.1 {
                    self.player_hp = self.player_hp.saturating_sub(absorb(if braced {
                        resolved / 2
                    } else {
                        resolved
                    }));
                    self.notice = if self.enemy_definition.is_some() {
                        if braced {
                            NOTICES[43]
                        } else {
                            NOTICES[42]
                        }
                    } else if matches!(self.opponent, Opponent::Area(_)) {
                        if braced {
                            NOTICES[36]
                        } else {
                            NOTICES[33]
                        }
                    } else if braced {
                        if self.opponent == Opponent::Scout {
                            NOTICES[22]
                        } else {
                            NOTICES[23]
                        }
                    } else if self.opponent == Opponent::Scout {
                        NOTICES[5]
                    } else {
                        NOTICES[16]
                    };
                } else {
                    self.notice = if matches!(self.opponent, Opponent::Area(_)) {
                        NOTICES[35]
                    } else if self.opponent == Opponent::Scout {
                        NOTICES[6]
                    } else {
                        NOTICES[21]
                    };
                }
                if !incoming_to_player && incoming_reachable && accuracy.1 {
                    self.notice = NOTICES[44];
                }
                events[1] = Some(Strike {
                    outgoing: false,
                    amount: if incoming_to_player {
                        before - self.player_hp
                    } else if incoming_reachable && accuracy.1 {
                        if braced {
                            resolved / 2
                        } else {
                            resolved
                        }
                    } else {
                        0
                    },
                    braced,
                });
            }
            if *elapsed >= 30 {
                self.enemy_swing = None;
                self.counter = enemy_recovery;
            }
        } else if incoming_reachable {
            self.counter = self.counter.saturating_sub(1);
            if self.counter == 0 {
                self.enemy_swing = Some(0);
                self.notice = if matches!(self.opponent, Opponent::Area(_)) {
                    NOTICES[34]
                } else if self.opponent == Opponent::Scout {
                    NOTICES[7]
                } else {
                    NOTICES[17]
                };
            }
        }
        if let Some(strike) = events[1].as_mut() {
            impact(self, strike);
        }
        if self.player_hp == 0 {
            self.finish(Outcome::Lost);
            self.notice = "Downed. R returns to spawn with full HP.";
        }
        events
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn normal_accuracy_misses_keep_two_hand_impact_timing_and_enemy_misses() {
        let mut r = super::Round::default();
        assert!(r.attack_with_hands(20, 528, 2));
        for _ in 0..14 {
            r.tick_accuracy_events(
                true,
                true,
                false,
                210,
                (true, 0),
                false,
                ([false, true], false),
            );
        }
        let hp = r.enemy_hp;
        let events = r.tick_accuracy_events(
            true,
            true,
            false,
            210,
            (true, 0),
            false,
            ([false, true], false),
        );
        assert_eq!(events[0].unwrap().amount, 0);
        assert_eq!(r.enemy_hp, hp);
        for _ in 0..5 {
            r.tick_accuracy_events(
                true,
                true,
                false,
                210,
                (true, 0),
                false,
                ([false, true], false),
            );
        }
        let events = r.tick_accuracy_events(
            true,
            true,
            false,
            210,
            (true, 0),
            false,
            ([false, true], false),
        );
        assert_eq!(events[0].unwrap().amount, 20);
        r.enemy_swing = Some(14);
        r.counter = 0;
        let hp = r.player_hp;
        let events =
            r.tick_accuracy_events(true, true, false, 210, (true, 0), false, ([true; 2], false));
        assert_eq!(events[1].unwrap().amount, 0);
        assert_eq!(r.player_hp, hp);
    }
    #[test]
    fn recruited_healer_uses_cure_threshold_cast_recast_resources_and_exact_save_phase() {
        let mut round = super::Round::for_opponent(super::Opponent::Rival, 100);
        assert_eq!(
            round.tick_companion_cure(true, 24, true, 66, 100),
            [false, false]
        );
        assert_eq!(
            round.tick_companion_cure(true, 24, true, 65, 100),
            [true, false]
        );
        for _ in 0..119 {
            assert_eq!(
                round.tick_companion_cure(true, 16, false, 50, 100),
                [false, false]
            );
        }
        assert_eq!(round.companion_cure_cast_elapsed(), Some(119));
        assert_eq!(
            round.tick_companion_cure(true, 16, false, 50, 100),
            [false, true]
        );
        assert_eq!(round.companion_cure_cast_elapsed(), None);

        let mut saved = super::Round::for_opponent(super::Opponent::Rival, 100);
        saved.tick_companion_cure(true, 16, false, 50, 100);
        for _ in 0..37 {
            saved.tick_companion_cure(true, 16, false, 50, 100);
        }
        let record = saved.encode_companion_cast(true);
        let mut restored = super::Round::decode_saved(&super::Round::encode_saved(Some(saved)))
            .unwrap()
            .unwrap();
        restored.restore_companion_cast(&record, true).unwrap();
        assert_eq!(restored, saved);
        assert_eq!(
            restored.tick_companion_cure(true, 16, false, 50, 100),
            [false, false]
        );
    }

    #[test]
    fn campaign_profiles_drive_health_damage_rewards_and_exact_midfight_restore() {
        use crate::{
            campaign::Campaign,
            jobs::{Career, Job},
        };
        let career = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        let old = Round::for_opponent(Opponent::Area(0x01064007), 100);
        assert_eq!((old.max_hp(), old.reward()), (48, 30));
        let mut round = Round::for_career(Opponent::Area(0x01064007), 100, career).unwrap();
        assert_eq!(
            (round.enemy_hp, round.max_hp(), round.reward()),
            (60, 60, 130)
        );
        for _ in 0..225 {
            round.tick_events_with_enemy_recovery(
                true,
                false,
                crate::campaign_timing::enemy_recovery(career),
            );
        }
        assert_eq!(round.player_hp, 90);
        round.validate_career(career).unwrap();
        let bytes = Round::encode_saved(Some(round));
        let reference = round.enemy_reference().unwrap();
        assert!(Round::decode_saved_with_area(&bytes, 100, true, false, true).is_err());
        assert_eq!(
            Round::decode_saved_with_definition(&bytes, 100, true, false, true, Some(reference))
                .unwrap(),
            Some(round)
        );
        let foreign = crate::enemies::builtin()
            .unwrap()
            .actor(0x01064006)
            .unwrap()
            .reference;
        assert!(
            Round::decode_saved_with_definition(&bytes, 100, true, false, true, Some(foreign))
                .is_err()
        );
        assert!(round
            .validate_career(Career::start_campaign(Job::Warrior, Campaign::SanDoria).unwrap())
            .is_err());
        let mut advanced = career;
        advanced
            .award(60_000, crate::job_content::rules_for(advanced).unwrap())
            .unwrap();
        assert!(round.validate_career(advanced).is_err());
        let weak = Round::for_career(Opponent::Area(0x01064006), 100, advanced).unwrap();
        assert_eq!(weak.reward(), 0);
    }

    #[test]
    fn castle_challenge_surge_is_actor_bound_and_round_trips_without_changing_base_actor_rules() {
        use crate::{
            campaign::Campaign,
            jobs::{Career, Job},
        };
        let mut career =
            Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        career.unlock_first_limit_break().unwrap();
        career.unlock_mountains().unwrap();
        career.unlock_crests().unwrap();
        career.unlock_clouds().unwrap();
        career.unlock_stars().unwrap();
        let rules = crate::job_content::rules_for(career).unwrap();
        let xp = career.progress(Job::Warrior, rules).unwrap().total_xp;
        career
            .award(
                crate::campaign::progression()
                    .unwrap()
                    .threshold(75)
                    .unwrap()
                    .saturating_sub(xp)
                    .saturating_add(1),
                rules,
            )
            .unwrap();
        let id = crate::castle_zvahl_challenge::DEMON_KNIGHTS[0];
        let normal = Round::for_career(Opponent::Area(id), 100, career).unwrap();
        let scaled = Round::for_challenge(Opponent::Area(id), 100, career, 2).unwrap();
        assert_eq!(normal.max_hp(), 2450);
        assert_eq!(scaled.max_hp(), 8575);
        assert_eq!(
            scaled.enemy_base_damage(),
            (normal.enemy_base_damage() * 160) / 100
        );
        let bytes = Round::encode_saved(Some(scaled));
        assert_eq!(u16::from_le_bytes(bytes[24..26].try_into().unwrap()), 128);
        let restored = Round::decode_saved_with_definition(
            &bytes,
            100,
            true,
            false,
            true,
            scaled.enemy_reference(),
        )
        .unwrap()
        .unwrap();
        assert_eq!(restored, scaled);
        assert!(Round::for_challenge(Opponent::Area(id), 100, career, 0).is_err());
        assert!(Round::for_challenge(Opponent::Area(0x010a_2001), 100, career, 1).is_err());
    }

    #[test]
    fn earned_limit_careers_resume_combat_above_the_initial_cap() {
        use crate::{
            campaign::Campaign,
            jobs::{Career, Job},
        };
        for rules in [
            crate::campaign::level_fifty_five_rules().unwrap(),
            crate::campaign::level_sixty_rules().unwrap(),
            crate::campaign::level_sixty_five_rules().unwrap(),
            crate::campaign::level_seventy_rules().unwrap(),
        ] {
            let initial =
                Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
            let mut bytes = initial
                .encode(crate::job_content::rules_for(initial).unwrap())
                .unwrap();
            bytes[8..16].copy_from_slice(&rules.identity().to_le_bytes());
            let mut career = Career::decode(&bytes, rules).unwrap();
            career
                .award(
                    crate::campaign::progression()
                        .unwrap()
                        .threshold(rules.level_cap())
                        .unwrap(),
                    rules,
                )
                .unwrap();
            let hp = crate::resources::caps(career).hp;
            let mut round = Round::for_career(Opponent::Area(0x01096036), hp, career).unwrap();
            assert!(round.attack());
            round.tick_events(true, false);
            round.validate_for_cap(hp).unwrap();
            round.validate_career(career).unwrap();
            let saved = Round::encode_saved(Some(round));
            let decode = |b: &[u8]| {
                Round::decode_saved_with_definition(
                    b,
                    hp,
                    true,
                    false,
                    true,
                    round.enemy_reference(),
                )
            };
            assert_eq!(decode(&saved).unwrap(), Some(round));
            let mut bad = saved;
            bad[30..32]
                .copy_from_slice(&u16::from(crate::campaign::EARNED_LEVEL_LIMIT + 1).to_le_bytes());
            assert!(decode(&bad).is_err());
            // A valid high-level record still cannot be attached to another career.
            assert!(round.validate_career(initial).is_err());
        }
    }

    #[test]
    fn hand_to_hand_each_impact_checks_reach_and_resume_does_not_replay_first() {
        let mut round = Round::default();
        assert!(round.attack_with_hands(29, 528, 2));
        for _ in 0..14 {
            assert_eq!(round.tick_events(true, false), [None, None]);
        }
        assert_eq!(round.tick_events(true, false)[0].unwrap().amount, 29);
        assert_eq!(round.enemy_hp, 31);
        let saved = Round::encode_saved(Some(round));
        assert!(Round::decode_saved_with_timing(&saved, 100, true).is_err());
        let mut restored = Round::decode_saved_with_equipment(&saved, 100, true, true)
            .unwrap()
            .unwrap();
        for _ in 0..5 {
            assert_eq!(restored.tick_events(false, false), [None, None]);
        }
        assert_eq!(restored.tick_events(false, false)[0].unwrap().amount, 0);
        assert_eq!(restored.enemy_hp, 31);
        assert_eq!(restored.cooldown, 507);
        let mut restored = Round::decode_saved_with_equipment(&saved, 100, true, true)
            .unwrap()
            .unwrap();
        for _ in 0..6 {
            restored.tick_events(true, false);
        }
        assert_eq!(restored.enemy_hp, 2);
        for _ in 0..9 {
            assert_eq!(restored.tick_events(true, false)[0], None);
        }
        assert_eq!(restored.player_swing, None);
        assert!(!restored.attack_with_hands(29, 528, 2));
    }
    #[test]
    fn hand_to_hand_lethal_or_incoming_defeat_cancels_remaining_hand() {
        let mut first = Round {
            enemy_hp: 20,
            ..Default::default()
        };
        assert!(first.attack_with_hands(29, 528, 2));
        for _ in 0..15 {
            first.tick_events(true, false);
        }
        assert_eq!(first.outcome, Outcome::Won);
        for _ in 0..540 {
            assert_eq!(first.tick_events(true, false), [None, None]);
        }
        let mut second = Round {
            enemy_hp: 50,
            ..Default::default()
        };
        assert!(second.attack_with_hands(29, 528, 2));
        for _ in 0..20 {
            second.tick_events(true, false);
        }
        assert_eq!(second.tick_events(true, false)[0].unwrap().amount, 21);
        assert_eq!(second.outcome, Outcome::Won);
        let mut lost = Round {
            player_hp: 1,
            enemy_swing: Some(0),
            counter: 0,
            ..Default::default()
        };
        assert!(lost.attack_with_hands(29, 528, 2));
        for _ in 0..15 {
            lost.tick_events(true, false);
        }
        assert_eq!(lost.outcome, Outcome::Lost);
        assert_eq!(lost.enemy_hp, 31);
        for _ in 0..6 {
            assert_eq!(lost.tick_events(true, false), [None, None]);
        }
    }
    #[test]
    fn weapon_cadence_keeps_impact_pose_and_exact_next_attack_boundary() {
        for cycle in [193, 195, 228, 231, 288, 366] {
            let mut round = super::Round::default();
            assert!(round.attack_with_timing(20, cycle));
            for tick in 1..=cycle {
                let hit = round.tick_events(true, false)[0];
                assert_eq!(hit.is_some(), tick == 15);
                assert_eq!(round.cooldown, cycle - tick);
                if tick < cycle {
                    assert!(!round.attack_with_timing(20, cycle));
                }
                let bytes = super::Round::encode_saved(Some(round));
                assert_eq!(
                    super::Round::decode_saved_with_timing(&bytes, 100, true).unwrap(),
                    Some(round)
                );
                assert!(super::Round::decode_saved(&bytes).is_err());
            }
            assert!(round.attack_with_timing(20, cycle));
            assert_eq!(round.cooldown, cycle);
        }
    }
    #[test]
    fn missed_attack_spends_full_interval_and_skill_uses_own_recovery() {
        let mut round = super::Round::default();
        assert!(!round.attack_with_timing(20, 0));
        assert!(round.attack_with_timing(20, 228));
        for _ in 0..15 {
            round.tick_events(false, false);
        }
        assert_eq!(round.enemy_hp, 60);
        assert_eq!(round.cooldown, 213);
        round.player_swing = None;
        round.cooldown = 0;
        round.fast_blade_checked(1, [true; 2]);
        assert_eq!((round.cycle_ticks, round.cooldown), (60, 60));
    }
    #[test]
    fn checked_weapon_skill_records_each_miss_without_damage_or_tp_eligible_hit() {
        let mut round = super::Round::default();
        assert_eq!(
            round.fast_blade_checked(11, [false, true]),
            [Some(0), Some(11)]
        );
        assert_eq!(round.enemy_hp, 49);
        assert_eq!((round.cycle_ticks, round.cooldown), (60, 60));

        let mut miss = super::Round::default();
        assert_eq!(miss.combo_checked(20, [false; 3]), [Some(0); 3]);
        assert_eq!(miss.enemy_hp, 60);
        assert!(miss.active());
    }

    use super::*;
    #[test]
    fn saved_round_preserves_every_tick_and_rejects_impossible_states() {
        assert_eq!(
            Round::decode_saved(&Round::encode_saved(None)).unwrap(),
            None
        );
        for damage in [20, 25] {
            for attack in [false, true] {
                let mut r = Round::default();
                for tick in 0..1000 {
                    if attack && tick % 60 == 0 {
                        r.attack_with_damage(damage);
                    }
                    assert_eq!(
                        Round::decode_saved(&Round::encode_saved(Some(r))).unwrap(),
                        Some(r)
                    );
                    r.tick(tick % 91 != 20);
                }
                assert!(matches!(r.outcome, Outcome::Won | Outcome::Lost));
            }
        }
        let mut stopped = Round::default();
        stopped.finish(Outcome::Stopped);
        assert_eq!(
            Round::decode_saved(&Round::encode_saved(Some(stopped))).unwrap(),
            Some(stopped)
        );
        let base = Round::encode_saved(Some(Round::default()));
        for (offset, value) in [
            (0, 2u16),
            (2, 99),
            (4, 0),
            (4, 101),
            (6, 61),
            (8, 30),
            (10, 0),
            (12, 61),
            (14, 211),
            (16, 40),
            (18, 99),
            (20, 2),
        ] {
            let mut bytes = base;
            bytes[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
            assert!(
                Round::decode_saved(&bytes).is_err(),
                "accepted field {offset}={value}"
            );
        }
        let mut absent = [0; 32];
        absent[20] = 1;
        assert!(Round::decode_saved(&absent).is_err());
    }
    #[test]
    fn timing_hit_dodge_cooldown_and_both_results() {
        let mut round = Round::default();
        assert!(round.attack());
        assert!(!round.attack());
        for _ in 0..14 {
            round.tick(true);
        }
        assert_eq!(round.enemy_hp, 60);
        round.tick(false);
        assert_eq!(round.enemy_hp, 60);
        for _ in 0..45 {
            round.tick(true);
        }
        assert!(round.attack());
        for _ in 0..15 {
            round.tick(true);
        }
        assert_eq!(round.enemy_hp, 40);
        assert!(round.enemy_swing.is_some());
        for _ in 0..15 {
            round.tick(false);
        }
        assert_eq!(round.player_hp, 100);
        for _ in 0..30 {
            round.tick(true);
        }
        assert!(round.attack());
        for _ in 0..60 {
            round.tick(true);
        }
        assert!(round.attack());
        for _ in 0..15 {
            round.tick(true);
        }
        assert_eq!(round.outcome, Outcome::Won);
        assert_eq!(round.enemy_hp, 0);
        assert!(!round.attack());
        let won = round;
        round.tick(true);
        assert_eq!(round, won);
        let mut lost = Round::default();
        for _ in 0..1000 {
            lost.tick(true);
        }
        assert_eq!(lost.outcome, Outcome::Lost);
        assert_eq!(lost.player_hp, 0);
    }
}

#[cfg(test)]
mod absorption_tests {
    use super::*;
    #[test]
    fn absorption_resolves_after_defense_and_brace_before_lethal_hp_clamp_for_each_hand() {
        let mut f = crate::absorption::Field::decode(&[0; crate::absorption::RECORD_SIZE]).unwrap();
        // Build the trusted test policy without a client command.
        let career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::WhiteMage,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        f.adopt(career, true).unwrap();
        assert!(f.apply(0, 350, 600));
        let mut r = Round::for_opponent(Opponent::Scout, 1);
        r.enemy_swing = Some(14);
        let reduced = crate::loadout::physical_damage(r.enemy_damage(), 10) / 2;
        let events = r.tick_absorbing_events(
            true,
            true,
            true,
            60,
            (true, 10),
            false,
            ([true; 2], true),
            100,
            100,
            false,
            2,
            |n| f.absorb(0, n),
        );
        assert_eq!(events[1].unwrap().amount, 0);
        assert_eq!(r.player_hp, 1);
        assert!(r.active());
        assert_eq!(f.at(0).capacity, 350 - reduced);
        for _ in 0..6 {
            r.tick_absorbing_events(
                true,
                true,
                true,
                60,
                (true, 10),
                false,
                ([true; 2], true),
                100,
                100,
                false,
                2,
                |n| f.absorb(0, n),
            );
        }
        assert_eq!(f.at(0).capacity, 350 - 2 * reduced);
        assert_eq!(r.player_hp, 1);
        // A hit redirected to another actor must not pay the player's pool.
        r.enemy_swing = Some(14);
        r.tick_absorbing_events(
            true,
            true,
            false,
            60,
            (false, 0),
            false,
            ([true; 2], true),
            100,
            100,
            false,
            1,
            |_| panic!("wrong recipient"),
        );
    }
}

#[cfg(test)]
mod physical_resolution_tests {
    use super::*;
    fn impact(
        r: &mut Round,
        hit: ([bool; 2], bool),
        reachable: bool,
        braced: bool,
        incoming: bool,
        resolve: impl FnMut(bool, u16) -> u16,
        absorb: impl FnMut(u16) -> u16,
    ) -> [Option<Strike>; 2] {
        r.tick_resolved_events(
            reachable,
            reachable,
            braced,
            30,
            (incoming, 300),
            false,
            hit,
            999,
            999,
            false,
            2,
            resolve,
            absorb,
        )
    }
    #[test]
    fn physical_resolver_runs_only_on_actual_unblocked_live_impacts() {
        let mut r = Round::default();
        r.attack_with_hands(20, 240, 2);
        let mut calls = 0;
        for _ in 0..14 {
            impact(
                &mut r,
                ([true; 2], true),
                true,
                false,
                true,
                |_, _| {
                    calls += 1;
                    7
                },
                |n| n,
            );
        }
        assert_eq!(calls, 0);
        assert_eq!(
            impact(
                &mut r,
                ([false, true], true),
                true,
                false,
                true,
                |_, _| {
                    calls += 1;
                    7
                },
                |n| n
            )[0]
            .unwrap()
            .amount,
            0
        );
        for _ in 15..20 {
            impact(
                &mut r,
                ([true; 2], true),
                true,
                false,
                true,
                |_, _| {
                    calls += 1;
                    7
                },
                |n| n,
            );
        }
        assert_eq!(
            impact(
                &mut r,
                ([true; 2], true),
                true,
                false,
                true,
                |out, _| {
                    assert!(out);
                    calls += 1;
                    7
                },
                |n| n
            )[0]
            .unwrap()
            .amount,
            7
        );
        assert_eq!(calls, 1);
        let mut blocked = Round {
            player_swing: Some(14),
            ..Round::default()
        };
        blocked.set_barrier(crate::shadow_battle::Barrier::Physical);
        assert_eq!(
            impact(
                &mut blocked,
                ([true; 2], true),
                true,
                false,
                true,
                |_, _| panic!("immune hit sampled damage"),
                |n| n
            )[0]
            .unwrap()
            .amount,
            0
        );
        let mut far = Round {
            player_swing: Some(14),
            enemy_swing: Some(14),
            ..Round::default()
        };
        impact(
            &mut far,
            ([true; 2], true),
            false,
            false,
            true,
            |_, _| panic!("out of range sampled damage"),
            |n| n,
        );
        let mut killed = Round {
            player_swing: Some(14),
            enemy_swing: Some(14),
            ..Round::default()
        };
        let events = impact(
            &mut killed,
            ([true; 2], true),
            true,
            false,
            true,
            |out, _| {
                assert!(out, "dead enemy sampled incoming damage");
                100
            },
            |n| n,
        );
        assert_eq!(events[0].unwrap().amount, 60);
        assert!(events[1].is_none());
        assert_eq!(killed.outcome, Outcome::Won);
    }
    #[test]
    fn physical_defense_precedes_bracing_absorption_hp_clamp_and_redirection() {
        let mut r = Round {
            enemy_swing: Some(14),
            player_hp: 5,
            ..Round::default()
        };
        let mut offered = 0;
        let events = impact(
            &mut r,
            ([true; 2], true),
            true,
            true,
            true,
            |out, _| {
                assert!(!out);
                30
            },
            |n| {
                offered = n;
                n.saturating_sub(12)
            },
        );
        assert_eq!(offered, 15);
        assert_eq!(r.player_hp, 2);
        assert_eq!(events[1].unwrap().amount, 3);
        let mut redirect = Round {
            enemy_swing: Some(14),
            ..Round::default()
        };
        let events = impact(
            &mut redirect,
            ([true; 2], true),
            true,
            false,
            false,
            |_, _| 30,
            |_| panic!("redirected hit used player shield"),
        );
        assert_eq!(redirect.player_hp, 100);
        assert_eq!(events[1].unwrap().amount, 30);
    }
    #[test]
    fn physical_weaponskill_resolves_each_landed_hit_and_stops_on_death() {
        let mut r = Round::default();
        let mut calls = 0;
        let hits = r.weapon_skill_resolved(
            || {
                calls += 1;
                Some(9)
            },
            999,
            [false, true, true],
        );
        assert_eq!(hits, [Some(0), Some(9), Some(9)]);
        assert_eq!(calls, 2);
        assert_eq!(r.cooldown, 60);
        let mut r = Round::default();
        let mut calls = 0;
        assert_eq!(
            r.weapon_skill_resolved(
                || {
                    calls += 1;
                    Some(100)
                },
                999,
                [true; 3]
            ),
            [Some(60), None, None]
        );
        assert_eq!(calls, 1);
        let mut r = Round::default();
        r.set_barrier(crate::shadow_battle::Barrier::Physical);
        assert_eq!(
            r.weapon_skill_resolved(|| panic!("immune WS sampled damage"), 999, [true; 2]),
            [Some(0); 2]
        );
    }
}

#[cfg(test)]
mod trait_damage_tests {
    use super::*;

    #[test]
    fn extra_damage_reduces_the_enemy_and_finishes_at_zero() {
        let mut r = Round::for_opponent(Opponent::Scout, 100);
        r.outcome = Outcome::Active;
        r.enemy_hp = 30;
        assert_eq!(r.apply_extra_damage(12), 12);
        assert_eq!(r.enemy_hp, 18);
        assert_eq!(r.apply_extra_damage(100), 18);
        assert_eq!(r.enemy_hp, 0);
        assert_eq!(r.outcome, Outcome::Won);
        // Once the round is over, or for zero damage, no extra hit applies.
        assert_eq!(r.apply_extra_damage(5), 0);
        assert_eq!(r.apply_extra_damage(0), 0);
    }
}

#[cfg(test)]
mod impact_callback_tests {
    use super::*;

    fn simultaneous() -> Round {
        let mut round = Round {
            player_hp: 20,
            ..Round::default()
        };
        assert!(round.attack_with_timing(10, 60));
        round.player_swing = Some(14);
        round.cooldown = 46;
        round.enemy_swing = Some(14);
        round
    }

    #[test]
    fn source_neutral_no_op_callback_preserves_the_predecessor_round_and_hits() {
        for paused in [false, true] {
            let mut old = simultaneous();
            let mut extended = old;
            let hits = old.tick_resolved_events_paused(
                true,
                true,
                false,
                210,
                (true, 0),
                false,
                ([true; 2], true),
                100,
                100,
                false,
                1,
                paused,
                |out, _| if out { 10 } else { 25 },
                |amount| amount,
            );
            let new_hits = extended.tick_resolved_events_paused_with_impact(
                true,
                true,
                false,
                210,
                (true, 0),
                false,
                ([true; 2], true),
                100,
                100,
                false,
                1,
                paused,
                |out, _| if out { 10 } else { 25 },
                |amount| amount,
                |_, _| {},
            );
            assert_eq!(new_hits, hits);
            assert_eq!(extended, old);
        }
    }

    #[test]
    fn outgoing_paid_cost_and_heal_settle_before_the_same_tick_incoming_clamp() {
        let mut round = simultaneous();
        let hits = round.tick_resolved_events_paused_with_impact(
            true,
            true,
            false,
            210,
            (true, 0),
            false,
            ([true; 2], true),
            100,
            100,
            false,
            1,
            false,
            |out, _| if out { 10 } else { 25 },
            |amount| amount,
            |round, strike| {
                if strike.outgoing && strike.amount > 0 {
                    assert_eq!((round.enemy_hp, round.player_hp), (50, 20));
                    round.player_hp = round.player_hp - 2 + strike.amount;
                }
            },
        );
        assert_eq!(hits[0].unwrap().amount, 10);
        assert_eq!(hits[1].unwrap().amount, 25);
        assert_eq!(round.player_hp, 3);
        assert!(round.active());
    }

    #[test]
    fn weapon_skill_callback_observes_actual_overkill_once_and_keeps_legacy_no_op_behavior() {
        let mut old = Round::default();
        let mut compatible = old;
        let expected = old.weapon_skill_resolved(|| Some(10), 0, [true, false, true]);
        let actual = compatible.weapon_skill_resolved_with_impact(
            || Some(10),
            0,
            [true, false, true],
            |_, _| {},
        );
        assert_eq!(actual, expected);
        assert_eq!(compatible, old);
        let mut overkill = Round {
            enemy_hp: 5,
            ..Round::default()
        };
        let mut observed = Vec::new();
        let actual = overkill.weapon_skill_resolved_with_impact(
            || Some(10),
            0,
            [true, true, true],
            |round, amount| {
                observed.push(*amount);
                round.player_hp -= 2;
            },
        );
        assert_eq!(actual, [Some(5), None, None]);
        assert_eq!(observed, [5]);
        assert_eq!(overkill.player_hp, 98);
        assert_eq!(overkill.outcome, Outcome::Won);
    }
}

#[cfg(test)]
mod hp_scale_tests {
    use super::*;

    fn area_round() -> Round {
        let career = crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        Round::for_career(Opponent::Area(0x01064007), 100, career).unwrap()
    }

    #[test]
    fn re757_adoption_scales_a_new_round_and_clamps_a_decoded_one() {
        let base = area_round();
        let b = base.max_hp();
        // 100: nothing changes.
        let mut same = base;
        same.adopt_hp_percent(100);
        assert_eq!((same.enemy_hp, same.max_hp()), (b, b));
        assert_eq!(
            Round::encode_saved(Some(same)),
            Round::encode_saved(Some(base))
        );
        // A new round at full HP starts at the full scaled HP; once only.
        let mut hard = base;
        hard.adopt_hp_percent(200);
        assert_eq!((hard.enemy_hp, hard.max_hp()), (b * 2, b * 2));
        hard.adopt_hp_percent(50);
        assert_eq!(hard.max_hp(), b * 2);
        assert_eq!(
            hard,
            base.with_enemy_hp(b * 2),
            "the scale is never compared"
        );
        // A decoded round above the base maximum (saved at a larger scale)
        // decodes, then keeps its HP within the adopted maximum.
        let bytes = Round::encode_saved(Some(hard));
        let reference = hard.enemy_reference();
        let mut decoded =
            Round::decode_saved_with_definition(&bytes, 100, true, false, true, reference)
                .unwrap()
                .unwrap();
        assert_eq!(decoded.enemy_hp, b * 2);
        decoded.adopt_hp_percent(150);
        assert_eq!((decoded.enemy_hp, decoded.max_hp()), (b * 3 / 2, b * 3 / 2));
        // Beyond the largest scale is still refused.
        let mut forged = bytes;
        // re809: the largest scale is the HP rates' 5x.
        forged[6..8].copy_from_slice(&(b * 5 + 1).to_le_bytes());
        assert!(
            Round::decode_saved_with_definition(&forged, 100, true, false, true, reference)
                .is_err()
        );
        // A practice opponent (no catalog definition) never scales.
        let mut scout = Round::for_opponent(Opponent::Scout, 100);
        scout.adopt_hp_percent(200);
        assert_eq!(scout.max_hp(), 60);
        assert!(!scout.notorious());
    }

    fn career() -> crate::jobs::Career {
        crate::jobs::Career::start_campaign_encounters(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap()
    }

    #[test]
    fn re809_field_and_quest_nms_are_notorious_and_ordinary_enemies_are_not() {
        let table = crate::field_spawns::table().unwrap();
        let nm = table.iter().find(|s| s.condition.notorious()).unwrap();
        let plain = table
            .iter()
            .find(|s| s.condition == crate::field_spawns::Condition::Always)
            .unwrap();
        let nm = Round::for_career(Opponent::Area(nm.id), 100, career()).unwrap();
        let plain = Round::for_career(Opponent::Area(plain.id), 100, career()).unwrap();
        assert!(nm.notorious());
        assert!(!plain.notorious());
        assert!(!area_round().notorious(), "a campaign enemy is ordinary");
        // re807's quest monsters are notorious too.
        let dradzad = Round::for_career(
            Opponent::Area(crate::crystal_war::FINGERFILCHER_DRADZAD),
            100,
            career(),
        )
        .unwrap();
        assert!(dradzad.notorious());
        // Every field NM and quest monster definition is notorious; every
        // ordinary field level profile is not.
        let catalog = crate::enemies::builtin().unwrap();
        for s in table {
            let d = catalog.actor(s.id).unwrap();
            assert_eq!(d.notorious(), s.condition.notorious(), "{:#010x}", s.id);
        }
        // re842: but an instance battle's troops (a mission battle's
        // opponent keeps the missions' own definition).
        for s in crate::quest_spawns::table().unwrap() {
            if !s.profiled() {
                assert!(!catalog.actor(s.id).unwrap().notorious(), "{}", s.name);
                continue;
            }
            assert_eq!(
                catalog.actor(s.id).unwrap().notorious(),
                !s.troop,
                "{:#010x}",
                s.id
            );
        }
        // Each adopts the percent it is handed: the host picks the rate.
        let rules = crate::session_rules::Rules::DEFAULT.with_hp(50, 300);
        for mut r in [nm, plain, dradzad] {
            let base = r.max_hp();
            r.adopt_hp_percent(rules.hp_percent(r.notorious()));
            let percent = if r.notorious() { 300 } else { 50 };
            assert_eq!(r.max_hp(), crate::session_rules::scale_hp(base, percent));
            assert_eq!(r.enemy_hp, r.max_hp(), "a new fight starts at full HP");
        }
    }
}
