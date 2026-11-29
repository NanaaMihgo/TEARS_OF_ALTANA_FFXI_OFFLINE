//! Packaged rule files that turn on the content policies of the jobs admitted
//! after Puppetmaster (Bard's Horde/Elegy extensions, Ninja, Blue Mage,
//! Corsair, Dancer, Scholar), of Rise of the Zilart, of Chains of
//! Promathia and of Treasures of Aht Urhgan.
//!
//! Like every other optional catalog policy, each is an exact file beside the
//! area catalog. A catalog without the file keeps the policy off and stays
//! byte-exact (older packages and saves are unchanged); a present file must
//! match its source exactly and have its dependencies, or the catalog is
//! refused so saves are preserved. The client never turns these on from a
//! saved grant or a client command.
use crate::jobs::Job;

/// One exact catalog rule file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyFile {
    /// File name beside the area catalog.
    pub name: &'static str,
    /// Exact bytes the file must hold.
    pub source: &'static str,
}

pub const BARD_HORDE: PolicyFile = PolicyFile {
    name: "bard-horde.rules",
    source: include_str!("../content/campaign/bard-horde-policy.txt"),
};
pub const BARD_ELEGY: PolicyFile = PolicyFile {
    name: "bard-elegy.rules",
    source: include_str!("../content/campaign/bard-elegy-policy.txt"),
};
pub const NINJA: PolicyFile = PolicyFile {
    name: "ninja.rules",
    source: include_str!("../content/campaign/ninja-policy.txt"),
};
/// Blue Mage is keyed on its exact learning-source table, as Bard is keyed on
/// its exact song tables.
pub const BLUE: PolicyFile = PolicyFile {
    name: "blue-sources.rules",
    source: crate::blue_sources::SOURCE,
};
pub const CORSAIR: PolicyFile = PolicyFile {
    name: "corsair.rules",
    source: include_str!("../content/campaign/corsair-policy.txt"),
};
pub const DANCER: PolicyFile = PolicyFile {
    name: "dancer.rules",
    source: include_str!("../content/campaign/dancer-policy.txt"),
};
pub const SCHOLAR: PolicyFile = PolicyFile {
    name: "scholar.rules",
    source: include_str!("../content/campaign/scholar-policy.txt"),
};
pub const ZILART: PolicyFile = PolicyFile {
    name: "zilart.rules",
    source: include_str!("../content/campaign/zilart-policy.txt"),
};
/// Chains of Promathia (27B onward); needs `zilart.rules` and a catalog whose
/// Tavnazian Safehold holds its mission residents.
pub const COP: PolicyFile = PolicyFile {
    name: "cop.rules",
    source: include_str!("../content/campaign/cop-policy.txt"),
};

/// 8-4 Dawn as an authored outcome (27K); needs `cop.rules` and a catalog
/// carrying Chains of Promathia chapter 8. Empyreal Paradox, Dawn's retail
/// arena, is not registered; this file is the explicit opt-in to settle Dawn
/// without it.
pub const COP_DAWN: PolicyFile = PolicyFile {
    name: "cop-dawn.rules",
    source: include_str!("../content/campaign/cop-dawn-policy.txt"),
};

/// Chains of Promathia chapter 8 teleports (27N); needs `cop.rules` and a
/// catalog carrying chapter 8. With it, the chapter 8 passages are host-only
/// teleports taken by examining their devices (session actors), and walking
/// them is refused; without it (`cop-working-r15`) they stay walking links.
pub const COP_TELEPORTS: PolicyFile = PolicyFile {
    name: "cop-teleports.rules",
    source: include_str!("../content/campaign/cop-teleports-policy.txt"),
};

/// 8-4 Dawn fought in Empyreal Paradox (27Q); needs `cop.rules`,
/// `cop-dawn.rules` and a catalog carrying Empyreal Paradox with exactly
/// Promathia. Without it (`cop-working-r18`) Dawn keeps its authored outcome.
pub const COP_PARADOX: PolicyFile = PolicyFile {
    name: "cop-paradox.rules",
    source: include_str!("../content/campaign/cop-paradox-policy.txt"),
};

