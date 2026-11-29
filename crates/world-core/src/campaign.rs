//! Versioned campaign content. Stable IDs name definitions; fingerprints bind a
//! particular revision. The full EXP curve is data, not a claim of level75 content.
use crate::jobs::Rules;
use std::sync::OnceLock;

pub const SUPPORTED_LEVEL: u8 = 50;
/// Highest implemented earned limit; fresh careers still start with cap50.
/// re791: the Nomad Moogle's five limit breaks raise it from 75 to 99.
pub const EARNED_LEVEL_LIMIT: u8 = 99;
/// The last limit Maat's own quests earn (Shattering Stars).
pub const MAAT_LEVEL_LIMIT: u8 = 75;
pub const EXPERIENCE_SOURCE: &str = include_str!("../content/campaign/experience.txt");
/// re791: revision 7 of the same curve: rows 1-75 unchanged plus retail's
/// 76-99 (LandSandBoat `data/experience.yaml`). Only the earned caps above
/// 75 bind it, so every rules identity at or below 75 is unchanged.
pub const EXPERIENCE_99_SOURCE: &str = include_str!("../content/lsb/experience-99.txt");
const LEVEL40_EXPERIENCE_SOURCE: &str = include_str!("../content/campaign/experience-v6.txt");
const LEVEL20_EXPERIENCE_SOURCE: &str = include_str!("../content/campaign/experience-v5.txt");
const LEVEL16_EXPERIENCE_SOURCE: &str = include_str!("../content/campaign/experience-v4.txt");
const LEVEL13_EXPERIENCE_SOURCE: &str = include_str!("../content/campaign/experience-v3.txt");
const LEVEL10_EXPERIENCE_SOURCE: &str = include_str!("../content/campaign/experience-v2.txt");
const LEGACY_EXPERIENCE_SOURCE: &str = include_str!("../content/campaign/experience-v1.txt");

/// Authored offline service at the checked initial home, pending a playable
/// Mog House. These coordinates and availability are not retail claims.
pub const SOUTHERN_SAN_DORIA: u64 = 0x6ed946f79fedf682;
/// Bastok Markets (area 235), the engine-authored Bastok start zone.
pub const BASTOK_MARKETS: u64 = 0xe1a49c5ea96709b8;
/// Windurst Woods (area 241), the engine-authored Windurst start zone.
pub const WINDURST_WOODS: u64 = 0xb282724e22d97505;
/// The San d'Oria home; kept as the historical constant every San d'Oria
/// save, fixture and package check already names.
pub const INITIAL_HOME: [f32; 3] = [-110., 0., -49.];
pub const JOB_STATION_ID: &str = "sandoria.home.jobs";
pub const JOB_STATION_REVISION: u32 = 1;

/// Where a nation campaign begins and keeps its home service.
///
/// ENGINE-AUTHORED, not a retail claim: retail scatters new characters over
/// several city zones. This engine picks one zone per nation and uses that
/// zone's baked explicit area spawn (the walkable, clearance-checked arrival
/// the bake already proves) as the initial home, job-change station and
/// defeat/Warp return point. San d'Oria keeps its established home.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Start {
    pub campaign: Campaign,
    pub scene: u64,
    pub area_ordinal: u16,
    pub zone: &'static str,
    pub home: [f32; 3],
    pub heading: f32,
    pub station_id: &'static str,
}

pub const STARTS: [Start; 3] = [
    Start {
        campaign: Campaign::SanDoria,
        scene: SOUTHERN_SAN_DORIA,
        area_ordinal: 230,
        zone: "Southern San d'Oria",
        home: INITIAL_HOME,
        heading: 0.,
        station_id: JOB_STATION_ID,
    },
    Start {
        campaign: Campaign::Bastok,
        scene: BASTOK_MARKETS,
        area_ordinal: 235,
        zone: "Bastok Markets",
        home: [-232.38, 0., 84.78],
        heading: 0.,
        station_id: "bastok.home.jobs",
    },
    Start {
        campaign: Campaign::Windurst,
        scene: WINDURST_WOODS,
        area_ordinal: 241,
        zone: "Windurst Woods",
        home: [117.62, 5., -41.28],
        heading: 0.,
        station_id: "windurst.home.jobs",
    },
];

pub fn job_station(campaign: Campaign, scene: u64, ordinal: u16) -> Option<glam::Vec3> {
    let start = campaign.start();
    (scene == start.scene && ordinal == start.area_ordinal)
        .then(|| glam::Vec3::from_array(start.home))
}

