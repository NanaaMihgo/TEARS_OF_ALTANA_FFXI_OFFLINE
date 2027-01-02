//! Magicite and its access quests. Behavior references and authored adaptations
//! are recorded in docs/research/provenance.md; no server scripts are imported.
use super::{appointment, Id, Progress};
use crate::{
    currency::Wallet,
    inventory::{Bag, Item},
};
pub const BEADEAUX: u64 = 0x1df35773f15687bf;
pub const QULUN: u64 = 0x23340e3d1e2ffa4f;
pub const MONASTIC: u64 = 0xfb88881357052adf;
pub const OZTROJA: u64 = 0xa8ab6ab86e29b4c2;
pub const ALTAR: u64 = 0x5342757e367e5f73;
pub const UPPER_JEUNO: u64 = 0x111d066161cdef72;
pub const LOWER_JEUNO: u64 = 0x2a9eea5c12d29aea;
pub const PORT_BASTOK: u64 = 0x661a45b82e2cbb74;
pub const AUDIENCE: u32 = 0x010f3092;
pub const BAUDIN: u32 = 0x010f4013;
pub const PAYA: u32 = 0x010f4020;
pub const MUCKVIX: u32 = 0x010f5019;
pub const ALDO: u32 = 0x010f5007;
pub const SATTAL: u32 = 0x010f500e;
pub const GHEBI: u32 = 0x010f5006;
pub const SILVER_OWL: u32 = 0x010ec00b;
pub const DARK_WALL: u32 = 0x010951cf;
pub const QULUN_DOOR: u32 = 0x0109402e;
pub const HANDLE_LEFT: u32 = 0x010971bc;
pub const HANDLE_RIGHT: u32 = 0x010971bd;
pub const TORCH_STAND: u32 = 0x010971c9;
pub const HEADHUNTER: u32 = 0x01093111;
pub const GASCON: u32 = 0x010930df;
pub const MAGICITES: [(u64, u32); 3] = [
    (MONASTIC, 0x010960d5),
    (QULUN, 0x01094022),
    (ALTAR, 0x0109801f),
];
const CREST_REQUEST: u16 = 1;
const CREST: u16 = 2;
const PAYA_BRIEF: u16 = 4;
const TORCH: u16 = 8;
const SATTAL_BRIEF: u16 = 16;
const ROSARY: u16 = 32;
const NECKLACE: u16 = 64;
const MEMBER_REQUEST: u16 = 128;
const APPLICATION: u16 = 256;
const MEMBER: u16 = 512;
const AIRSHIP: u16 = 1024;
const FLAGS: u16 = 2047;
impl Progress {
    pub fn magicite_used(self) -> bool {
        self.magicite_flags != 0
            || self.magicites != 0
            || self.active == Some(Id::Magicite)
            || self.completed(Id::Magicite)
    }
    pub fn has_airship_pass(self) -> bool {
        self.magicite_flags & AIRSHIP != 0
    }
    pub fn has_tenshodo_membership(self) -> bool {
        self.magicite_flags & MEMBER != 0
    }
    pub fn has_yagudo_torch(self) -> bool {
        self.magicite_flags & TORCH != 0
    }
    pub fn has_qulun_access(self) -> bool {
        self.magicite_flags & (ROSARY | NECKLACE) == ROSARY | NECKLACE
            && (self.completed(Id::Magicite)
                || self.active == Some(Id::Magicite) && self.stage >= 3)
    }
    pub fn collected_magicites(self) -> u8 {
        self.magicites
    }
    /// Route permits depend on earned key items, never character level or EXP grants.
    pub fn passage_blocker(self, source: u64, destination: u64) -> Option<&'static str> {
        if source == super::DAVOI_SCENE
            && destination == MONASTIC
            && self.magicite_flags & CREST == 0
        {
            Some("Crest of Davoi required: trade one Coeurl Meat to Baudin in Upper Jeuno.")
        } else if source == OZTROJA && destination == ALTAR && self.magicite_flags & TORCH == 0 {
            Some("Yagudo Torch required: speak with Paya-Sabya, then Muckvix in Jeuno.")
        } else {
            None
        }
    }
    /// Door/handle transfers stand in for their unimplemented open/close animations.
    /// The first-floor choice alternates on simulation days (authored selection).
    pub fn service_destination(
        self,
        scene: u64,
        actor: u32,
        clock: crate::clock::WorldClock,
    ) -> Option<Result<glam::Vec3, &'static str>> {
        let at = |x, y, z| Ok(glam::Vec3::new(x, y, z));
        match (scene, actor) {
            (QULUN, QULUN_DOOR) => Some(
                if self.magicite_flags & (ROSARY | NECKLACE) != ROSARY | NECKLACE
                    || !(self.completed(Id::Magicite)
                        || self.active == Some(Id::Magicite) && self.stage >= 3)
                {
                    Err("Silver bell, Coruscant rosary and Black Matinee Necklace required. Complete Aldo's briefing and both Sattal-Mansal exchanges.")
                } else {
                    at(60., -24.080896, -14.)
                },
            ),
            (OZTROJA, TORCH_STAND) => Some(if self.magicite_flags & TORCH == 0 {
                Err("Yagudo Torch required to light this stand. Speak with Paya-Sabya, then Muckvix.")
            } else {
                at(-160.3232, -24.25, -139.9032)
            }),
            (OZTROJA, HANDLE_LEFT | HANDLE_RIGHT) => Some(
                if actor
                    == if clock.calendar().day.is_multiple_of(2) {
                        HANDLE_LEFT
                    } else {
                        HANDLE_RIGHT
                    }
                {
                    at(20., -0.25, -4.)
                } else {
                    at(20., -23.952452, -14.)
                },
            ),
            _ => None,
        }
    }
    pub fn barrier_pages(self, scene: u64, actor: u32) -> Option<Vec<String>> {
        let text = match (scene, actor) {
            (super::DAVOI_SCENE, DARK_WALL) => self.passage_blocker(scene, MONASTIC).unwrap_or("The Crest of Davoi permits entry. Walk south into Monastic Cavern."),
            (QULUN, QULUN_DOOR) => "Qulun's sealed door requires the Silver bell, Coruscant rosary and Black Matinee Necklace. E uses your earned access; the key items remain yours.",
            (OZTROJA, TORCH_STAND) => "Use the Yagudo Torch to light this stand and pass the brass door to the Altar Room.",
            (OZTROJA, HANDLE_LEFT | HANDLE_RIGHT) => "One first-floor handle opens the door; the other opens the trap floor. The choice changes with the world day. You can climb back from the lower corridor.",
            _ => return None,
        };
        Some(vec![text.into()])
    }
    pub fn magicite_keys(self) -> Vec<&'static str> {
        let mut keys = Vec::new();
        for (flag, name) in [
            (CREST, "Crest of Davoi"),
            (TORCH, "Yagudo Torch"),
            (ROSARY, "Coruscant rosary"),
            (NECKLACE, "Black Matinee Necklace"),
            (APPLICATION, "Tenshodo Application Form"),
            (MEMBER, "Tenshodo Member's Card"),
            (AIRSHIP, "Airship pass"),
        ] {
            if self.magicite_flags & flag != 0 {
                keys.push(name);
            }
        }
        if self.active == Some(Id::Magicite) {
            if self.stage >= 1 {
                keys.push("Archducal audience permit");
            }
            if self.stage >= 2 {
                keys.push("Letter to Aldo");
            }
            if self.stage >= 3 {
                keys.push("Silver bell");
            }
        }
        keys
    }
    /// Whom or what to see next (`spots`): Aldo and the membership he asks
    /// for, then of each stone its next permit or itself.
    pub(super) fn magicite_spots(self, bag: Bag) -> Vec<u32> {
        let has = |flag| self.magicite_flags & flag != 0;
        match self.stage {
            0 => vec![appointment::EMBASSY],
            1 => vec![AUDIENCE],
            2 if self.has_tenshodo_membership() => vec![ALDO],
            2 if has(MEMBER_REQUEST)
                && !has(APPLICATION)
                && bag.count(Item::TenshodoInvite) == 0 =>
            {
                vec![SILVER_OWL]
            }
            2 => vec![GHEBI],
            3 if self.magicites == 7 => vec![AUDIENCE],
            3 => {
                let monastic = if has(CREST) { MAGICITES[0].1 } else { BAUDIN };
                let qulun = if !has(SATTAL_BRIEF) {
                    SATTAL
                } else if !has(ROSARY) && bag.count(Item::QuadavCharm) == 0 {
                    HEADHUNTER
                } else if !has(NECKLACE) && bag.count(Item::QuadavAuguryShell) == 0 {
                    GASCON
                } else if !has(ROSARY) || !has(NECKLACE) {
                    SATTAL
                } else {
                    MAGICITES[1].1
                };
                let altar = if has(TORCH) {
                    MAGICITES[2].1
                } else if has(PAYA_BRIEF) {
                    MUCKVIX
                } else {
                    PAYA
                };
                [monastic, qulun, altar]
                    .into_iter()
                    .enumerate()
                    .filter(|(i, _)| self.magicites & (1 << i) == 0)
                    .map(|(_, id)| id)
                    .collect()
            }
            _ => Vec::new(),
        }
    }
    pub fn access_quest_objectives(self) -> Vec<&'static str> {
        let mut tasks = Vec::new();
        if self.magicite_flags & CREST_REQUEST != 0 && self.magicite_flags & CREST == 0 {
            tasks.push("Crest of Davoi: bring one Coeurl Meat to Baudin in Upper Jeuno.");
        }
        if self.magicite_flags & PAYA_BRIEF != 0 && self.magicite_flags & TORCH == 0 {
            tasks.push("Yagudo Torch: speak with Muckvix in Lower Jeuno.");
        }
        if self.magicite_flags & MEMBER_REQUEST != 0 && !self.has_tenshodo_membership() {
            tasks.push(if self.magicite_flags & APPLICATION != 0 { "Tenshodo Membership: return the form to Ghebi in Lower Jeuno; leave a bag slot for the invitation." } else { "Tenshodo Membership: ask Silver Owl in Port Bastok for your application form." });
        }
        if self.magicite_flags & SATTAL_BRIEF != 0 {
            if self.magicite_flags & ROSARY == 0 {
                tasks.push("Mysteries of Beadeaux I: obtain a Quadav Charm from De'Vyu Headhunter and trade it to Sattal-Mansal.");
            }
            if self.magicite_flags & NECKLACE == 0 {
                tasks.push("Mysteries of Beadeaux II: obtain a Quadav Augury Shell from Go'Bhu Gascon and trade it to Sattal-Mansal.");
            }
        }
        tasks
    }
    pub fn magicite_objective(self) -> &'static str {
        match self.stage {
            0 => "Examine Door:San d'Orian Emb. in Ru'Lude Gardens for your Archducal audience permit.",
            1 => "Examine Door:Audience Chamber in Ru'Lude Gardens for the Letter to Aldo.",
            2 if !self.has_tenshodo_membership() => "Obtain Tenshodo membership from Ghebi: receive an application from Silver Owl in Port Bastok and return it, or trade a Tenshodo Invite. Then speak with Aldo in Lower Jeuno.",
            2 => "Speak with Aldo in Lower Jeuno for the Silver bell and beastmen investigation.",
            3 if self.magicites == 7 => "All three magicites recovered. Return to Door:Audience Chamber for the Archduke's report and airship pass.",
            3 => "Recover all three magicites in any order: Monastic Cavern, Qulun Dome and Altar Room. Complete Crest of Davoi, Yagudo Torch and Mysteries of Beadeaux access quests.",
            _ => "Report to Nelcabrit in Ru'Lude Gardens for Rank 5 and 10,000 gil.",
        }
    }
    pub(super) fn validate_magicite(self) -> bool {
        self.magicite_flags & !FLAGS == 0
            && self.magicites <= 7
            && (self.magicite_flags & CREST == 0 || self.magicite_flags & CREST_REQUEST != 0)
            && (self.magicite_flags & TORCH == 0 || self.magicite_flags & PAYA_BRIEF != 0)
            && (self.magicite_flags & (ROSARY | NECKLACE) == 0
                || self.magicite_flags & SATTAL_BRIEF != 0)
            && (self.magicite_flags & SATTAL_BRIEF == 0
                || self.active == Some(Id::Magicite) && self.stage >= 3
                || self.completed(Id::Magicite))
            && (self.magicite_flags & APPLICATION == 0
                || self.magicite_flags & MEMBER_REQUEST != 0 && !self.has_tenshodo_membership())
            && (self.magicites == 0
                || (self.active == Some(Id::Magicite) && self.stage >= 3
                    || self.completed(Id::Magicite))
                    && self.has_tenshodo_membership())
            && (self.magicites & 1 == 0 || self.magicite_flags & CREST != 0)
            && (self.magicites & 2 == 0
                || self.magicite_flags & (ROSARY | NECKLACE) == ROSARY | NECKLACE)
            && (self.magicites & 4 == 0 || self.magicite_flags & TORCH != 0)
            && (!self.has_airship_pass() || self.magicites == 7)
            && (!self.completed(Id::Magicite) || self.has_airship_pass() && self.magicites == 7)
    }
    /// Nearby trusted services use this transaction. No story reward is given by
    /// a gate guard. Access quest flags survive other mission/repeat assignments.
    pub fn visit_magicite(
        &mut self,
        scene: u64,
        actor: u32,
        bag: &mut Bag,
        wallet: &mut Wallet,
    ) -> Option<Id> {
        if self.active.is_none()
            && self.completed(Id::AppointmentToJeuno)
            && !self.completed(Id::Magicite)
            && scene == appointment::RULUDE
            && actor == appointment::NELCABRIT
            && self.accept(Id::Magicite)
        {
            return Some(Id::Magicite);
        }
        match (scene, actor) {
            (UPPER_JEUNO, BAUDIN) => {
                if self.magicite_flags & CREST_REQUEST == 0 {
                    self.magicite_flags |= CREST_REQUEST;
                    return Some(Id::Magicite);
                }
                if self.magicite_flags & CREST == 0 && bag.remove(Item::CoeurlMeat, 1) {
                    self.magicite_flags |= CREST;
                    return Some(Id::Magicite);
                }
            }
            (UPPER_JEUNO, PAYA) if self.magicite_flags & PAYA_BRIEF == 0 => {
                self.magicite_flags |= PAYA_BRIEF;
                return Some(Id::Magicite);
            }
            (LOWER_JEUNO, MUCKVIX)
                if self.magicite_flags & PAYA_BRIEF != 0 && self.magicite_flags & TORCH == 0 =>
            {
                self.magicite_flags |= TORCH;
                return Some(Id::Magicite);
            }
            (LOWER_JEUNO, GHEBI) if !self.has_tenshodo_membership() => {
                let mut next = *bag;
                if self.magicite_flags & APPLICATION != 0 || bag.count(Item::TenshodoInvite) > 0 {
                    if bag.count(Item::TenshodoInvite) > 0 {
                        if !next.remove(Item::TenshodoInvite, 1)
                            || !next.add(Item::TenshodoInvite, 1)
                        {
                            return None;
                        }
                    } else if !next.add(Item::TenshodoInvite, 1) {
                        return None;
                    }
                    self.magicite_flags = (self.magicite_flags | MEMBER) & !APPLICATION;
                    *bag = next;
                    return Some(Id::Magicite);
                }
                if self.magicite_flags & MEMBER_REQUEST == 0 {
                    self.magicite_flags |= MEMBER_REQUEST;
                    return Some(Id::Magicite);
                }
            }
            (PORT_BASTOK, SILVER_OWL)
                if self.magicite_flags & MEMBER_REQUEST != 0
                    && self.magicite_flags & APPLICATION == 0
                    && !self.has_tenshodo_membership() =>
            {
                self.magicite_flags |= APPLICATION;
                return Some(Id::Magicite);
            }
            (LOWER_JEUNO, SATTAL) if self.active == Some(Id::Magicite) && self.stage >= 3 => {
                if self.magicite_flags & SATTAL_BRIEF == 0 {
                    self.magicite_flags |= SATTAL_BRIEF;
                    return Some(Id::Magicite);
                }
                for (item, key) in [
                    (Item::QuadavCharm, ROSARY),
                    (Item::QuadavAuguryShell, NECKLACE),
                ] {
                    if self.magicite_flags & key == 0 && bag.remove(item, 1) {
                        self.magicite_flags |= key;
                        return Some(Id::Magicite);
                    }
                }
            }
            _ => {}
        }
        if self.active != Some(Id::Magicite) {
            return None;
        }
        match (self.stage, scene, actor) {
            (0, appointment::RULUDE, appointment::EMBASSY) => self.stage = 1,
            (1, appointment::RULUDE, AUDIENCE) => self.stage = 2,
            (2, LOWER_JEUNO, ALDO) if self.has_tenshodo_membership() => self.stage = 3,
            (3, appointment::RULUDE, AUDIENCE) if self.magicites == 7 => {
                if self.has_airship_pass() && !wallet.credit(20000) {
                    return None;
                }
                self.magicite_flags |= AIRSHIP;
                self.stage = 4;
            }
            (4, appointment::RULUDE, appointment::NELCABRIT) if self.rank_points < u16::MAX => {
                if !wallet.credit(10000) {
                    return None;
                }
                self.completed |= 1 << (Id::Magicite as u8 - 1);
                self.rank_points += 1;
                self.active = None;
                self.stage = 0;
            }
            (3, _, _) => {
                let (index, _) = MAGICITES
                    .iter()
                    .enumerate()
                    .find(|(_, pair)| **pair == (scene, actor))?;
                let required = [CREST, ROSARY | NECKLACE, TORCH][index];
                if self.magicite_flags & required != required || self.magicites & (1 << index) != 0
                {
                    return None;
                }
                self.magicites |= 1 << index;
            }
            _ => return None,
        }
        Some(Id::Magicite)
    }
    pub fn magicite_pages(self, scene: u64, actor: u32, bag: Bag) -> Option<Vec<String>> {
        if let Some(pages) = self.barrier_pages(scene, actor) {
            return Some(pages);
        }
        let side = match (scene, actor) {
            (UPPER_JEUNO, BAUDIN) => Some(if self.magicite_flags & CREST != 0 { "Crest of Davoi obtained. The Wall of Dark Arts admits its bearer." } else if bag.count(Item::CoeurlMeat) == 0 { "Crest of Davoi: bring one Coeurl Meat. Coeurls in Meriphataud Mountains carry it." } else { "Crest of Davoi: speak again to trade one Coeurl Meat for the crest." }),
            (UPPER_JEUNO, PAYA) | (LOWER_JEUNO, MUCKVIX) => Some(if self.magicite_flags & TORCH != 0 { "Yagudo Torch obtained. Use the Torch Stand before the Altar Room." } else if self.magicite_flags & PAYA_BRIEF == 0 { "Speak with Paya-Sabya in Upper Jeuno about the Yagudo before asking Muckvix for a torch." } else { "Speak with Muckvix in Lower Jeuno to receive the Yagudo Torch." }),
            (LOWER_JEUNO, GHEBI) | (PORT_BASTOK, SILVER_OWL) => Some(if self.has_tenshodo_membership() { "Tenshodo membership recorded. You may speak with Aldo and Sattal-Mansal." } else if self.magicite_flags & APPLICATION != 0 { "Return the Tenshodo Application Form to Ghebi in Lower Jeuno. Make room for your invitation reward." } else if self.magicite_flags & MEMBER_REQUEST != 0 { "Speak with Silver Owl in Port Bastok for your Tenshodo Application Form, then return to Ghebi." } else { "Tenshodo Membership: ask Ghebi in Lower Jeuno about an application, or trade a Tenshodo Invite." }),
            (LOWER_JEUNO, SATTAL) => Some("Mysteries of Beadeaux: after Aldo's briefing, trade a Quadav Charm for the Coruscant rosary and a Quadav Augury Shell for the Black Matinee Necklace. Speak once per exchange."),
            _ => None,
        };
        let mission = scene == appointment::RULUDE
            && [appointment::NELCABRIT, appointment::EMBASSY, AUDIENCE].contains(&actor)
            && (self.active == Some(Id::Magicite) || self.completed(Id::AppointmentToJeuno))
            || scene == LOWER_JEUNO && actor == ALDO
            || MAGICITES.contains(&(scene, actor));
        if side.is_none() && !mission {
            return None;
        }
        let mut pages = vec![side.map(str::to_owned).unwrap_or_else(|| if self.active == Some(Id::Magicite) { format!("Magicite: {}", self.magicite_objective()) } else if self.completed(Id::Magicite) { "Magicite investigation complete. You are San d'Oria Rank 5.".into() } else { "After Appointment to Jeuno, speak with Nelcabrit in Ru'Lude Gardens to accept Magicite.".into() })];
        pages.push(format!(
            "Access key items: {}",
            self.magicite_keys().join(", ")
        ));
        if self.active == Some(Id::Magicite) {
            pages.push(format!(
                "Magicite recovered: {}/3. {}",
                self.magicites.count_ones(),
                self.magicite_objective()
            ));
        }
        Some(pages)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(p: &mut Progress, scene: u64, actor: u32, bag: &mut Bag, wallet: &mut Wallet) {
        assert_eq!(
            p.visit_magicite(scene, actor, bag, wallet),
            Some(Id::Magicite)
        );
        p.validate().unwrap();
        *p = Progress::decode(&p.encode()).unwrap();
    }
    #[test]
    fn all_three_branches_and_access_quests_survive_restart_and_reward_once() {
        for order in [[0, 1, 2], [2, 0, 1], [1, 2, 0]] {
            let mut p = Progress {
                completed: 511,
                rank_points: 9,
                journey_route: 1,
                delkfutt_access: true,
                ..Default::default()
            };
            let mut bag = Bag::default();
            let mut wallet = Wallet::default().prepare();
            assert_eq!(
                p.visit_magicite(LOWER_JEUNO, ALDO, &mut bag, &mut wallet),
                None
            );
            event(&mut p, UPPER_JEUNO, BAUDIN, &mut bag, &mut wallet);
            assert!(bag.add(Item::CoeurlMeat, 1));
            event(&mut p, UPPER_JEUNO, BAUDIN, &mut bag, &mut wallet);
            assert_eq!(bag.count(Item::CoeurlMeat), 0);
            assert_eq!(
                p.visit_magicite(LOWER_JEUNO, MUCKVIX, &mut bag, &mut wallet),
                None
            );
            event(&mut p, UPPER_JEUNO, PAYA, &mut bag, &mut wallet);
            event(&mut p, LOWER_JEUNO, MUCKVIX, &mut bag, &mut wallet);
            event(&mut p, LOWER_JEUNO, GHEBI, &mut bag, &mut wallet);
            event(&mut p, PORT_BASTOK, SILVER_OWL, &mut bag, &mut wallet);
            event(&mut p, LOWER_JEUNO, GHEBI, &mut bag, &mut wallet);
            assert_eq!(bag.count(Item::TenshodoInvite), 1);
            event(
                &mut p,
                appointment::RULUDE,
                appointment::NELCABRIT,
                &mut bag,
                &mut wallet,
            );
            assert_eq!(p.active(), Some(Id::Magicite));
            assert_eq!(p.hand_in_blocker(bag), Some(p.magicite_objective()));
            for (scene, actor) in [
                (appointment::RULUDE, appointment::EMBASSY),
                (appointment::RULUDE, AUDIENCE),
                (LOWER_JEUNO, ALDO),
                (LOWER_JEUNO, SATTAL),
            ] {
                event(&mut p, scene, actor, &mut bag, &mut wallet);
            }
            assert_eq!(
                p.visit_magicite(QULUN, MAGICITES[1].1, &mut bag, &mut wallet),
                None
            );
            for item in [Item::QuadavCharm, Item::QuadavAuguryShell] {
                assert!(bag.add(item, 1));
                event(&mut p, LOWER_JEUNO, SATTAL, &mut bag, &mut wallet);
                assert_eq!(bag.count(item), 0);
            }
            assert_eq!(
                p.visit_magicite(appointment::RULUDE, AUDIENCE, &mut bag, &mut wallet),
                None
            );
            for index in order {
                let (scene, actor) = MAGICITES[index];
                event(&mut p, scene, actor, &mut bag, &mut wallet);
                assert_eq!(p.visit_magicite(scene, actor, &mut bag, &mut wallet), None);
            }
            event(&mut p, appointment::RULUDE, AUDIENCE, &mut bag, &mut wallet);
            assert!(p.has_airship_pass());
            assert_eq!(wallet.gil(), 0);
            let before = p;
            assert!(wallet.credit(crate::currency::MAX_GIL));
            assert_eq!(
                p.visit_magicite(
                    appointment::RULUDE,
                    appointment::NELCABRIT,
                    &mut bag,
                    &mut wallet
                ),
                None
            );
            assert_eq!(p, before);
            wallet = Wallet::default().prepare();
            event(
                &mut p,
                appointment::RULUDE,
                appointment::NELCABRIT,
                &mut bag,
                &mut wallet,
            );
            assert_eq!(p.rank(), 5);
            assert_eq!(wallet.gil(), 10000);
            assert_eq!(p.report(&mut bag, &mut wallet), None);
            assert_eq!(
                p.visit_magicite(
                    appointment::RULUDE,
                    appointment::NELCABRIT,
                    &mut bag,
                    &mut wallet
                ),
                None
            );
            assert!(!p.accept(Id::Magicite));
            // Earlier repeatable content remains usable after Rank5.
            assert!(p.accept(Id::CrystalSpring));
            p.validate().unwrap();
            assert!(p.pages(bag)[0].starts_with("The Crystal Spring"));
        }
    }
    #[test]
    fn early_access_flags_require_new_schema_and_cannot_award_story_progress() {
        let mut p = Progress::default();
        let mut bag = Bag::default();
        let mut wallet = Wallet::default().prepare();
        event(&mut p, LOWER_JEUNO, GHEBI, &mut bag, &mut wallet);
        assert_eq!(p.available(), Some(Id::SmashTheOrcishScouts));
        assert_eq!(p.rank(), 1);
        assert_eq!(wallet.gil(), 0);
        let bytes = p.encode();
        assert_eq!(&bytes[8..12], &9u32.to_le_bytes());
        assert_eq!(bytes.len(), 32);
        for (at, value) in [(27, 0), (28, 128), (29, 8), (30, 1), (31, 1)] {
            let mut invalid = bytes.clone();
            invalid[at] = value;
            assert!(Progress::decode(&invalid).is_err());
        }
        let mut old = bytes;
        old[8..12].copy_from_slice(&8u32.to_le_bytes());
        assert!(Progress::decode(&old).is_err());
        assert_eq!(
            p.visit_magicite(
                appointment::RULUDE,
                appointment::NELCABRIT,
                &mut bag,
                &mut wallet
            ),
            None
        );
        assert_eq!(
            p.visit_magicite(PORT_BASTOK, ALDO, &mut bag, &mut wallet),
            None
        );
        event(&mut p, PORT_BASTOK, SILVER_OWL, &mut bag, &mut wallet);
    }
}