/// Zilart's Apocalypse Nigh fought in Empyreal Paradox (27R); needs
/// `zilart.rules`, `cop-paradox.rules` and a catalog whose Empyreal Paradox
/// holds Promathia and Kam'lanaut and Eald'narche. Without it
/// (`cop-working-r19` and every Zilart package) Apocalypse Nigh keeps its
/// authored outcome.
pub const ZILART_PARADOX: PolicyFile = PolicyFile {
    name: "zilart-paradox.rules",
    source: include_str!("../content/campaign/zilart-paradox-policy.txt"),
};

/// Treasures of Aht Urhgan (28A): Aht Urhgan Whitegate and Al Zahbi
/// (spawn-only) and the host-only Mhaura ferry. Needs a catalog carrying both
/// zones and Mhaura (`aht_urhgan_zones::validate_catalog`); a catalog
/// carrying either zone needs it. Eligibility is a nation campaign career
/// only. No save field, population or journal changes.
pub const TOAU: PolicyFile = PolicyFile {
    name: "toau.rules",
    source: include_str!("../content/campaign/toau-policy.txt"),
};

/// Treasures of Aht Urhgan finale (28I): missions 45 to 48 and the line
/// complete. Needs `toau.rules` and a catalog carrying Nyzul Isle (28H).
/// Without it (`toau-working-r9`) the line keeps the Ragnarok stop. Adds no
/// zone, population or save field; the finale rewards are owned items.
pub const TOAU_FINALE: PolicyFile = PolicyFile {
    name: "toau-finale.rules",
    source: include_str!("../content/campaign/toau-finale-policy.txt"),
};

/// The single-file job policies, in roster order.
pub const JOBS: [(Job, PolicyFile); 5] = [
    (Job::Ninja, NINJA),
    (Job::BlueMage, BLUE),
    (Job::Corsair, CORSAIR),
    (Job::Dancer, DANCER),
    (Job::Scholar, SCHOLAR),
];

/// The policy file that turns on `job`'s own consumers, when it has one.
pub fn job_policy(job: Job) -> Option<PolicyFile> {
    JOBS.into_iter().find(|(j, _)| *j == job).map(|(_, p)| p)
}

/// Every file this module introduces (the eleven earlier Bard rule files are
/// owned by their own modules).
pub const ALL: [PolicyFile; 15] = [
    BARD_HORDE,
    BARD_ELEGY,
    NINJA,
    BLUE,
    CORSAIR,
    DANCER,
    SCHOLAR,
    ZILART,
    COP,
    COP_DAWN,
    COP_TELEPORTS,
    COP_PARADOX,
    ZILART_PARADOX,
    TOAU,
    TOAU_FINALE,
];