/// Campaign play (any nation campaign) rather than a San d'Oria story gate.
/// Feature packs, combat rules and progression apply to every nation.
pub fn nation_play(campaign: Option<Campaign>) -> bool {
    campaign.is_some()
}

/// The campaign whose new characters begin in this scene.
pub fn for_start_scene(scene: u64) -> Option<Campaign> {
    STARTS
        .iter()
        .find(|start| start.scene == scene)
        .map(|start| start.campaign)
}

/// Display names of the nation city zones, by area ordinal. Zone names are
/// identifiers, not dialogue; used by generic engine-authored greetings.
pub fn town_name(ordinal: u16) -> Option<&'static str> {
    Some(match ordinal {
        80 => "Southern San d'Oria [S]",
        230 => "Southern San d'Oria",
        231 => "Northern San d'Oria",
        232 => "Port San d'Oria",
        233 => "Chateau d'Oraguille",
        234 => "Bastok Mines",
        235 => "Bastok Markets",
        236 => "Port Bastok",
        237 => "Metalworks",
        238 => "Windurst Waters",
        239 => "Windurst Walls",
        240 => "Port Windurst",
        241 => "Windurst Woods",
        242 => "Heavens Tower",
        243 => "Ru'Lude Gardens",
        244 => "Upper Jeuno",
        245 => "Lower Jeuno",
        246 => "Port Jeuno",
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum Campaign {
    SanDoria = 1,
    Bastok = 2,
    Windurst = 3,
}
impl Campaign {
    pub const ALL: [Self; 3] = [Self::SanDoria, Self::Bastok, Self::Windurst];
    /// Stable save IDs: 1 San d'Oria (unchanged), 2 Bastok, 3 Windurst.
    pub fn decode(id: u8) -> Result<Self, String> {
        match id {
            1 => Ok(Self::SanDoria),
            2 => Ok(Self::Bastok),
            3 => Ok(Self::Windurst),
            _ => Err("Unknown campaign ID; retain the save and install compatible content.".into()),
        }
    }
    pub fn parse(name: &str) -> Result<Self, String> {
        match name {
            "sandoria" => Ok(Self::SanDoria),
            "bastok" => Ok(Self::Bastok),
            "windurst" => Ok(Self::Windurst),
            _ => Err(
                "Unknown campaign. Supported starting campaigns: sandoria, bastok, windurst."
                    .into(),
            ),
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Self::SanDoria => "sandoria",
            Self::Bastok => "bastok",
            Self::Windurst => "windurst",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::SanDoria => "San d'Oria",
            Self::Bastok => "Bastok",
            Self::Windurst => "Windurst",
        }
    }
    /// The engine-authored start zone, initial home and job station.
    pub fn start(self) -> Start {
        STARTS[self as usize - 1]
    }
    /// The new-character start scene. A parallel opening-cutscene table keys
    /// off this scene (`world_core::opening::event_for(scene)`).
    pub fn start_scene(self) -> u64 {
        self.start().scene
    }
    /// Station guidance, `(visit, approach)`, for the job and storage services.
    pub fn station_blockers(self) -> [&'static str; 4] {
        match self {
            Self::SanDoria => [
                "Visit the San d'Oria home job station",
                "Approach the San d'Oria home job station",
                "Visit the San d'Oria home storage service",
                "Approach the San d'Oria home storage service",
            ],
            Self::Bastok => [
                "Visit the Bastok home job station",
                "Approach the Bastok home job station",
                "Visit the Bastok home storage service",
                "Approach the Bastok home storage service",
            ],
            Self::Windurst => [
                "Visit the Windurst home job station",
                "Approach the Windurst home job station",
                "Visit the Windurst home storage service",
                "Approach the Windurst home storage service",
            ],
        }
    }
    /// The authored rank chain that is this campaign's own nation mission
    /// line. San d'Oria keeps its real mission records instead.
    pub fn own_rank_chain(self) -> Option<crate::other_nations::Nation> {
        match self {
            Self::SanDoria => None,
            Self::Bastok => Some(crate::other_nations::Nation::Bastok),
            Self::Windurst => Some(crate::other_nations::Nation::Windurst),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Progression {
    id: String,
    revision: u32,
    thresholds: Vec<u32>,
    fingerprint: u64,
}
impl Progression {
    pub fn parse(source: &str) -> Result<Self, String> {
        if source.len() > 16 * 1024 {
            return Err("Progression definition exceeds 16KiB.".into());
        }
        let mut lines = source.lines().filter_map(|line| {
            let line = line.split('#').next().unwrap().trim();
            (!line.is_empty()).then_some(line)
        });
        let header: Vec<_> = lines
            .next()
            .ok_or("Missing progression header.")?
            .split_whitespace()
            .collect();
        if header.len() != 4 || header[0] != "FFXI_PROGRESSION" || header[1] != "1" {
            return Err("Unsupported progression format.".into());
        }
        let id = header[2];
        if id.len() > 64
            || !id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.')
        {
            return Err("Invalid stable progression ID.".into());
        }
        let revision = header[3]
            .parse::<u32>()
            .map_err(|_| "Invalid content revision.")?;
        if revision == 0 {
            return Err("Content revision must be positive.".into());
        }
        let mut thresholds = Vec::new();
        for line in lines {
            let fields: Vec<_> = line.split_whitespace().collect();
            if fields.len() != 2 || thresholds.len() == 99 {
                return Err("Invalid progression row or level beyond99.".into());
            }
            let level = fields[0]
                .parse::<usize>()
                .map_err(|_| "Invalid progression level.")?;
            let xp = fields[1]
                .parse::<u32>()
                .map_err(|_| "Invalid progression EXP.")?;
            if level != thresholds.len() + 1 {
                return Err("Progression levels must be consecutive from1.".into());
            }
            thresholds.push(xp);
        }
        // Reuse the authority's strict monotonic/zero-origin validation.
        let checked = Rules::new(thresholds.clone(), Vec::new())?;
        let mut bytes = b"campaign-progression-v1".to_vec();
        bytes.extend(id.as_bytes());
        bytes.extend(revision.to_le_bytes());
        bytes.extend(checked.identity().to_le_bytes());
        Ok(Self {
            id: id.into(),
            revision,
            thresholds,
            fingerprint: crate::area::fingerprint(&bytes),
        })
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn revision(&self) -> u32 {
        self.revision
    }
    pub fn fingerprint(&self) -> u64 {
        self.fingerprint
    }
    pub fn levels(&self) -> usize {
        self.thresholds.len()
    }
    pub fn threshold(&self, level: u8) -> Option<u32> {
        level
            .checked_sub(1)
            .and_then(|i| self.thresholds.get(usize::from(i)))
            .copied()
    }
    /// Extension compatibility is explicit: an existing level's earned EXP may
    /// never silently acquire a different interpretation.
    pub fn validate_extension(&self, next: &Self) -> Result<(), String> {
        if self.id != next.id
            || next.revision <= self.revision
            || !next.thresholds.starts_with(&self.thresholds)
        {
            return Err("Progression migration requires the same stable ID, a newer revision and an unchanged existing curve.".into());
        }
        Ok(())
    }
    fn rules(&self, cap: u8) -> Result<Rules, String> {
        if cap < 2 || usize::from(cap) > self.levels() {
            return Err("Unsupported campaign level cap.".into());
        }
        let mut rules =
            crate::spellbook::career_rules(self.thresholds[..usize::from(cap)].to_vec())?;
        rules.bind_content(self.id(), self.revision(), self.fingerprint());
        // re788: at a limit the career banks to one short of the next level,
        // as retail does; the curve's last level keeps its own threshold.
        if let Some(next) = self.thresholds.get(usize::from(cap)) {
            rules.bank_below(*next)?;
        }
        Ok(rules)
    }
}

pub fn progression() -> Result<&'static Progression, String> {
    static DATA: OnceLock<Result<Progression, String>> = OnceLock::new();
    DATA.get_or_init(|| Progression::parse(EXPERIENCE_SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}
/// re791: the 99-row curve (revision 7). Its first 75 rows are `progression()`'s.
pub fn progression_99() -> Result<&'static Progression, String> {
    static DATA: OnceLock<Result<Progression, String>> = OnceLock::new();
    DATA.get_or_init(|| {
        let next = Progression::parse(EXPERIENCE_99_SOURCE)?;
        progression()?.validate_extension(&next)?;
        if next.levels() != 99 {
            return Err("The level-99 curve needs 99 rows.".into());
        }
        Ok(next)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// re791: the earned limits above 75, in ladder order: New Worlds Await (80),
/// Expanding Horizons (85), Beyond the Stars (90), Dormant Powers Dislodged
/// (95) and Beyond Infinity (99).
pub const POST_75_CAPS: [u8; 5] = [80, 85, 90, 95, 99];

/// re791: the earned rules at `cap` (one of [`POST_75_CAPS`]), bound to the
/// 99-row curve. A career at 75 or below never names these.
pub fn post_75_rules(cap: u8) -> Result<&'static Rules, String> {
    static RULES: [OnceLock<Result<Rules, String>>; 5] = [const { OnceLock::new() }; 5];
    let index = POST_75_CAPS
        .iter()
        .position(|c| *c == cap)
        .ok_or_else(|| format!("No earned limit {cap} above 75"))?;
    RULES[index]
        .get_or_init(|| progression_99()?.rules(cap))
        .as_ref()
        .map_err(Clone::clone)
}

/// Every nation campaign shares one EXP curve and level-cap ladder, so the
/// rules identity is campaign-independent; the career records the campaign.
pub fn rules(_campaign: Campaign) -> Result<&'static Rules, String> {
    static RULES: OnceLock<Result<Rules, String>> = OnceLock::new();
    RULES
        .get_or_init(|| progression()?.rules(SUPPORTED_LEVEL))
        .as_ref()
        .map_err(Clone::clone)
}

/// Resolve a saved campaign rules identity without reinterpreting an older
/// character under the current level cap. Historical definitions remain
/// available until their saves explicitly adopt a compatible extension.
pub fn rules_for_identity(campaign: Campaign, identity: u64) -> Result<&'static Rules, String> {
    let earned = level_fifty_five_rules()?;
    if identity == earned.identity() {
        return Ok(earned);
    }
    let mountain = level_sixty_rules()?;
    if identity == mountain.identity() {
        return Ok(mountain);
    }
    let crest = level_sixty_five_rules()?;
    if identity == crest.identity() {
        return Ok(crest);
    }
    let clouds = level_seventy_rules()?;
    if identity == clouds.identity() {
        return Ok(clouds);
    }
    let stars = level_seventy_five_rules()?;
    if identity == stars.identity() {
        return Ok(stars);
    }
    for cap in POST_75_CAPS {
        let earned = post_75_rules(cap)?;
        if identity == earned.identity() {
            return Ok(earned);
        }
    }
    let current = rules(campaign)?;
    if identity == current.identity() {
        return Ok(current);
    }
    // Historical definitions are campaign-independent too; only San d'Oria
    // saves ever recorded them, and resolving them is harmless for any nation.
    let level40 = level_forty_rules()?;
    if identity == level40.identity() {
        return Ok(level40);
    }
    let level20 = level_twenty_rules()?;
    if identity == level20.identity() {
        return Ok(level20);
    }
    let level10 = level_ten_rules()?;
    if identity == level10.identity() {
        return Ok(level10);
    }
    let level13 = level_thirteen_rules()?;
    if identity == level13.identity() {
        return Ok(level13);
    }
    let level16 = level_sixteen_rules()?;
    if identity == level16.identity() {
        return Ok(level16);
    }
    let legacy = predecessor_rules(campaign)?;
    if identity == legacy.identity() {
        Ok(legacy)
    } else {
        Err(
            "Unknown saved campaign progression; retain the save and install compatible content."
                .into(),
        )
    }
}

/// Immutable revision-6 cap40 rules used by the midgame and Appointment packages.
pub fn level_forty_rules() -> Result<&'static Rules, String> {
    static LEVEL40: OnceLock<Result<Rules, String>> = OnceLock::new();
    LEVEL40
        .get_or_init(|| Progression::parse(LEVEL40_EXPERIENCE_SOURCE)?.rules(40))
        .as_ref()
        .map_err(Clone::clone)
}

/// Immutable revision-5 rules used by all level-20 story checkpoints.
pub fn level_twenty_rules() -> Result<&'static Rules, String> {
    static LEVEL20: OnceLock<Result<Rules, String>> = OnceLock::new();
    LEVEL20
        .get_or_init(|| Progression::parse(LEVEL20_EXPERIENCE_SOURCE)?.rules(20))
        .as_ref()
        .map_err(Clone::clone)
}

/// Immutable revision-4 rules used by the level-16 San d'Oria checkpoint.
pub fn level_sixteen_rules() -> Result<&'static Rules, String> {
    static LEVEL16: OnceLock<Result<Rules, String>> = OnceLock::new();
    LEVEL16
        .get_or_init(|| Progression::parse(LEVEL16_EXPERIENCE_SOURCE)?.rules(16))
        .as_ref()
        .map_err(Clone::clone)
}

/// Immutable revision-3 rules used by the level-13 San d'Oria checkpoint.
pub fn level_thirteen_rules() -> Result<&'static Rules, String> {
    static LEVEL13: OnceLock<Result<Rules, String>> = OnceLock::new();
    LEVEL13
        .get_or_init(|| Progression::parse(LEVEL13_EXPERIENCE_SOURCE)?.rules(13))
        .as_ref()
        .map_err(Clone::clone)
}

/// Immutable revision-2 rules used by the validated level-10 checkpoint.
pub fn level_ten_rules() -> Result<&'static Rules, String> {
    static LEVEL10: OnceLock<Result<Rules, String>> = OnceLock::new();
    LEVEL10
        .get_or_init(|| Progression::parse(LEVEL10_EXPERIENCE_SOURCE)?.rules(10))
        .as_ref()
        .map_err(Clone::clone)
}

/// Immutable rules used by the earlier five-level San d'Oria checkpoint.
pub fn predecessor_rules(_campaign: Campaign) -> Result<&'static Rules, String> {
    static LEGACY: OnceLock<Result<Rules, String>> = OnceLock::new();
    LEGACY
        .get_or_init(|| Progression::parse(LEGACY_EXPERIENCE_SOURCE)?.rules(5))
        .as_ref()
        .map_err(Clone::clone)
}

