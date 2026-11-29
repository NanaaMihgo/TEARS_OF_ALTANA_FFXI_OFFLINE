//! Documented 5-2 sequence; readable event staging replaces cinematics initially.
//! Owned IDs/names verified; event associations/placements remain authored.
use super::{journey, rank_three, Id, Progress};
pub const XARCABARD: u64 = 0x437e817dc1e85fd4;
pub const BAILEYS: u64 = 0xa53d8dc40d16c5ce;
pub const KEEP: u64 = 0x274d398973d8dfb2;
pub const THRONE: u64 = 0x26b5c1741d6a90be;
pub const ENTRANCE: u32 = 0x010a50d9;
pub const FIRST: u32 = 0x010a5001;
pub const SECOND: u32 = 0x010a5002;
pub const GREAT_HALL: [u32; 2] = [0x010e902c, 0x010e902d];
pub const FORMATION: u32 = 5;
pub const KEEP_GATES: [u32; 4] = [0x010a20fa, 0x010a20fb, 0x010a20fe, 0x010a20ff];
/// Owned gate identities, with explicit local staging rather than global travel.
/// Placements and paired door sides are offline approximations.
pub fn door_destination(scene: u64, actor: u32) -> Option<glam::Vec3> {
    if scene != KEEP {
        return None;
    }
    match actor {
        0x010a20fa => Some(glam::Vec3::new(-56., 0., -20.)),
        0x010a20fb => Some(glam::Vec3::new(-40., 0., -20.)),
        0x010a20fe => Some(glam::Vec3::new(-578., 70.1, 60.)),
        0x010a20ff => Some(glam::Vec3::new(-564., 70.1, 60.)),
        _ => None,
    }
}

/// Devices activate intermittently in FFXI. This10s-on/10s-off schedule is an
/// authored approximation, driven by the existing saved simulation clock.
pub fn transport_blocker(scene: u64, clock: crate::clock::WorldClock) -> Option<&'static str> {
    (scene == KEEP && clock.ticks() % 1200 >= 600).then_some(
        "The transport device is dormant. Wait for its next cycle, then step onto it again.",
    )
}