#[cfg(test)]
mod transaction_tests {
    use super::*;
    #[test]
    fn membership_application_reward_requires_space_and_consumes_once() {
        let mut p = Progress::default();
        let mut bag = Bag::default();
        let mut wallet = Wallet::default().prepare();
        p.visit_magicite(LOWER_JEUNO, GHEBI, &mut bag, &mut wallet)
            .unwrap();
        p.visit_magicite(PORT_BASTOK, SILVER_OWL, &mut bag, &mut wallet)
            .unwrap();
        for item in [
            Item::CureScroll,
            Item::StoneScroll,
            Item::BronzeKnife,
            Item::OnionDagger,
            Item::OnionSword,
            Item::BronzeSword,
            Item::OnionRod,
            Item::OnionStaff,
            Item::AshStaff,
            Item::Cesti,
            Item::BatFang,
            Item::BatWing,
            Item::RabbitHide,
            Item::BombAsh,
            Item::BirdFeather,
            Item::Sleepshroom,
            Item::InsectWing,
            Item::LizardSkin,
            Item::LizardTail,
            Item::AnimalGlue,
        ] {
            if !bag.add(item, 1) {
                break;
            }
        }
        let before = (p, bag);
        assert_eq!(
            p.visit_magicite(LOWER_JEUNO, GHEBI, &mut bag, &mut wallet),
            None
        );
        assert_eq!((p, bag), before);
        let salves = bag.count(Item::TrainingSalve);
        assert!(bag.remove(Item::TrainingSalve, salves));
        assert_eq!(
            p.visit_magicite(LOWER_JEUNO, GHEBI, &mut bag, &mut wallet),
            Some(Id::Magicite)
        );
        assert!(p.has_tenshodo_membership());
        assert_eq!(bag.count(Item::TenshodoInvite), 1);
        assert_eq!(
            p.visit_magicite(LOWER_JEUNO, GHEBI, &mut bag, &mut wallet),
            None
        );
        assert_eq!(bag.count(Item::TenshodoInvite), 1);
        p.validate().unwrap();
    }
}