pub fn validate_rules_extension(campaign: Campaign, before: u64, after: u64) -> Result<(), String> {
    let old_rules = rules_for_identity(campaign, before)?;
    let new_rules = rules(campaign)?;
    if new_rules.identity() != after {
        return Err("Progression migration target is not the installed campaign revision.".into());
    }
    let old = if before == level_forty_rules()?.identity() {
        Progression::parse(LEVEL40_EXPERIENCE_SOURCE)?
    } else if before == level_twenty_rules()?.identity() {
        Progression::parse(LEVEL20_EXPERIENCE_SOURCE)?
    } else if before == level_sixteen_rules()?.identity() {
        Progression::parse(LEVEL16_EXPERIENCE_SOURCE)?
    } else if before == level_thirteen_rules()?.identity() {
        Progression::parse(LEVEL13_EXPERIENCE_SOURCE)?
    } else if before == level_ten_rules()?.identity() {
        Progression::parse(LEVEL10_EXPERIENCE_SOURCE)?
    } else if before == predecessor_rules(campaign)?.identity() {
        Progression::parse(LEGACY_EXPERIENCE_SOURCE)?
    } else {
        return Err(
            "Unknown saved campaign progression; retain the save and install compatible content."
                .into(),
        );
    };
    if old.rules(old_rules.level_cap())?.identity() != old_rules.identity() {
        return Err("Saved progression does not match its retained predecessor definition.".into());
    }
    let target = progression()?;
    // A cap-only extension reuses the exact immutable experience definition.
    // Different definitions still require the established revision/prefix check.
    if old.fingerprint() != target.fingerprint() {
        old.validate_extension(target)?;
    }
    if old_rules.level_cap() >= new_rules.level_cap() {
        return Err("Campaign progression is not an upward level-cap extension.".into());
    }
    Ok(())
}