/// The policies a selected catalog turns on, as the shared content loader
/// (viewer worker and package verifier) hands them to the authority.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Selected {
    pub bard_horde: bool,
    pub bard_elegy: bool,
    pub ninja: bool,
    pub blue: bool,
    pub corsair: bool,
    pub dancer: bool,
    pub scholar: bool,
    pub zilart: bool,
    pub cop: bool,
    /// Not a rule file: the Chains of Promathia catalog also carries the
    /// three Spires with their bosses (`promathia_zones::validate_spires`).
    pub cop_spires: bool,
    /// Not a rule file: the catalog also carries the chapter 2 zones
    /// (`promathia_zones::validate_chapter_two`, 27D).
    pub cop_chapter_two: bool,
    /// Not a rule file: the catalog also carries the chapter 3 zones and the
    /// areas of its session actors (`promathia_zones::validate_chapter_three`,
    /// 27E).
    pub cop_chapter_three: bool,
    /// Not a rule file: the catalog also carries the chapter 4 zones, the
    /// areas of its session actors and Ouryu in Monarch Linn
    /// (`promathia_zones::validate_chapter_four`, 27F).
    pub cop_chapter_four: bool,
    /// Not a rule file: the catalog also carries Promyvion - Vahzl, the Spire
    /// of Vahzl and the area of its session actor
    /// (`promathia_zones::validate_chapter_five`, 27G).
    pub cop_chapter_five: bool,
    /// Not a rule file: the catalog also carries Oldton and Newton Movalpolos
    /// and Mine Shaft #2716 (`promathia_zones::validate_louverance`, 27H).
    pub cop_louverance: bool,
    /// Not a rule file: the catalog also carries Uleguerand Range, Bearclaw
    /// Pinnacle and Boneyard Gully and the hub areas of the paths' session
    /// actors (`promathia_zones::validate_ulmia`, 27H2).
    pub cop_three_paths: bool,
    /// Not a rule file: the catalog also carries the chapters 6 and 7
    /// extended Misareaux Coast, Carpenters' Landing and Sealion's Den
    /// populations and the new speakers' hosts
    /// (`promathia_zones::validate_late`, 27I).
    pub cop_chapters_six_seven: bool,
    /// Not a rule file: the catalog also carries Al'Taieu, the Grand Palace
    /// of Hu'Xzoi and The Garden of Ru'Hmet with their exact populations
    /// (`promathia_zones::validate_chapter_eight`, 27J).
    pub cop_chapter_eight: bool,
    /// The exact `cop-dawn.rules` file beside a chapter 8 catalog: 8-4 Dawn
    /// is an authored outcome (27K).
    pub cop_dawn: bool,
    /// Not a rule file: the catalog also carries Bibiki Bay with its exact
    /// population and Buburimu Peninsula (`promathia_zones::validate_bibiki`,
    /// 27L), so 7-4 also needs Dalham.
    pub cop_bibiki: bool,
    /// The exact `cop-teleports.rules` file beside a chapter 8 catalog: the
    /// chapter 8 passages are talk-triggered host teleports (27N).
    pub cop_teleports: bool,
    /// Not a rule file: the catalog also carries Pso'Xja in its extended
    /// shape (`promathia_zones::validate_psoxja`, 27O), so 5-1 is fought
    /// against Nunyunuwi.
    pub cop_psoxja: bool,
    /// The exact `cop-paradox.rules` file beside a Dawn catalog carrying
    /// Empyreal Paradox with Promathia: 8-4 Dawn is fought there (27Q).
    pub cop_paradox: bool,
    /// The exact `zilart-paradox.rules` file beside a `cop-paradox.rules`
    /// catalog whose Empyreal Paradox also stages Kam'lanaut and Eald'narche:
    /// Zilart's Apocalypse Nigh is fought there (27R).
    pub zilart_paradox: bool,
    /// The exact `toau.rules` file beside a catalog carrying Aht Urhgan
    /// Whitegate, Al Zahbi and Mhaura: the Mhaura ferry runs (28A).
    pub toau: bool,
    /// Not a rule file: a `toau.rules` catalog whose Aht Urhgan Whitegate
    /// also holds its mission residents (`aht_urhgan_zones::missions_in`):
    /// the Treasures of Aht Urhgan missions and their AHT1/BCF4 records
    /// (28B). The 28A `toau.rules` bytes are unchanged.
    pub toau_missions: bool,
    /// Not a rule file: a mission catalog that also carries Wajaom Woodlands
    /// and Bhaflau Thickets with their exact populations
    /// (`aht_urhgan_zones::validate_chapter_one`): the Runic Portals and the
    /// line to Undersea Scouting (28C).
    pub toau_chapter_one: bool,
    /// Not a rule file: a 28C catalog that also carries Nashmau, Caedarva
    /// Mire, Aydeewa Subterrane and the Alzadaal Undersea Ruins with their
    /// exact populations (`toau_chapter_two::validate_chapter_two`): the
    /// Silver Sea ferry, the Undersea Scouting route and the line to The
    /// Black Coffin (28D).
    pub toau_chapter_two: bool,
    /// Not a rule file: a 28D catalog that also carries Arrapago Reef with
    /// its exact population (`toau_chapter_three::validate_chapter_three`):
    /// The Black Coffin's fight and the line to Shield of Diplomacy (28E).
    pub toau_chapter_three: bool,
    /// Not a rule file: a 28E catalog that also carries Mount Zhayolm and the
    /// Navukgo Execution Chamber with their exact populations
    /// (`toau_chapter_four::validate_chapter_four`): Shield of Diplomacy's
    /// fight and the line to Puppet in Peril (28F).
    pub toau_chapter_four: bool,
    /// Not a rule file: a 28F catalog that also carries the Jade Sepulcher,
    /// Periqia and Talacca Cove with their exact populations
    /// (`toau_chapter_five::validate_chapter_five`): the fights of Puppet in
    /// Peril, Shades of Vengeance and Legacy of the Lost and the line to
    /// Stirrings of War (28G).
    pub toau_chapter_five: bool,
    /// Not a rule file: a 28G catalog that also carries Nyzul Isle with its
    /// exact population (`toau_chapter_six::validate_chapter_six`): the
    /// fights of Path of Darkness and Nashmeira's Plea and the line to
    /// Ragnarok (28H).
    pub toau_chapter_six: bool,
    /// The exact `toau-finale.rules` file beside a 28H catalog: missions 45
    /// to 48 and the finished line (28I).
    pub toau_finale: bool,
}
impl Selected {
    pub const ALL: Self = Self {
        bard_horde: true,
        bard_elegy: true,
        ninja: true,
        blue: true,
        corsair: true,
        dancer: true,
        scholar: true,
        zilart: true,
        cop: true,
        cop_spires: true,
        cop_chapter_two: true,
        cop_chapter_three: true,
        cop_chapter_four: true,
        cop_chapter_five: true,
        cop_louverance: true,
        cop_three_paths: true,
        cop_chapters_six_seven: true,
        cop_chapter_eight: true,
        cop_dawn: true,
        cop_bibiki: true,
        cop_teleports: true,
        cop_psoxja: true,
        cop_paradox: true,
        zilart_paradox: true,
        toau: true,
        toau_missions: true,
        toau_chapter_one: true,
        toau_chapter_two: true,
        toau_chapter_three: true,
        toau_chapter_four: true,
        toau_chapter_five: true,
        toau_chapter_six: true,
        toau_finale: true,
    };
}

