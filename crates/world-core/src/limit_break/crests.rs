//! Whence Blows the Wind and its Crimson Orb/stronghold access dependencies.
use crate::{
    clock::WorldClock,
    jobs::Career,
    nation_mission::{self, magicite as mi},
};
use glam::Vec3;
pub const QUEST_ID: u32 = 6;
pub const DAVOI: u64 = nation_mission::DAVOI_SCENE;
pub const SEDAL: u32 = 0x010951d3;
pub const WALL: u32 = 0x010951d0;
pub const PONDS: [u32; 4] = [0x010951d7, 0x010951d8, 0x010951d9, 0x010951da];
pub const CRESTS: [(u64, u32); 3] = [
    (mi::MONASTIC, 0x010960ea),
    (mi::QULUN, 0x0109403a),
    (mi::OZTROJA, 0x01097217),
];
pub const NAMES: [&str; 3] = ["Orcish crest", "Quadav crest", "Yagudo crest"];
pub const INSCRIPTIONS: [u32; 3] = [0x010971cd, 0x010971d2, 0x010971f4];
pub const LEVERS: [u32; 4] = [0x010971c1, 0x010971c2, 0x010971c3, 0x010971c4];
pub const HINT: u32 = 0x010971c8;
pub const COMBINATION_DOOR: u32 = 0x010971c0;
pub const UPPER_TORCH: u32 = 0x010971db;
pub const PASSWORD_STATUE: u32 = 0x010971e0;
pub const COURTYARD_EXIT: u32 = 0x010971e1;
pub const WORDS: [&str; 10] = [
    "Buxu", "Deggi", "Duzu", "Gadu", "Haqa", "Mjuu", "Mong", "Ouzi", "Puqu", "Xicu",
];
// Native service landings are filled from local owned support checks before packaging.
pub const COMBINATION_ARRIVAL: Vec3 = Vec3::new(-117.333374, 16.0, -65.487335);
pub const TORCH_ARRIVAL: Vec3 = Vec3::new(-99.333305, 71.737_46, -83.333336);
pub const COURTYARD_ARRIVAL: Vec3 = Vec3::new(-99.333_41, 56.0, 20.666666);
pub const COURTYARD_RETURN: Vec3 = Vec3::new(-99.333374, 71.75, -31.333336);
pub const ORCISH_ARRIVAL: Vec3 = Vec3::new(268., 17.556545, -20.);
/// Gate N4: the stronghold access Whence Blows the Wind's Quadav and Yagudo
/// crests depend on. Limit breaks are not nation-specific, so this is not tied
/// to San d'Oria's mission record: a San d'Oria character earns it there (the
/// Magicite access quests), a Bastok or Windurst campaign character through
/// its own rank chain (engine policy: completing rank 4, *Magicite*, which
/// already took that character through Qulun Dome and Castle Oztroja's Altar
/// Room on the owned events).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Access {
    pub qulun: bool,
    pub torch: bool,
}
/// Gate N4: own-chain rank that grants [`Access`] (rank 4, *Magicite*, done).
pub const OWN_CHAIN_ACCESS_RANK: u8 = 4;
impl From<nation_mission::Progress> for Access {
    fn from(mission: nation_mission::Progress) -> Self {
        Self {
            qulun: mission.has_qulun_access(),
            torch: mission.has_yagudo_torch(),
        }
    }
}
impl Access {
    /// The character's access: San d'Oria's record, or for a Bastok/Windurst
    /// campaign character its own rank chain.
    pub fn for_character(
        career: Career,
        mission: nation_mission::Progress,
        other: crate::other_nations::State,
    ) -> Self {
        if Self::own_chain(career, other) {
            Self {
                qulun: true,
                torch: true,
            }
        } else {
            Self::from(mission)
        }
    }
    /// Whether a Bastok/Windurst campaign character's own rank chain grants
    /// the access (San d'Oria characters never use this path).
    pub fn own_chain(career: Career, other: crate::other_nations::State) -> bool {
        career
            .campaign()
            .and_then(|c| c.own_rank_chain())
            .is_some_and(|nation| {
                other.nation() == Some(nation)
                    && other.progress(nation).rank() >= OWN_CHAIN_ACCESS_RANK
            })
    }
}
const SOURCE: &str = include_str!("../../content/campaign/crests.txt");
pub fn identity() -> u64 {
    crate::area::fingerprint(
        SOURCE
            .lines()
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n")
            .as_bytes(),
    )
}
pub fn validate_definition() -> Result<(), String> {
    let rows = SOURCE
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect::<Vec<_>>();
    if rows
        != [
            "FFXI_CRESTS 1",
            "quest 6 1 jeuno.whence.blows.the.wind 56 65 6939162fc69bc198 0x010f3031",
            "orb 149 0x010951d3 0x010951d0",
            "ponds 0x010951d7 0x010951d8 0x010951d9 0x010951da",
            "crest 150 0x010960ea orcish",
            "crest 148 0x0109403a quadav",
            "crest 151 0x01097217 yagudo",
            "words 0x010971cd 0x010971d2 0x010971f4",
            "levers 0x010971c1 0x010971c2 0x010971c3 0x010971c4",
            "services 0x010971c8 0x010971c0 0x010971db 0x010971e0 0x010971e1",
            "policy day-tag24 rotation-v1 recorded-password-autofill curse-half-until-sedal",
        ]
    {
        return Err("Unknown Whence Blows the Wind revision; preserve the save".into());
    }
    Ok(())
}
pub fn day(clock: WorldClock) -> u32 {
    ((clock.ticks() / (144 * 1440)) & 0x00ff_ffff) as u32
}
pub fn passwords(clock: WorldClock) -> [&'static str; 3] {
    let n = day(clock) as usize * 3;
    [WORDS[n % 10], WORDS[(n + 4) % 10], WORDS[(n + 7) % 10]]
}
pub fn combination(clock: WorldClock) -> u8 {
    (day(clock) % 15 + 1) as u8
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    stage: u8,
    crests: u8,
    orb: u8,
    ponds: u8,
    words: u8,
    opened: bool,
    levers: u8,
    hint: bool,
    cursed: bool,
    lever_passed: bool,
    day: u32,
    courtyard: bool,
}
impl Progress {
    pub fn used(self) -> bool {
        self.stage != 0
    }
    pub fn accepted(self) -> bool {
        self.stage == 1
    }
    pub fn completed(self) -> bool {
        self.stage == 2
    }
    pub fn clear_curse(&mut self) {
        self.cursed = false;
    }
    pub fn cursed(self) -> bool {
        self.cursed
    }
    pub fn crimson(self) -> bool {
        self.orb == 5
    }
    pub fn has(self, i: usize) -> bool {
        i < 3 && self.crests & (1 << i) != 0
    }
    /// The orb held, by its present colour: a key item from the White orb on.
    pub fn orb(self) -> Option<&'static str> {
        (self.orb >= 3).then(|| self.orb_label())
    }
    pub fn validate(self, c: Career, previous: bool) -> Result<(), String> {
        validate_definition()?;
        let cap = crate::job_content::rules_for(c)?.level_cap();
        if self.stage > 2
            || self.crests > 7
            || self.orb > 5
            || self.ponds > 15
            || self.words > 7
            || self.levers > 15
            || self.day > 0x00ff_ffff
            || !self.used() && self != Self::default()
            || self.used() && !previous
            || self.completed() != (cap >= 65)
            || self.accepted() && cap != 60
            || self.completed() && self.crests != 7
            || self.orb < 3 && self.ponds != 0
            || self.orb == 3 && self.ponds == 15
            || self.orb >= 4 && self.ponds != 15
            || self.cursed && self.orb != 4
            || self.has(0) && !self.crimson()
            || self.opened && !self.courtyard
        {
            return Err(
                "Crest/orb access state and character limit disagree; preserve the save".into(),
            );
        }
        Ok(())
    }
    pub fn accept(&mut self, c: Career) -> Result<bool, String> {
        let r = crate::job_content::rules_for(c)?;
        if self.used()
            || r.level_cap() != 60
            || c.main()
                .is_none_or(|j| c.progress(j, r).map_or(true, |p| p.level < 56))
        {
            return Ok(false);
        }
        self.stage = 1;
        Ok(true)
    }
    pub fn hand_in_blocker(self) -> Option<&'static str> {
        if self.completed() {
            Some("Whence Blows the Wind is already completed")
        } else if !self.accepted() {
            Some("Speak with Maat at main level 56 or higher after Atop the Highest Mountains")
        } else if self.crests != 7 {
            Some("Obtain the Orcish, Quadav and Yagudo crests before reporting to Maat")
        } else {
            None
        }
    }
    pub fn finish(&mut self, c: &mut Career) -> Result<bool, String> {
        if self.hand_in_blocker().is_some() {
            return Ok(false);
        }
        let mut next = *c;
        next.unlock_crests()?;
        let mut p = *self;
        p.stage = 2;
        p.validate(next, true)?;
        *self = p;
        *c = next;
        Ok(true)
    }
    fn refresh_day(&mut self, clock: WorldClock) {
        if self.day != day(clock) {
            self.day = day(clock);
            self.words = 0;
            self.opened = false;
            self.levers = 0;
            self.hint = false;
        }
    }
    pub fn visit(
        &mut self,
        area: &crate::area::Definition,
        actor: u32,
        mission: impl Into<Access>,
        clock: WorldClock,
    ) -> Option<&'static str> {
        let mission: Access = mission.into();
        use crate::area::Role;
        if !self.used()
            || crate::landscapes::validate(area).is_err()
            || area
                .actor(actor)
                .is_none_or(|a| a.role != Role::Interactable)
        {
            return None;
        }
        let scene = area.binding().scene;
        if scene == DAVOI {
            if actor == SEDAL {
                return Some(match self.orb {
                0=>{self.orb=1;"Sedal-Godjal asks you to examine the Wall of Banishing, then return."},
                1=>"Examine the Wall of Banishing before requesting the White orb.",
                2=>{self.orb=3;"Key item obtained: White orb. Visit all four named ponds in Davoi."},
                4=>{self.orb=5;self.cursed=false;"Key item obtained: Crimson orb. Sedal-Godjal removes the orb's curse as offline assistance; spent HP/MP stay spent."},
                5=>"Your Crimson orb opens the Wall of Banishing route to the Orcish crest.",
                _=>"Bring the orb to each of the four ponds before returning. A pond counts once.",
            });
            }
            if actor == WALL {
                return Some(if self.orb == 1 {
                    self.orb = 2;
                    "The Wall of Banishing rejects you. Return to Sedal-Godjal for the White orb."
                } else if self.crimson() {
                    "Your Crimson orb parts the Wall of Banishing. Walk through the connected cave entrance."
                } else {
                    "The Wall of Banishing requires a Crimson orb. Speak with Sedal-Godjal."
                });
            }
            if let Some(i) = PONDS.iter().position(|id| *id == actor) {
                if self.orb != 3 {
                    return Some(
                        "Carry Sedal-Godjal's White orb or its changing form to the ponds.",
                    );
                }
                if self.ponds & (1 << i) != 0 {
                    return Some("This pond has already changed your orb.");
                }
                self.ponds |= 1 << i;
                return Some(match self.ponds.count_ones() {
                    1 => "The White orb becomes a Pink orb.",
                    2 => "The Pink orb becomes a Red orb.",
                    3 => "The Red orb becomes a Blood orb.",
                    _ => {
                        self.orb = 4;
                        self.cursed = true;
                        "The Blood orb becomes a Cursed orb. Maximum HP/MP and walking speed are halved (authored). Return to Sedal-Godjal."
                    }
                });
            }
        }
        if scene == mi::OZTROJA {
            self.refresh_day(clock);
            if let Some(i) = INSCRIPTIONS.iter().position(|id| *id == actor) {
                self.words |= 1 << i;
                return Some("The day's password has been recorded. F4 lists the words; all three expire on the next world day.");
            }
            if actor == HINT {
                self.hint = true;
                return Some("The four-handle pattern for this world day is recorded in F4.");
            }
            if let Some(i) = LEVERS.iter().position(|id| *id == actor) {
                self.levers ^= 1 << i;
                return Some("A handle changes position. Match the four-handle pattern, then examine the Brass Door.");
            }
            if actor == COMBINATION_DOOR && self.levers == combination(clock) {
                self.lever_passed = true;
                return Some("The four-handle Brass Door opens.");
            }
            if actor == PASSWORD_STATUE && self.statue_blocker(mission, clock).is_none() {
                self.opened = true;
                self.courtyard = true;
                return Some("Your three recorded passwords are entered. The local trap floor opens to the courtyard.");
            }
        }
        if let Some(i) = CRESTS.iter().position(|v| *v == (scene, actor)) {
            if self.has(i) {
                return Some(
                    "You already have this crest. Return to Maat after collecting all three.",
                );
            }
            let blocked = match i {
                0 => !self.crimson(),
                1 => !mission.qulun,
                _ => !mission.torch || !self.courtyard,
            };
            if blocked {
                return Some(match i {0=>"Crimson orb required: complete Sedal-Godjal's four-pond request.",1=>"Silver bell, Coruscant rosary and Black Matinee Necklace required from the Magicite access quests.",_=>"Use the Yagudo Torch and the three-password Brass Statue before examining the Yagudo crest."});
            }
            self.crests |= 1 << i;
            return Some(match i {
                0 => "Key item obtained: Orcish crest.",
                1 => "Key item obtained: Quadav crest.",
                _ => "Key item obtained: Yagudo crest.",
            });
        }
        None
    }
    fn statue_blocker(self, mission: impl Into<Access>, clock: WorldClock) -> Option<&'static str> {
        let mission: Access = mission.into();
        if !self.used() {
            Some("Accept Whence Blows the Wind from Maat first")
        } else if !mission.torch {
            Some("Yagudo Torch required: speak with Paya-Sabya and Muckvix")
        } else if !self.lever_passed {
            Some("Pass the four-handle Brass Door first")
        } else if self.day != day(clock) || self.words != 7 {
            Some("Read all three password inscriptions during this world day; F4 shows progress")
        } else {
            None
        }
    }
    pub fn service_destination(
        self,
        scene: u64,
        actor: u32,
        mission: impl Into<Access>,
        clock: WorldClock,
    ) -> Option<Result<Vec3, &'static str>> {
        let mission: Access = mission.into();
        if scene != mi::OZTROJA {
            return None;
        }
        Some(match actor {
            COMBINATION_DOOR => {
                if self.used() && self.day == day(clock) && self.levers == combination(clock) {
                    Ok(COMBINATION_ARRIVAL)
                } else {
                    Err("Match the four-handle pattern for the current world day before opening this door")
                }
            }
            UPPER_TORCH => {
                if mission.torch && self.lever_passed {
                    Ok(TORCH_ARRIVAL)
                } else {
                    Err("Yagudo Torch and access through the four-handle door required")
                }
            }
            PASSWORD_STATUE => match self.statue_blocker(mission, clock) {
                Some(s) => Err(s),
                None => Ok(COURTYARD_ARRIVAL),
            },
            COURTYARD_EXIT => Ok(COURTYARD_RETURN),
            _ => return None,
        })
    }
    pub fn pages(self, clock: WorldClock) -> Vec<String> {
        if self.completed() {
            let mut p:Vec<String>=vec!["Whence Blows the Wind completed. Your character's level limit is 65 for all starting jobs. No EXP, gil or resources were granted. Speak with Maat at main level 61+ for Riding on the Clouds.".into()];
            p.extend(self.access_pages(clock));
            return p;
        }
        let mut p=vec!["Whence Blows the Wind: speak with Maat at main 56+ after Atop the Highest Mountains. Obtain the Orcish crest in Monastic Cavern, Quadav crest in Qulun Dome, and Yagudo crest in Castle Oztroja. Complete the Crimson Orb request and earned Magicite access; return to Maat with all three.".into()];
        if self.accepted() {
            p.push(
                [
                    "Groaning Pond",
                    "Howling Pond",
                    "Wailing Pond",
                    "Screaming Pond",
                ]
                .into_iter()
                .enumerate()
                .map(|(i, n)| {
                    format!(
                        "{n}: {}",
                        if self.ponds & (1 << i) != 0 {
                            "Visited"
                        } else {
                            "Missing"
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join(" | "),
            );
            p.push("Oztroja inscriptions: entrance hall and two second-floor side rooms. The pattern statue/four handles are on the second floor; the upper torch and password statue are on the fourth. The Yagudo crest lies in the northern courtyard.".into());
            p.push(
                NAMES
                    .iter()
                    .enumerate()
                    .map(|(i, n)| {
                        format!("{n}: {}", if self.has(i) { "Obtained" } else { "Missing" })
                    })
                    .collect::<Vec<_>>()
                    .join(" | "),
            );
            p.push(format!("Orb: {}. Unique ponds: {}/4. {}",self.orb_label(),self.ponds.count_ones(),if self.cursed{"Curse: maximum HP/MP and walking speed halved until Sedal-Godjal assists. No recovery refill."}else{""}));
            let words = passwords(clock);
            p.push(format!(
                "Today's recorded passwords: {}. {}",
                (0..3)
                    .map(
                        |i| if self.day == day(clock) && self.words & (1 << i) != 0 {
                            words[i]
                        } else {
                            "Unread"
                        }
                    )
                    .collect::<Vec<_>>()
                    .join(" / "),
                if self.day != day(clock) {
                    "Earlier words have expired."
                } else {
                    "The Brass Statue automatically enters all three recorded words."
                }
            ));
            p.push(format!(
                "Handles: {:04b}. Today's pattern: {}. First bit is handle1 (rightmost digit).",
                if self.day == day(clock) {
                    self.levers
                } else {
                    0
                },
                if self.day == day(clock) && self.hint {
                    format!("{:04b}", combination(clock))
                } else {
                    "Read the pattern statue".into()
                }
            ));
        }
        p
    }
    pub fn access_pages(self, clock: WorldClock) -> Vec<String> {
        let words = passwords(clock);
        vec![format!("Permanent Crimson orb: {}. Today's handles: {:04b}; pattern: {}.",self.crimson(),if self.day==day(clock){self.levers}else{0},if self.day==day(clock)&&self.hint {format!("{:04b}",combination(clock))}else{"Read the pattern statue".into()}),format!("Today's recorded passwords: {}. Read the inscriptions again after the world day changes, then use the Brass Statue. Access remains usable after quest completion.",(0..3).map(|i|if self.day==day(clock)&&self.words&(1<<i)!=0{words[i]}else{"Unread"}).collect::<Vec<_>>().join(" / "))]
    }
    pub fn orb_label(self) -> &'static str {
        match self.orb {
            0 => "None",
            1 | 2 => "Speak with Sedal-Godjal / examine wall",
            3 => match self.ponds.count_ones() {
                0 => "White orb",
                1 => "Pink orb",
                2 => "Red orb",
                _ => "Blood orb",
            },
            4 => "Cursed orb",
            _ => "Crimson orb",
        }
    }
    pub fn actor_pages(
        self,
        scene: u64,
        actor: u32,
        mission: impl Into<Access>,
        clock: WorldClock,
    ) -> Option<Vec<String>> {
        let mission: Access = mission.into();
        let text = if scene == DAVOI {
            if actor == SEDAL {
                format!("Sedal-Godjal: examine the Wall of Banishing, then return for a White orb. Visit each of the four named ponds once and bring the changed orb back. Current: {}. The final curse halves HP/MP and walking speed; I will remove it when accepting the Cursed orb (offline assistance).",self.orb_label())
            } else if actor == WALL {
                "The Wall of Banishing responds to a Crimson orb. Examine it after speaking with Sedal-Godjal, then return to request the White orb.".into()
            } else if PONDS.contains(&actor) {
                format!("A pond in Davoi. Examine with the changing orb; each of the four ponds counts once. Current: {}.",self.orb_label())
            } else {
                return None;
            }
        } else if scene == mi::OZTROJA && INSCRIPTIONS.contains(&actor) {
            let i = INSCRIPTIONS.iter().position(|id| *id == actor).unwrap();
            format!("Today's inscription: {}. Examine it to record this password. The words change at the next world day.",passwords(clock)[i])
        } else if scene == mi::OZTROJA
            && [
                HINT,
                COMBINATION_DOOR,
                UPPER_TORCH,
                PASSWORD_STATUE,
                COURTYARD_EXIT,
            ]
            .contains(&actor)
        {
            let mut text = self.pages(clock).join("\n\n");
            if actor == PASSWORD_STATUE {
                if let Some(s) = self.statue_blocker(mission, clock) {
                    text.push_str(s);
                }
            }
            text
        } else if scene == mi::OZTROJA && LEVERS.contains(&actor) {
            format!("Handle {}. Examine to toggle its position; F4 shows the pattern and current positions.",LEVERS.iter().position(|id|*id==actor).unwrap()+1)
        } else if CRESTS.contains(&(scene, actor)) {
            self.pages(clock).join("\n\n")
        } else {
            return None;
        };
        Some(vec![text])
    }
    pub(super) fn packed(self) -> [u8; 6] {
        [
            self.stage | (self.crests << 2) | (self.orb << 5),
            self.ponds | (self.words << 4) | ((self.opened as u8) << 7),
            self.levers
                | ((self.hint as u8) << 4)
                | ((self.cursed as u8) << 5)
                | ((self.lever_passed as u8) << 6)
                | ((self.courtyard as u8) << 7),
            self.day as u8,
            (self.day >> 8) as u8,
            (self.day >> 16) as u8,
        ]
    }
    pub(super) fn unpack(b: [u8; 6]) -> Self {
        Self {
            stage: b[0] & 3,
            crests: (b[0] >> 2) & 7,
            orb: b[0] >> 5,
            ponds: b[1] & 15,
            words: (b[1] >> 4) & 7,
            opened: b[1] & 128 != 0,
            levers: b[2] & 15,
            hint: b[2] & 16 != 0,
            cursed: b[2] & 32 != 0,
            lever_passed: b[2] & 64 != 0,
            courtyard: b[2] & 128 != 0,
            day: u32::from(b[3]) | (u32::from(b[4]) << 8) | (u32::from(b[5]) << 16),
        }
    }
}
pub fn apply_curse(mut caps: crate::resources::Caps, cursed: bool) -> crate::resources::Caps {
    if cursed {
        caps.hp = (caps.hp / 2).max(1);
        caps.mp /= 2;
    }
    caps
}
pub fn service_arrivals(scene: u64, actor: u32) -> Vec<Vec3> {
    if scene != mi::OZTROJA {
        return vec![];
    }
    match actor {
        COMBINATION_DOOR => vec![COMBINATION_ARRIVAL],
        UPPER_TORCH => vec![TORCH_ARRIVAL],
        PASSWORD_STATUE => vec![COURTYARD_ARRIVAL],
        COURTYARD_EXIT => vec![COURTYARD_RETURN],
        _ => vec![],
    }
}
pub fn passage_blocker(
    source: u64,
    destination: u64,
    arrival: Vec3,
    progress: Progress,
) -> Option<&'static str> {
    (source==DAVOI&&destination==mi::MONASTIC&&arrival.distance(ORCISH_ARRIVAL)<0.01&&!progress.crimson()).then_some("Crimson orb required for this Wall of Banishing entrance; complete Sedal-Godjal's four-pond request")
}

pub const GUARDS: [(u64, u32); 7] = [
    (mi::MONASTIC, 0x0109600f),
    (mi::MONASTIC, 0x01096017),
    (mi::MONASTIC, 0x01096036),
    (mi::QULUN, 0x01094001),
    (mi::QULUN, 0x01094009),
    (mi::OZTROJA, 0x01097180),
    (mi::OZTROJA, 0x0109719f),
];
pub fn additions(scene: u64) -> Vec<(u32, crate::area::Role)> {
    use crate::area::Role;
    let mut rows = GUARDS
        .iter()
        .filter(|g| g.0 == scene)
        .map(|g| (g.1, Role::Hostile))
        .collect::<Vec<_>>();
    rows.extend(
        CRESTS
            .iter()
            .filter(|c| c.0 == scene)
            .map(|c| (c.1, Role::Interactable)),
    );
    if scene == DAVOI {
        rows.extend(
            [SEDAL, WALL]
                .into_iter()
                .chain(PONDS)
                .map(|id| (id, Role::Interactable)),
        );
    }
    if scene == mi::OZTROJA {
        rows.extend(
            INSCRIPTIONS
                .into_iter()
                .chain(LEVERS)
                .chain([
                    HINT,
                    COMBINATION_DOOR,
                    UPPER_TORCH,
                    PASSWORD_STATUE,
                    COURTYARD_EXIT,
                ])
                .map(|id| (id, Role::Interactable)),
        );
    }
    rows
}
pub fn validate_expansion(
    before: &crate::area::Definition,
    after: &crate::area::Definition,
) -> Result<(), String> {
    before.validate_extension(after)?;
    crate::landscapes::validate(after)?;
    let required = additions(after.binding().scene);
    if ![mi::MONASTIC, mi::QULUN, mi::OZTROJA].contains(&after.binding().scene)
        || after
            .actors()
            .iter()
            .filter(|a| before.actor(a.id).is_none())
            .count()
            != required.len()
        || required.iter().any(|(id, role)| {
            before.actor(*id).is_some() || after.actor(*id).is_none_or(|a| a.role != *role)
        })
    {
        return Err("Crest expansion needs the exact source-bound crest access actors and guardians on their verified landscapes".into());
    }
    crate::enemies::builtin()?.validate_area(after)?;
    Ok(())
}
pub fn validate_pack(areas: &[crate::area::Definition]) -> Result<(), String> {
    if !areas.iter().any(|a| {
        additions(a.binding().scene)
            .iter()
            .any(|(id, _)| a.actor(*id).is_some())
    }) {
        return Ok(());
    }
    for scene in [DAVOI, mi::MONASTIC, mi::QULUN, mi::OZTROJA] {
        let a = areas
            .iter()
            .find(|a| a.binding().scene == scene)
            .ok_or("Missing crest access area")?;
        crate::landscapes::validate(a)?;
        if additions(scene)
            .iter()
            .any(|(id, role)| a.actor(*id).is_none_or(|a| a.role != *role))
        {
            return Err("Whence Blows the Wind needs all orb, pond, crest, password/door and guardian actors".into());
        }
    }
    if !areas
        .iter()
        .any(|a| a.binding().scene == super::RULUDE && a.actor(super::MAAT).is_some())
    {
        return Err("Crest quest needs Maat".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        area::{Actor, Binding, Definition},
        campaign::Campaign,
        jobs::Job,
        limit_break::Progress as Limits,
    };
    fn area(scene: u64, ordinal: u16) -> Definition {
        Definition::new(
            Binding {
                scene,
                area_ordinal: ordinal,
                entity_slot: u32::from(ordinal) + 6720,
                entity_source: 1,
                area_source: 2,
            },
            additions(scene)
                .into_iter()
                .enumerate()
                .map(|(i, (id, role))| Actor {
                    id,
                    source_row: i as u32 + 1,
                    name: "Fixture".into(),
                    home: Vec3::new(i as f32 * 4., 0., 0.),
                    radius: 0.1,
                    height: 0.32,
                    role,
                })
                .collect(),
        )
        .unwrap()
    }
    fn mission() -> nation_mission::Progress {
        let mut b = [0u8; 32];
        b[..8].copy_from_slice(b"FFXIMISS");
        b[8..12].copy_from_slice(&10u32.to_le_bytes());
        b[12..16].copy_from_slice(&2047u32.to_le_bytes());
        b[18..20].copy_from_slice(&11u16.to_le_bytes());
        b[23] = 1;
        b[26] = 1;
        b[27..29].copy_from_slice(&1663u16.to_le_bytes());
        b[29] = 7;
        nation_mission::Progress::decode(&b).unwrap()
    }
    fn fixture() -> (Career, Limits) {
        let mut c = Career::start_campaign_encounters(Job::WhiteMage, Campaign::SanDoria).unwrap();
        c.unlock_first_limit_break().unwrap();
        c.unlock_mountains().unwrap();
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(55)
                .unwrap(),
            crate::job_content::rules_for(c).unwrap(),
        )
        .unwrap();
        let q = Limits {
            stage: 2,
            mountains: super::super::mountains::Progress::from_bytes([2, 7]),
            crests: Progress::default(),
            clouds: super::super::clouds::Progress::default(),
        };
        q.validate(c).unwrap();
        (c, q)
    }
    #[test]
    fn orb_password_day_reset_and_report_preserve_prior_schemas_and_earn_sixty_five_once() {
        let (mut c, mut q) = fixture();
        let before = q.encode();
        assert_eq!(&before[8..12], &2u32.to_le_bytes());
        assert_eq!(q.visit_maat(&mut c).unwrap(), None);
        let r = crate::job_content::rules_for(c).unwrap();
        let xp = c.progress(Job::WhiteMage, r).unwrap().total_xp;
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(56)
                .unwrap()
                - xp,
            r,
        )
        .unwrap();
        assert_eq!(q.visit_maat(&mut c).unwrap(), Some((QUEST_ID, false)));
        let clock = WorldClock::default();
        let mission = mission();
        let davoi = area(DAVOI, 149);
        let oz = area(mi::OZTROJA, 151);
        let p = &mut q.crests;
        assert!(p.visit(&davoi, PONDS[0], mission, clock).is_some());
        assert_eq!(p.ponds, 0);
        p.visit(&davoi, SEDAL, mission, clock);
        p.visit(&davoi, SEDAL, mission, clock);
        assert_eq!(p.orb, 1);
        p.visit(&davoi, WALL, mission, clock);
        p.visit(&davoi, SEDAL, mission, clock);
        assert_eq!(p.orb, 3);
        for id in PONDS {
            p.visit(&davoi, id, mission, clock);
            let once = *p;
            p.visit(&davoi, id, mission, clock);
            assert_eq!(*p, once);
        }
        assert!(p.cursed());
        assert_eq!(
            apply_curse(crate::resources::caps(c), true).mp,
            crate::resources::caps(c).mp / 2
        );
        p.visit(&davoi, SEDAL, mission, clock);
        assert!(p.crimson());
        assert!(!p.cursed());
        p.visit(&area(mi::MONASTIC, 150), CRESTS[0].1, mission, clock);
        assert!(p.has(0));
        p.visit(
            &area(mi::QULUN, 148),
            CRESTS[1].1,
            nation_mission::Progress::default(),
            clock,
        );
        assert!(!p.has(1));
        p.visit(&area(mi::QULUN, 148), CRESTS[1].1, mission, clock);
        assert!(p.has(1));
        assert!(p
            .service_destination(mi::OZTROJA, PASSWORD_STATUE, mission, clock)
            .unwrap()
            .is_err());
        for id in INSCRIPTIONS {
            p.visit(&oz, id, mission, clock);
        }
        let tomorrow = WorldClock::decode(144 * 1440).unwrap();
        assert!(p.statue_blocker(mission, tomorrow).is_some());
        p.visit(&oz, INSCRIPTIONS[0], mission, tomorrow);
        assert_eq!(p.words, 1);
        for id in INSCRIPTIONS {
            p.visit(&oz, id, mission, tomorrow);
        }
        let combo = combination(tomorrow);
        for (i, id) in LEVERS.into_iter().enumerate() {
            if combo & (1 << i) != 0 {
                p.visit(&oz, id, mission, tomorrow);
            }
        }
        p.visit(&oz, COMBINATION_DOOR, mission, tomorrow);
        assert!(p.lever_passed);
        assert!(p
            .service_destination(mi::OZTROJA, UPPER_TORCH, mission, tomorrow)
            .unwrap()
            .is_ok());
        p.visit(&oz, PASSWORD_STATUE, mission, tomorrow);
        assert!(p.courtyard);
        p.visit(&oz, CRESTS[2].1, mission, tomorrow);
        assert!(p.has(2));
        let old = c.encode(r).unwrap();
        assert_eq!(&q.encode()[8..12], &3u32.to_le_bytes());
        q = Limits::decode(&q.encode(), c).unwrap();
        assert_eq!(q.visit_maat(&mut c).unwrap(), Some((QUEST_ID, true)));
        let earned = crate::job_content::rules_for(c).unwrap();
        assert_eq!(earned.level_cap(), 65);
        let new = c.encode(earned).unwrap();
        assert_eq!(old[..8], new[..8]);
        assert_eq!(old[16..], new[16..]);
        assert_eq!(q.visit_maat(&mut c).unwrap(), None);
        assert_eq!(Limits::decode(&q.encode(), c).unwrap(), q);
        assert!(Limits::decode(&before, c).is_err());
        // Password access is still usable for later content after completion.
        let later = WorldClock::decode(2 * 144 * 1440).unwrap();
        q.crests.visit(&oz, INSCRIPTIONS[0], mission, later);
        assert_eq!(q.crests.words, 1);
        for id in INSCRIPTIONS {
            q.crests.visit(&oz, id, mission, later);
        }
        for (i, id) in LEVERS.into_iter().enumerate() {
            if combination(later) & (1 << i) != 0 {
                q.crests.visit(&oz, id, mission, later);
            }
        }
        assert!(q
            .crests
            .service_destination(mi::OZTROJA, COMBINATION_DOOR, mission, later)
            .unwrap()
            .is_ok());
        assert!(q
            .crests
            .service_destination(mi::OZTROJA, PASSWORD_STATUE, mission, later)
            .unwrap()
            .is_ok());
        let total = c.progress(Job::WhiteMage, earned).unwrap().total_xp;
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(65)
                .unwrap()
                - total,
            earned,
        )
        .unwrap();
        c.recruit_companion(crate::party::Member::SanDoriaHealer)
            .unwrap();
        let party = crate::party_battle::State::adopt(c).unwrap();
        assert_eq!(party.level(), 65);
        assert_eq!(
            crate::party_battle::State::decode(&party.encode(), c, None).unwrap(),
            party
        );
        assert_eq!(
            crate::campaign::rules(Campaign::SanDoria)
                .unwrap()
                .level_cap(),
            50
        );
    }
    #[test]
    fn curse_stride_does_not_slow_gravity_and_unknown_packed_states_reject() {
        use crate::collision::{CollisionWorld, Player};
        use glam::Vec2;
        let floor = CollisionWorld::new([
            [[-20., 0., -20.], [20., 0., 20.], [20., 0., -20.]],
            [[-20., 0., -20.], [-20., 0., 20.], [20., 0., 20.]],
        ]);
        let mut normal = Player::new(Vec3::ZERO);
        let mut cursed = normal;
        normal.tick_with_stride(&floor, Vec2::X, (0., 1.), 0.1, &[]);
        cursed.tick_with_stride(&floor, Vec2::X, (0., 0.5), 0.1, &[]);
        assert!((normal.position.x - cursed.position.x * 2.).abs() < 0.0001);
        let empty = CollisionWorld::new([]);
        normal = Player::new(Vec3::Y * 10.);
        cursed = normal;
        normal.tick_with_stride(&empty, Vec2::ZERO, (0., 1.), 0.1, &[]);
        cursed.tick_with_stride(&empty, Vec2::ZERO, (0., 0.5), 0.1, &[]);
        assert_eq!(normal.position.y, cursed.position.y);
        let (mut c, mut q) = fixture();
        let r = crate::job_content::rules_for(c).unwrap();
        let xp = c.progress(crate::jobs::Job::WhiteMage, r).unwrap().total_xp;
        c.award(
            crate::campaign::progression()
                .unwrap()
                .threshold(56)
                .unwrap()
                - xp,
            r,
        )
        .unwrap();
        q.visit_maat(&mut c).unwrap();
        let mut bytes = q.encode();
        bytes[26] |= 3;
        assert!(Limits::decode(&bytes, c).is_err());
    }
    /// Gate N4: a Bastok/Windurst campaign character's stronghold access for
    /// the Quadav and Yagudo crests comes from its own chain's rank 4, not
    /// San d'Oria's record; San d'Oria characters keep their own record.
    #[test]
    fn own_chain_rank_four_grants_the_crest_access_for_bastok_and_windurst() {
        use crate::other_nations::{Nation, State};
        fn chain(nation: Nation, rank: u8) -> State {
            let mut s = State::default();
            assert!(s.adopt(nation).unwrap());
            let mut b = s.encode();
            b[20 + nation.index() * 4] = rank;
            State::decode(&b).unwrap()
        }
        let none = nation_mission::Progress::default();
        for (campaign, nation) in [
            (Campaign::Bastok, Nation::Bastok),
            (Campaign::Windurst, Nation::Windurst),
        ] {
            let c = Career::start_campaign_encounters(Job::Warrior, campaign).unwrap();
            assert_eq!(
                Access::for_character(c, none, chain(nation, 3)),
                Access::default()
            );
            assert!(!Access::own_chain(c, chain(nation, 3)));
            let a = Access::for_character(c, none, chain(nation, 4));
            assert!(a.qulun && a.torch);
            assert!(Access::own_chain(c, chain(nation, 5)));
            // The Quadav crest opens on that access.
            let mut p = Progress {
                stage: 1,
                ..Progress::default()
            };
            let qulun = area(mi::QULUN, 148);
            let clock = WorldClock::default();
            assert_eq!(
                p.visit(&qulun, CRESTS[1].1, Access::default(), clock),
                Some("Silver bell, Coruscant rosary and Black Matinee Necklace required from the Magicite access quests.")
            );
            assert_eq!(
                p.visit(&qulun, CRESTS[1].1, a, clock),
                Some("Key item obtained: Quadav crest.")
            );
            assert!(p.has(1));
        }
        // San d'Oria: only its own record counts, even with a consulate chain.
        let c = Career::start_campaign_encounters(Job::Warrior, Campaign::SanDoria).unwrap();
        assert!(!Access::own_chain(c, chain(Nation::Bastok, 6)));
        assert_eq!(
            Access::for_character(c, none, chain(Nation::Bastok, 6)),
            Access::default()
        );
        assert_eq!(
            Access::for_character(c, mission(), State::default()),
            Access::from(mission())
        );
    }
}