/// Earned cap55 rules. Fresh characters and generic package migrations stay at50.
pub fn level_fifty_five_rules() -> Result<&'static Rules, String> {
    static RULES: OnceLock<Result<Rules, String>> = OnceLock::new();
    RULES
        .get_or_init(|| progression()?.rules(55))
        .as_ref()
        .map_err(Clone::clone)
}

/// Earned second limit; the default/generic upgrade cap remains50.
pub fn level_sixty_rules() -> Result<&'static Rules, String> {
    static RULES: OnceLock<Result<Rules, String>> = OnceLock::new();
    RULES
        .get_or_init(|| progression()?.rules(60))
        .as_ref()
        .map_err(Clone::clone)
}

/// Earned third limit; the default campaign/generic upgrade remains50.
pub fn level_sixty_five_rules() -> Result<&'static Rules, String> {
    static RULES: OnceLock<Result<Rules, String>> = OnceLock::new();
    RULES
        .get_or_init(|| progression()?.rules(65))
        .as_ref()
        .map_err(Clone::clone)
}

/// Earned fourth limit; new careers/generic upgrades remain50.
pub fn level_seventy_rules() -> Result<&'static Rules, String> {
    static RULES: OnceLock<Result<Rules, String>> = OnceLock::new();
    RULES
        .get_or_init(|| progression()?.rules(70))
        .as_ref()
        .map_err(Clone::clone)
}