/// The job's content definition must be complete before its policy may turn on.
pub fn validate_job(job: Job) -> Result<(), String> {
    job_policy(job).ok_or_else(|| format!("{} has no catalog policy", job.label()))?;
    match crate::job_access::capabilities(job).blocker() {
        None => Ok(()),
        Some(reason) => Err(format!("{} policy: {reason}", job.label())),
    }
}

pub fn validate_definition() -> Result<(), String> {
    for (index, file) in ALL.iter().enumerate() {
        if file.source.is_empty() || !file.source.ends_with('\n') || !file.name.ends_with(".rules")
        {
            return Err(format!("Malformed catalog policy {}", file.name));
        }
        if ALL[..index].iter().any(|other| other.name == file.name) {
            return Err(format!("Repeated catalog policy {}", file.name));
        }
    }
    crate::bard_sleep::validate_definition()?;
    crate::bard_enfeebling::validate_definition()?;
    crate::blue_sources::validate_definition()?;
    crate::zilart_missions::validate_definition()?;
    crate::cop_missions::validate_definition()?;
    crate::zilart_paradox::validate_definition()?;
    crate::aht_urhgan_zones::validate_ferries()?;
    crate::toau_missions::validate_definition()?;
    crate::aht_urhgan_zones::validate_portals()?;
    crate::toau_chapter_two::validate_routes()?;
    crate::toau_chapter_three::validate_routes()?;
    crate::toau_chapter_four::validate_routes()?;
    crate::toau_chapter_five::validate_routes()?;
    crate::toau_chapter_six::validate_routes()?;
    for (job, _) in JOBS {
        validate_job(job)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_policy_file_is_distinct_exact_and_its_job_is_complete() {
        validate_definition().unwrap();
        for (job, file) in JOBS {
            assert_eq!(job_policy(job), Some(file));
            assert!(crate::job_access::capabilities(job).complete(), "{job:?}");
        }
        assert_eq!(job_policy(Job::Bard), None);
        assert_eq!(job_policy(Job::Warrior), None);
        assert!(validate_job(Job::Warrior).is_err());
        assert_eq!(BLUE.source, crate::blue_sources::SOURCE);
    }
}
