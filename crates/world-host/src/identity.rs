//! Host-owned entry for a bounded local character roster. No remote authentication.
use crate::save::{fingerprint, SaveStore};
use std::{
    fs::File,
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

const MAGIC: &[u8; 8] = b"FFXINAME";
const SIZE: usize = 48;
/// Profile revision carrying an explicit face, hair and size.
const LOOK_REVISION: u32 = 7;
/// Profile revision carrying the chosen nation (Gate C1): the revision-7
/// envelope with the look always written and the nation's stable campaign ID
/// in byte 71. Only Bastok and Windurst use it; San d'Oria (the only nation an
/// older revision could mean) keeps its exact revision 1-7 bytes and identity,
/// so every existing profile, roster and journal key is migrated in place by
/// reading it as San d'Oria.
const NATION_REVISION: u32 = 8;

pub use world_core::appearance::{Appearance, Look};
pub(crate) const MAX_PROFILE_BYTES: usize = 96;
use world_core::appearance::PresentationCapabilities;
use world_core::{attributes::Race, race_attributes::Readiness};

/// Issued only after an actual host validates this immutable profile/world.
pub(crate) struct ProfileAdmission {
    profile: u64,
    scene: u64,
}
impl ProfileAdmission {
    pub(crate) fn new(profile: &Profile, scene: u64) -> Self {
        Self {
            profile: profile.identity(),
            scene,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub name: String,
    pub appearance: Appearance,
    /// Immutable starting choice; saved journeys own the current main job.
    /// None preserves legacy training starts.
    pub starting_job: Option<world_core::jobs::Job>,
    /// Creation face, hair and size. Revisions 1-6 record none; they decode
    /// as their appearance's own head ([`Appearance::implied_look`]) at medium
    /// size and keep their exact bytes. Any other look is revision 7.
    pub look: Look,
    /// The nation chosen at creation; it drives the character's campaign.
    /// Revisions 1-7 decode as San d'Oria; Bastok/Windurst are revision 8.
    pub nation: world_core::campaign::Campaign,
}
impl Profile {
    pub fn new(name: String) -> Result<Self, String> {
        Self::with_appearance(name, Appearance::Default)
    }
    pub fn with_appearance(name: String, appearance: Appearance) -> Result<Self, String> {
        Self::with_starting_job(name, appearance, None)
    }
    pub fn with_starting_job(
        name: String,
        appearance: Appearance,
        starting_job: Option<world_core::jobs::Job>,
    ) -> Result<Self, String> {
        Self::with_look(name, appearance, appearance.implied_look(), starting_job)
    }
    /// A profile with an explicit look. The appearance is canonicalised from
    /// its body and the look's face/hair (Hume male Face 7 A/B keep the two
    /// frozen heads), so equal choices always encode to equal bytes.
    pub fn with_look(
        name: String,
        appearance: Appearance,
        look: Look,
        starting_job: Option<world_core::jobs::Job>,
    ) -> Result<Self, String> {
        if name.is_empty() || name.len() > 24 || !name.bytes().all(|c| c.is_ascii_alphabetic()) {
            return Err("Choose a name using 1 to 24 letters.".into());
        }
        if starting_job.is_some_and(|job| job.expansion().is_some()) {
            return Err("Geomancer and Rune Fencer are unlocked in play.".into());
        }
        Ok(Self {
            name,
            appearance: appearance.body().appearance(look),
            starting_job,
            look,
            nation: world_core::campaign::Campaign::SanDoria,
        })
    }
    /// The same profile for another creation nation.
    pub fn with_nation(mut self, nation: world_core::campaign::Campaign) -> Self {
        self.nation = nation;
        self
    }
    /// The look recorded by revisions 1-6: the body's own head at medium size.
    pub fn has_implied_look(&self) -> bool {
        self.look == self.appearance.implied_look()
    }
    /// Stored in the 96-byte envelope (revisions 4-7) rather than 48 bytes.
    pub fn uses_envelope(&self) -> bool {
        !self.appearance.is_legacy()
            || !self.has_implied_look()
            || self.nation != world_core::campaign::Campaign::SanDoria
    }
    /// "Hume male | Face 7B | M".
    pub fn label(&self) -> String {
        let body = self.appearance.label();
        let body = body.split(" / ").next().unwrap_or(body);
        format!("{body} | {}", self.look.label())
    }
    pub fn identity(&self) -> u64 {
        fingerprint(&self.encode())
    }
    pub(crate) fn encode(&self) -> Vec<u8> {
        let canonical = self.appearance.body().appearance(self.look);
        if canonical != self.appearance {
            let mut profile = self.clone();
            profile.appearance = canonical;
            return profile.encode();
        }
        if self.nation != world_core::campaign::Campaign::SanDoria {
            return self.encode_envelope(NATION_REVISION, self.nation as u8);
        }
        if !self.has_implied_look() {
            return self.encode_look();
        }
        if let Some(assembly) = world_core::appearance::assembly_for(self.appearance) {
            let mut bytes = vec![0; MAX_PROFILE_BYTES];
            bytes[..8].copy_from_slice(MAGIC);
            let version: u32 = match self.appearance {
                Appearance::HumeFemale => 4,
                Appearance::ElvaanMale | Appearance::ElvaanFemale => 5,
                Appearance::Default | Appearance::Alternate => unreachable!(),
                Appearance::TarutaruMale
                | Appearance::TarutaruFemale
                | Appearance::Mithra
                | Appearance::Galka => 6,
            };
            bytes[8..12].copy_from_slice(&version.to_le_bytes());
            bytes[12..16].copy_from_slice(&(MAX_PROFILE_BYTES as u32).to_le_bytes());
            let mut nested = self.clone();
            nested.appearance = Appearance::Default;
            nested.look = Appearance::Default.implied_look();
            bytes[16..64].copy_from_slice(&nested.encode());
            let pair = self.appearance.pair();
            bytes[64..66].copy_from_slice(&(pair.body as u16).to_le_bytes());
            bytes[66..68].copy_from_slice(&(pair.head as u16).to_le_bytes());
            bytes[72..80].copy_from_slice(&assembly.to_le_bytes());
            bytes[80..88].copy_from_slice(
                &world_core::appearance::profile_motion_identity(self.appearance).to_le_bytes(),
            );
            let check = fingerprint(&bytes[..88]);
            bytes[88..96].copy_from_slice(&check.to_le_bytes());
            return bytes;
        }
        let mut bytes = [0; SIZE];
        bytes[..8].copy_from_slice(MAGIC);
        let mut version: u32 = match self.appearance {
            Appearance::Default => 1,
            Appearance::Alternate => {
                bytes[37] = 1;
                2
            }
            _ => {
                unreachable!("new body uses envelope")
            }
        };
        if let Some(job) = self.starting_job {
            version = 3;
            bytes[38] = job as u8;
        }
        bytes[8..12].copy_from_slice(&version.to_le_bytes());
        bytes[12] = self.name.len() as u8;
        bytes[13..13 + self.name.len()].copy_from_slice(self.name.as_bytes());
        let check = fingerprint(&bytes[..40]);
        bytes[40..].copy_from_slice(&check.to_le_bytes());
        bytes.to_vec()
    }
    /// Revision 7: the revision 4-6 envelope with the look in bytes 68-70,
    /// one-based (face 1-8, hair 1/2 = A/B, size 1/2/3 = S/M/L; byte 71
    /// zero). The assembly field is
    /// zero for Hume male, whose body belongs to the world bundle. Only looks
    /// that differ from the appearance's implied look use it.
    fn encode_look(&self) -> Vec<u8> {
        self.encode_envelope(LOOK_REVISION, 0)
    }
    /// Revisions 7 and 8 share one envelope; revision 8 adds the nation in
    /// byte 71 (2 Bastok, 3 Windurst) and records the look even when implied.
    fn encode_envelope(&self, revision: u32, nation: u8) -> Vec<u8> {
        let appearance = self.appearance;
        let mut bytes = vec![0; MAX_PROFILE_BYTES];
        bytes[..8].copy_from_slice(MAGIC);
        bytes[8..12].copy_from_slice(&revision.to_le_bytes());
        bytes[12..16].copy_from_slice(&(MAX_PROFILE_BYTES as u32).to_le_bytes());
        let nested =
            Self::with_starting_job(self.name.clone(), Appearance::Default, self.starting_job)
                .map(|p| p.encode())
                .unwrap_or_else(|_| vec![0; SIZE]);
        bytes[16..64].copy_from_slice(&nested);
        let pair = appearance.pair();
        bytes[64..66].copy_from_slice(&(pair.body as u16).to_le_bytes());
        bytes[66..68].copy_from_slice(&(pair.head as u16).to_le_bytes());
        bytes[68] = self.look.face() + 1;
        bytes[69] = self.look.hair() as u8 + 1;
        bytes[70] = self.look.size() as u8 + 1;
        bytes[71] = nation;
        bytes[72..80].copy_from_slice(
            &world_core::appearance::assembly_for(appearance)
                .unwrap_or(0)
                .to_le_bytes(),
        );
        bytes[80..88].copy_from_slice(
            &world_core::appearance::profile_motion_identity(appearance).to_le_bytes(),
        );
        let check = fingerprint(&bytes[..88]);
        bytes[88..96].copy_from_slice(&check.to_le_bytes());
        bytes
    }
    fn decode_look(bytes: &[u8]) -> Result<Self, String> {
        use world_core::appearance::{AppearancePair, BodyKey, HeadKey};
        let nation = if bytes[8..12] == NATION_REVISION.to_le_bytes() {
            match world_core::campaign::Campaign::decode(bytes[71]) {
                Ok(world_core::campaign::Campaign::SanDoria) | Err(_) => {
                    return Err("Character nation is incompatible".into())
                }
                Ok(nation) => nation,
            }
        } else {
            world_core::campaign::Campaign::SanDoria
        };
        if (nation == world_core::campaign::Campaign::SanDoria && bytes[71] != 0)
            || fingerprint(&bytes[..88]) != u64::from_le_bytes(bytes[88..96].try_into().unwrap())
        {
            return Err("New character profile envelope is damaged or incompatible".into());
        }
        let pair = AppearancePair {
            body: BodyKey::decode(u16::from_le_bytes(bytes[64..66].try_into().unwrap()))?,
            head: HeadKey::decode(u16::from_le_bytes(bytes[66..68].try_into().unwrap()))?,
        };
        let appearance = pair.appearance()?;
        // Stored one-based, so an older envelope's zero bytes never decode.
        let [face, hair, size] =
            [bytes[68], bytes[69], bytes[70]].map(|b| b.checked_sub(1).unwrap_or(u8::MAX));
        let look = world_core::appearance::Look::decode(face, hair, size)?;
        if u64::from_le_bytes(bytes[72..80].try_into().unwrap())
            != world_core::appearance::assembly_for(appearance).unwrap_or(0)
            || bytes[80..88]
                != world_core::appearance::profile_motion_identity(appearance).to_le_bytes()
        {
            return Err("New character appearance definition is incompatible".into());
        }
        let nested = Self::decode(&bytes[16..64])?;
        if nested.appearance != Appearance::Default || !nested.has_implied_look() {
            return Err("Noncanonical profile projection".into());
        }
        let profile = Self::with_look(nested.name, appearance, look, nested.starting_job)?
            .with_nation(nation);
        // Canonical: the stored pair is the look's own appearance, a look an
        // older revision can record never uses revision 7, and San d'Oria never
        // uses revision 8.
        if profile.appearance != appearance || profile.encode() != bytes {
            return Err("Noncanonical new character profile".into());
        }
        Ok(profile)
    }
    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() == MAX_PROFILE_BYTES
            && &bytes[..8] == MAGIC
            && (bytes[8..12] == LOOK_REVISION.to_le_bytes()
                || bytes[8..12] == NATION_REVISION.to_le_bytes())
            && bytes[12..16] == (MAX_PROFILE_BYTES as u32).to_le_bytes()
        {
            return Self::decode_look(bytes);
        }
        if bytes.len() == MAX_PROFILE_BYTES {
            use world_core::appearance::{AppearancePair, BodyKey, HeadKey};
            if &bytes[..8] != MAGIC
                || !matches!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 4..=6)
                || bytes[12..16] != (MAX_PROFILE_BYTES as u32).to_le_bytes()
                || bytes[68..72] != [0; 4]
                || fingerprint(&bytes[..88])
                    != u64::from_le_bytes(bytes[88..96].try_into().unwrap())
            {
                return Err("New character profile envelope is damaged or incompatible".into());
            }
            let pair = AppearancePair {
                body: BodyKey::decode(u16::from_le_bytes(bytes[64..66].try_into().unwrap()))?,
                head: HeadKey::decode(u16::from_le_bytes(bytes[66..68].try_into().unwrap()))?,
            };
            let appearance = pair.appearance()?;
            let version = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
            if !matches!(
                (version, appearance),
                (4, Appearance::HumeFemale)
                    | (5, Appearance::ElvaanMale | Appearance::ElvaanFemale)
                    | (
                        6,
                        Appearance::TarutaruMale
                            | Appearance::TarutaruFemale
                            | Appearance::Mithra
                            | Appearance::Galka
                    )
            ) || Some(u64::from_le_bytes(bytes[72..80].try_into().unwrap()))
                != world_core::appearance::assembly_for(appearance)
                || bytes[80..88]
                    != world_core::appearance::profile_motion_identity(appearance).to_le_bytes()
            {
                return Err("New character appearance definition is incompatible".into());
            }
            let mut profile = Self::decode(&bytes[16..64])?;
            if profile.appearance != Appearance::Default {
                return Err("Noncanonical profile projection".into());
            }
            profile.appearance = appearance;
            profile.look = appearance.implied_look();
            if profile.encode() != bytes {
                return Err("Noncanonical new character profile".into());
            }
            return Ok(profile);
        }
        if bytes.len() != SIZE
            || &bytes[..8] != MAGIC
            || !matches!(u32::from_le_bytes(bytes[8..12].try_into().unwrap()), 1..=3)
        {
            return Err("Character profile is incomplete or incompatible.".into());
        }
        let n = bytes[12] as usize;
        let appearance = match (
            u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
            bytes[37],
        ) {
            (1, 0) => Appearance::Default,
            (2 | 3, 1) => Appearance::Alternate,
            (3, 0) => Appearance::Default,
            _ => return Err("Character appearance is incompatible.".into()),
        };
        let starting_job = match (
            u32::from_le_bytes(bytes[8..12].try_into().unwrap()),
            bytes[38],
        ) {
            (1 | 2, 0) => None,
            // re795: Geomancer and Rune Fencer are unlocked in play, never a
            // starting job.
            (3, key) => Some(
                world_core::jobs::Job::decode(key)
                    .ok()
                    .filter(|job| job.expansion().is_none())
                    .ok_or("Character starting job is incompatible.")?,
            ),
            _ => return Err("Character starting job is incompatible.".into()),
        };
        if n == 0
            || n > 24
            || bytes[13 + n..37]
                .iter()
                .chain(&bytes[39..40])
                .any(|b| *b != 0)
            || fingerprint(&bytes[..40]) != u64::from_le_bytes(bytes[40..].try_into().unwrap())
        {
            return Err("Character profile is damaged.".into());
        }
        Self::with_starting_job(
            String::from_utf8(bytes[13..13 + n].to_vec())
                .map_err(|_| "Character name is invalid.")?,
            appearance,
            starting_job,
        )
    }
}

/// Capability to inspect entry status; only the owning character session activates it.
#[derive(Clone)]
pub struct Gate(Arc<AtomicBool>);
impl Gate {
    pub(crate) fn same_session(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
    pub(crate) fn entered(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[derive(Clone)]
pub struct EntryView {
    pub playing: bool,
    pub profile: Option<Profile>,
    pub profiles: Vec<Profile>,
    pub error: Option<String>,
}
pub struct CharacterEntry {
    view: EntryView,
    path: PathBuf,
    gate: Gate,
    roster: Option<crate::roster::Loaded>,
    blocked: Option<String>,
    legacy_original: Option<Vec<u8>>,
    presentation: Option<PresentationCapabilities>,
    race_readiness: Option<Readiness>,
    admission: Option<ProfileAdmission>,
}
/// The saved profile named `name` in `root` (the roster, else the legacy
/// `character.profile`), so offline upgrade tools open a journal with the
/// character's own race. A name with no saved profile, or an unreadable
/// roster, keeps the bare-name profile (Hume), which the journal's own race
/// check still guards.
pub fn saved_profile(root: &Path, name: &str) -> Result<Profile, String> {
    let bare = Profile::new(name.to_owned())?;
    let entry = CharacterEntry::load(root);
    Ok(entry
        .view()
        .profiles
        .iter()
        .find(|p| p.name == name)
        .cloned()
        .unwrap_or(bare))
}
impl CharacterEntry {
    pub fn load(root: &Path) -> Self {
        let path = root.join("character.profile");
        let mut legacy_original = None;
        let loaded = (|| -> Result<Option<Profile>, String> {
            let file = match File::open(&path) {
                Ok(f) => f,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(format!("Cannot read character profile: {e}")),
            };
            let mut bytes = Vec::with_capacity(MAX_PROFILE_BYTES + 1);
            file.take(MAX_PROFILE_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            legacy_original = Some(bytes.clone());
            Profile::decode(&bytes).map(Some)
        })();
        let future_blocked = loaded.as_ref().err().and_then(|error| {
            legacy_original.as_ref().and_then(|bytes| {
                (bytes.len() > SIZE
                    || (bytes.len() >= 12
                        && u32::from_le_bytes(bytes[8..12].try_into().unwrap()) >= 4))
                    .then(|| error.clone())
            })
        });
        let (mut profile, mut error) = match loaded {
            Ok(p) => (p, None),
            Err(e) => (None, Some(format!("{e} Enter a name to replace it."))),
        };
        let mut profiles = profile.clone().into_iter().collect();
        let mut roster = None;
        let mut blocked = None;
        match root.join("characters.roster").try_exists() {
            Ok(false) => {}
            Ok(true) => match crate::roster::Store::new(root).load() {
                Ok(loaded) => {
                    profile = loaded.roster().selected().cloned();
                    profiles = loaded.roster().profiles().to_vec();
                    error = None;
                    roster = Some(loaded);
                }
                Err(e) => {
                    profile = None;
                    profiles = Vec::new();
                    blocked = Some(e.clone());
                    error = Some(e);
                }
            },
            Err(e) => {
                profile = None;
                profiles = Vec::new();
                blocked = Some(e.to_string());
                error = blocked.clone();
            }
        }
        if roster.is_none() && future_blocked.is_some() {
            blocked = future_blocked;
            error = blocked.clone();
        }
        Self {
            view: EntryView {
                playing: false,
                profile,
                profiles,
                error,
            },
            path,
            gate: Gate(Arc::new(AtomicBool::new(false))),
            roster,
            blocked,
            legacy_original,
            presentation: None,
            race_readiness: None,
            admission: None,
        }
    }
    pub fn presentation_capabilities(&self) -> Option<&PresentationCapabilities> {
        self.presentation.as_ref()
    }
    pub fn set_presentation_capabilities(&mut self, caps: Option<PresentationCapabilities>) {
        self.presentation = caps;
        self.admission = None;
    }
    pub(crate) fn race_readiness(&self) -> Option<&Readiness> {
        self.race_readiness.as_ref()
    }
    pub(crate) fn set_race_readiness(&mut self, readiness: Option<Readiness>) {
        self.race_readiness = readiness;
        self.admission = None;
    }
    pub(crate) fn set_admission(&mut self, admission: ProfileAdmission) {
        self.admission = Some(admission);
    }
    pub(crate) fn admit_profile(&self, profile: &Profile) -> Result<(), String> {
        if profile.appearance.stat_race() != Race::Hume {
            let caps = self
                .presentation
                .as_ref()
                .ok_or("This appearance requires validated presentation capabilities")?;
            self.race_readiness
                .ok_or("This appearance requires validated race policy readiness")?
                .require(caps.scene(), profile.appearance.stat_race())?;
            if !self
                .admission
                .as_ref()
                .is_some_and(|a| a.profile == profile.identity() && a.scene == caps.scene())
            {
                return Err("This appearance requires a staged host admission".into());
            }
        }
        match &self.presentation {
            Some(caps) => caps
                .require(profile.identity(), profile.appearance)
                .map(|_| ()),
            None if profile.appearance.is_legacy() && profile.has_implied_look() => Ok(()),
            None => Err("This appearance requires validated presentation capabilities".into()),
        }
    }
    pub(crate) fn admit_selected(&self) -> Result<(), String> {
        self.admit_profile(
            self.view
                .profile
                .as_ref()
                .ok_or("Select a saved character first")?,
        )
    }
    pub fn view(&self) -> &EntryView {
        &self.view
    }
    pub fn gate(&self) -> Gate {
        self.gate.clone()
    }
    pub fn name(&self) -> Option<&str> {
        self.view.profile.as_ref().map(|p| p.name.as_str())
    }
    pub fn clear_error(&mut self) {
        self.view.error = None;
    }
    pub(crate) fn report_error(&mut self, error: String) {
        self.view.error = Some(error);
    }
    pub(crate) fn reject_entry(&mut self, error: String) {
        self.view.playing = false;
        self.gate.0.store(false, Ordering::Release);
        self.view.error = Some(error);
    }
    /// Only the original legacy identity may import an unbound old zone save.
    pub(crate) fn allows_legacy(&self) -> bool {
        let decoded = (|| {
            let file = File::open(&self.path).ok()?;
            let mut bytes = Vec::new();
            file.take(MAX_PROFILE_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .ok()?;
            Profile::decode(&bytes).ok()
        })();
        decoded.as_ref().is_some_and(|profile| {
            profile.starting_job.is_none()
                && profile.appearance.is_legacy()
                && profile.has_implied_look()
        }) && decoded == self.view.profile
    }
    fn roster_change(&mut self, profile: Option<Profile>, index: usize) -> Result<(), String> {
        let result = (|| {
            if self.view.playing {
                return Err("Cannot change characters after entry.".into());
            }
            if let Some(error) = &self.blocked {
                return Err(error.clone());
            }
            let root = self
                .path
                .parent()
                .ok_or("Character profile has no parent")?;
            let store = crate::roster::Store::new(root);
            let initial;
            let prior = match &self.roster {
                Some(loaded) => loaded,
                None => {
                    initial = store.load()?;
                    &initial
                }
            };
            if prior.roster().profiles() != self.view.profiles {
                return Err("Character identity changed; restart character entry.".into());
            }
            let candidate = match profile {
                Some(profile) => prior.roster().create_profile(profile)?,
                None => prior.roster().select(index)?,
            };
            let committed = store.commit(prior, &candidate)?;
            self.view.profile = committed.roster().selected().cloned();
            self.view.profiles = committed.roster().profiles().to_vec();
            self.roster = Some(committed);
            Ok(())
        })();
        self.view.error = result.as_ref().err().cloned();
        result
    }
    pub fn create(&mut self, name: String) -> Result<(), String> {
        self.create_with_appearance(name, Appearance::Default)
    }
    pub fn create_with_appearance(
        &mut self,
        name: String,
        appearance: Appearance,
    ) -> Result<(), String> {
        self.create_with_starting_job(name, appearance, None)
    }
    pub fn create_with_starting_job(
        &mut self,
        name: String,
        appearance: Appearance,
        starting_job: Option<world_core::jobs::Job>,
    ) -> Result<(), String> {
        self.create_with_look(name, appearance, appearance.implied_look(), starting_job)
    }
    pub fn create_with_look(
        &mut self,
        name: String,
        appearance: Appearance,
        look: Look,
        starting_job: Option<world_core::jobs::Job>,
    ) -> Result<(), String> {
        self.create_with_nation(
            name,
            appearance,
            look,
            starting_job,
            world_core::campaign::Campaign::SanDoria,
        )
    }
    /// Add a roster character that remembers its creation nation.
    pub fn create_with_nation(
        &mut self,
        name: String,
        appearance: Appearance,
        look: Look,
        starting_job: Option<world_core::jobs::Job>,
        nation: world_core::campaign::Campaign,
    ) -> Result<(), String> {
        match Profile::with_look(name, appearance, look, starting_job)
            .map(|p| p.with_nation(nation))
        {
            Ok(profile) => {
                self.admit_profile(&profile)?;
                self.roster_change(Some(profile), 0)
            }
            Err(error) => {
                self.view.error = Some(error.clone());
                Err(error)
            }
        }
    }
    /// Remove one character through the roster's delete-with-backup operation
    /// (see [`crate::roster::Store::delete`]). Returns the backup directory.
    /// Only an unentered session may delete; the per-character save format is
    /// unchanged.
    pub fn delete(&mut self, index: usize) -> Result<PathBuf, String> {
        let result = (|| {
            if self.view.playing {
                return Err("Cannot delete characters after entry.".to_string());
            }
            if let Some(error) = &self.blocked {
                return Err(error.clone());
            }
            let root = self
                .path
                .parent()
                .ok_or("Character profile has no parent")?
                .to_path_buf();
            let store = crate::roster::Store::new(&root);
            let initial;
            let prior = match &self.roster {
                Some(loaded) => loaded,
                None => {
                    initial = store.load()?;
                    &initial
                }
            };
            if prior.roster().profiles() != self.view.profiles {
                return Err("Character identity changed; restart character entry.".into());
            }
            let deleted = store.delete(prior, index, std::time::SystemTime::now())?;
            let empty = deleted.loaded.roster().profiles().is_empty();
            self.view.profile = deleted.loaded.roster().selected().cloned();
            self.view.profiles = deleted.loaded.roster().profiles().to_vec();
            self.roster = (!empty).then_some(deleted.loaded);
            self.admission = None;
            if empty {
                // The legacy file (if any) moved into the backup with the roster.
                self.legacy_original = match File::open(&self.path) {
                    Ok(file) => {
                        let mut bytes = Vec::new();
                        file.take(MAX_PROFILE_BYTES as u64 + 1)
                            .read_to_end(&mut bytes)
                            .map_err(|e| e.to_string())?;
                        Some(bytes)
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                    Err(e) => return Err(e.to_string()),
                };
            }
            Ok(deleted.backup)
        })();
        self.view.error = result.as_ref().err().cloned();
        result
    }
    pub fn select(&mut self, index: usize) -> Result<(), String> {
        self.admit_profile(
            self.view
                .profiles
                .get(index)
                .ok_or("Character selection is out of range")?,
        )?;
        self.roster_change(None, index)
    }
    /// Persist a valid new character before granting entry. Selecting a saved
    /// character does not rewrite it. Failures preserve profile and closed gate.
    pub fn enter(&mut self, draft: String) -> Result<(), String> {
        self.enter_with_appearance(draft, Appearance::Default)
    }
    pub fn enter_with_appearance(
        &mut self,
        draft: String,
        appearance: Appearance,
    ) -> Result<(), String> {
        self.enter_with_starting_job(draft, appearance, None)
    }
    pub fn enter_with_starting_job(
        &mut self,
        draft: String,
        appearance: Appearance,
        starting_job: Option<world_core::jobs::Job>,
    ) -> Result<(), String> {
        self.enter_with_look(draft, appearance, appearance.implied_look(), starting_job)
    }
    pub fn enter_with_look(
        &mut self,
        draft: String,
        appearance: Appearance,
        look: Look,
        starting_job: Option<world_core::jobs::Job>,
    ) -> Result<(), String> {
        self.enter_with_nation(
            draft,
            appearance,
            look,
            starting_job,
            world_core::campaign::Campaign::SanDoria,
        )
    }
    /// First entry; a new first character records its creation nation.
    pub fn enter_with_nation(
        &mut self,
        draft: String,
        appearance: Appearance,
        look: Look,
        starting_job: Option<world_core::jobs::Job>,
        nation: world_core::campaign::Campaign,
    ) -> Result<(), String> {
        if self.view.playing {
            return Err("Character session is already entered.".into());
        }
        let result: Result<(), String> = (|| {
            if let Some(error) = &self.blocked {
                return Err(error.clone());
            }
            if let Some(profile) = &self.view.profile {
                self.admit_profile(profile)?;
            }
            if self.view.profile.is_none() {
                let profile =
                    Profile::with_look(draft, appearance, look, starting_job)?.with_nation(nation);
                self.admit_profile(&profile)?;
                let root = self
                    .path
                    .parent()
                    .ok_or("Character profile has no parent")?;
                std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
                let _lock = crate::journal::lock(&root.join("characters.roster.lock"))?;
                if root
                    .join("characters.roster")
                    .try_exists()
                    .map_err(|e| e.to_string())?
                {
                    return Err("Character roster changed; restart character entry.".into());
                }
                let current = match File::open(&self.path) {
                    Ok(file) => {
                        let mut bytes = Vec::new();
                        file.take(MAX_PROFILE_BYTES as u64 + 1)
                            .read_to_end(&mut bytes)
                            .map_err(|e| e.to_string())?;
                        Some(bytes)
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                    Err(e) => return Err(e.to_string()),
                };
                if current != self.legacy_original {
                    return Err("Character identity changed; restart character entry.".into());
                }
                let store = SaveStore {
                    zone: 0,
                    path: self.path.clone(),
                };
                store.replace_with(|file| std::io::Write::write_all(file, &profile.encode()))?;
                self.legacy_original = Some(profile.encode().to_vec());
                self.view.profiles = vec![profile.clone()];
                self.view.profile = Some(profile);
            }
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.view.error = None;
                self.view.playing = true;
                self.gate.0.store(true, Ordering::Release);
                Ok(())
            }
            Err(error) => {
                self.view.error = Some(error.clone());
                Err(error)
            }
        }
    }
}
impl Drop for CharacterEntry {
    fn drop(&mut self) {
        self.gate.0.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn starting_jobs_round_trip_and_reject_invalid_profile_fields() {
        for job in world_core::jobs::Job::ALL {
            for appearance in [Appearance::Default, Appearance::Alternate] {
                let profile =
                    Profile::with_starting_job("Explorer".into(), appearance, Some(job)).unwrap();
                let bytes = profile.encode();
                assert_eq!(bytes.len(), 48);
                assert_eq!(bytes[8..12], 3u32.to_le_bytes());
                assert_eq!(Profile::decode(&bytes).unwrap(), profile);
                for (at, value) in [
                    (8, 4),
                    (37, 2),
                    (38, 0),
                    (38, 21),
                    (38, 22),
                    (38, 23),
                    (39, 1),
                ] {
                    let mut bad = bytes.clone();
                    bad[at] = value;
                    let sum = fingerprint(&bad[..40]);
                    bad[40..].copy_from_slice(&sum.to_le_bytes());
                    assert!(Profile::decode(&bad).is_err());
                }
            }
        }
    }

    #[test]
    fn appearance_codec_retains_legacy_bytes_and_rejects_forged_values() {
        let name = "ABCDEFGHIJKLMNOPQRSTUVWX".to_string();
        let default = Profile::new(name.clone()).unwrap();
        let legacy = default.encode();
        let mut expected = [0u8; SIZE];
        expected[..8].copy_from_slice(MAGIC);
        expected[8..12].copy_from_slice(&1u32.to_le_bytes());
        expected[12] = 24;
        expected[13..37].copy_from_slice(name.as_bytes());
        let sum = fingerprint(&expected[..40]);
        expected[40..].copy_from_slice(&sum.to_le_bytes());
        assert_eq!(legacy, expected, "default profile changed legacy encoding");
        assert_eq!(&legacy[8..12], &1u32.to_le_bytes());
        assert_eq!(&legacy[37..40], &[0; 3]);
        assert_eq!(Profile::decode(&legacy).unwrap(), default);
        let alternate = Profile::with_appearance(name, Appearance::Alternate).unwrap();
        let bytes = alternate.encode();
        assert_eq!(Profile::decode(&bytes).unwrap(), alternate);
        assert_eq!(&bytes[8..12], &2u32.to_le_bytes());
        assert_eq!(&bytes[13..37], &legacy[13..37]);
        for (at, value) in [(8, 3), (37, 0), (37, 2), (38, 1), (39, 1), (12, 25)] {
            let mut forged = bytes.clone();
            forged[at] = value;
            let sum = fingerprint(&forged[..40]);
            forged[40..].copy_from_slice(&sum.to_le_bytes());
            assert!(
                Profile::decode(&forged).is_err(),
                "accepted forged field {at}={value}"
            );
        }
        let mut forged = legacy;
        forged[37] = 1;
        let sum = fingerprint(&forged[..40]);
        forged[40..].copy_from_slice(&sum.to_le_bytes());
        assert!(Profile::decode(&forged).is_err());
    }

    #[test]
    fn delete_backs_up_unentered_characters_and_returns_to_creation_when_empty() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-entry-delete-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut entry = CharacterEntry::load(&root);
        entry.enter("Explorer".into()).unwrap();
        drop(entry);
        let mut entry = CharacterEntry::load(&root);
        entry.create("Adventurer".into()).unwrap();
        assert!(entry.delete(5).is_err());
        let backup = entry.delete(0).unwrap();
        assert!(backup.starts_with(root.join(crate::roster::DELETED_DIR)));
        assert!(backup.join("character.profile").is_file());
        assert_eq!(entry.name(), Some("Adventurer"));
        assert_eq!(entry.view().profiles.len(), 1);
        drop(entry);
        let mut entry = CharacterEntry::load(&root);
        assert_eq!(entry.name(), Some("Adventurer"));
        entry.enter(String::new()).unwrap();
        assert!(entry.delete(0).is_err(), "entered sessions cannot delete");
        drop(entry);
        let mut entry = CharacterEntry::load(&root);
        entry.delete(0).unwrap();
        assert!(entry.name().is_none() && entry.view().profiles.is_empty());
        assert!(!root.join("characters.roster").exists());
        entry.enter("Newcomer".into()).unwrap();
        drop(entry);
        assert_eq!(CharacterEntry::load(&root).name(), Some("Newcomer"));
        assert_eq!(
            std::fs::read_dir(root.join(crate::roster::DELETED_DIR))
                .unwrap()
                .count(),
            2
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn saved_appearance_survives_entry_and_roster_selection() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-appearance-entry-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut entry = CharacterEntry::load(&root);
        entry
            .enter_with_appearance("Explorer".into(), Appearance::Alternate)
            .unwrap();
        let original = std::fs::read(root.join("character.profile")).unwrap();
        drop(entry);
        let mut entry = CharacterEntry::load(&root);
        assert_eq!(
            entry.view.profile.as_ref().unwrap().appearance,
            Appearance::Alternate
        );
        entry.create("Adventurer".into()).unwrap();
        assert_eq!(
            entry.view.profile.as_ref().unwrap().appearance,
            Appearance::Default
        );
        entry.select(0).unwrap();
        entry
            .enter_with_appearance(String::new(), Appearance::Default)
            .unwrap();
        assert_eq!(
            entry.view.profile.as_ref().unwrap().appearance,
            Appearance::Alternate
        );
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            original
        );
        assert!(entry
            .create_with_appearance("Forbidden".into(), Appearance::Alternate)
            .is_err());
        drop(entry);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[cfg(unix)]
    #[test]
    fn stale_initial_entry_cannot_overwrite_another_profile_or_escape_a_new_roster() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-entry-race-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&root).unwrap();
        let mut first = CharacterEntry::load(&root);
        let mut stale = CharacterEntry::load(&root);
        first.enter("Explorer".into()).unwrap();
        let bytes = std::fs::read(root.join("character.profile")).unwrap();
        assert!(stale.enter("Outdated".into()).is_err());
        assert!(!stale.view.playing);
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            bytes
        );
        drop(first);
        drop(stale);
        std::fs::remove_file(root.join("character.profile")).unwrap();
        let mut stale = CharacterEntry::load(&root);
        let mut creator = CharacterEntry::load(&root);
        creator.create("Adventurer".into()).unwrap();
        let roster = std::fs::read(root.join("characters.roster")).unwrap();
        assert!(stale.enter("Outdated".into()).is_err());
        assert!(!stale.view.playing);
        assert!(!root.join("character.profile").exists());
        assert_eq!(
            std::fs::read(root.join("characters.roster")).unwrap(),
            roster
        );
        assert_eq!(CharacterEntry::load(&root).name(), Some("Adventurer"));
        drop(creator);
        drop(stale);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn bounded_profile_codec_and_padding_reject_damage() {
        let profile = Profile::new("Explorer".into()).unwrap();
        let bytes = profile.encode();
        assert_eq!(Profile::decode(&bytes).unwrap(), profile);
        for end in 0..SIZE {
            assert!(Profile::decode(&bytes[..end]).is_err());
        }
        let mut bad = bytes.clone();
        bad[15] ^= 1;
        assert!(Profile::decode(&bad).is_err());
        bad = bytes.clone();
        bad[39] = 1;
        let sum = fingerprint(&bad[..40]);
        bad[40..].copy_from_slice(&sum.to_le_bytes());
        assert!(Profile::decode(&bad).is_err());
        for name in ["", "bad7", "名字", "abcdefghijklmnopqrstuvwxyz"] {
            assert!(Profile::new(name.into()).is_err());
        }
    }
}

#[cfg(test)]
mod body_identity_tests {
    use super::*;
    fn root() -> PathBuf {
        std::env::temp_dir().join(format!(
            "ffxi-body-identity-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            crate::test_dir_serial()
        ))
    }
    fn caps() -> PresentationCapabilities {
        use world_core::appearance::*;
        PresentationCapabilities::new(
            42,
            vec![AvatarDescriptor::verified(
                Appearance::HumeFemale,
                HUME_FEMALE_ASSEMBLY,
                calibration_identity(Appearance::HumeFemale),
                REQUIRED_FEATURES,
            )
            .unwrap()],
        )
        .unwrap()
    }
    #[test]
    fn body_profile96_canonical_envelope_and_strict_unknowns() {
        for job in [None, Some(world_core::jobs::Job::WhiteMage)] {
            let profile =
                Profile::with_starting_job("Explorer".into(), Appearance::HumeFemale, job).unwrap();
            let bytes = profile.encode();
            assert_eq!(bytes.len(), 96);
            assert_eq!(Profile::decode(&bytes).unwrap(), profile);
            let legacy = Profile::with_starting_job(profile.name.clone(), Appearance::Default, job)
                .unwrap()
                .encode();
            assert_eq!(&bytes[16..64], legacy);
            assert_eq!(bytes[55], 0);
            assert_eq!(profile.identity(), fingerprint(&bytes));
            for at in [0, 8, 12, 16, 24, 53, 54, 55, 64, 66, 68, 72, 80, 88, 95] {
                let mut bad = bytes.clone();
                bad[at] ^= 0xff;
                if at < 88 {
                    let sum = fingerprint(&bad[..88]);
                    bad[88..].copy_from_slice(&sum.to_le_bytes());
                }
                assert!(Profile::decode(&bad).is_err(), "field{at}");
            }
            for n in 0..96 {
                assert!(Profile::decode(&bytes[..n]).is_err());
            }
            let mut extra = bytes;
            extra.push(0);
            assert!(Profile::decode(&extra).is_err());
        }
    }
    #[test]
    fn body_entry_requires_proof_and_saved_pair_wins_without_legacy_import() {
        let root = root();
        let mut entry = CharacterEntry::load(&root);
        assert!(entry
            .enter_with_appearance("Explorer".into(), Appearance::HumeFemale)
            .is_err());
        assert!(!root.exists());
        assert!(entry
            .create_with_appearance("Explorer".into(), Appearance::HumeFemale)
            .is_err());
        assert!(!root.exists());
        entry.set_presentation_capabilities(Some(caps()));
        entry
            .enter_with_appearance("Explorer".into(), Appearance::HumeFemale)
            .unwrap();
        assert!(!entry.allows_legacy());
        let original = std::fs::read(root.join("character.profile")).unwrap();
        drop(entry);
        let mut entry = CharacterEntry::load(&root);
        assert!(entry.enter("IgnoredDraft".into()).is_err());
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            original
        );
        entry.set_presentation_capabilities(Some(caps()));
        entry.enter("IgnoredDraft".into()).unwrap();
        assert_eq!(
            entry.view().profile.as_ref().unwrap().appearance,
            Appearance::HumeFemale
        );
        assert!(!entry.allows_legacy());
        assert_eq!(
            std::fs::read(root.join("character.profile")).unwrap(),
            original
        );
        drop(entry);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn body_future_or_unknown_profile_blocks_replacement() {
        let root = root();
        std::fs::create_dir(&root).unwrap();
        let profile = Profile::with_appearance("Explorer".into(), Appearance::HumeFemale).unwrap();
        for at in [8, 64, 72, 80] {
            let mut bad = profile.encode();
            bad[at] ^= 0xff;
            let sum = fingerprint(&bad[..88]);
            bad[88..].copy_from_slice(&sum.to_le_bytes());
            std::fs::write(root.join("character.profile"), &bad).unwrap();
            let mut entry = CharacterEntry::load(&root);
            assert!(entry.enter("Replacement".into()).is_err());
            assert_eq!(std::fs::read(root.join("character.profile")).unwrap(), bad);
            assert!(!entry.view().playing);
        }
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn v64_profiles_bind_original_identity_and_cannot_bypass_missing_presentation() {
        for appearance in [
            Appearance::TarutaruMale,
            Appearance::TarutaruFemale,
            Appearance::Mithra,
            Appearance::Galka,
        ] {
            for job in std::iter::once(None).chain(world_core::jobs::Job::ALL.map(Some)) {
                let profile =
                    Profile::with_starting_job("Original".into(), appearance, job).unwrap();
                let bytes = profile.encode();
                assert_eq!(bytes.len(), MAX_PROFILE_BYTES);
                assert_eq!(bytes[8..12], 6u32.to_le_bytes());
                assert_eq!(Profile::decode(&bytes).unwrap(), profile);
                let mut nested = profile.clone();
                nested.appearance = Appearance::Default;
                nested.look = Appearance::Default.implied_look();
                assert_eq!(&bytes[16..64], nested.encode());
                for at in [8, 64, 66, 68, 72, 80] {
                    let mut bad = bytes.clone();
                    bad[at] ^= 1;
                    let sum = fingerprint(&bad[..88]);
                    bad[88..].copy_from_slice(&sum.to_le_bytes());
                    assert!(Profile::decode(&bad).is_err(), "{appearance:?} field {at}");
                }
                for len in 0..bytes.len() {
                    assert!(Profile::decode(&bytes[..len]).is_err());
                }
                let mut extra = bytes.clone();
                extra.push(0);
                assert!(Profile::decode(&extra).is_err());
                let root = root();
                std::fs::create_dir(&root).unwrap();
                std::fs::write(root.join("character.profile"), &bytes).unwrap();
                let mut entry = CharacterEntry::load(&root);
                entry.set_presentation_capabilities(Some(caps()));
                assert!(entry.enter("Replacement".into()).is_err());
                assert!(!entry.view().playing);
                assert_eq!(
                    std::fs::read(root.join("character.profile")).unwrap(),
                    bytes
                );
                std::fs::remove_dir_all(root).unwrap();
            }
        }
    }
    #[test]
    fn elvaan_profile5_is_closed_and_preserves_hume_envelope_version() {
        for appearance in [Appearance::ElvaanMale, Appearance::ElvaanFemale] {
            let profile = Profile::with_starting_job(
                "Elvaan".into(),
                appearance,
                Some(world_core::jobs::Job::RedMage),
            )
            .unwrap();
            let bytes = profile.encode();
            assert_eq!(bytes.len(), 96);
            assert_eq!(bytes[8..12], 5u32.to_le_bytes());
            assert_eq!(Profile::decode(&bytes).unwrap(), profile);
            let mut nested = profile.clone();
            nested.appearance = Appearance::Default;
            nested.look = Appearance::Default.implied_look();
            assert_eq!(&bytes[16..64], nested.encode());
            for (at, value) in [(8, 4), (8, 6), (64, 2), (66, 2), (68, 1), (72, 0), (80, 0)] {
                let mut bad = bytes.clone();
                bad[at] = value;
                let sum = fingerprint(&bad[..88]);
                bad[88..96].copy_from_slice(&sum.to_le_bytes());
                assert!(Profile::decode(&bad).is_err(), "field{at}");
            }
            for len in 0..96 {
                assert!(Profile::decode(&bytes[..len]).is_err());
            }
            let mut extra = bytes.clone();
            extra.push(0);
            assert!(Profile::decode(&extra).is_err());
            // Apparent future or damaged new identity is never a legacy replacement.
            let root = root();
            std::fs::create_dir(&root).unwrap();
            let mut future = bytes;
            future[8..12].copy_from_slice(&6u32.to_le_bytes());
            std::fs::write(root.join("character.profile"), &future).unwrap();
            let mut entry = CharacterEntry::load(&root);
            assert!(entry.enter("Replacement".into()).is_err());
            assert_eq!(
                std::fs::read(root.join("character.profile")).unwrap(),
                future
            );
            std::fs::remove_dir_all(root).unwrap();
        }
        let profile = Profile::with_starting_job(
            "Hume".into(),
            Appearance::HumeFemale,
            Some(world_core::jobs::Job::RedMage),
        )
        .unwrap();
        assert_eq!(profile.encode()[8..12], 4u32.to_le_bytes());
        let mut bad = profile.encode();
        bad[8..12].copy_from_slice(&5u32.to_le_bytes());
        let sum = fingerprint(&bad[..88]);
        bad[88..96].copy_from_slice(&sum.to_le_bytes());
        assert!(Profile::decode(&bad).is_err());
    }
}

#[cfg(test)]
mod look_profile_tests {
    use super::*;
    use world_core::appearance::{Hair, Size};
    fn look(face: u8, hair: Hair, size: Size) -> Look {
        Look::new(face, hair, size).unwrap()
    }
    fn resum(bytes: &mut [u8]) {
        let sum = fingerprint(&bytes[..88]);
        bytes[88..].copy_from_slice(&sum.to_le_bytes());
    }
    #[test]
    fn every_older_revision_decodes_with_its_implied_look_and_keeps_its_bytes() {
        use world_core::jobs::Job;
        // (appearance, job, expected revision, expected length)
        let cases = [
            (Appearance::Default, None, 1u32, 48usize),
            (Appearance::Alternate, None, 2, 48),
            (Appearance::Default, Some(Job::Warrior), 3, 48),
            (Appearance::Alternate, Some(Job::WhiteMage), 3, 48),
            (Appearance::HumeFemale, None, 4, 96),
            (Appearance::HumeFemale, Some(Job::Thief), 4, 96),
            (Appearance::ElvaanMale, None, 5, 96),
            (Appearance::ElvaanFemale, Some(Job::RedMage), 5, 96),
            (Appearance::TarutaruMale, None, 6, 96),
            (Appearance::TarutaruFemale, Some(Job::BlackMage), 6, 96),
            (Appearance::Mithra, Some(Job::Thief), 6, 96),
            (Appearance::Galka, Some(Job::Warrior), 6, 96),
        ];
        for (appearance, job, revision, len) in cases {
            let profile = Profile::with_starting_job("Explorer".into(), appearance, job).unwrap();
            assert_eq!(profile.look, appearance.implied_look());
            assert_eq!(profile.look.size(), Size::Medium);
            assert!(profile.has_implied_look());
            let bytes = profile.encode();
            assert_eq!(bytes.len(), len, "{appearance:?}");
            assert_eq!(bytes[8..12], revision.to_le_bytes(), "{appearance:?}");
            let decoded = Profile::decode(&bytes).unwrap();
            assert_eq!(decoded, profile);
            assert_eq!(decoded.encode(), bytes);
            assert_eq!(decoded.uses_envelope(), len == 96);
            // The same choice made through the look constructor is identical.
            let explicit = Profile::with_look(
                "Explorer".into(),
                appearance,
                appearance.implied_look(),
                job,
            )
            .unwrap();
            assert_eq!(explicit, profile);
            assert_eq!(explicit.identity(), profile.identity());
        }
        // Frozen identity of the first legacy profile is unchanged.
        let legacy = Profile::new("Explorer".into()).unwrap();
        assert_eq!(legacy.encode().len(), 48);
        assert_eq!(&legacy.encode()[..12], b"FFXINAME\x01\0\0\0");
    }
    #[test]
    fn revision7_records_every_other_look_canonically() {
        use world_core::appearance::BodyKey;
        let mut identities = std::collections::BTreeSet::new();
        for body in BodyKey::ALL {
            for face in 0..8 {
                for hair in [Hair::A, Hair::B] {
                    for size in Size::ALL {
                        let chosen = look(face, hair, size);
                        let appearance = body.appearance(chosen);
                        let profile = Profile::with_look(
                            "Explorer".into(),
                            appearance,
                            chosen,
                            Some(world_core::jobs::Job::Monk),
                        )
                        .unwrap();
                        assert_eq!(profile.appearance, appearance);
                        assert_eq!(profile.appearance.body(), body);
                        let bytes = profile.encode();
                        let decoded = Profile::decode(&bytes).unwrap();
                        assert_eq!(decoded, profile);
                        assert_eq!(decoded.look, chosen);
                        identities.insert(profile.identity());
                        if profile.has_implied_look() {
                            assert_ne!(bytes[8..12], 7u32.to_le_bytes());
                            continue;
                        }
                        assert_eq!(bytes.len(), 96);
                        assert_eq!(bytes[8..12], 7u32.to_le_bytes());
                        assert_eq!(bytes[68..72], [face + 1, hair as u8 + 1, size as u8 + 1, 0]);
                        assert!(profile.uses_envelope());
                        // Any other appearance of the same body is the same profile.
                        let other = if body == BodyKey::HumeMale {
                            [Appearance::Default, Appearance::Alternate]
                        } else {
                            [appearance, appearance]
                        };
                        for a in other {
                            let same = Profile::with_look(
                                "Explorer".into(),
                                a,
                                chosen,
                                profile.starting_job,
                            )
                            .unwrap();
                            assert_eq!(same, profile);
                        }
                        for n in 0..96 {
                            assert!(Profile::decode(&bytes[..n]).is_err());
                        }
                        let mut extra = bytes.clone();
                        extra.push(0);
                        assert!(Profile::decode(&extra).is_err());
                        for at in [16, 24, 53, 55, 64, 66, 68, 69, 70, 71, 72, 80, 88, 95] {
                            let mut bad = bytes.clone();
                            bad[at] ^= 0xff;
                            if at < 88 {
                                resum(&mut bad);
                            }
                            assert!(Profile::decode(&bad).is_err(), "{body:?} byte {at}");
                        }
                    }
                }
            }
        }
        // 8 bodies × 16 heads × 3 sizes are distinct characters.
        assert_eq!(identities.len(), 8 * 16 * 3);
    }
    #[test]
    fn revision7_rejects_looks_an_older_revision_records_and_forged_pairs() {
        // An implied look forged into revision 7 is noncanonical.
        let hf =
            Profile::with_starting_job("Explorer".into(), Appearance::HumeFemale, None).unwrap();
        let mut bytes = Profile::with_look(
            "Explorer".into(),
            Appearance::HumeFemale,
            look(7, Hair::B, Size::Medium),
            None,
        )
        .unwrap()
        .encode();
        bytes[69] = 1;
        resum(&mut bytes);
        assert!(Profile::decode(&bytes).is_err());
        assert_eq!(hf.encode()[8..12], 4u32.to_le_bytes());
        // An older envelope relabelled as revision 7 never decodes.
        for old in [
            hf.encode(),
            Profile::with_starting_job("Explorer".into(), Appearance::Galka, None)
                .unwrap()
                .encode(),
        ] {
            let mut bad = old;
            bad[8..12].copy_from_slice(&7u32.to_le_bytes());
            resum(&mut bad);
            assert!(Profile::decode(&bad).is_err());
        }
        // Hume male Face 7 A is the Alternate head, never Default + look.
        let alternate = Profile::with_look(
            "Explorer".into(),
            Appearance::Default,
            look(6, Hair::A, Size::Large),
            None,
        )
        .unwrap();
        assert_eq!(alternate.appearance, Appearance::Alternate);
        let mut bytes = alternate.encode();
        assert_eq!(bytes[66..68], 2u16.to_le_bytes());
        assert_eq!(bytes[72..80], [0; 8]);
        Profile::decode(&bytes).unwrap();
        bytes[66..68].copy_from_slice(&1u16.to_le_bytes());
        resum(&mut bytes);
        assert!(Profile::decode(&bytes).is_err());
        // Out-of-range look bytes.
        let base = Profile::with_look(
            "Explorer".into(),
            Appearance::Galka,
            look(4, Hair::B, Size::Large),
            None,
        )
        .unwrap()
        .encode();
        for (at, value) in [
            (68, 0u8),
            (68, 9),
            (69, 0),
            (69, 3),
            (70, 0),
            (70, 4),
            (71, 1),
        ] {
            let mut bad = base.clone();
            bad[at] = value;
            resum(&mut bad);
            assert!(Profile::decode(&bad).is_err(), "byte {at}={value}");
        }
        // A nested projection must be the plain legacy profile.
        let mut bad = base.clone();
        let nested = Profile::with_starting_job("Explorer".into(), Appearance::Alternate, None)
            .unwrap()
            .encode();
        bad[16..64].copy_from_slice(&nested);
        resum(&mut bad);
        assert!(Profile::decode(&bad).is_err());
        // Unknown future revisions stay closed.
        let mut future = base;
        future[8..12].copy_from_slice(&8u32.to_le_bytes());
        resum(&mut future);
        assert!(Profile::decode(&future).is_err());
    }
    #[test]
    fn revision7_format_is_pinned() {
        let profile = Profile::with_look(
            "Explorer".into(),
            Appearance::Galka,
            look(4, Hair::B, Size::Large),
            Some(world_core::jobs::Job::Warrior),
        )
        .unwrap();
        assert_eq!(profile.label(), "Galka | Face 5B | L");
        assert_eq!(profile.identity(), PINNED);
    }
    const PINNED: u64 = 12913143935729100172;
    #[test]
    fn nation_profiles_use_revision8_and_older_revisions_read_as_san_doria() {
        use world_core::campaign::Campaign;
        let job = Some(world_core::jobs::Job::Warrior);
        let bases = [
            Profile::with_starting_job("Legacy".into(), Appearance::Default, job).unwrap(),
            Profile::with_starting_job("Galka".into(), Appearance::Galka, job).unwrap(),
            Profile::with_look(
                "Facer".into(),
                Appearance::Galka,
                look(4, Hair::B, Size::Large),
                job,
            )
            .unwrap(),
        ];
        for base in bases {
            // Every pre-nation profile keeps its exact bytes and identity and
            // decodes as San d'Oria: the migration is reading, not rewriting.
            assert_eq!(base.nation, Campaign::SanDoria);
            let old = base.encode();
            assert_ne!(old[8..12], NATION_REVISION.to_le_bytes());
            let decoded = Profile::decode(&old).unwrap();
            assert_eq!(decoded, base);
            assert_eq!(decoded.encode(), old);
            assert_eq!(
                base.clone().with_nation(Campaign::SanDoria).identity(),
                base.identity()
            );
            for nation in [Campaign::Bastok, Campaign::Windurst] {
                let profile = base.clone().with_nation(nation);
                assert!(profile.uses_envelope());
                let bytes = profile.encode();
                assert_eq!(bytes.len(), MAX_PROFILE_BYTES);
                assert_eq!(bytes[8..12], NATION_REVISION.to_le_bytes());
                assert_eq!(bytes[71], nation as u8);
                assert_ne!(profile.identity(), base.identity());
                let decoded = Profile::decode(&bytes).unwrap();
                assert_eq!(decoded, profile);
                assert_eq!(decoded.nation, nation);
                // San d'Oria never uses revision 8, revision 7 never carries a
                // nation, and unknown nation IDs stay closed.
                for (revision, byte) in [
                    (NATION_REVISION, Campaign::SanDoria as u8),
                    (NATION_REVISION, 0),
                    (NATION_REVISION, 4),
                    (LOOK_REVISION, nation as u8),
                ] {
                    let mut forged = bytes.clone();
                    forged[8..12].copy_from_slice(&revision.to_le_bytes());
                    forged[71] = byte;
                    let check = fingerprint(&forged[..88]);
                    forged[88..96].copy_from_slice(&check.to_le_bytes());
                    assert!(Profile::decode(&forged).is_err(), "{revision} {byte}");
                }
            }
        }
    }
    #[test]
    fn nation_profiles_survive_roster_creation_and_reload() {
        use world_core::campaign::Campaign;
        let root = std::env::temp_dir().join(format!(
            "ffxi-nation-roster-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let mut entry = CharacterEntry::load(&root);
        entry
            .create_with_nation(
                "Miner".into(),
                Appearance::Default,
                Appearance::Default.implied_look(),
                Some(world_core::jobs::Job::Warrior),
                Campaign::Bastok,
            )
            .unwrap();
        entry
            .create_with_nation(
                "Sander".into(),
                Appearance::Default,
                Appearance::Default.implied_look(),
                Some(world_core::jobs::Job::Warrior),
                Campaign::SanDoria,
            )
            .unwrap();
        drop(entry);
        let reloaded = CharacterEntry::load(&root);
        let nations = reloaded
            .view()
            .profiles
            .iter()
            .map(|p| (p.name.as_str(), p.nation))
            .collect::<Vec<_>>();
        assert_eq!(
            nations,
            [("Miner", Campaign::Bastok), ("Sander", Campaign::SanDoria)]
        );
        assert_eq!(reloaded.view().error, None);
        drop(reloaded);
        // A first character entered directly records its nation too.
        let first = root.join("first");
        std::fs::create_dir_all(&first).unwrap();
        let mut entry = CharacterEntry::load(&first);
        entry
            .enter_with_nation(
                "Tarutaru".into(),
                Appearance::Default,
                Appearance::Default.implied_look(),
                Some(world_core::jobs::Job::BlackMage),
                Campaign::Windurst,
            )
            .unwrap();
        drop(entry);
        let reloaded = CharacterEntry::load(&first);
        assert_eq!(
            reloaded.view().profile.as_ref().map(|p| p.nation),
            Some(Campaign::Windurst)
        );
        drop(reloaded);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn look_profiles_survive_roster_entry_and_hume_male_needs_no_legacy_import() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-look-roster-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let chosen = look(2, Hair::B, Size::Small);
        let mut entry = CharacterEntry::load(&root);
        // A separate head needs a validated presentation world.
        assert!(entry
            .create_with_look("Facer".into(), Appearance::Default, chosen, None)
            .is_err());
        use world_core::appearance::*;
        entry.set_presentation_capabilities(Some(
            PresentationCapabilities::new(
                42,
                vec![AvatarDescriptor::verified(
                    Appearance::Default,
                    1,
                    calibration_identity(Appearance::Default),
                    LEGACY_MIN_FEATURES,
                )
                .unwrap()],
            )
            .unwrap(),
        ));
        entry
            .create_with_look("Facer".into(), Appearance::Default, chosen, None)
            .unwrap();
        entry
            .create_with_starting_job("Plain".into(), Appearance::Default, None)
            .unwrap();
        let reloaded = CharacterEntry::load(&root);
        let profiles = &reloaded.view().profiles;
        assert_eq!(profiles.len(), 2);
        assert_eq!(profiles[0].look, chosen);
        assert_eq!(profiles[0].appearance, Appearance::Default);
        assert!(profiles[0].uses_envelope());
        assert!(profiles[1].has_implied_look());
        let roster = std::fs::read(root.join("characters.roster")).unwrap();
        assert_eq!(roster[8..12], 2u32.to_le_bytes(), "framed for the envelope");
        assert!(!reloaded.allows_legacy());
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod saved_profile_tests {
    use super::*;
    #[test]
    fn saved_profile_keeps_the_rostered_race_for_upgrade_tools() {
        let root = std::env::temp_dir().join(format!(
            "ffxi-saved-profile-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let store = crate::roster::Store::new(&root);
        let loaded = store.load().unwrap();
        let next = loaded
            .roster()
            .create_with_appearance("MithraBum".into(), Appearance::Mithra)
            .unwrap();
        store.commit(&loaded, &next).unwrap();
        let profile = saved_profile(&root, "MithraBum").unwrap();
        assert_eq!(
            profile.appearance.stat_race(),
            world_core::attributes::Race::Mithra
        );
        // An unknown name keeps the bare profile.
        let other = saved_profile(&root, "Nobody").unwrap();
        assert_eq!(other, Profile::new("Nobody".into()).unwrap());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