pub fn validate_pack(areas: &[crate::area::Definition]) -> Result<(), String> {
    use crate::area::Role;
    if !areas
        .iter()
        .any(|a| [XARCABARD, BAILEYS, KEEP, THRONE].contains(&a.binding().scene))
    {
        return Ok(());
    }
    for (scene, ordinal) in [
        (XARCABARD, 112),
        (BAILEYS, 161),
        (KEEP, 162),
        (THRONE, 165),
        (0x881614c45baf2645, 111),
    ] {
        if !areas
            .iter()
            .any(|a| a.binding().scene == scene && a.binding().area_ordinal == ordinal)
        {
            return Err(format!(
                "Shadow Lord needs source-bound northern route area {ordinal}"
            ));
        }
    }
    let mut required = vec![
        (journey::CHATEAU, journey::HALVER, Role::Interactable),
        (
            journey::CHATEAU,
            rank_three::PRINCE_DOOR,
            Role::Interactable,
        ),
        (journey::CHATEAU, GREAT_HALL[0], Role::Interactable),
        (THRONE, ENTRANCE, Role::Interactable),
        (THRONE, FIRST, Role::Hostile),
        (THRONE, SECOND, Role::Hostile),
    ];
    required.extend(KEEP_GATES.map(|id| (KEEP, id, Role::Interactable)));
    for (scene, actor, role) in required {
        if !areas
            .iter()
            .any(|a| a.binding().scene == scene && a.actor(actor).is_some_and(|a| a.role == role))
        {
            return Err(format!(
                "Shadow Lord requires actor {actor:#010x} in its source-bound area"
            ));
        }
    }
    Ok(())
}
const FRAGMENT: u8 = 1;
const EPILOGUE: u8 = 2;
impl Progress {
    pub fn shadow_used(self) -> bool {
        self.active == Some(Id::ShadowLord)
            || self.completed(Id::ShadowLord)
            || self.shadow_flags != 0
    }
    pub fn has_shadow_fragment(self) -> bool {
        self.shadow_flags & FRAGMENT != 0
    }
    pub fn shadow_epilogue_seen(self) -> bool {
        self.shadow_flags & EPILOGUE != 0
    }
    pub fn shadow_objective(self) -> &'static str {
        match self.stage {
        0=>"Speak with Halver in Chateau d'Oraguille about Prince Trion's summons.",
        1=>"Examine Door:Prince Royal's Rm for Prince Trion's briefing.",
        2=>"Walk Beaucedine -> Xarcabard -> Castle Zvahl Baileys -> Keep -> Throne Room. Examine the Throne Room door for the briefing.",
        3=>"Examine the Throne Room door again and enter The Shadow Lord Battle.",
        4=>"Defeat both Shadow Lord forms within thirty minutes. His first form alternates magic/physical immunity; the second uses Implosion. Retreat, defeat or timeout resets this attempt without refilling party resources.",
        _=>"Shadow fragment obtained. Return to Halver for Rank 6 and 20,000 gil, then examine Door:Great Hall for the royal epilogue.",
    }
    }
    pub fn shadow_keys(self) -> Vec<&'static str> {
        if self.has_shadow_fragment() {
            vec!["Shadow fragment"]
        } else {
            vec![]
        }
    }
    pub fn visit_shadow(
        &mut self,
        scene: u64,
        actor: u32,
        wallet: &mut crate::currency::Wallet,
    ) -> Option<Id> {
        if scene == journey::CHATEAU
            && GREAT_HALL.contains(&actor)
            && self.completed(Id::ShadowLord)
            && !self.shadow_epilogue_seen()
        {
            self.shadow_flags |= EPILOGUE;
            return Some(Id::ShadowLord);
        }
        if self.active != Some(Id::ShadowLord) {
            return None;
        }
        match (self.stage, scene, actor) {
            (0, journey::CHATEAU, journey::HALVER) => self.stage = 1,
            (1, journey::CHATEAU, rank_three::PRINCE_DOOR) => self.stage = 2,
            (2, THRONE, ENTRANCE) => self.stage = 3,
            (5, journey::CHATEAU, journey::HALVER) if self.rank_points < u16::MAX => {
                let mut next = *wallet;
                if !next.credit(20_000) {
                    return None;
                }
                self.completed |= 1 << (Id::ShadowLord as u8 - 1);
                self.rank_points += 1;
                self.active = None;
                self.stage = 0;
                *wallet = next;
            }
            _ => return None,
        }
        Some(Id::ShadowLord)
    }
    pub fn shadow_pages(self, scene: u64, actor: u32) -> Option<Vec<String>> {
        if door_destination(scene, actor).is_some() {
            return Some(vec!["Castle Zvahl passage: open the gate to cross to its other side. The transport devices farther inside activate intermittently.".into()]);
        }
        let relevant = scene == journey::CHATEAU
            && (actor == journey::HALVER
                || actor == rank_three::PRINCE_DOOR
                || GREAT_HALL.contains(&actor))
            && self.shadow_used()
            || scene == THRONE && actor == ENTRANCE;
        relevant.then(||if self.active==Some(Id::ShadowLord){vec![format!("The Shadow Lord: {}",self.shadow_objective())]}else if self.completed(Id::ShadowLord){
            if self.shadow_epilogue_seen(){vec!["Rank 6: the royal family acknowledges your victory. The northern threat is ended, but San d'Oria's story continues. Shadow fragment retained. Later Zilart/Dynamis content is not included in this campaign yet.".into()]}else{vec!["Rank 6 and 20,000 gil recorded. Examine Door:Great Hall in Chateau d'Oraguille for the royal epilogue. Shadow fragment retained.".into()]}
        }else{vec!["Complete The Ruins of Fei'Yin and accept The Shadow Lord from Endracion. Halver and Prince Trion's briefing are required before entering this battle.".into()]})
    }
    pub fn shadow_entry_blocker(self) -> Option<&'static str> {
        if self.active != Some(Id::ShadowLord) {
            Some("Accept The Shadow Lord from Endracion after The Ruins of Fei'Yin")
        } else if self.stage < 2 {
            Some("Speak with Halver, then examine Prince Trion's room first")
        } else if self.stage == 2 {
            Some("Examine the Throne Room door for the briefing first")
        } else if self.stage != 3 {
            Some(self.shadow_objective())
        } else {
            None
        }
    }
    pub fn enter_shadow_battle(&mut self) -> bool {
        if self.shadow_entry_blocker().is_some() {
            return false;
        }
        self.stage = 4;
        true
    }
    pub fn shadow_victory(&mut self, actor: u32) -> bool {
        if self.active != Some(Id::ShadowLord) || self.stage != 4 || actor != SECOND {
            return false;
        }
        self.stage = 5;
        self.shadow_flags |= FRAGMENT;
        true
    }
    pub fn fail_shadow_battle(&mut self) {
        if self.active == Some(Id::ShadowLord) && self.stage == 4 {
            self.stage = 3;
        }
    }
    pub fn validate_shadow_battle(
        self,
        group: crate::battle_group::Group,
        scene: u64,
    ) -> Result<(), String> {
        let battling = self.active == Some(Id::ShadowLord) && self.stage == 4;
        let shadow = group.active() && group.formation_id() == Some(FORMATION);
        if battling != shadow || shadow && scene != THRONE {
            return Err("Shadow Lord mission/battlefield mismatch; preserve save".into());
        }
        Ok(())
    }
    pub(super) fn validate_shadow(self) -> bool {
        self.shadow_flags & !3 == 0
            && (!self.shadow_used() || self.completed(Id::RuinsOfFeiYin))
            && (self.has_shadow_fragment()
                == (self.completed(Id::ShadowLord)
                    || self.active == Some(Id::ShadowLord) && self.stage == 5))
            && (!self.shadow_epilogue_seen() || self.completed(Id::ShadowLord))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transport_cycle_uses_saved_clock_and_is_scoped_to_the_keep() {
        for (tick, dormant) in [
            (0, false),
            (599, false),
            (600, true),
            (1199, true),
            (1200, false),
        ] {
            let clock = crate::clock::WorldClock::decode(tick).unwrap();
            assert_eq!(transport_blocker(KEEP, clock).is_some(), dormant);
            assert!(transport_blocker(super::super::appointment::MIDDLE, clock).is_none());
            let restored = crate::clock::WorldClock::decode(clock.ticks()).unwrap();
            assert_eq!(
                transport_blocker(KEEP, restored),
                transport_blocker(KEEP, clock)
            );
        }
        assert!(door_destination(BAILEYS, KEEP_GATES[0]).is_none());
        assert!(door_destination(KEEP, ENTRANCE).is_none());
    }
    fn ready() -> Progress {
        Progress {
            completed: 0x7ff,
            rank_points: 11,
            journey_route: 1,
            delkfutt_access: true,
            magicite_flags: 1663,
            magicites: 7,
            ..Progress::default()
        }
    }
    #[test]
    fn ordered_briefings_two_forms_once_only_rank_reward_and_epilogue() {
        let mut p = ready();
        let mut wallet = crate::currency::Wallet::default().prepare();
        p.validate().unwrap();
        assert_eq!(p.available(), Some(Id::ShadowLord));
        assert!(p.accept(Id::ShadowLord));
        assert!(!p.enter_shadow_battle());
        assert_eq!(p.visit_shadow(THRONE, ENTRANCE, &mut wallet), None);
        assert!(p
            .visit_shadow(journey::CHATEAU, journey::HALVER, &mut wallet)
            .is_some());
        assert!(p
            .visit_shadow(journey::CHATEAU, rank_three::PRINCE_DOOR, &mut wallet)
            .is_some());
        assert!(p.visit_shadow(THRONE, ENTRANCE, &mut wallet).is_some());
        p = Progress::decode(&p.encode()).unwrap();
        assert!(p.enter_shadow_battle());
        assert!(!p.shadow_victory(FIRST));
        assert!(!p.has_shadow_fragment());
        p.fail_shadow_battle();
        assert_eq!(p.stage(), 3);
        assert!(p.enter_shadow_battle());
        assert!(p.shadow_victory(SECOND));
        assert_eq!(p.rank(), 5);
        assert!(p.has_shadow_fragment());
        assert_eq!(wallet.gil(), 0);
        p = Progress::decode(&p.encode()).unwrap();
        assert!(p
            .visit_shadow(journey::CHATEAU, journey::HALVER, &mut wallet)
            .is_some());
        assert_eq!(p.rank(), 6);
        assert_eq!(wallet.gil(), 20_000);
        assert_eq!(p.rank_points(), 12);
        let done = p;
        assert_eq!(
            p.visit_shadow(journey::CHATEAU, journey::HALVER, &mut wallet),
            None
        );
        assert_eq!(p, done);
        assert_eq!(wallet.gil(), 20_000);
        assert!(!p.shadow_epilogue_seen());
        assert!(p
            .visit_shadow(journey::CHATEAU, GREAT_HALL[0], &mut wallet)
            .is_some());
        assert!(p.shadow_epilogue_seen());
        assert_eq!(
            p.visit_shadow(journey::CHATEAU, GREAT_HALL[1], &mut wallet),
            None
        );
        assert_eq!(Progress::decode(&p.encode()).unwrap(), p);
        let mut old = p.encode();
        old[8..12].copy_from_slice(&10u32.to_le_bytes());
        assert!(Progress::decode(&old).is_err());
    }
}
