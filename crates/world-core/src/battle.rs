//! Bounded host-produced session feedback, excluded from every durable record.
use crate::{inventory::Item, jobs::Job, practice::Opponent};
use std::collections::VecDeque;
pub const CAPACITY: usize = 64;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Strike,
    Ranged,
    Shadow(crate::shadow_battle::Move),
    FastBlade,
    HeavySwing,
    WaspSting,
    ThousandNeedles,
    Combo,
    WeaponSkill(crate::weapon_skills::Id),
    Poison,
    Salve,
    Rest,
    Benediction,
    CompanionCure,
    BardSong,
    /// A cast of the spell.
    Real(crate::spellbook::Spell),
    /// What a spell still does after its cast: each tick of Dia, Bio, a
    /// poison or an elemental debuff, and the HP Dread Spikes or a samba
    /// drains. It is no cast, so its effect is not played.
    Lingering(crate::spellbook::Spell),
    Prototype(crate::magic::Spell),
    /// re717: a monster TP move (an incoming result).
    MonsterSkill(crate::monster_skills::Skill),
}
impl Source {
    pub fn label(self) -> &'static str {
        match self {
            Self::Strike => "Strike",
            Self::Ranged => "Ranged attack",
            Self::Shadow(m) => m.label(),
            Self::FastBlade => "Fast Blade",
            Self::HeavySwing => "Heavy Swing",
            Self::WaspSting => "Wasp Sting",
            Self::ThousandNeedles => "1000 Needles",
            Self::Combo => "Combo",
            Self::WeaponSkill(id) => id.name(),
            Self::Poison => "Poison",
            Self::Salve => "Salve",
            Self::Rest => "Rest",
            Self::Benediction => "Benediction",
            Self::CompanionCure => "Companion Cure",
            Self::BardSong => "Bard song",
            Self::Real(spell) | Self::Lingering(spell) => spell.definition().label,
            Self::Prototype(spell) => spell.label(),
            Self::MonsterSkill(skill) => skill.name(),
        }
    }
}
/// re723: whom a monster spell is cast on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpellTarget {
    Player,
    Companion(crate::party::Member),
    /// The player's pet.
    Pet(crate::pets::Recipient),
    Itself,
}
/// re723: one step of a field monster's spell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonsterSpellEvent {
    Casting(SpellTarget),
    Interrupted,
    /// Fully resisted (the engine's resistance tier 0).
    Resisted(SpellTarget),
    Enfeebled {
        target: SpellTarget,
        applied: bool,
    },
    /// A heal on the caster itself, with the HP it restored.
    Healed(u16),
    /// Damage dealt to a companion.
    Damaged(crate::party::Member, u16),
}
/// re723: what an added effect did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddedKind {
    /// Extra elemental damage of an enspell (`spell`), part of the hit.
    Damage {
        spell: crate::spellbook::Spell,
        amount: u16,
    },
    /// An affliction the hit inflicted on its recipient.
    Affliction(crate::friendly_afflictions::Effect),
}
impl AddedKind {
    /// The `dada` added-effect value (result variable 0x2F, `atpr`) the
    /// owned client presents it with: an enspell's element, in the client's
    /// element order (Enfire 100 .. Enwater 105 and their II, 312 .. 317,
    /// give 1 .. 6; `atpr` 1 `hit3`, 2 `hit5` .. 5 `hit4`, the routines the
    /// spikes `sb00`, `sb01`, `sb04` of Blaze, Ice and Shock Spikes also
    /// run: engine-authored join, LIKELY by order). An affliction has no
    /// identified routine and presents none (0).
    pub fn animation(self) -> u32 {
        use crate::spellbook::Spell as S;
        match self {
            Self::Damage { spell, .. } => match spell {
                S::Enfire | S::EnfireII => 1,
                S::Enblizzard | S::EnblizzardII => 2,
                S::Enaero | S::EnaeroII => 3,
                S::Enstone | S::EnstoneII => 4,
                S::Enthunder | S::EnthunderII => 5,
                S::Enwater | S::EnwaterII => 6,
                // Auspice's light, the seventh element of the order (LIKELY).
                S::Auspice => 7,
                _ => 0,
            },
            Self::Affliction(_) => 0,
        }
    }
}
/// re723: the `dam0` spikes value (result variable 0x33) of a spikes spell:
/// Blaze 1 (`sb00`, which runs `hit3`), Ice 2 (`sb01`, `hit5`), Shock 5
/// (`sb04`, `hit4`), in the owned spell order (249, 250, 251) with the
/// added-effect element join above; `None` for any other source.
pub fn spikes_value(spell: crate::spellbook::Spell) -> Option<u32> {
    use crate::spellbook::Spell as S;
    match spell {
        S::BlazeSpikes => Some(1),
        S::IceSpikes => Some(2),
        S::ShockSpikes => Some(5),
        _ => None,
    }
}
/// re723: the `dam0` counter value (result variable 0x33 = 63, `cnt0`).
pub const COUNTER_VALUE: u32 = 63;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    BardSongResolved {
        song: crate::bard_catalog::SongId,
        target: crate::pets::Target,
        divisor: Option<u8>,
        applied: bool,
    },
    BardSongDamage {
        target: crate::pets::Target,
        amount: u16,
    },
    AuxiliaryMp {
        id: crate::weapon_skills::Id,
        target: crate::pets::Target,
        amount: u16,
    },
    ShieldBlocked {
        opponent: Opponent,
        amount: u16,
    },
    Reprisal {
        opponent: Opponent,
        amount: u16,
    },
    PartyAbility {
        ability: crate::party_abilities::Ability,
        member: Option<crate::party::Member>,
        opponent: Option<Opponent>,
        affected: u8,
        ce: u32,
        ve: u32,
    },
    RangedStarted {
        target: u32,
        spent: bool,
    },
    SamuraiWeaponSkill {
        id: crate::weapon_skills::Id,
        cost: u16,
        effective_tp: u16,
    },
    SamuraiAbility {
        ability: crate::samurai::Ability,
        tp: u16,
        ally: Option<crate::party::Member>,
    },
    SamuraiBash {
        opponent: Opponent,
        amount: u16,
        plague: bool,
    },
    SamuraiPlague {
        target: u32,
        mp: u16,
        tp: u16,
    },
    ThirdEye {
        opponent: Opponent,
        counter: bool,
        retained: bool,
    },
    Zanshin {
        opponent: Opponent,
        amount: u16,
    },
    RangerStarted {
        target: u32,
        reserved: u8,
        spent: u8,
        weapon_skill: Option<crate::weapon_skills::Id>,
        eagle: bool,
    },
    RangedCancelled,
    RangedWeaponSkillStarted {
        id: crate::weapon_skills::Id,
    },
    WeaponSkillEffect {
        opponent: Opponent,
        ticks: u16,
    },
    MaatAction(crate::maat::Event),
    LightbringerSpecial(u32, crate::special_abilities::Ability),
    Fountain(crate::nation_mission::finale::fountain::Event),
    FieldMagic(crate::field_magic::Event),
    FinaleEvent {
        mission: crate::nation_mission::finale::Mission,
        complete: bool,
    },
    TrionStruck {
        amount: u16,
        remaining: u16,
    },
    MedicineUsed {
        actor: u8,
        item: Item,
        removed: bool,
    },
    StatusRemoved {
        actor: u8,
        effect: crate::friendly_afflictions::Effect,
        spell: crate::spellbook::Spell,
    },
    StatusTransferred {
        actor: u8,
        ailment: crate::additional_magic::SacrificeAilment,
    },
    Afflicted {
        actor: u8,
        effect: crate::friendly_afflictions::Effect,
    },
    Paralyzed {
        actor: u8,
        action: crate::friendly_afflictions::Action,
    },
    MaatHealed {
        amount: u16,
        source: Source,
    },
    MaatManaDrain {
        amount: u16,
    },
    Steal {
        target: u32,
        result: crate::steal::Attempt,
    },
    /// re765: a Mug's result: the damage it dealt, 0 when it failed.
    Mug {
        target: u32,
        damage: u16,
    },
    ControlMagic {
        spell: crate::spellbook::Spell,
        opponent: crate::practice::Opponent,
        applied: bool,
        amount: u16,
        duration: u16,
        hp: u16,
        mp: u16,
    },
    MagicResisted {
        spell: crate::spellbook::Spell,
        opponent: crate::practice::Opponent,
        divisor: u8,
    },
    AbilityRecovery {
        actor: u8,
        ability: crate::job_abilities::Ability,
        effect: crate::friendly_afflictions::Effect,
    },
    FriendlyPoison {
        actor: u8,
        amount: u16,
    },
    CompanionAbility {
        member: crate::party::Member,
        ability: crate::job_abilities::Ability,
    },
    JobAbility {
        ability: crate::job_abilities::Ability,
        cancelled: bool,
    },
    Chakra {
        healed: u16,
    },
    /// One commanded group-2 merit row, with the quantity it moved.
    MeritAbility {
        row: crate::merits::Group2,
        value: u16,
    },
    Converted {
        hp: u16,
        mp: u16,
        exchanged: bool,
    },
    /// JAB3: one stored Boost punch banked, with the running charge count.
    Boost {
        charges: u8,
    },
    /// JAB3: Chi Blast spent its charges on one target for this much damage.
    ChiBlast {
        target: u32,
        damage: u16,
        charges: u8,
    },
    SupportMagic {
        spell: crate::spellbook::Spell,
        member: Option<crate::party::Member>,
    },
    BlinkAbsorbed {
        remaining: u8,
    },
    UtsusemiAbsorbed {
        remaining: u8,
    },
    NinjutsuReleased {
        native: u16,
        applied: bool,
    },
    /// Gated Corsair Quick Draw (CARDS index) and its actual damage.
    QuickDraw {
        card: u8,
        amount: u16,
    },
    HelixHit {
        native: u16,
        amount: u16,
        dot: bool,
    },
    FlourishResolved {
        flourish: u8,
        opponent: Opponent,
        applied: bool,
    },
    WaltzHealed {
        waltz: u8,
        amount: u16,
    },
    PhantomRoll {
        roll: u8,
        total: u8,
    },
    BlueMagicEnfeeble {
        native: u16,
        opponent: Opponent,
        applied: bool,
    },
    BlueMagicHealed {
        native: u16,
        amount: u16,
    },
    BlueMagicHit {
        native: u16,
        opponent: Opponent,
        amount: u16,
    },
    BlueMagicLearned {
        native: u16,
    },
    MaatShadowAbsorbed {
        remaining: u8,
    },
    MijinGakure {
        opponent: Opponent,
        amount: u16,
    },
    NinjutsuEnfeeble {
        native: u16,
        opponent: Opponent,
        applied: bool,
        divisor: u8,
    },
    NinjutsuDamage {
        native: u16,
        opponent: Opponent,
        amount: u16,
        divisor: u8,
    },
    Defended {
        opponent: Opponent,
        recipient: u32,
        skill: crate::melee_skills::Skill,
    },
    SkillUp {
        skill: crate::melee_skills::Skill,
        total: u16,
        /// The rise in tenths (1-5), for the original "rises 0.n points".
        gain: u16,
    },
    /// A finished cast raised its magic skill (tenths, as `SkillUp`).
    MagicSkillUp {
        skill: crate::magic_skills::Skill,
        total: u16,
        gain: u16,
    },
    /// re784: a retail weapon skill's added effect took hold on its target.
    WeaponSkillStatus {
        opponent: Opponent,
        id: crate::weapon_skills::Id,
        status: crate::retail_weapon_skills::Status,
    },
    /// Two weapon skills closed an authored pair: the chain and its burst window.
    Skillchain {
        chain: crate::skillchains::Chain,
        opponent: Opponent,
        /// re784: the chain's own damage (a retail closing row; 0 for the old
        /// authored pairs, which deal none).
        damage: u16,
    },
    /// A damaging spell of the open chain's element landed inside its window.
    MagicBurst {
        chain: crate::skillchains::Chain,
        opponent: Opponent,
        spell: crate::spellbook::Spell,
    },
    FriendlyMagic {
        spell: crate::spellbook::Spell,
        member: Option<crate::party::Member>,
        amount: u16,
        raised: bool,
    },
    EnemyGil {
        amount: u32,
        received: bool,
    },
    PassageBlocked(&'static str),
    BattlefieldExpired,
    ThousandNeedles {
        targets: u8,
        damage: u16,
    },
    Reinforcement,
    ShadowPhaseTwo,
    BossBarrier(crate::shadow_battle::Barrier),
    BossMove(crate::shadow_battle::Move),
    EnemyMagic(crate::battle_magic::Event),
    CloudStone(u8),
    SpecialAbility {
        actor: u32,
        ability: crate::special_abilities::Ability,
    },
    QuestAccepted(u32),
    Frigicite(u8),
    LimitBreakEvent(&'static str),
    /// re870: WotG mission 21's signatures gathered (Southern San d'Oria
    /// [S]'s owned `HAVE_GATHERED_SIGNATURE`) and held (`CURRENT_PETITIONS`).
    WingsSignatures(u8),
    WingsPetition(u8),
    /// re796: a Geomancer or Rune Fencer action (session-only state).
    Expansion(crate::expansion_runtime::Event),
    /// A mission of an expansion line completed by its last beat
    /// (`crate::story_beats`).
    StoryMission {
        line: crate::story_beats::Line,
        step: u8,
    },
    /// A key item one of those beats hands over.
    StoryKeyItem(crate::key_items::KeyItem),
    /// A Rise of the Zilart text stage completed its mission step.
    ZilartMission(u8),
    /// re797: a Wings of the Goddess mission completed (its mission id).
    WingsMission(u8),
    /// A Moogle Kupo d'Etat's line (`crate::amk`).
    Moogle(crate::amk::Log),
    /// A Shantotto Ascension's line (`crate::asa`).
    Ascension(crate::asa::Log),
    /// A key item obtained in area `zone` that nothing else in the log told
    /// (`authority::key_item_actions`).
    KeyItemObtained {
        zone: u16,
        key: crate::key_items::Held,
    },
    /// A way of Delkfutt's Tower examined without its key, in area `zone`.
    TowerLocked {
        zone: u16,
    },
    /// Rhapsodies of Vana'diel's line (`crate::rov`).
    Rhapsodies(crate::rov::Log),
    /// The Sky gods' ??? and called monsters (`crate::sky`).
    Sky(crate::sky::Log),
    /// The Sea's ??? and called monsters (`crate::sea`).
    Sea(crate::sea::Log),
    /// Limbus: the cards and the Cosmo-Cleanse (`crate::limbus`).
    Limbus(crate::limbus::Log),
    /// Abyssea's ??? and called notorious monsters (`crate::abyssea_nms`).
    AbysseaNm(crate::abyssea_nms::Log),
    /// The field ??? and the Voidwalkers (`crate::field_pops`).
    FieldPop(crate::field_pops::Log),
    /// Dynamis: the unlock, the hourglass, the hour and the ejection
    /// (`crate::dynamis`).
    Dynamis(crate::dynamis::Event),
    /// Assault: the tag, orders, armband, a mission's clock, objective,
    /// points and settlement (`crate::assault`).
    Assault(crate::assault::Event),
    /// Nyzul Isle Investigation: the orders, the disc, a floor's lines,
    /// the clock, the tokens (`crate::nyzul`).
    Nyzul(crate::nyzul::Event),
    /// A temporary item obtained, used or gone (`crate::temporary_items`).
    Temporary(crate::temporary_items::Event),
    /// re846: a title earned (`crate::titles`; the viewer names it from
    /// the owned title table when it has one).
    TitleEarned(u16),
    /// re847: an item reward given (`crate::item_awards`).
    RewardObtained {
        item: crate::inventory::Item,
        count: u16,
    },
    /// re847: an item reward waits for room in the bag.
    RewardWaiting(crate::inventory::Item),
    /// A quest's person took these from the bag (item, count).
    HandedOver(u16, u16),
    /// re848: a kept Elixir used (`kept_uses`): the HP and MP it restored.
    ItemRecovered {
        item: crate::inventory::Item,
        hp: u16,
        mp: u16,
    },
    /// re847: the current title changed at a title-changer NPC.
    TitleChanged(u16),
    /// re814: WotG mission 7's battlefield was entered, won, lost to the
    /// time limit or left (`Fell`: knocked out).
    WingsBattlefield(crate::battlefield::Event),
    /// re814: the battlefield was left through its arena gateway.
    WingsBattlefieldLeft,
    /// re803: Abyssea's clock, cruor and quests (`abyssea::Event`).
    Abyssea(crate::abyssea::Event),
    /// re816: Seekers of Adoulin's missions, quests and Waypoints
    /// (`soa::Event`).
    Adoulin(crate::soa::Event),
    /// re823: Trust quests, calls and releases (`trust::Event`).
    Trust(crate::trust::Event),
    /// re817: a field monster's drop, the treasure pool and Signet
    /// (`field_drops::Event`).
    FieldDrop(crate::field_drops::Event),
    /// Conquest points earned or spent, Signet worn off (`conquest::Event`).
    Conquest(crate::conquest::Event),
    /// Records of Eminence (`crate::roe`).
    Eminence(crate::roe::Event),
    /// A Chains of Promathia text stage completed its mission step.
    PromathiaMission(u8),
    /// A Treasures of Aht Urhgan text stage completed its mission step (28B).
    AhtUrhganMission(u8),
    /// A Treasures of Aht Urhgan battlefield was entered, won or lost (28D;
    /// The Black Coffin 28E; Shield of Diplomacy 28F; Puppet in Peril, Shades
    /// of Vengeance and Legacy of the Lost 28G; Path of Darkness and
    /// Nashmeira's Plea 28H).
    AhtUrhganBattlefield {
        index: u8,
        event: crate::battlefield::Event,
    },
    /// A Great Ameretat dropped Jody's acid while Royal Puppeteer was due
    /// (28D).
    AhtUrhganAcid,
    /// A Treasures of Aht Urhgan finale reward was received (28I): the
    /// Imperial Standard, the chosen ring or the Glory Crown.
    AhtUrhganItem(crate::inventory::Item),
    /// A Chains of Promathia path talk set its branch bit (5-3, 27H).
    PromathiaPath(u16),
    /// The Empyreal Paradox win completed 8-4 Dawn (27Q).
    PromathiaDawnFought,
    /// Explicit authored living withdrawal, not a timeout, KO or victory.
    HollaRetreated,
    /// A Chains of Promathia battlefield was entered, won or lost.
    PromathiaBattlefield {
        index: u8,
        event: crate::battlefield::Event,
    },
    /// A Rise of the Zilart battlefield was entered, won (authored) or lost.
    ZilartBattlefield {
        index: u8,
        event: crate::battlefield::Event,
    },
    QuestCompleted {
        id: u32,
        gil: u32,
    },
    RoyalMissionAccepted(crate::nation_mission::royal::Mission),
    RankSevenEvent {
        mission: crate::nation_mission::rank_seven::Mission,
        complete: bool,
    },
    MarauderSpecial(crate::special_abilities::Ability),
    SecretWeapon(crate::nation_mission::rank_seven::secret::Event),
    RoyalMissionEvent {
        mission: crate::nation_mission::royal::Mission,
        complete: bool,
    },
    NationMissionAccepted(crate::nation_mission::Id),
    /// re777: the owned offer event ended on the decline answer.
    NationMissionDeclined(crate::nation_mission::Id),
    /// re781: the same for a 6-1..9-2 mission (its label).
    LaterMissionDeclined(&'static str),
    NationMissionCompleted(crate::nation_mission::Id),
    NationMissionInvestigated(crate::nation_mission::Id),
    /// Gate N1: a mission NPC plays an owned event (`nation_events::cue`);
    /// presentation plays it through the cutscene player.
    MissionCue {
        nation: crate::other_nations::Nation,
        rank: u8,
        step: u8,
        npc: u32,
        advances: bool,
    },
    /// Gate N1: a step of an owned-event mission was carried out.
    MissionStep {
        nation: crate::other_nations::Nation,
        rank: u8,
        step: u8,
    },
    NationMissionItem {
        item: Item,
        received: bool,
    },
    ObjectiveAccepted {
        giver: u32,
        required: u16,
    },
    ObjectiveProgress {
        kills: u16,
        required: u16,
    },
    ObjectiveClaimed {
        giver: u32,
        xp: u32,
        job: Job,
    },
    RegionalReward {
        giver: u32,
        gil: u32,
    },
    /// One authored artifact route step: the earned piece, or the refusal.
    Artifact {
        chain: crate::artifact_chains::Chain,
        piece: crate::artifact_chains::Piece,
        earned: bool,
    },
    CompanionJoined(crate::party::Member),
    CompanionLeft(crate::party::Member),
    CompanionAction(crate::party_battle::Event),
    PartyOrder(crate::party_battle::Order),
    PetOrder(crate::pets::Command),
    SummonerAbility(crate::summoner::Ability),
    SummonCast {
        summon: crate::summoner::Summon,
        complete: bool,
    },
    BloodPact {
        id: crate::summoner_pacts::Id,
        target: crate::pets::Target,
        amount: u16,
    },
    /// A level 76-99 ability used (`crate::post75_abilities`); `amount` is
    /// its HP, TP or MP figure when it has one.
    Post75Ability {
        ability: crate::post75_abilities::Ability,
        amount: Option<u16>,
    },
    /// An ability of `crate::job_kit` used; `amount` is its figure (TP, a
    /// daze's level) when its message has one.
    JobKit {
        ability: crate::job_kit::Ability,
        target: Option<crate::practice::Opponent>,
        amount: u16,
    },
    /// One of its effects wore off the player.
    JobKitOff(crate::job_kit::Effect),
    /// A level 76-99 ability's effect wore off.
    Post75AbilityOff(crate::post75_abilities::Ability),
    DragoonAbility {
        ability: crate::dragoon::Ability,
        amount: u16,
        target: Option<crate::pets::Target>,
    },
    WyvernBreath {
        pet: crate::pets::Recipient,
        target: crate::pets::Target,
        action: u16,
        amount: u16,
    },
    BeastmasterAbility {
        ability: crate::beastmaster::Ability,
        success: bool,
    },
    BeastmasterGauge {
        actor: u32,
        chance: u8,
    },
    BeastmasterMove {
        id: crate::beastmaster::MoveId,
        target: crate::pets::Target,
        amount: u16,
    },
    BeastmasterScan {
        actor: u32,
        distance: u16,
    },
    /// The player's called pet (its profile) was defeated.
    PetFell {
        profile: u16,
    },
    PetReleased {
        kind: crate::pets::Kind,
        source: Option<u32>,
    },
    PetHit {
        pet: crate::pets::Recipient,
        target: crate::pets::Target,
        amount: u16,
        outgoing: bool,
    },
    AreaEquipmentClaimed {
        giver: u32,
        item: crate::inventory::Item,
    },
    EnemyDrop {
        item: crate::inventory::Item,
        count: u16,
        delivery: crate::loot::Delivery,
    },
    LootCollected {
        count: u16,
    },
    LearnedFastBlade,
    LearnedHeavySwing,
    LearnedWaspSting,
    LearnedCombo,
    Poisoned {
        opponent: Opponent,
        ticks: u16,
    },
    Started(Opponent),
    /// re717: a monster TP move used on a companion or on the monster
    /// itself (`amount` is the damage dealt or the HP restored).
    MonsterSkill {
        opponent: Opponent,
        skill: crate::monster_skills::Skill,
        recipient: crate::monster_skills::Recipient,
        amount: u16,
    },
    /// re830: a monster readies a TP move (LandSandBoat's category 7 start,
    /// message 43 "readies"): it lands once its readying window has passed
    /// (`monster_skills::Move::prepare_ticks`). Session-only.
    MonsterReadies {
        opponent: Opponent,
        skill: crate::monster_skills::Skill,
    },
    /// re830: a readied TP move was interrupted (the monster was stunned,
    /// put to sleep or terrorised before it landed): it never lands.
    MonsterSkillInterrupted {
        opponent: Opponent,
        skill: crate::monster_skills::Skill,
    },
    /// re768: a monster TP move's status took hold on its holder (`gained`,
    /// pushed right after the move's own entry) or wore off. Session-only,
    /// like the statuses; the log takes the owned messages 242 / 186 / 206.
    MonsterStatus {
        holder: crate::monster_skills::Holder,
        status: crate::monster_skills::Status,
        gained: bool,
    },
    /// re778: a monster's Shell or Stoneskin took `amount` of the damage the
    /// player's last hit on it dealt (restored to it). Session-only.
    MonsterWard {
        opponent: Opponent,
        status: crate::monster_skills::Status,
        amount: u16,
    },
    Hit {
        opponent: Opponent,
        outgoing: bool,
        amount: u16,
        source: Source,
        braced: bool,
    },
    /// re721: the next melee `Hit` with this opponent and direction (same
    /// tick) was a critical hit. Pushed ahead of it; presentation and log
    /// only (the original's message 67 and the `crtl` branch of `dada`).
    Critical {
        opponent: Opponent,
        outgoing: bool,
    },
    /// re723: a field monster's spell (`monster_spells`): its start, its
    /// interruption and every result that is not damage to the player (the
    /// player's damage is an incoming `Hit` with `Source::Real`).
    MonsterSpell {
        opponent: Opponent,
        spell: crate::spellbook::Spell,
        event: MonsterSpellEvent,
    },
    /// re723: the next melee `Hit` with this opponent and direction (same
    /// tick) carried an added effect: an enspell's extra damage (already in
    /// the hit's amount) or a monster's on-hit affliction. Presentation and
    /// log only (message 163 and `dada`'s `atpr` branch).
    AddedEffect {
        opponent: Opponent,
        outgoing: bool,
        effect: AddedKind,
    },
    /// re723: the player answered this opponent's melee swing (same tick)
    /// with a counter (the MNK Counter trait) or Retaliation; `amount` is the
    /// damage the counter dealt. Presentation and log only (message 33 /
    /// 536 and `dam0`'s counter branch, `cnt0`).
    Counter {
        opponent: Opponent,
        amount: u16,
        retaliation: bool,
    },
    Healed {
        amount: u16,
        source: Source,
    },
    Casting(Source),
    Interrupted(Source),
    Won {
        opponent: Opponent,
        xp: u32,
        job: Option<Job>,
        /// The experience chain's number (0: none, `crate::exp_chain`).
        chain: u16,
    },
    /// re794: a victory's EXP became limit points; `merit_total` is the
    /// merit-point stock when a point was earned (owned messages 371, 50).
    LimitPoints {
        points: u32,
        merit_total: Option<u8>,
        /// The chain's number (0: none).
        chain: u16,
    },
    /// re799: a victory's capacity points; `job_point_total` is the main
    /// job's job points when one was earned (LandSandBoat messages 718, 719).
    CapacityPoints {
        points: u32,
        job_point_total: Option<u16>,
        /// The capacity chain's number (0: none).
        chain: u16,
    },
    /// re799: a job point type raised (LandSandBoat message 720).
    JobPointRaised {
        job: Job,
        index: u8,
        rank: u8,
    },
    Lost(Opponent),
    Stopped(Opponent),
    /// The player's main job (or training) level changed after a reward:
    /// the original's message 9 (level up) or 11 (level down).
    Level {
        job: Option<Job>,
        level: u16,
        up: bool,
    },
    /// re876: a synthesis made `count` of `item` (quality 0 normal, 1-3
    /// high quality tiers).
    Synthesized {
        item: u16,
        count: u8,
        quality: u8,
    },
    /// re919: a desynthesis gave `count` of `item` (quality 0 normal, 1-3
    /// the high quality tiers).
    Desynthesized {
        item: u16,
        count: u8,
        quality: u8,
    },
    /// re919: a guild key item bought (ENGINE: for gil).
    CraftKeyItem {
        id: u16,
        gil: u32,
    },
    /// re876: a synthesis broke (the crystal is lost).
    SynthesisFailed,
    /// re876: a broken synthesis lost this ingredient.
    SynthesisLost {
        item: u16,
    },
    /// re876: a synthesis was cancelled before anything was spent.
    SynthesisCanceled(crate::crafting::Cancel),
    /// re876: a craft skill rose, reached a level or dropped (owned
    /// battle messages 38, 53, 310).
    CraftSkill(crate::crafting::Change),
    /// re876: a guild rank test passed.
    CraftRank {
        craft: crate::crafting::Craft,
        rank: u8,
    },
    /// ENGINE: the craft stands at its guild rank's cap: what the guild
    /// master takes for the next one (`crate::crafting::test_item`).
    CraftCapped {
        craft: crate::crafting::Craft,
        rank: u8,
    },
    /// ENGINE: what a guild master wants for the next rank (`rank`): its
    /// test item, or a higher skill first.
    CraftTest {
        craft: crate::crafting::Craft,
        rank: u8,
        ready: bool,
    },
    /// ENGINE: a "Synthesize all" ended after `done` syntheses.
    SynthesisRunEnded {
        done: u16,
        why: crate::authority::SynthesisRunEnd,
    },
    /// re876: a craft renounced to Craftsman 70.0.
    CraftRenounced {
        craft: crate::crafting::Craft,
    },
    /// re876: crafting supplies bought or sold (ENGINE).
    CraftSupply {
        item: u16,
        count: u16,
        gil: u32,
        bought: bool,
    },
    /// re878: a fishing line (`crate::fishing::Event`).
    Fishing(crate::fishing::Event),
    /// A harvesting, excavation, logging or mining line (`crate::helm::Event`).
    Helm(crate::helm::Event),
    /// A line of the side systems (`crate::side_systems`).
    Side(crate::side_systems::Event),
    /// A line of a used item (`crate::item_uses`).
    Item(crate::item_uses::Event),
    /// A satchel item eaten or drunk (`crate::meals`): a food (`ate`), or
    /// a medicine with what it restored and how many effects it removed.
    SatchelUsed {
        item: u16,
        ate: bool,
        hp: u16,
        mp: u16,
        removed: u8,
    },
    /// An item found in a treasure chest or coffer (`crate::treasure`):
    /// a bag item or a crafting item.
    TreasureFound(u16),
    /// An orb battlefield's event (`crate::bcnm`).
    OrbBattlefield(crate::bcnm::Event),
    /// A defeat counted toward the training regime (`crate::regimes`): the
    /// slot's new count and what it needs.
    RegimeProgress {
        killed: u8,
        needed: u8,
    },
    /// The training regime is complete: the experience it gave (its gil
    /// follows as `EnemyGil`).
    RegimeComplete {
        exp: u32,
    },
}
/// ENGINE: a pet's melee hit in the engine's wording, with the pet and its
/// target named by the caller (`outgoing`: the pet hits; else it is hit).
pub fn pet_hit_text(pet: &str, target: &str, amount: u16, outgoing: bool) -> String {
    let mut line = if outgoing {
        format!("{pet} hits {target}: {amount} HP.")
    } else {
        format!("{pet} takes {amount} damage from {target}.")
    };
    // The line starts with a capital ("Your pet", "The enemy's pet").
    if let Some(first) = line.get(..1) {
        line.replace_range(..1, &first.to_uppercase());
    }
    line
}
impl Kind {
    /// re847: a reward line (a title earned, an item reward given or
    /// waiting) that follows the line of the completion that earned it.
    pub fn is_award(&self) -> bool {
        matches!(
            self,
            Self::TitleEarned(_) | Self::RewardObtained { .. } | Self::RewardWaiting(_)
        )
    }
    pub fn line(self) -> String {
        match self {
            Self::PartyAbility { ability, member, opponent, affected, ce, ve } => {
                use crate::party_abilities::Ability;
                match ability {
                    Ability::Provoke => format!("Provoke draws {}'s attention.", opponent.map_or(std::borrow::Cow::Borrowed("the enemy"), Opponent::label)),
                    Ability::Warcry => format!("Warcry: attack raised for {affected} nearby party members for 30 seconds."),
                    Ability::Accomplice | Ability::Collaborator => format!("{}: {} enmity moved (CE {ce}, VE {ve}; your caps apply).", ability.name(), member.map_or("Party member", crate::party_battle::label)),
                }
            },
            Self::RangedStarted{target:_,spent}=>if spent {"Aiming: one ammunition spent.".into()}else{"Aiming a returning weapon.".into()},
            Self::SamuraiWeaponSkill{id,cost,effective_tp}=>format!("{}: {cost} TP paid, {effective_tp} effective TP.",id.name()),
            Self::SamuraiAbility{ability,tp,ally}=>if ability==crate::samurai::Ability::Shikikoyo{format!("Shikikoyo transfers {tp} TP to {:?}.",ally)}else if tp>0{format!("{} grants {tp} TP.",ability.label())}else{format!("{} takes effect.",ability.label())},
            Self::SamuraiBash{opponent,amount,plague}=>format!("Blade Bash hits {} for {amount}{}.",opponent.label(),if plague{" and inflicts Plague"}else{""}),
            Self::SamuraiPlague{target:_,mp,tp}=>format!("Plague drains {mp} MP and {tp} TP."),
            Self::ThirdEye{opponent,counter,retained}=>format!("Third Eye anticipates {}{}{}.",opponent.label(),if counter{" and counters"}else{""},if retained{"; anticipation remains"}else{""}),
            Self::Zanshin{opponent,amount}=>format!("Zanshin hits {} for {amount}.",opponent.label()),
            Self::RangerStarted{target:_,reserved,spent,weapon_skill,eagle}=>{
                let action=weapon_skill.map(|id|id.name()).unwrap_or(if eagle {"Eagle Eye Shot"}else{"ranged attack"});
                let tp=if weapon_skill.is_some(){"; all TP spent"}else{""};
                format!("Aiming {action}: ammunition reserved {reserved}, spent {spent}{tp}.")
            },
            Self::RangedWeaponSkillStarted{id}=>format!("Aiming {}: all TP and one ammunition spent.", id.name()),
            Self::RangedCancelled=>"Projectile cancelled. Spent ammunition is not refunded.".into(),
            Self::WeaponSkillEffect{opponent,ticks} => if ticks==0 {
                format!("{} resists Shield Break's Evasion Down.",opponent.label())
            } else {
                format!("{}: Evasion -40 for {} seconds.",opponent.label(),ticks.div_ceil(60))
            },
            Self::WeaponSkillStatus { opponent, id, status } => {
                format!("{}: {} takes {}.", id.name(), opponent.label(), status.label())
            }

            Self::ControlMagic{spell,opponent,applied,amount,duration,hp,mp}=>{
                let label=spell.definition().label;
                if !applied {format!("{label} has no effect on {}.",opponent.label())}
                else if spell==crate::spellbook::Spell::Drain {format!("Drain absorbs {amount} HP from {}; you recover {hp} HP.",opponent.label())}
                else if spell==crate::spellbook::Spell::Aspir {format!("Aspir absorbs {amount} MP from {}; you recover {mp} MP.",opponent.label())}
                else if spell==crate::spellbook::Spell::Dispel {format!("{} {} one beneficial effect.",label,if applied {format!("removes from {}",opponent.label())} else {format!("has no effect on {}",opponent.label())})}
                else if duration>0 {format!("{} is afflicted by {label} for {} seconds.",opponent.label(),duration.div_ceil(60))}
                else {format!("{label} hits {} for {amount} damage.",opponent.label())}
            },
            Self::MagicResisted{spell,opponent,divisor}=>{
                if divisor == 0 {
                    format!("{} is fully resisted by {}.", spell.definition().label, opponent.label())
                } else {
                    format!("{} is partially resisted by {} ({} damage).", spell.definition().label, opponent.label(), match divisor {2=>"50%",4=>"25%",_=>"12.5%"})
                }
            },
            Self::CompanionAbility{member,ability}=>format!("{} uses {}.",crate::party_battle::label(member),ability.definition().label),
            Self::AbilityRecovery{actor,ability,effect}=>format!("{} removes {} from {}.",ability.definition().label,effect.label(),if actor==0 {"you"} else {crate::party_battle::label(crate::party::Member::decode(actor).expect("bounded recovery actor"))}),
            Self::FriendlyPoison{actor,amount}=>format!("Poison deals {amount} damage to {}.",if actor==0 {"you"} else {crate::party_battle::label(crate::party::Member::decode(actor).expect("bounded poison actor"))}),
            Self::JobAbility{ability,cancelled}=>format!("{} {}.",ability.definition().label,if cancelled {"effect removed; recast retained"} else {"activated"}),
            Self::Chakra{healed}=>format!("Chakra restores {healed} HP."),
            Self::MeritAbility{row,value}=>format!("{} ({value}).",row.label()),
            Self::Converted{hp,mp,exchanged:true}=>format!("Convert exchanges your HP and MP: {hp} HP, {mp} MP. Excess above each maximum is lost."),
            Self::Converted{exchanged:false,..}=>"Convert has no effect at zero MP; the recast is spent.".into(),
            Self::Boost{charges}=>format!("Boost banks one stored punch; {charges} ready for Chi Blast."),
            Self::ChiBlast{damage,charges,..}=>if damage==0 {"Chi Blast spends the stored punches with no visible effect; recast spent.".into()} else {format!("Chi Blast spends {charges} stored punches for {damage} damage.")},
            Self::Steal{result,..}=> match result {
                crate::steal::Attempt::Stolen(item)=>format!("Steal: obtained {}.",item.label()),
                crate::steal::Attempt::Failed=>"Steal failed; recast spent.".into(),
                crate::steal::Attempt::NoItem=>"Steal: nothing available; recast spent.".into(),
                crate::steal::Attempt::Unavailable=>"Steal: item could not be received.".into(),
            },
            Self::Mug{damage,..}=>if damage==0 {"Mug failed; recast spent.".into()} else {format!("Mug deals {damage} damage.")},
            Self::SupportMagic{spell,member}=>format!("{} gains {}.",crate::party_magic::label(member),spell.definition().label),
            Self::BlinkAbsorbed{remaining}=>format!("Blink absorbs the melee hit; {remaining} shadow{} remain.",if remaining==1 {""} else {"s"}),
Self::QuickDraw{card,amount}=>format!("{} Quick Draw hits for {amount}.",crate::corsair_cards::card(card).map_or("Card",|(c,_)|c.label())),Self::HelixHit{native,amount,dot}=>if dot {format!("Helix deals {amount} damage over time.")} else {format!("{} hits for {amount}.",crate::scholar::HELIX.iter().position(|h|h.0==native).map_or("Helix",crate::scholar::helix_name))},
Self::FlourishResolved{flourish,opponent,applied}=>{let name=match crate::dancer::Flourish::decode(flourish){Some(crate::dancer::Flourish::DesperateFlourish)=>"Desperate Flourish",Some(crate::dancer::Flourish::ViolentFlourish)=>"Violent Flourish",Some(crate::dancer::Flourish::WildFlourish)=>"Wild Flourish",None=>"Flourish"};if applied {format!("{name} takes effect on {}.",opponent.label())} else {format!("{} resists {name}.",opponent.label())}},
Self::WaltzHealed{waltz,amount}=>format!("{} restores {amount} HP.",crate::dancer::Waltz::decode(waltz).map_or("Waltz",|w|w.label())),
Self::PhantomRoll{roll,total}=>{let name=crate::corsair_rolls::ROLLS.get(usize::from(roll)).map_or("Phantom Roll",|r|r.name);if total>11 {format!("{name}: {total}. Bust!")} else {format!("{name}: {total}.")}},
Self::BlueMagicEnfeeble{native,opponent,applied}=>{let name=crate::blue_catalog::by_native(native).map_or("Blue Magic",|s|s.name);if applied {format!("{name} takes effect on {}.",opponent.label())} else {format!("{} resists {name}.",opponent.label())}},
Self::BlueMagicHealed{native,amount}=>format!("{} restores {amount} HP.",crate::blue_catalog::by_native(native).map_or("Blue Magic",|s|s.name)),
Self::BlueMagicHit{native,opponent,amount}=>{let name=crate::blue_catalog::by_native(native).map_or("Blue Magic",|s|s.name);if amount==0 {format!("{name} misses {}.",opponent.label())} else {format!("{name} hits {} for {amount}.",opponent.label())}},
Self::BlueMagicLearned{native}=>format!("You learn {}!",crate::blue_catalog::by_native(native).map_or("Blue Magic",|s|s.name)),
Self::MaatShadowAbsorbed{remaining}=>format!("Maat's shadow absorbs your hit; {remaining} remain."),
Self::MijinGakure{opponent,amount}=>format!("Mijin Gakure deals {amount} damage to {}.",opponent.label()),
Self::NinjutsuEnfeeble{native,opponent,applied,divisor}=>{let name=crate::ninja_catalog::by_native(native).map_or("Ninjutsu",|n|n.name);if divisor==0 {format!("{} resists {name}.",opponent.label())} else if applied {format!("{name} takes effect on {}.",opponent.label())} else {format!("{name} has no effect on {}.",opponent.label())}},
Self::NinjutsuDamage{native,opponent,amount,divisor}=>{let name=crate::ninja_catalog::by_native(native).map_or("Ninjutsu",|n|n.name);if divisor==0 {format!("{} resists {name}.",opponent.label())} else if divisor>1 {format!("{name} hits {} for {amount} (resisted 1/{divisor}).",opponent.label())} else {format!("{name} hits {} for {amount}.",opponent.label())}},
Self::NinjutsuReleased{native,applied}=>format!("{} {}.",crate::ninja_catalog::by_native(native).map_or("Ninjutsu",|n|n.name),if applied {"takes effect"} else {"has no effect"}),
                        Self::UtsusemiAbsorbed{remaining}=>format!("A shadow absorbs the melee hit; {remaining} shadow{} remain.",if remaining==1 {""} else {"s"}),
            Self::ShieldBlocked {amount,..} => format!("Shield blocks {amount} damage."),
            Self::Critical {opponent,outgoing} => if outgoing {format!("Critical hit on {}!",opponent.label())} else {format!("{} scores a critical hit!",opponent.label())},
            Self::Reprisal {opponent,amount} => format!("Reprisal deals {amount} damage to {}.",opponent.label()),
            Self::Defended {opponent,recipient,skill} => {
                let actor=if recipient==0 {"You".into()} else if let Ok(m)=u8::try_from(recipient).map_err(|_|()).and_then(|v|crate::party::Member::decode(v).map_err(|_|())) {crate::party_battle::label(m).into()} else if recipient==crate::nation_mission::finale::TRION {"Trion".into()} else {opponent.label()};
                format!("{actor}: {} activates.",skill.label())
            },
            Self::MagicSkillUp {skill,total,..} => format!("{} skill rises to {}.{}.",skill.label(),total/10,total%10),
            Self::SkillUp {skill,total,..} => format!("{} skill rises to {}.{}.",skill.label(),total/10,total%10),
            Self::Skillchain{chain,opponent,damage} => {
                let elements: Vec<&str> = crate::retail_weapon_skills::burst_elements(chain).iter().map(|e| e.label()).collect();
                let hurt = if damage > 0 { format!(" {} takes {damage} points of damage.", opponent.label()) } else { String::new() };
                format!("Skillchain: {} on {}!{hurt} {} burst window open.",chain.label(),opponent.label(),elements.join("/"))
            }
            Self::MagicBurst{chain,opponent,spell} => format!("Magic burst: {} rides {}'s {} window on {}.",spell.definition().label,chain.label(),crate::skillchains::element(chain).label(),opponent.label()),
            Self::FriendlyMagic{spell,member,amount,raised}=>if raised {format!("{} revives {}. Weakness: 5 minutes.",spell.definition().label,crate::party_magic::label(member))}else{format!("{} restores {amount} HP to {}.",spell.definition().label,crate::party_magic::label(member))},
            Self::EnemyGil { amount, received: true } => format!("Obtained {amount} gil."),
            Self::EnemyGil { amount: _, received: false } => "Gil limit reached; no gil received.".into(),
            Self::PassageBlocked(reason) => reason.into(),
            Self::ShadowPhaseTwo=>"The Shadow Lord rises in his second form. Defeat him to finish the battle.".into(),
            Self::BossBarrier(b)=>format!("Shadow Lord: {}.",b.label()),
            Self::BossMove(m)=>format!("Shadow Lord uses {}.",m.label()),
            Self::EnemyMagic(e)=>e.line(),
            Self::FieldMagic(e)=>e.line(),
            Self::Reinforcement=>"An Ancient Warrior entered the battlefield.".into(),
            Self::BattlefieldExpired=>"The battlefield time limit expired. Return to the entrance to retry.".into(),
            Self::QuestAccepted(id) if crate::quest_log::name_by_code(id).is_some() => format!("Quest accepted: {}.", crate::quest_log::name_by_code(id).unwrap()),
            Self::QuestCompleted { id, gil } if crate::quest_log::name_by_code(id).is_some() => { let name = crate::quest_log::name_by_code(id).unwrap(); if gil > 0 { format!("{name} complete. You receive {gil} gil.") } else { format!("{name} complete.") } }
            Self::QuestAccepted(id) if id==crate::support_job::QUEST_ID => "Quest accepted: Elder Memories.".into(),
            Self::QuestCompleted {id,gil:_} if id==crate::support_job::QUEST_ID => "Elder Memories complete. Support jobs unlocked; leave Selbina before selecting one.".into(),
            Self::CloudStone(g)=>format!("Traded one Kindred's Seal. Key item obtained: {}.",crate::limit_break::clouds::STONES.get(usize::from(g)).unwrap_or(&"Strange stone")),
            Self::MaatAction(e)=>match e {
                crate::maat::Event::Cast(s)=>format!("Maat begins casting {}.",s.definition().label),
                crate::maat::Event::Interrupted(s)=>format!("Maat's {} is interrupted.",s.definition().label),
                crate::maat::Event::Impact(s)=>format!("Maat finishes {}.",s.definition().label),
                crate::maat::Event::Special(a)=>format!("Maat uses {}.",a.label()),
                crate::maat::Event::Invincible=>"Maat uses Invincible.".into(),
                crate::maat::Event::BloodWeapon=>"Maat uses Blood Weapon.".into(),
                crate::maat::Event::Familiar=>"Maat uses Familiar on his surviving pet.".into(),
                crate::maat::Event::SpiritSurge=>"Maat absorbs his wyvern with Spirit Surge.".into(),
                crate::maat::Event::AstralFlow=>"Maat uses Astral Flow.".to_owned(),
                crate::maat::Event::BardSong=>"Maat begins to sing.".to_owned(),
                crate::maat::Event::NinjaUtsusemi=>"Maat casts Utsusemi: Ni.".to_owned(),
                crate::maat::Event::BlueStrike{azure}=>if azure {"Maat's Azure Lore Blue Magic strikes!".to_owned()} else {"Maat casts Blue Magic.".to_owned()},
                crate::maat::Event::AzureLore=>"Maat uses Azure Lore!".to_owned(),
                crate::maat::Event::CorsairDraw=>"Maat uses Quick Draw.".to_owned(),
                crate::maat::Event::WildCard=>"Maat uses Wild Card!".to_owned(),
                crate::maat::Event::DancerFlourish=>"Maat uses Violent Flourish.".to_owned(),
                crate::maat::Event::Trance=>"Maat uses Trance!".to_owned(),
                crate::maat::Event::ScholarHelix=>"Maat casts a Helix.".to_owned(),
                crate::maat::Event::TabulaRasa=>"Maat uses Tabula Rasa!".to_owned(),
                crate::maat::Event::MijinGakure=>"Maat uses Mijin Gakure!".to_owned(),
                crate::maat::Event::SummonerPact{ward,astral_flow}=>format!("Maat orders {}.",if astral_flow {"an Astral Flow pact"} else if ward {"a Ward pact"} else {"a Rage pact"}),
                crate::maat::Event::DragoonJump{kind}=>format!("Maat uses {}.",match kind {1=>"Jump",2=>"High Jump",_=>"Super Jump"}),
                crate::maat::Event::MeikyoShisui=>"Maat uses Meikyo Shisui:3000 finite TP.".into(),
                crate::maat::Event::SamuraiAim{strike}=>format!("Maat prepares Samurai weapon skill {strike};1000 TP paid."),
                crate::maat::Event::SamuraiStrike{strike}=>format!("Maat releases Samurai weapon skill {strike}."),
                crate::maat::Event::SamuraiInterrupted{strike}=>format!("Maat's paid Samurai weapon skill {strike} is interrupted."),
                crate::maat::Event::RangedAim{eagle_eye}=>if eagle_eye {"Maat prepares Eagle Eye Shot.".into()} else {"Maat takes aim.".into()},
                crate::maat::Event::RangedShot{eagle_eye}=>if eagle_eye {"Maat releases Eagle Eye Shot.".into()} else {"Maat releases a ranged shot.".into()},
                crate::maat::Event::RangedInterrupted{..}=>"Maat's paid ranged aim is interrupted.".into(),
                crate::maat::Event::Technique(t)=>format!("Maat prepares {}.",t.label()),
            },
            Self::MaatHealed{amount,source}=>format!("Maat recovers {amount} HP with {}.",source.label()),
            Self::AuxiliaryMp { id, target, amount } => {
                let who = match target {
                    crate::pets::Target::Enemy(enemy) => crate::practice::Opponent::Area(enemy).label().into_owned(),
                    crate::pets::Target::Friendly(crate::pets::Recipient::Player) => "you".into(),
                    crate::pets::Target::Friendly(crate::pets::Recipient::Companion(member)) => crate::party_battle::label(member).into(),
                    crate::pets::Target::Friendly(_) => "the pet".into(),
                };
                if matches!(id, crate::weapon_skills::Id::PupEnergySteal | crate::weapon_skills::Id::PupEnergyDrain) {
                    format!("{} absorbs {amount} MP from {who}.", id.name())
                } else {
                    format!("{} restores {amount} MP to {who}.", id.name())
                }
            },
            Self::MaatManaDrain{amount}=>format!("Maat drains {amount} MP with Aspir."),
            Self::SpecialAbility{actor,ability}=>format!("{} {} {}.",if actor==0 {"You"}else if actor<=6 {crate::party_battle::label(crate::party::Member::ALL[actor as usize-1])}else{"Maat"},if actor==0 {"use"}else{"uses"},ability.label()),
            Self::QuestAccepted(id) if id==crate::limit_break::clouds::QUEST_ID=>"Quest accepted: Riding on the Clouds. F4 records your four clues.".into(),
            Self::QuestCompleted{id,gil:_} if id==crate::limit_break::clouds::QUEST_ID=>"Riding on the Clouds complete. Level limit raised to 70; earn EXP normally.".into(),
            Self::QuestAccepted(id) if crate::limit_break::beyond::quest(id).is_some() => format!("Quest accepted: {}.", crate::limit_break::beyond::quest(id).unwrap().name),
            Self::QuestCompleted { id, gil: _ } if crate::limit_break::beyond::quest(id).is_some() => { let q = crate::limit_break::beyond::quest(id).unwrap(); format!("{} complete. Level limit raised to {}; earn EXP normally to advance.", q.name, q.to) }
            Self::NationMissionItem { item, received: true } if matches!(item, crate::inventory::Item::KindredsCrest | crate::inventory::Item::HighKindredsCrest) => format!("Obtained a {}. The Nomad Moogle in Ru'Lude Gardens collects these.", item.label()),
            Self::NationMissionItem { item, received: false } if matches!(item, crate::inventory::Item::KindredsCrest | crate::inventory::Item::HighKindredsCrest) => format!("No room for the {}. Free a bag slot.", item.label()),
            Self::QuestAccepted(id) if id == crate::limit_break::QUEST_ID => "Quest accepted: In Defiant Challenge.".into(),
            Self::QuestCompleted { id, gil: _ } if id == crate::limit_break::QUEST_ID => "In Defiant Challenge complete. Level limit raised to 55; earn EXP normally to advance.".into(),
            Self::NationMissionItem { item, received: true } if crate::limit_break::ITEMS.contains(&item) => format!("Obtained {}. Maat in Ru'Lude Gardens requests this for In Defiant Challenge.", item.label()),
            Self::LimitBreakEvent(message)=>message.into(),
            Self::WingsSignatures(1) => "You have gathered 1 signature for the North-bound Petition!".into(),
            Self::WingsSignatures(n) => format!("You have gathered {n} signatures for the North-bound Petition!"),
            Self::WingsPetition(n) => format!("Current North-bound Petition: {n}."),
            Self::TitleEarned(id) => format!("You have earned the title: {}.", crate::titles::fallback_name(id)),
            Self::RewardObtained { item, count: 1 } => format!("Obtained: {}.", item.label()),
            Self::RewardObtained { item, count } => format!("Obtained: {} x{count}.", item.label()),
            Self::ItemRecovered { item, hp, mp } => format!("You use the {}. You recover {hp} HP and {mp} MP.", item.label()),
            Self::RewardWaiting(item) => format!("{} cannot be obtained: your inventory is full. It waits for you.", item.label()),
            Self::HandedOver(item, 1) => format!("You hand over: {}.", crate::quest_log::item_name(item)),
            Self::HandedOver(item, n) => format!("You hand over: {} x{n}.", crate::quest_log::item_name(item)),
            Self::TitleChanged(id) => format!("Your title is now {}.", crate::titles::fallback_name(id)),
            Self::Moogle(log) => log.text(),
            Self::Ascension(log) => log.text(),
            Self::KeyItemObtained { key, .. } => format!("Obtained key item: {}.", key.name()),
            Self::TowerLocked { .. } => "It is locked. A Delkfutt Key opens it.".into(),
            Self::Rhapsodies(log) => log.text(),
            Self::Sky(log) => log.text(),
            Self::Sea(log) => log.text(),
            Self::Limbus(log) => log.text(),
            Self::AbysseaNm(log) => log.text(),
            Self::FieldPop(log) => log.text(),
            Self::Dynamis(event) => event.text(),
            Self::Assault(event) => event.line(),
            Self::Nyzul(event) => event.line(),
            Self::Temporary(event) => event.line(),
            Self::WingsMission(id) => {
                let name = crate::wotg::mission_name(id).unwrap_or("Wings of the Goddess");
                let keys = if id == crate::wotg::CAVERNOUS_MAWS { " Key item obtained: Pure White Feather." } else { "" };
                format!("Wings of the Goddess: {name} complete.{keys}")
            }

            Self::WingsBattlefield(event) => {
                let name = crate::wotg::BATTLEFIELD_NAME;
                match event {
                    crate::battlefield::Event::Entered => format!("Entering the battlefield for {name}! The time limit for this battle is 30 minutes."),
                    crate::battlefield::Event::Won => format!("{name}: victory. Galarhigg was defeated in combat."),
                    crate::battlefield::Event::TimedOut => "Your time in the battlefield is up! Now exiting...".into(),
                    crate::battlefield::Event::Fell => format!("{name}: you were knocked out. The battlefield is lost; examine the Reinforced Gateway to try again."),
                }
            }
            Self::WingsBattlefieldLeft => format!("You leave the battlefield {}.", crate::wotg::BATTLEFIELD_NAME),
            Self::Expansion(event) => event.line(),
            Self::Abyssea(event) => event.line(),
            Self::Adoulin(event) => event.line(),
            Self::Trust(event) => event.line(),
            Self::FieldDrop(event) => event.line(),
            Self::Conquest(event) => event.line(),
            Self::Eminence(event) => event.line(),
            Self::ZilartBattlefield { index, event } => {
                let b = &crate::battlefield::ZILART[usize::from(index).min(crate::battlefield::ZILART.len() - 1)];
                match event {
                    crate::battlefield::Event::Entered => format!("Entered battlefield: {}. Authored time limit {} minutes.", b.name, b.limit / 3600),
                    crate::battlefield::Event::Won if b.fought() => format!("{}: victory. Every opponent was defeated in combat.", b.name),
                    crate::battlefield::Event::Won => format!("{}: victory. Authored outcome; this battlefield stages no opponents.", b.name),
                    crate::battlefield::Event::TimedOut => format!("{}: time expired. The battlefield is lost; examine its entrance to try again.", b.name),
                    crate::battlefield::Event::Fell => format!("{}: you were knocked out. The battlefield is lost.", b.name),
                }
            }
            Self::HollaRetreated => "Withdrew from Holla. No victory or refunds; examine the Memory Flux to retry.".into(),
            Self::PromathiaBattlefield { index, event } => {
                let fields = &crate::battlefield::PROMATHIA;
                let b = &fields[usize::from(index).min(fields.len() - 1)];
                match event {
                    crate::battlefield::Event::Entered => format!("Entered battlefield: {}. Authored time limit {} minutes.", b.name, b.limit / 3600),
                    crate::battlefield::Event::Won if b.fought() => format!("{}: victory. Every opponent was defeated in combat.", b.name),
                    crate::battlefield::Event::Won => format!("{}: victory. Authored outcome; this battlefield stages no opponents.", b.name),
                    crate::battlefield::Event::TimedOut => format!("{}: time expired. The battlefield is lost; examine the {} to try again.", b.name, crate::cop_missions::entrance_name(usize::from(index))),
                    crate::battlefield::Event::Fell => format!("{}: you were knocked out. The battlefield is lost.", b.name),
                }
            }
            Self::AhtUrhganBattlefield { index, event } => {
                let fields = &crate::battlefield::AHT_URHGAN;
                let b = &fields[usize::from(index).min(fields.len() - 1)];
                match event {
                    crate::battlefield::Event::Entered => format!("Entered battlefield: {}. Authored time limit {} minutes.", b.name, b.limit / 3600),
                    crate::battlefield::Event::Won => format!("{}: victory. Every opponent was defeated in combat.", b.name),
                    crate::battlefield::Event::TimedOut => format!("{}: time expired. The battlefield is lost; examine {} to try again.", b.name, match index { 0 => "Jazaraat's Headstone", 1 => "the Cutter", 2 => "the Decorative Bronze Gate", 3 => "the Ornamental Door", 4 => "the Iron Gate", 5 => "the Rock Slab", _ => "the blank target on Nyzul Isle" }),
                    crate::battlefield::Event::Fell => format!("{}: you were knocked out. The battlefield is lost.", b.name),
                }
            }
            Self::AhtUrhganItem(item) => format!("Obtained: {}.", item.label()),
            Self::AhtUrhganAcid => "The Great Ameretat leaves behind a flask of acid. Key item obtained: Jody's Acid.".into(),
            Self::AhtUrhganMission(step) => {
                let line = &crate::mission_line::AHT_URHGAN;
                let name = line.get(usize::from(step)).map_or("Treasures of Aht Urhgan", |s| s.name);
                let log = crate::toau_missions::fight_log(step).or_else(|| crate::toau_missions::choice_log(step)).unwrap_or_else(|| crate::toau_missions::stage(step).map_or("", |s| s.log));
                let keys = line.get(usize::from(step)).map_or_else(String::new, |s| s.grants.iter().map(|k| format!(" Key item obtained: {}.", k.label())).collect());
                format!("Treasures of Aht Urhgan: {name} complete. {log}{keys}")
            }
            Self::PromathiaMission(step) => {
                let line = &crate::mission_line::PROMATHIA;
                let name = line.get(usize::from(step)).map_or("Chains of Promathia", |s| s.name);
                let log = if step == crate::cop_missions::DAWN { crate::cop_missions::DAWN_LOG } else { crate::cop_missions::stage(step).map_or("", |s| s.log) };
                let keys = line.get(usize::from(step)).map_or_else(String::new, |s| s.grants.iter().map(|k| format!(" Key item obtained: {}.", k.label())).collect());
                format!("Chains of Promathia: {name} complete. {log}{keys}")
            }
            Self::PromathiaDawnFought => format!("Chains of Promathia: Dawn complete. {}", crate::cop_missions::DAWN_FOUGHT_LOG),
            Self::PromathiaPath(bit) => {
                let log = crate::cop_missions::PATH_STAGES.iter().find(|s| s.bit == bit).map_or("", |s| s.log);
                format!("Chains of Promathia: Three Paths. {log}")
            }
            Self::StoryMission { line, step } => {
                let step = line.steps().get(usize::from(step));
                let keys = step.map_or_else(String::new, |s| s.grants.iter().map(|k| format!(" Key item obtained: {}.", k.label())).collect());
                format!("{}: {} complete.{keys}", line.name(), step.map_or("a mission", |s| s.name))
            }
            Self::StoryKeyItem(key) => format!("Key item obtained: {}.", key.label()),
            Self::ZilartMission(step) => {
                let name = crate::mission_line::ZILART.get(usize::from(step)).map_or("Rise of the Zilart", |s| s.name);
                let log = crate::zilart_missions::stage(step).map_or("", |s| s.log);
                let keys = crate::mission_line::ZILART.get(usize::from(step)).map_or_else(String::new, |s| s.grants.iter().map(|k| format!(" Key item obtained: {}.", k.label())).collect());
                format!("Rise of the Zilart: {name} complete. {log}{keys}")
            }
            Self::Artifact { chain, piece, earned } => {
                let step = crate::artifact_chains::step(chain, piece);
                if earned {
                    format!("Obtained: {}.", step.item.label())
                } else {
                    format!("{} is not earned here: the authored source is absent, out of reach or its gate is unmet.", step.item.label())
                }
            }
            Self::QuestAccepted(id) if id==crate::limit_break::crests::QUEST_ID => "Quest accepted: Whence Blows the Wind.".into(),
            Self::QuestCompleted{id,gil:_} if id==crate::limit_break::crests::QUEST_ID=>"Whence Blows the Wind complete. Level limit raised to 65; earn EXP normally to advance.".into(),
            Self::Frigicite(index) => format!("Key item obtained: {}.",crate::limit_break::mountains::NAMES.get(usize::from(index)).unwrap_or(&"Frigicite")),
            Self::QuestAccepted(id) if id==crate::limit_break::mountains::QUEST_ID => "Quest accepted: Atop the Highest Mountains.".into(),
            Self::QuestCompleted {id,gil:_} if id==crate::limit_break::mountains::QUEST_ID => "Atop the Highest Mountains complete. Level limit raised to 60; earn EXP normally to advance.".into(),
            Self::QuestAccepted(id) if id==crate::limit_break::stars::QUEST_ID => "Quest accepted: Shattering Stars. Acquire the testimony for your current main job, then return to Maat.".into(),
            Self::QuestCompleted{id,gil:_} if id==crate::limit_break::stars::QUEST_ID=>"Shattering Stars victory reported. Earned level limit 75; no EXP or levels granted.".into(),
            Self::QuestAccepted(id) => format!("Quest accepted: {}.", crate::quests::builtin().expect("validated quests").current(id).expect("known quest").title),
            Self::QuestCompleted { id, gil } => format!("Quest complete: {}. Received {gil} gil.", crate::quests::builtin().expect("validated quests").current(id).expect("known quest").title),
            Self::ThousandNeedles { targets, damage } => format!("Sabotender Enamorado uses 1000 Needles: {damage} damage each across {targets} nearby living party members."),
            Self::RoyalMissionAccepted(mission) => format!("Mission accepted: {}.", mission.label()),
            Self::RankSevenEvent{mission,complete}=>format!("{}: {}. Follow the mission journal for the next step.",mission.label(),if complete {"mission complete"}else{"event recorded"}),
            Self::MedicineUsed{actor,item,removed}=>format!("{} {} {}: {}.",if actor==0{"You"}else{crate::party::Member::decode(actor).map_or("Companion",crate::party_battle::label)},if actor==0{"use"}else{"uses"},item.label(),if removed{format!("{} removed",crate::medicine::effect(item).expect("medicine effect").label())}else{"no effect".into()}),
            Self::StatusRemoved{actor,effect,spell}=>format!("{} removes {} from {}.", spell.definition().label, effect.label(), if actor == 0 { "you" } else { crate::party::Member::decode(actor).map_or("companion", crate::party_battle::label) }),
            Self::StatusTransferred{actor,ailment}=>format!("{} transfers {} to you with Sacrifice.", crate::party::Member::decode(actor).map_or("A companion", crate::party_battle::label), ailment.label()),
            Self::Afflicted{actor,effect}=>format!("{} is afflicted with {}.", if actor == 0 { "You" } else { crate::party::Member::decode(actor).map_or("Companion", crate::party_battle::label) }, effect.label()),
            Self::Paralyzed{actor,action}=>format!("{}: paralysis prevents the {}.", if actor == 0 { "You" } else { crate::party::Member::decode(actor).map_or("Companion", crate::party_battle::label) }, action.label()),
            Self::LightbringerSpecial(id, ability)=>format!("{} uses {}.", match id {
                crate::nation_mission::finale::GUARDIAN => "Temple Guardian",
                id if id == crate::nation_mission::finale::NIOS[0] => "Nio-A",
                _ => "Nio-Hum",
            }, ability.label()),
            Self::Fountain(event)=>event.label(),
            Self::FinaleEvent{mission,complete}=>format!("{}: {}. Follow the mission journal.",mission.label(),if complete {"mission complete"}else{"event recorded"}),
            Self::TrionStruck { amount, remaining } => format!("Rojgnoj strikes Trion for {amount} damage. Trion has {remaining} HP remaining."),
            Self::SecretWeapon(event)=>event.label(),
            Self::MarauderSpecial(ability)=>format!("Marauder Dvogzog uses {}.",ability.label()),
            Self::RoyalMissionEvent { mission, complete } => format!("{}: {}. Follow the mission journal for the next step.", mission.label(), if complete { "mission complete" } else { "event recorded" }),
            Self::NationMissionAccepted(mission) => format!("Mission accepted: {}.", mission.label()),
            Self::NationMissionDeclined(mission) => format!("You decline the mission: {}.", mission.label()),
            Self::LaterMissionDeclined(label) => format!("You decline the mission: {label}."),
            Self::NationMissionCompleted(mission) => format!("Mission complete: {}. Rank points earned.", mission.label()),
            Self::MissionCue { nation, rank, step, npc, advances } => {
                let name = crate::nation_events::npc_name(npc).unwrap_or("The guard");
                match crate::nation_events::line(nation, rank).and_then(|l| l.step(usize::from(step))) {
                    Some(s) if advances => format!("{name}: mission {} {}.", s.mission, s.title),
                    Some(s) => format!("{name} reminds you of mission {} {}.", s.mission, s.title),
                    None => format!("{name} speaks with you."),
                }
            }
            Self::MissionStep { nation, rank, step } => crate::nation_events::line(nation, rank)
                .and_then(|l| l.step(usize::from(step)))
                .map_or_else(|| "Mission step recorded.".into(), |s| s.log.to_owned()),
            Self::NationMissionInvestigated(mission) => format!("Mission event recorded: {}. Follow your objective tracker for the next step.", mission.label()),
            Self::NationMissionItem { item: crate::inventory::Item::SanDorianFlag, received: true } => "Obtained the San d'Orian Flag. The Heir to the Light is complete, rank 10 is recorded, and 100,000 gil has been awarded.".into(),
            Self::NationMissionItem {item,received:true} if crate::support_job::ITEMS.contains(&item) => format!("Obtained {}. Isacio in Selbina requests these items for Elder Memories at level 18.",item.label()),
            Self::NationMissionItem {item,received:false} if crate::support_job::ITEMS.contains(&item) => format!("No room for {}. Free a bag slot and defeat another eligible enemy.",item.label()),
            Self::NationMissionItem { item, received: true } => format!("Obtained {}. Complete the investigation and return to Endracion; G trades during dialogue.", item.label()),
            Self::NationMissionItem { item, received: false } => format!("No room for {}. Free one bag slot, then defeat another mission enemy.", item.label()),
            Self::ObjectiveAccepted { required, .. } => {
                format!("Field Practice accepted. Defeat {required} designated enemies.")
            }
            Self::ObjectiveProgress { kills, required } => format!(
                "Field Practice: {kills}/{required}.{}",
                if kills == required {
                    " Return to claim your reward."
                } else {
                    ""
                }
            ),
            Self::ObjectiveClaimed { xp, job, .. } => {
                format!("Field Practice complete. +{xp} {} EXP.", job.label())
            }
            Self::RegionalReward { gil, .. } => format!("Regional field reward: +{gil} gil."),
            Self::CompanionJoined(_) => "A companion joins the party.".into(),
            Self::CompanionLeft(_) => "The companion leaves the party.".into(),
            Self::SummonerAbility(ability)=>format!("{}: accepted.",ability.label()),
            Self::SummonCast{summon,complete}=>format!("{}: {}.",summon.label(),if complete {"summoned"} else {"paid casting started"}),
            Self::BloodPact{id,target,amount}=>format!("{} toward {}: {amount} HP.",id.label(),target.label()),
            Self::BeastmasterAbility{ability,success}=>format!("{}: {}.",ability.label(),if success {"accepted"} else {"resisted"}),
            Self::DragoonAbility{ability,amount,..}=>format!("{}: {amount} HP.",ability.label()),
            Self::Post75Ability { ability, amount: Some(amount) } => format!("{}: {amount}.", ability.label()),
            Self::Post75Ability { ability, amount: None } => format!("You use {}.", ability.label()),
            Self::JobKit { ability, amount: 0, .. } => format!("You use {}.", ability.label()),
            Self::JobKit { ability, amount, .. } => format!("{}: {amount}.", ability.label()),
            Self::JobKitOff(effect) => format!("{} wears off.", effect.label()),
            Self::Post75AbilityOff(ability) => format!("{} wears off.", ability.label()),
            Self::WyvernBreath{action,amount,..}=>format!("{}: {amount} HP.",u8::try_from(action.saturating_sub(200)).ok().and_then(|id|crate::dragoon::BreathKind::decode(id).ok()).map_or("Wyvern breath",|b|b.label())),
            Self::BeastmasterGauge{actor,chance}=>format!("Gauge: Charm chance {chance}% (target {actor:#010x})."),
            Self::BeastmasterMove{id,target,amount}=>format!("Pet {} toward {}: {amount} HP.",id.label(),target.label()),
            Self::BeastmasterScan{actor,distance}=>format!("Wide Scan: {actor:#010x}, {distance}m."),
            Self::PetOrder(order) => format!("Pet order: {}.", order.label()),
            Self::PetFell { profile } => format!("{} falls to the ground.", crate::pets::profile(profile).map_or("Your pet", |d| d.label)),
            Self::PetReleased { kind, source } => format!("{} released{}.", kind.label(), source.map_or_else(String::new, |id| format!(" (source {id:#010x})"))),
            Self::BardSongResolved { song,target,divisor,applied } => {
                let result=if applied && crate::bard_catalog::definition(song).family==crate::bard_catalog::Family::Finale {"removed one effect"}
                    else if applied {match divisor {Some(2)=>"applied for half duration",Some(4)=>"applied for quarter duration",_=>"applied"}}
                    else if divisor==Some(0) {"resisted"} else {"no effect"};
                format!("{} toward {}: {result}.",crate::bard_catalog::definition(song).name,target.label())
            },
            Self::BardSongDamage { target,amount } => format!("Requiem toward {}: {amount} HP.",target.label()),
            Self::PetHit { pet, target, amount, outgoing } => pet_hit_text(&pet.label(), &target.label(), amount, outgoing),
            Self::PartyOrder(order) => format!("Party order: {}.",order.label()),
            Self::CompanionAction(event) => {
                use crate::party_battle::{Event,label};
                match event {
                    Event::Barrier(m,n)=>format!("{} casts Stoneskin, absorbing up to {n} damage.",label(m)),
                    Event::Support(m,s,t)=>format!("{} casts {} on {}.",label(m),crate::support_magic::definition(s).label,if t==0 {"you"} else {label(crate::party::Member::decode(t).unwrap())}),
                    Event::SpellHit(m,s,n)=>format!("{} casts {} for {n} damage.",label(m),s.definition().label),
                    Event::StatusRemoved(m,s,t)=>format!("{} casts {} on {}.", label(m), s.definition().label, if t == 0 { "you" } else { label(crate::party::Member::decode(t).unwrap()) }),
                    Event::Ability(m,a)=>format!("{} uses {}.", label(m), a.definition().label),
                    Event::SpellHeal(m,s,t,n)=>format!("{} casts {} on {} for {n} HP.",label(m),s.definition().label,if t==0 {"you"} else {label(crate::party::Member::decode(t).unwrap())}),
                    Event::Defended(_,skill)=>format!("The opponent uses {}.",skill.label()),
                    Event::Hit(m,n)=>format!("{} hits for {n}.",label(m)),
                    Event::Hurt(m,n)=>format!("{} takes {n} damage.",label(m)),
                    Event::Cast(m,s)=>format!("{} begins casting {}.",label(m),s.definition().label),
                    Event::Heal(m,t,n)=>format!("{} heals {} for {n} HP.",label(m),if t==0 {"you"} else {label(crate::party::Member::decode(t).unwrap())}),
                    Event::Wake(m,t)=>format!("{} uses Cure to wake {}.",label(m),if t==0 {"you"}else{label(crate::party::Member::decode(t).unwrap())}),
                    Event::Paralyzed(m,a)=>format!("{}: paralysis prevents the {}.",label(m),a.label()),
                    Event::Provoke(m)=>format!("{} uses Provoke.",label(m)),
                    Event::WeaponSkill(m,skill,n)=>format!("{} uses {}: {n} HP.",label(m),crate::trust::skill_name(skill)),
                    Event::Readies(m,skill)=>format!("{} readies {}.",label(m),crate::trust::skill_name(skill)),
                    Event::ReadyInterrupted(m,skill)=>format!("{}'s {} is interrupted.",label(m),crate::trust::skill_name(skill)),
                    Event::SongBegin(m,id)=>format!("{} begins casting {}.",label(m),crate::trust_combat::song(id).map_or("a song".into(),|s|s.label())),
                    Event::Song(m,id)=>format!("{} casts {}.",label(m),crate::trust_combat::song(id).map_or("a song".into(),|s|s.label())),
                    Event::TrustAbility(m,a)=>format!("{} uses {}.",label(m),a.label()),
                    Event::Enfeeble(m,s)=>format!("{} casts {}.",label(m),s.definition().label),
                    Event::Anticipated(m)=>format!("{} anticipates the attack.",label(m)),
                    Event::Counter(m,n)=>format!("{} retaliates for {n} damage.",label(m)),
                }
            },
            Self::AreaEquipmentClaimed { item, .. } => {
                format!("Equipment reward: {}. Added to inventory.", item.label())
            }
            Self::EnemyDrop {
                item,
                count,
                delivery,
            } => format!(
                "Enemy drop: {} x{count}. {}",
                item.label(),
                match delivery {
                    crate::loot::Delivery::Inventory => "Added to inventory.",
                    crate::loot::Delivery::Pending =>
                        "Bag full; I opens Inventory, U collects after making room.",
                    crate::loot::Delivery::Lost => "Bag and ten-drop pool full; drop lost.",
                }
            ),
            Self::LootCollected { count } => format!("Collected {count} pending enemy drop(s)."),
            Self::LearnedFastBlade => "Learned Fast Blade. Sword proficiency reached 5.".into(),
            Self::LearnedHeavySwing => "Learned Heavy Swing. Staff proficiency reached 5.".into(),
            Self::LearnedCombo => "Learned Combo. Hand proficiency reached 5.".into(),
            Self::LearnedWaspSting => "Learned Wasp Sting. Dagger proficiency reached 5.".into(),
            Self::Poisoned { opponent, ticks } => format!(
                "{} poisoned for {:.2}s.",
                opponent.label(),
                f32::from(ticks) / 60.
            ),
            Self::Started(opponent) => format!("{} encounter started.", opponent.label()),
            Self::Hit {
                opponent,
                outgoing,
                amount,
                source,
                braced,
            } => {
                if outgoing {
                    if amount == 0 {
                        format!("{} misses {}.", source.label(), opponent.label())
                    } else {
                        format!("{} hits {}: {amount} HP.", source.label(), opponent.label())
                    }
                } else if let Source::MonsterSkill(skill) = source {
                    if amount == 0 {
                        format!("{} uses {}, but misses.", opponent.label(), skill.name())
                    } else {
                        format!(
                            "{} uses {}: {amount} HP.",
                            opponent.label(),
                            skill.name()
                        )
                    }
                } else if amount == 0 {
                    format!("You dodge {}'s strike.", opponent.label())
                } else {
                    format!(
                        "{} hits you: {amount} HP{}.",
                        opponent.label(),
                        if braced { " (Brace)" } else { "" }
                    )
                }
            }
            Self::MonsterSkill {
                opponent,
                skill,
                recipient,
                amount,
            } => match recipient {
                crate::monster_skills::Recipient::Itself
                    if skill.definition().kind == crate::monster_skills::Kind::Buff =>
                {
                    format!("{} uses {}.", opponent.label(), skill.name())
                }
                crate::monster_skills::Recipient::Itself => format!(
                    "{} uses {}: {amount} HP restored.",
                    opponent.label(),
                    skill.name()
                ),
                crate::monster_skills::Recipient::Companion(m) => format!(
                    "{} uses {} on {}: {amount} HP.",
                    opponent.label(),
                    skill.name(),
                    crate::party_battle::label(m)
                ),
            },
            Self::MonsterReadies { opponent, skill } => {
                format!("{} readies {}.", opponent.label(), skill.name())
            }
            Self::MonsterSkillInterrupted { opponent, skill } => {
                format!("{}'s {} is interrupted.", opponent.label(), skill.name())
            }
            Self::MonsterStatus {
                holder,
                status,
                gained,
            } => {
                let who = match holder {
                    crate::monster_skills::Holder::Friendly(0) => "You".to_string(),
                    crate::monster_skills::Holder::Friendly(m) => crate::party::Member::decode(m)
                        .map_or_else(|_| "A companion".into(), |m| {
                            crate::party_battle::label(m).to_string()
                        }),
                    crate::monster_skills::Holder::Monster(id) => {
                        Opponent::Area(id).label().to_string()
                    }
                };
                if gained {
                    format!("{who}: {}.", status.label())
                } else {
                    format!("{who}: {} wears off.", status.label())
                }
            }
            Self::MonsterWard {
                opponent,
                status,
                amount,
            } => format!(
                "{}'s {} takes {amount} of the damage.",
                opponent.label(),
                status.label()
            ),
            Self::MonsterSpell {
                opponent,
                spell,
                event,
            } => {
                let label = spell.definition().label;
                let who = |t: SpellTarget| match t {
                    SpellTarget::Player => "you".to_string(),
                    SpellTarget::Companion(m) => crate::party_battle::label(m).to_string(),
                    SpellTarget::Pet(pet) => pet.label().to_string(),
                    SpellTarget::Itself => "itself".to_string(),
                };
                match event {
                    MonsterSpellEvent::Casting(t) => {
                        format!("{} starts casting {label} on {}.", opponent.label(), who(t))
                    }
                    MonsterSpellEvent::Interrupted => {
                        format!("{}'s {label} is interrupted.", opponent.label())
                    }
                    MonsterSpellEvent::Resisted(t) => {
                        format!("{} casts {label}; {} resists.", opponent.label(), who(t))
                    }
                    MonsterSpellEvent::Enfeebled { target, applied } => format!(
                        "{} casts {label} on {}{}.",
                        opponent.label(),
                        who(target),
                        if applied { "" } else { ": no effect" }
                    ),
                    MonsterSpellEvent::Healed(amount) => {
                        format!("{} casts {label}: {amount} HP restored.", opponent.label())
                    }
                    MonsterSpellEvent::Damaged(m, amount) => format!(
                        "{} casts {label} on {}: {amount} HP.",
                        opponent.label(),
                        crate::party_battle::label(m)
                    ),
                }
            }
            Self::AddedEffect {
                opponent,
                outgoing,
                effect,
            } => match effect {
                AddedKind::Damage { amount, .. } => {
                    format!("Additional effect: {amount} points of damage.")
                }
                AddedKind::Affliction(a) if outgoing => {
                    format!("Additional effect on {}: {}.", opponent.label(), a.label())
                }
                AddedKind::Affliction(a) => format!("Additional effect: {}.", a.label()),
            },
            Self::Counter {
                opponent,
                amount,
                retaliation,
            } => format!(
                "You {} {}: {amount} damage.",
                if retaliation { "retaliate against" } else { "counter" },
                opponent.label()
            ),
            Self::Healed { amount, source } => format!("{} restores {amount} HP.", source.label()),
            Self::Casting(source) => format!("Casting {}.", source.label()),
            Self::Interrupted(source) => format!("{} interrupted.", source.label()),
            Self::Won {
                opponent, xp, job, ..
            } => format!(
                "{} defeated. +{xp} {} EXP.",
                opponent.label(),
                job.map_or("training", Job::label)
            ),
            Self::LimitPoints {
                points,
                merit_total,
                ..
            } => match merit_total {
                Some(total) => format!(
                    "You gain {points} limit points. You earn a merit point! (Total: {total})"
                ),
                None => format!("You gain {points} limit points."),
            },
            Self::CapacityPoints {
                points,
                job_point_total,
                ..
            } => match job_point_total {
                Some(total) => format!(
                    "You gain {points} capacity points. You earn a job point! (Total: {total})"
                ),
                None => format!("You gain {points} capacity points."),
            },
            Self::JobPointRaised { job, index, rank } => format!(
                "Your {} modification has risen to level {rank}.",
                crate::job_points::category(job, usize::from(index)).fallback_name()
            ),
            Self::Lost(opponent) => format!("Downed by {}.", opponent.label()),
            Self::Stopped(opponent) => format!("{} encounter stopped.", opponent.label()),
            Self::Level { job, level, up } => format!(
                "{} level {} to {level}.",
                job.map_or("Training", Job::label),
                if up { "up" } else { "down" }
            ),
            Self::Synthesized { item, count, .. } => {
                let name = crate::crafting::item_name(item);
                if count > 1 {
                    format!("You synthesized {count} {name}.")
                } else {
                    format!("You synthesized {name}.")
                }
            }
            // re919: ENGINE wording (no owned desynthesis line was found).
            Self::Desynthesized { item, count, .. } => format!(
                "Desynthesis: you obtain {count} {}.",
                crate::crafting::item_name(item)
            ),
            Self::CraftKeyItem { id, gil: 0 } => {
                format!(
                    "Obtained key item: {}.",
                    crate::crafting::key_item_name(id)
                )
            }
            Self::CraftKeyItem { id, gil } => format!(
                "Obtained key item: {} ({gil} gil).",
                crate::crafting::key_item_name(id)
            ),
            Self::SynthesisFailed => "Synthesis failed. You lost the crystal you were using.".into(),
            Self::SynthesisLost { item } => format!("{} was lost.", crate::crafting::item_name(item)),
            Self::SynthesisCanceled(why) => why.text().into(),
            Self::CraftSkill(change) => {
                use crate::crafting::Change;
                match change {
                    Change::Gain { craft, amount, .. } => format!("Your {} skill rises 0.{amount} points.", craft.log_name()),
                    Change::Level { craft, level } => format!("Your {} skill reaches level {level}.", craft.log_name()),
                    Change::Drop { craft, amount, .. } => format!("Your {} skill drops 0.{amount} points!", craft.log_name()),
                }
            }
            Self::CraftRank { craft, rank } => format!(
                "Your {} guild rank is now {}.",
                craft.label(),
                crate::crafting::rank_name(rank)
            ),
            Self::CraftCapped { craft, rank } => format!(
                "Your {} skill is as high as {} rank allows. Take {} to the guild master {}.",
                craft.log_name(),
                crate::crafting::rank_name(rank),
                crate::crafting::test_item_name(craft, rank + 1),
                crate::crafting::guild_master_places(craft)
            ),
            Self::CraftTest { craft, rank, ready: true } => format!(
                "Bring {} to the guild master to rise to {}.",
                crate::crafting::test_item_name(craft, rank),
                crate::crafting::rank_name(rank)
            ),
            Self::CraftTest { craft, rank, ready: false } => format!(
                "Reach {} skill {} for the {} test.",
                craft.log_name(),
                (crate::crafting::rank_cap(rank - 1) / 10).saturating_sub(2),
                crate::crafting::rank_name(rank)
            ),
            Self::SynthesisRunEnded { done, why } => {
                format!("Synthesize all ends after {done}. {}", why.text())
            }
            Self::CraftRenounced { craft } => format!(
                "You renounce your {} rank: Craftsman, 70.0.",
                craft.label()
            ),
            Self::Fishing(event) => event.line(),
            Self::Helm(event) => event.line(),
            Self::Side(event) => event.line(),
            Self::Item(event) => event.line(),
            Self::SatchelUsed { item, ate, hp, mp, removed } => {
                let name = crate::crafting::item_name(item);
                if ate {
                    format!("You eat the {name}.")
                } else if hp > 0 || mp > 0 {
                    format!("You use the {name}. You recover {hp} HP and {mp} MP.")
                } else {
                    format!("You use the {name}: {removed} effect(s) removed.")
                }
            }
            Self::OrbBattlefield(event) => event.line(),
            Self::RegimeProgress { killed, needed } => {
                format!("Training regime: {killed}/{needed} defeated.")
            }
            Self::RegimeComplete { exp: 0 } => "Training regime complete!".into(),
            Self::RegimeComplete { exp } => {
                format!("Training regime complete! You gain {exp} experience points.")
            }
            // What the bag does not carry goes to the crafting satchel.
            Self::TreasureFound(item) => {
                match crate::inventory::Item::decode(u32::from(item)) {
                    Ok(i) => format!("Obtained: {}.", i.label()),
                    Err(_) => format!(
                        "Obtained: {} (crafting satchel).",
                        crate::crafting::item_name(item)
                    ),
                }
            }
            Self::CraftSupply { item, count, gil, bought } => format!(
                "You {} {count} {} for {gil} gil.",
                if bought { "buy" } else { "sell" },
                crate::crafting::item_name(item)
            ),
        }
    }
}
/// Where the independent accepted-result producer obtained its presentation
/// intensity. The owned client does not specify a server selection formula.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectBOrigin {
    AcceptedNativeField,
    EngineAuthored,
}
/// Full unsigned5-bit field. Unknown is represented by Option::None, distinct
/// from received zero (which suppresses a normal state-backed reaction).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectB {
    value: u8,
    origin: EffectBOrigin,
}
impl EffectB {
    pub fn new(value: u8, origin: EffectBOrigin) -> Result<Self, String> {
        if value > 31 {
            return Err("effectB exceeds accepted5-bit field".into());
        }
        Ok(Self { value, origin })
    }
    pub fn value(self) -> u8 {
        self.value
    }
    pub fn origin(self) -> EffectBOrigin {
        self.origin
    }
}
/// Explicit session-only visual policy. No native server selection formula is
/// known. Unknown is the default and leaves every accepted field unavailable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResultPresentationPolicy {
    #[default]
    Unknown,
    /// Successful owned Stone completions receive the gentlest nonzero native
    /// consumer category. This constant is engine-authored, independent of HP,
    /// amount, ordinary reaction, equipment and subsequent target selection.
    StoneQuarterStrength,
}
impl ResultPresentationPolicy {
    pub fn spell_result(
        self,
        source: Source,
        hit: bool,
        target: ResultTarget,
    ) -> ResultPresentation {
        let effect_b = (self == Self::StoneQuarterStrength
            && hit
            && source == Source::Real(crate::spellbook::Spell::Stone))
        .then_some(EffectB {
            value: 1,
            origin: EffectBOrigin::EngineAuthored,
        });
        ResultPresentation { target, effect_b }
    }
}
/// Stable recipient of this particular accepted result, independent of later
/// selected targets and casts. This is not a native actor-state snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultTarget {
    Player,
    Companion(crate::party::Member),
    Npc(u32),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResultPresentation {
    pub target: ResultTarget,
    pub effect_b: Option<EffectB>,
}
impl ResultPresentation {
    pub fn unknown(target: ResultTarget) -> Self {
        Self {
            target,
            effect_b: None,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub sequence: u64,
    pub tick: u64,
    pub kind: Kind,
    /// Optional session feedback; excluded with the feed from durable saves.
    pub presentation: Option<ResultPresentation>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Feed {
    entries: VecDeque<Entry>,
    next_sequence: u64,
}
impl Feed {
    pub fn entries(&self) -> &VecDeque<Entry> {
        &self.entries
    }
    pub(crate) fn push(&mut self, tick: u64, kind: Kind) {
        self.push_inner(tick, kind, None);
    }
    /// Called at an accepted-result producer boundary. A chosen authored
    /// effectB must say EngineAuthored; this API never derives it from HP.
    /// This transient feed is not a durable accepted-result history.
    pub fn push_result(&mut self, tick: u64, kind: Kind, presentation: ResultPresentation) {
        self.push_inner(tick, kind, Some(presentation));
    }
    fn push_inner(&mut self, tick: u64, kind: Kind, presentation: Option<ResultPresentation>) {
        if matches!(kind, Kind::PassageBlocked(_))
            && self
                .entries
                .back()
                .is_some_and(|e| e.kind == kind && tick.saturating_sub(e.tick) < 60)
        {
            return;
        }
        let Some(next) = self.next_sequence.checked_add(1) else {
            return;
        };
        if self.entries.len() == CAPACITY {
            self.entries.pop_front();
        }
        self.entries.push_back(Entry {
            sequence: self.next_sequence,
            tick,
            kind,
            presentation,
        });
        self.next_sequence = next;
    }
}

/// re721: what a melee `Hit` (source `Strike`) was, joined from the result
/// facts the host pushes with it on the same tick: a `Critical` of the
/// same opponent and direction (landed hits only) and a `Defended` by the
/// hit's recipient (the monster for an outgoing hit, the player, recipient
/// 0, for an incoming one; a parry only on a zero-damage result). re723:
/// also an `AddedEffect` of the same opponent and direction (landed hits),
/// the spikes damage the player's spikes returned for a landed incoming hit
/// (an outgoing `Hit` with a spikes spell as its source) and a `Counter` of
/// the opponent for an incoming swing. Facts ahead of the hit join first;
/// re723's spikes and monster added effects are pushed after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MeleeDetail {
    pub critical: bool,
    pub defense: Option<crate::melee_skills::Skill>,
    pub added: Option<AddedKind>,
    /// (spikes spell, damage it dealt to the attacker)
    pub spikes: Option<(crate::spellbook::Spell, u16)>,
    /// (counter damage, Retaliation)
    pub counter: Option<(u16, bool)>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Annotation {
    #[default]
    None,
    /// A melee hit with its joined facts.
    Melee(MeleeDetail),
    /// A fact joined into a melee hit of the same tick.
    Joined,
}
/// The annotation of every entry of `entries` (oldest first).
pub fn annotate<'a>(entries: impl IntoIterator<Item = &'a Entry>) -> Vec<Annotation> {
    let entries: Vec<&Entry> = entries.into_iter().collect();
    let mut out = vec![Annotation::None; entries.len()];
    for i in 0..entries.len() {
        let Kind::Hit {
            opponent,
            outgoing,
            amount,
            source: Source::Strike,
            ..
        } = entries[i].kind
        else {
            continue;
        };
        let recipient = if outgoing { opponent.npc_id() } else { 0 };
        let mut detail = MeleeDetail::default();
        let tick = entries[i].tick;
        // Same-tick entries, nearest first: those ahead of the hit, then
        // those after it.
        let before = (0..i).rev().take_while(|j| entries[*j].tick == tick);
        let after = (i + 1..entries.len()).take_while(|j| entries[*j].tick == tick);
        for j in before.chain(after) {
            if out[j] != Annotation::None {
                continue;
            }
            let ahead = j < i;
            let joined = match entries[j].kind {
                Kind::Critical {
                    opponent: o,
                    outgoing: d,
                } if ahead && !detail.critical && o == opponent && d == outgoing && amount > 0 => {
                    detail.critical = true;
                    true
                }
                Kind::Defended {
                    opponent: o,
                    recipient: r,
                    skill,
                } if ahead
                    && detail.defense.is_none()
                    && o == opponent
                    && r == recipient
                    && (skill != crate::melee_skills::Skill::Parry || amount == 0) =>
                {
                    detail.defense = Some(skill);
                    true
                }
                Kind::AddedEffect {
                    opponent: o,
                    outgoing: d,
                    effect,
                } if detail.added.is_none() && o == opponent && d == outgoing && amount > 0 => {
                    detail.added = Some(effect);
                    true
                }
                Kind::Hit {
                    opponent: o,
                    outgoing: true,
                    amount: n,
                    source: Source::Real(spell),
                    ..
                } if !ahead
                    && !outgoing
                    && amount > 0
                    && detail.spikes.is_none()
                    && o == opponent
                    && spikes_value(spell).is_some() =>
                {
                    detail.spikes = Some((spell, n));
                    true
                }
                Kind::Counter {
                    opponent: o,
                    amount: n,
                    retaliation,
                } if !outgoing && detail.counter.is_none() && o == opponent => {
                    detail.counter = Some((n, retaliation));
                    true
                }
                _ => false,
            };
            if joined {
                out[j] = Annotation::Joined;
            }
        }
        out[i] = Annotation::Melee(detail);
    }
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn melee_hits_join_their_critical_and_defense_facts() {
        use crate::melee_skills::Skill;
        let at = |sequence: u64, tick: u64, kind: Kind| Entry {
            sequence,
            tick,
            kind,
            presentation: None,
        };
        let o = Opponent::Area(0x0106_4007);
        let hit = |outgoing, amount| Kind::Hit {
            opponent: o,
            outgoing,
            amount,
            source: Source::Strike,
            braced: false,
        };
        let feed = [
            // A critical outgoing hit and a guarded incoming one, one tick.
            at(
                0,
                5,
                Kind::Critical {
                    opponent: o,
                    outgoing: true,
                },
            ),
            at(
                1,
                5,
                Kind::Defended {
                    opponent: o,
                    recipient: 0,
                    skill: Skill::Guard,
                },
            ),
            at(
                2,
                5,
                Kind::SkillUp {
                    skill: Skill::Guard,
                    total: 31,
                    gain: 1,
                },
            ),
            at(3, 5, hit(true, 30)),
            at(4, 5, hit(false, 2)),
            // The monster parries (zero damage); a later tick does not join.
            at(
                5,
                9,
                Kind::Defended {
                    opponent: o,
                    recipient: o.npc_id(),
                    skill: Skill::Parry,
                },
            ),
            at(6, 9, hit(true, 0)),
            at(
                7,
                12,
                Kind::Critical {
                    opponent: o,
                    outgoing: false,
                },
            ),
            at(8, 13, hit(false, 9)),
            // A critical whose damage was taken away stays unjoined.
            at(
                9,
                20,
                Kind::Critical {
                    opponent: o,
                    outgoing: true,
                },
            ),
            at(10, 20, hit(true, 0)),
        ];
        let a = annotate(feed.iter());
        let melee = |critical, defense| {
            Annotation::Melee(MeleeDetail {
                critical,
                defense,
                ..Default::default()
            })
        };
        assert_eq!(
            a,
            [
                Annotation::Joined,
                Annotation::Joined,
                Annotation::None,
                melee(true, None),
                melee(false, Some(Skill::Guard)),
                Annotation::Joined,
                melee(false, Some(Skill::Parry)),
                Annotation::None,
                melee(false, None),
                Annotation::None,
                melee(false, None),
            ]
        );
    }
    #[test]
    fn melee_hits_join_added_effects_spikes_and_counters() {
        use crate::spellbook::Spell;
        let at = |sequence: u64, tick: u64, kind: Kind| Entry {
            sequence,
            tick,
            kind,
            presentation: None,
        };
        let o = Opponent::Area(0x0106_4007);
        let hit = |outgoing, amount, source| Kind::Hit {
            opponent: o,
            outgoing,
            amount,
            source,
            braced: false,
        };
        let enfire = AddedKind::Damage {
            spell: Spell::Enfire,
            amount: 5,
        };
        let poison = AddedKind::Affliction(crate::friendly_afflictions::Effect::Poison);
        let feed = [
            // An enspell hit: the added damage is pushed ahead of it.
            at(
                0,
                5,
                Kind::AddedEffect {
                    opponent: o,
                    outgoing: true,
                    effect: enfire,
                },
            ),
            at(1, 5, hit(true, 12, Source::Strike)),
            // An incoming hit, then its counter, the player's spikes and a
            // monster's poison, all after it on the same tick.
            at(2, 7, hit(false, 6, Source::Strike)),
            at(
                3,
                7,
                Kind::Counter {
                    opponent: o,
                    amount: 4,
                    retaliation: false,
                },
            ),
            at(4, 7, hit(true, 3, Source::Real(Spell::BlazeSpikes))),
            at(
                5,
                7,
                Kind::AddedEffect {
                    opponent: o,
                    outgoing: false,
                    effect: poison,
                },
            ),
            // A spell hit is not a spikes result; a later tick never joins.
            at(6, 9, hit(false, 6, Source::Strike)),
            at(7, 9, hit(true, 3, Source::Real(Spell::Stone))),
            at(
                8,
                10,
                Kind::Counter {
                    opponent: o,
                    amount: 4,
                    retaliation: true,
                },
            ),
        ];
        let a = annotate(feed.iter());
        assert_eq!(a[0], Annotation::Joined);
        assert_eq!(
            a[1],
            Annotation::Melee(MeleeDetail {
                added: Some(enfire),
                ..Default::default()
            })
        );
        assert_eq!(
            a[2],
            Annotation::Melee(MeleeDetail {
                added: Some(poison),
                spikes: Some((Spell::BlazeSpikes, 3)),
                counter: Some((4, false)),
                ..Default::default()
            })
        );
        assert_eq!(&a[3..6], [Annotation::Joined; 3]);
        assert_eq!(a[6], Annotation::Melee(MeleeDetail::default()));
        assert_eq!(a[7..], [Annotation::None; 2]);
        assert_eq!(enfire.animation(), 1);
        assert_eq!(poison.animation(), 0);
        assert_eq!(spikes_value(Spell::ShockSpikes), Some(5));
        assert_eq!(spikes_value(Spell::Stone), None);
    }
    #[test]
    fn accepted_result_metadata_preserves_full_field_origin_target_and_unknown() {
        let mut feed = Feed::default();
        let kind = Kind::Hit {
            opponent: Opponent::Scout,
            outgoing: true,
            amount: 20,
            source: Source::Real(crate::spellbook::Spell::Stone),
            braced: false,
        };
        feed.push(0, kind);
        assert_eq!(feed.entries()[0].presentation, None);
        for (value, origin, target) in [
            (
                5,
                EffectBOrigin::AcceptedNativeField,
                ResultTarget::Npc(101),
            ),
            (3, EffectBOrigin::EngineAuthored, ResultTarget::Npc(202)),
            (0, EffectBOrigin::AcceptedNativeField, ResultTarget::Player),
        ] {
            let field = EffectB::new(value, origin).unwrap();
            feed.push_result(
                1,
                kind,
                ResultPresentation {
                    target,
                    effect_b: Some(field),
                },
            );
            assert_eq!(
                feed.entries()
                    .back()
                    .unwrap()
                    .presentation
                    .unwrap()
                    .effect_b
                    .unwrap()
                    .value(),
                value
            );
        }
        let copy = feed.clone();
        assert_eq!(
            copy, feed,
            "transport state clones retain metadata unchanged"
        );
        assert_eq!(
            copy.entries()[2]
                .presentation
                .unwrap()
                .effect_b
                .unwrap()
                .origin(),
            EffectBOrigin::EngineAuthored
        );
        assert_eq!(
            copy.entries()[1].presentation.unwrap().target,
            ResultTarget::Npc(101)
        );
        assert!(EffectB::new(32, EffectBOrigin::EngineAuthored).is_err());
        assert!(EffectB::new(255, EffectBOrigin::AcceptedNativeField).is_err());
    }
    #[test]
    fn authored_stone_result_policy_rejects_miss_other_source_and_default() {
        use crate::spellbook::Spell;
        let target = ResultTarget::Npc(101);
        let policy = ResultPresentationPolicy::StoneQuarterStrength;
        for (p, source, hit) in [
            (
                ResultPresentationPolicy::Unknown,
                Source::Real(Spell::Stone),
                true,
            ),
            (policy, Source::Real(Spell::Stone), false),
            (policy, Source::Real(Spell::Cure), true),
            (policy, Source::Prototype(crate::magic::Spell::Spark), true),
        ] {
            assert_eq!(
                p.spell_result(source, hit, target),
                ResultPresentation::unknown(target)
            );
        }
        let p = policy.spell_result(Source::Real(Spell::Stone), true, target);
        assert_eq!(p.target, target);
        assert_eq!(p.effect_b.unwrap().value(), 1);
        assert_eq!(p.effect_b.unwrap().origin(), EffectBOrigin::EngineAuthored);
    }
    #[test]
    fn bounded_feed_retains_order_and_clones_independently() {
        let mut feed = Feed::default();
        for tick in 0..100 {
            feed.push(tick, Kind::Started(Opponent::Scout));
        }
        assert_eq!(feed.entries().len(), CAPACITY);
        assert_eq!(feed.entries().front().unwrap().sequence, 36);
        let old = feed.clone();
        feed.push(100, Kind::Stopped(Opponent::Scout));
        assert_eq!(old.entries().back().unwrap().sequence, 99);
        assert_eq!(feed.entries().back().unwrap().sequence, 100);
    }
}