/// Existing Appointment catalogs cannot accept a mission whose new actors and
/// strongholds are absent. The audience actor explicitly declares the new pack.
/// Gate N3: Qulun Dome's sealed door for a Bastok or Windurst Magicite (4-1):
/// the Silver Bell Aldo hands over (owned 245/152 msg 7146) opens it to the
/// same arrival as San d'Oria's route. Engine policy: the Mysteries of
/// Beadeaux trades live in San d'Oria's record, so the bell alone admits.
pub fn bell_passage(scene: u64, actor: u32, bell: bool) -> Option<glam::Vec3> {
    (bell && scene == QULUN && actor == QULUN_DOOR).then(|| glam::Vec3::new(60., -24.080896, -14.))
}
pub fn supports_events(area: &crate::area::Definition) -> bool {
    area.binding().scene != appointment::RULUDE || area.actor(AUDIENCE).is_some()
}
pub fn validate_pack(areas: &[crate::area::Definition]) -> Result<(), String> {
    use crate::area::Role;
    if !areas.iter().any(|a| {
        a.actor(AUDIENCE).is_some()
            || [BEADEAUX, QULUN, MONASTIC, OZTROJA, ALTAR].contains(&a.binding().scene)
    }) {
        return Ok(());
    }
    for (scene, actor, role) in [
        (
            appointment::RULUDE,
            appointment::NELCABRIT,
            Role::Interactable,
        ),
        (
            appointment::RULUDE,
            appointment::EMBASSY,
            Role::Interactable,
        ),
        (appointment::RULUDE, AUDIENCE, Role::Interactable),
        (super::DAVOI_SCENE, DARK_WALL, Role::Interactable),
        (QULUN, QULUN_DOOR, Role::Interactable),
        (OZTROJA, HANDLE_LEFT, Role::Interactable),
        (OZTROJA, HANDLE_RIGHT, Role::Interactable),
        (OZTROJA, TORCH_STAND, Role::Interactable),
        (UPPER_JEUNO, BAUDIN, Role::Interactable),
        (UPPER_JEUNO, PAYA, Role::Interactable),
        (LOWER_JEUNO, GHEBI, Role::Interactable),
        (LOWER_JEUNO, ALDO, Role::Interactable),
        (LOWER_JEUNO, SATTAL, Role::Interactable),
        (LOWER_JEUNO, MUCKVIX, Role::Interactable),
        (PORT_BASTOK, SILVER_OWL, Role::Interactable),
        (BEADEAUX, HEADHUNTER, Role::Hostile),
        (BEADEAUX, GASCON, Role::Hostile),
        (MONASTIC, MAGICITES[0].1, Role::Interactable),
        (QULUN, MAGICITES[1].1, Role::Interactable),
        (ALTAR, MAGICITES[2].1, Role::Interactable),
    ] {
        if !areas
            .iter()
            .any(|a| a.binding().scene == scene && a.actor(actor).is_some_and(|a| a.role == role))
        {
            return Err(format!(
                "Magicite requires actor {actor:#010x} in scene {scene:016x}"
            ));
        }
    }
    for scene in [super::DAVOI_SCENE, OZTROJA] {
        if !areas.iter().any(|a| a.binding().scene == scene) {
            return Err(format!("Magicite lacks beastmen access area {scene:016x}"));
        }
    }
    let coeurls = [
        0x0107710a, 0x0107710b, 0x0107713e, 0x0107713f, 0x01077147, 0x01077148, 0x01077149,
        0x010771b5, 0x010771b6,
    ];
    if !areas.iter().any(|a| {
        a.binding().area_ordinal == 119
            && coeurls
                .iter()
                .any(|id| a.actor(*id).is_some_and(|a| a.role == Role::Hostile))
    }) {
        return Err("Magicite needs a Meriphataud Coeurl source for Crest of Davoi".into());
    }
    Ok(())
}