/// Earned Shattering Stars limit. Creation and generic upgrades remain at50.
pub fn level_seventy_five_rules() -> Result<&'static Rules, String> {
    static RULES: OnceLock<Result<Rules, String>> = OnceLock::new();
    RULES
        .get_or_init(|| progression()?.rules(75))
        .as_ref()
        .map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nation_campaigns_parse_decode_and_keep_stable_save_ids() {
        assert_eq!(Campaign::SanDoria as u8, 1, "San d'Oria saves keep ID 1");
        assert_eq!(Campaign::Bastok as u8, 2);
        assert_eq!(Campaign::Windurst as u8, 3);
        for campaign in Campaign::ALL {
            assert_eq!(Campaign::parse(campaign.key()), Ok(campaign));
            assert_eq!(Campaign::decode(campaign as u8), Ok(campaign));
            assert_eq!(campaign.start().campaign, campaign);
            assert!(nation_play(Some(campaign)));
        }
        assert!(!nation_play(None));
        for bad in ["", "Bastok", "jeuno", "sandoria "] {
            assert!(Campaign::parse(bad).is_err(), "{bad:?}");
        }
        for bad in [0, 4, 255] {
            assert!(Campaign::decode(bad).is_err());
        }
        // One EXP curve and cap ladder for every nation.
        let identity = rules(Campaign::SanDoria).unwrap().identity();
        for campaign in Campaign::ALL {
            assert_eq!(rules(campaign).unwrap().identity(), identity);
            assert_eq!(rules(campaign).unwrap().level_cap(), SUPPORTED_LEVEL);
            assert_eq!(
                rules_for_identity(campaign, level_forty_rules().unwrap().identity())
                    .unwrap()
                    .level_cap(),
                40
            );
        }
    }
    #[test]
    fn start_zones_are_distinct_verified_nation_cities_with_their_homes() {
        assert_eq!(Campaign::SanDoria.start_scene(), SOUTHERN_SAN_DORIA);
        assert_eq!(Campaign::SanDoria.start().home, INITIAL_HOME);
        assert_eq!(Campaign::SanDoria.start().station_id, JOB_STATION_ID);
        assert_eq!(Campaign::Bastok.start_scene(), BASTOK_MARKETS);
        assert_eq!(Campaign::Windurst.start_scene(), WINDURST_WOODS);
        let mut scenes = std::collections::BTreeSet::new();
        for campaign in Campaign::ALL {
            let start = campaign.start();
            assert!(scenes.insert(start.scene));
            assert!(crate::landscapes::VERIFIED
                .iter()
                .any(|l| l.scene == start.scene && l.area == start.area_ordinal));
            assert_eq!(town_name(start.area_ordinal), Some(start.zone));
            assert_eq!(for_start_scene(start.scene), Some(campaign));
            assert_eq!(
                job_station(campaign, start.scene, start.area_ordinal),
                Some(glam::Vec3::from_array(start.home))
            );
            assert_eq!(
                job_station(campaign, start.scene, start.area_ordinal + 1),
                None
            );
            for other in Campaign::ALL.into_iter().filter(|c| *c != campaign) {
                assert_eq!(job_station(other, start.scene, start.area_ordinal), None);
            }
            assert!(start.home.iter().all(|v| v.is_finite()));
        }
        assert_eq!(for_start_scene(0), None);
        // Bastok and Windurst serve their own rank chain; San d'Oria keeps its missions.
        assert_eq!(Campaign::SanDoria.own_rank_chain(), None);
        assert_eq!(
            Campaign::Bastok.own_rank_chain(),
            Some(crate::other_nations::Nation::Bastok)
        );
        assert_eq!(
            Campaign::Windurst.own_rank_chain(),
            Some(crate::other_nations::Nation::Windurst)
        );
        assert_eq!(town_name(80), Some("Southern San d'Oria [S]"));
        assert_eq!(town_name(100), None);
    }
    #[test]
    fn cap40_identity_and_thresholds_survive_explicit_extension_to50() {
        let old = level_forty_rules().unwrap();
        let current = rules(Campaign::SanDoria).unwrap();
        assert_eq!(old.level_cap(), 40);
        assert_eq!(current.level_cap(), 50);
        assert_eq!(
            rules_for_identity(Campaign::SanDoria, old.identity())
                .unwrap()
                .identity(),
            old.identity()
        );
        assert!(
            validate_rules_extension(Campaign::SanDoria, old.identity(), current.identity())
                .is_ok()
        );
        assert_eq!(
            Progression::parse(LEVEL40_EXPERIENCE_SOURCE)
                .unwrap()
                .fingerprint(),
            progression().unwrap().fingerprint()
        );
    }
    #[test]
    fn documented_boundaries_and_release_cap_are_distinct() {
        let p = progression().unwrap();
        for (level, xp) in [
            (1, 0),
            (2, 500),
            (5, 3500),
            (10, 13350),
            (20, 48350),
            (50, 235550),
            (75, 801350),
        ] {
            assert_eq!(p.threshold(level), Some(xp));
        }
        assert_eq!(p.threshold(0), None);
        assert_eq!(p.threshold(76), None);
        assert_eq!(rules(Campaign::SanDoria).unwrap().level_cap(), 50);
        assert_eq!(level_twenty_rules().unwrap().level_cap(), 20);
        assert_eq!(level_sixteen_rules().unwrap().level_cap(), 16);
        assert_eq!(level_thirteen_rules().unwrap().level_cap(), 13);
        assert!(validate_rules_extension(
            Campaign::SanDoria,
            level_thirteen_rules().unwrap().identity(),
            rules(Campaign::SanDoria).unwrap().identity(),
        )
        .is_ok());
        assert_eq!(level_ten_rules().unwrap().level_cap(), 10);
        let old = Progression::parse(LEGACY_EXPERIENCE_SOURCE).unwrap();
        let old_rules = old.rules(5).unwrap();
        assert_eq!(
            rules_for_identity(Campaign::SanDoria, old_rules.identity())
                .unwrap()
                .level_cap(),
            5
        );
        assert_eq!(
            rules_for_identity(Campaign::SanDoria, level_ten_rules().unwrap().identity())
                .unwrap()
                .level_cap(),
            10
        );
        assert_eq!(
            rules_for_identity(
                Campaign::SanDoria,
                level_thirteen_rules().unwrap().identity()
            )
            .unwrap()
            .level_cap(),
            13
        );
        assert_eq!(
            rules_for_identity(
                Campaign::SanDoria,
                level_sixteen_rules().unwrap().identity()
            )
            .unwrap()
            .level_cap(),
            16
        );
        assert!(validate_rules_extension(
            Campaign::SanDoria,
            level_sixteen_rules().unwrap().identity(),
            rules(Campaign::SanDoria).unwrap().identity(),
        )
        .is_ok());
        assert_eq!(p.id(), "sandoria.experience");
    }
    #[test]
    fn content_revisions_are_canonical_and_incompatible_changes_fail() {
        let old = Progression::parse("FFXI_PROGRESSION 1 test.xp 1\n1 0\n2 500\n").unwrap();
        let next = Progression::parse("FFXI_PROGRESSION 1 test.xp 2\n1 0\n2 500\n3 1250").unwrap();
        old.validate_extension(&next).unwrap();
        assert_ne!(old.fingerprint(), next.fingerprint());
        assert!(next.validate_extension(&old).is_err());
        for text in [
            "FFXI_PROGRESSION 2 test.xp 1\n1 0\n2 500",
            "FFXI_PROGRESSION 1 test.xp 0\n1 0\n2 500",
            "FFXI_PROGRESSION 1 test.xp 1\n1 0\n3 500",
            "FFXI_PROGRESSION 1 test.xp 1\n1 0\n2 0",
        ] {
            assert!(Progression::parse(text).is_err());
        }
        let changed = Progression::parse("FFXI_PROGRESSION 1 test.xp 2\n1 0\n2 501").unwrap();
        assert!(old.validate_extension(&changed).is_err());
        let reformatted =
            Progression::parse("# comment\nFFXI_PROGRESSION 1 test.xp 1\n 1   0\n2 500 # note")
                .unwrap();
        assert_eq!(old.fingerprint(), reformatted.fingerprint());
    }
}