/// Every possible service landing is checked by the content validator without
/// exchanging keys or advancing a character's mission.
pub fn service_arrivals(scene: u64, actor: u32) -> Vec<glam::Vec3> {
    use glam::Vec3;
    match (scene, actor) {
        (QULUN, QULUN_DOOR) => vec![Vec3::new(60., -24.080896, -14.)],
        (OZTROJA, TORCH_STAND) => vec![Vec3::new(-160.3232, -24.25, -139.9032)],
        (OZTROJA, HANDLE_LEFT | HANDLE_RIGHT) => {
            vec![Vec3::new(20., -0.25, -4.), Vec3::new(20., -23.952452, -14.)]
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod barrier_tests {
    use super::*;
    #[test]
    fn earned_keys_gate_inbound_routes_and_doors_without_closing_returns() {
        let mut p = Progress::default();
        let mut bag = Bag::default();
        let mut wallet = Wallet::default().prepare();
        assert!(p
            .passage_blocker(super::super::DAVOI_SCENE, MONASTIC)
            .is_some());
        assert_eq!(p.passage_blocker(MONASTIC, super::super::DAVOI_SCENE), None);
        assert!(p.passage_blocker(OZTROJA, ALTAR).is_some());
        assert_eq!(p.passage_blocker(ALTAR, OZTROJA), None);
        p.visit_magicite(UPPER_JEUNO, BAUDIN, &mut bag, &mut wallet)
            .unwrap();
        bag.add(Item::CoeurlMeat, 1);
        p.visit_magicite(UPPER_JEUNO, BAUDIN, &mut bag, &mut wallet)
            .unwrap();
        assert_eq!(p.passage_blocker(super::super::DAVOI_SCENE, MONASTIC), None);
        assert!(p
            .service_destination(OZTROJA, TORCH_STAND, Default::default())
            .unwrap()
            .is_err());
        p.visit_magicite(UPPER_JEUNO, PAYA, &mut bag, &mut wallet)
            .unwrap();
        p.visit_magicite(LOWER_JEUNO, MUCKVIX, &mut bag, &mut wallet)
            .unwrap();
        let stored = p.encode();
        assert!(p
            .service_destination(OZTROJA, TORCH_STAND, Default::default())
            .unwrap()
            .is_ok());
        assert_eq!(p.encode(), stored);
        assert_eq!(p.passage_blocker(OZTROJA, ALTAR), None);
        assert!(p
            .service_destination(QULUN, QULUN_DOOR, Default::default())
            .unwrap()
            .is_err());
    }
    #[test]
    fn first_floor_handle_choices_alternate_and_keep_clock_and_quest_resources() {
        let p = Progress::default();
        let day1 = crate::clock::WorldClock::default();
        let day2 = crate::clock::WorldClock::decode(144 * 1440).unwrap();
        let a = p
            .service_destination(OZTROJA, HANDLE_LEFT, day1)
            .unwrap()
            .unwrap();
        let b = p
            .service_destination(OZTROJA, HANDLE_RIGHT, day1)
            .unwrap()
            .unwrap();
        assert!(a.y < -20.);
        assert_eq!(b.y, -0.25);
        assert_eq!(
            p.service_destination(OZTROJA, HANDLE_LEFT, day2)
                .unwrap()
                .unwrap(),
            b
        );
        assert_eq!(
            p.service_destination(OZTROJA, HANDLE_RIGHT, day2)
                .unwrap()
                .unwrap(),
            a
        );
        assert!(p.is_empty());
        assert_eq!(service_arrivals(OZTROJA, HANDLE_LEFT), vec![b, a]);
    }
}
