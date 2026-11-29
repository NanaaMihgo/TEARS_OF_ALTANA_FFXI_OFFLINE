//! Versioned item-turn-in quests. Stable IDs persist independently of revisions.
//! Text and placement are authored; behavior sources are in provenance.md.
use crate::{
    area::{fingerprint, Definition as Area, Role},
    currency::Wallet,
    inventory::{Bag, Item},
};
use std::sync::OnceLock;
pub const MAX_ENTRIES: usize = 32;
pub const RECORD_SIZE: usize = 16 + MAX_ENTRIES * 24;
const SOURCE: &str = include_str!("../content/campaign/quests.txt");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reference {
    pub id: u32,
    pub revision: u32,
    pub fingerprint: u64,
}
#[derive(Clone, Debug)]
pub struct Definition {
    pub reference: Reference,
    pub key: String,
    pub area: u16,
    pub scene: u64,
    pub giver: u32,
    pub item: Item,
    pub quantity: u16,
    pub gil: u32,
    pub repeatable: bool,
    pub title: String,
    pub request: String,
    pub completion: String,
}
#[derive(Clone, Debug)]
pub struct Catalog {
    definitions: Vec<Definition>,
}
impl Catalog {
    pub fn parse(source: &str) -> Result<Self, String> {
        if source.len() > 64 * 1024 {
            return Err("Quest catalog exceeds64KiB".into());
        }
        let mut lines = source
            .lines()
            .filter(|line| !line.trim().is_empty() && !line.starts_with('#'));
        if lines.next() != Some("FFXI_QUESTS 1") {
            return Err("Unknown quest catalog".into());
        }
        let mut definitions = Vec::new();
        for line in lines {
            let f: Vec<_> = line.split('\t').collect();
            if f.len() != 14 || f[0] != "quest" || definitions.len() == 128 {
                return Err("Invalid quest row".into());
            }
            let number = |i: usize| -> Result<u32, String> {
                f[i].strip_prefix("0x")
                    .map_or_else(|| f[i].parse(), |s| u32::from_str_radix(s, 16))
                    .map_err(|_| "Invalid quest number".into())
            };
            let (id, revision, area, giver, item, quantity, gil) = (
                number(1)?,
                number(2)?,
                number(4)?,
                number(6)?,
                number(7)?,
                number(8)?,
                number(9)?,
            );
            let scene = u64::from_str_radix(f[5], 16).map_err(|_| "Invalid quest scene")?;
            let repeatable = match f[10] {
                "true" => true,
                "false" => false,
                _ => return Err("Invalid quest repeat flag".into()),
            };
            if id == 0
                || revision == 0
                || !(1..298).contains(&area)
                || giver <= 3
                || scene == 0
                || f[5].len() != 16
                || !(1..=99).contains(&quantity)
                || gil == 0
                || gil > crate::currency::MAX_GIL
                || f[3].is_empty()
                || f[3].len() > 64
                || !f[3]
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.')
                || f[11..].iter().any(|s| {
                    s.is_empty() || s.len() > 1024 || !s.bytes().all(|b| (32..=126).contains(&b))
                })
            {
                return Err("Quest definition exceeds supported bounds".into());
            }
            definitions.push(Definition {
                reference: Reference {
                    id,
                    revision,
                    fingerprint: fingerprint(line.as_bytes()),
                },
                key: f[3].into(),
                area: area as u16,
                scene,
                giver,
                item: Item::decode(item)?,
                quantity: quantity as u16,
                gil,
                repeatable,
                title: f[11].into(),
                request: f[12].into(),
                completion: f[13].into(),
            });
        }
        definitions.sort_by_key(|d| (d.reference.id, d.reference.revision));
        if definitions.is_empty()
            || definitions.windows(2).any(|d| {
                d[0].reference == d[1].reference
                    || d[0].reference.id == d[1].reference.id
                        && (d[0].reference.revision == d[1].reference.revision
                            || d[0].key != d[1].key)
            })
        {
            return Err("Duplicate or reidentified quest".into());
        }
        Ok(Self { definitions })
    }
    pub fn current(&self, id: u32) -> Result<&Definition, String> {
        self.definitions
            .iter()
            .rev()
            .find(|d| d.reference.id == id)
            .ok_or_else(|| "Unknown quest ID".into())
    }
    pub fn resolve(&self, reference: Reference) -> Result<&Definition, String> {
        self.definitions
            .iter()
            .find(|d| d.reference == reference)
            .ok_or_else(|| {
                "Unknown quest revision; preserve the save and install its definitions".into()
            })
    }
    pub fn for_actor(&self, scene: u64, actor: u32) -> Option<&Definition> {
        self.definitions
            .iter()
            .rev()
            .find(|d| d.scene == scene && d.giver == actor)
    }
    pub fn validate_area(&self, area: &Area) -> Result<(), String> {
        for def in self
            .definitions
            .iter()
            .filter(|d| d.scene == area.binding().scene)
        {
            if def.area != area.binding().area_ordinal
                || area
                    .actor(def.giver)
                    .is_none_or(|a| a.role != Role::Interactable)
            {
                return Err(format!(
                    "Quest {} has no interactable giver in area{}",
                    def.key, def.area
                ));
            }
        }
        Ok(())
    }
}
pub fn builtin() -> Result<&'static Catalog, String> {
    static CATALOG: OnceLock<Result<Catalog, String>> = OnceLock::new();
    CATALOG
        .get_or_init(|| Catalog::parse(SOURCE))
        .as_ref()
        .map_err(Clone::clone)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Entry {
    reference: Reference,
    completions: u32,
    accepted: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    entries: [Entry; MAX_ENTRIES],
}
impl Default for Progress {
    fn default() -> Self {
        Self {
            entries: [Entry::default(); MAX_ENTRIES],
        }
    }
}
impl Progress {
    pub fn is_empty(self) -> bool {
        self == Self::default()
    }
    /// Only recorded quests are shown; inspecting the log never accepts content.
    pub fn recorded(&self) -> impl Iterator<Item = Reference> + '_ {
        self.entries
            .iter()
            .filter(|e| e.reference.id != 0)
            .map(|e| e.reference)
    }
    fn entry(&self, id: u32) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|e| e.reference.id == id && id != 0)
    }
    pub fn accepted(self, id: u32) -> bool {
        self.entry(id).is_some_and(|e| e.accepted)
    }
    pub fn completions(self, id: u32) -> u32 {
        self.entry(id).map_or(0, |e| e.completions)
    }
    pub fn definition(&self, id: u32) -> Result<&'static Definition, String> {
        let catalog = builtin()?;
        self.entry(id)
            .map_or_else(|| catalog.current(id), |e| catalog.resolve(e.reference))
    }
    pub fn validate(self, career: crate::jobs::Career) -> Result<(), String> {
        if !self.is_empty() && !crate::campaign::nation_play(career.campaign()) {
            return Err("San d'Oria quests require the campaign".into());
        }
        let mut last = 0;
        let mut empty = false;
        for entry in self.entries {
            if entry.reference.id == 0 {
                if entry != Entry::default() {
                    return Err("Noncanonical empty quest".into());
                }
                empty = true;
                continue;
            }
            let def = builtin()?.resolve(entry.reference)?;
            if empty
                || entry.reference.id <= last
                || entry.completions == 0 && !entry.accepted
                || !def.repeatable
                    && (entry.completions > 1 || entry.completions == 1 && entry.accepted)
            {
                return Err("Invalid quest progress".into());
            }
            last = entry.reference.id;
        }
        Ok(())
    }
    pub fn accept(&mut self, id: u32) -> Result<bool, String> {
        let def = self.definition(id)?;
        if self.accepted(id)
            || !def.repeatable && self.completions(id) > 0
            || self.completions(id) == u32::MAX
        {
            return Ok(false);
        }
        if let Some(entry) = self.entries.iter_mut().find(|e| e.reference.id == id) {
            entry.accepted = true;
            return Ok(true);
        }
        let Some(entry) = self.entries.iter_mut().find(|e| e.reference.id == 0) else {
            return Err("Quest log is full".into());
        };
        *entry = Entry {
            reference: def.reference,
            accepted: true,
            completions: 0,
        };
        self.entries.sort_by_key(|e| {
            if e.reference.id == 0 {
                u32::MAX
            } else {
                e.reference.id
            }
        });
        Ok(true)
    }
    pub fn hand_in_blocker(self, id: u32, bag: Bag, wallet: Wallet) -> Option<&'static str> {
        let Ok(def) = self.definition(id) else {
            return Some("Quest definition unavailable");
        };
        if !self.accepted(id) {
            return Some("Speak to the quest giver to accept first");
        }
        if self.completions(id) == u32::MAX {
            return Some("Quest completion counter is full");
        }
        if bag.count(def.item) < def.quantity {
            return Some("Bring the requested items in your bag");
        }
        if !wallet.enabled() || wallet.gil() > crate::currency::MAX_GIL - def.gil {
            return Some("No room for the gil reward");
        }
        None
    }
    /// Commit item consumption, gil and durable completion as one transaction.
    pub fn hand_in(
        &mut self,
        id: u32,
        bag: &mut Bag,
        wallet: &mut Wallet,
    ) -> Result<Option<u32>, String> {
        if self.hand_in_blocker(id, *bag, *wallet).is_some() {
            return Ok(None);
        }
        let def = self.definition(id)?;
        let (mut next_bag, mut next_wallet) = (*bag, *wallet);
        if !next_bag.remove(def.item, def.quantity) || !next_wallet.credit(def.gil) {
            return Ok(None);
        }
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.reference.id == id)
            .ok_or("Missing accepted quest")?;
        entry.completions += 1;
        entry.accepted = false;
        *bag = next_bag;
        *wallet = next_wallet;
        Ok(Some(def.gil))
    }
    pub fn pages(self, id: u32, bag: Bag) -> Result<Vec<String>, String> {
        let def = self.definition(id)?;
        Ok(if self.accepted(id) {
            vec![def.request.clone(),format!("{}: {} / {} {} in your bag. Press G to trade one set for {} gil. Completed {} times.",def.title,bag.count(def.item),def.quantity,def.item.label(),def.gil,self.completions(id))]
        } else if self.completions(id) > 0 {
            vec![
                def.completion.clone(),
                format!(
                    "{} completed {} times. {}",
                    def.title,
                    self.completions(id),
                    if def.repeatable {
                        "Speak again to accept another delivery."
                    } else {
                        "Your service has been recorded."
                    }
                ),
            ]
        } else {
            vec![def.request.clone()]
        })
    }
    pub fn encode(self) -> [u8; RECORD_SIZE] {
        let mut b = [0; RECORD_SIZE];
        if self.is_empty() {
            return b;
        }
        b[..8].copy_from_slice(b"FFXIQUES");
        b[8..12].copy_from_slice(&1u32.to_le_bytes());
        let count = self.entries.iter().filter(|e| e.reference.id != 0).count() as u32;
        b[12..16].copy_from_slice(&count.to_le_bytes());
        for (e, row) in self.entries.iter().zip(b[16..].as_chunks_mut::<24>().0) {
            row[..4].copy_from_slice(&e.reference.id.to_le_bytes());
            row[4..8].copy_from_slice(&e.reference.revision.to_le_bytes());
            row[8..16].copy_from_slice(&e.reference.fingerprint.to_le_bytes());
            row[16..20].copy_from_slice(&e.completions.to_le_bytes());
            row[20] = u8::from(e.accepted);
        }
        b
    }
    pub fn decode(b: &[u8], career: crate::jobs::Career) -> Result<Self, String> {
        if b.len() != RECORD_SIZE {
            return Err("Invalid quest log extent".into());
        }
        if b == [0; RECORD_SIZE] {
            return Ok(Self::default());
        }
        let count = u32::from_le_bytes(b[12..16].try_into().unwrap()) as usize;
        if &b[..8] != b"FFXIQUES"
            || b[8..12] != 1u32.to_le_bytes()
            || !(1..=MAX_ENTRIES).contains(&count)
            || b[16 + count * 24..].iter().any(|v| *v != 0)
        {
            return Err("Unknown or corrupt quest log".into());
        }
        let mut p = Self::default();
        for (e, row) in p
            .entries
            .iter_mut()
            .take(count)
            .zip(b[16..].as_chunks::<24>().0)
        {
            if row[20] > 1 || row[21..] != [0; 3] {
                return Err("Invalid quest flags".into());
            }
            *e = Entry {
                reference: Reference {
                    id: u32::from_le_bytes(row[..4].try_into().unwrap()),
                    revision: u32::from_le_bytes(row[4..8].try_into().unwrap()),
                    fingerprint: u64::from_le_bytes(row[8..16].try_into().unwrap()),
                },
                completions: u32::from_le_bytes(row[16..20].try_into().unwrap()),
                accepted: row[20] == 1,
            };
        }
        p.validate(career)?;
        Ok(p)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fear_of_dark_consumes_pairs_with_atomic_reward_and_repeat_acceptance() {
        let career = crate::jobs::Career::start_campaign(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let (mut progress, mut bag, mut wallet) = (
            Progress::default(),
            Bag::default(),
            Wallet::default().prepare(),
        );
        assert!(progress.accept(1).unwrap());
        bag.add(Item::BatWing, 3);
        assert_eq!(
            progress.hand_in(1, &mut bag, &mut wallet).unwrap(),
            Some(200)
        );
        assert_eq!(bag.count(Item::BatWing), 1);
        assert_eq!(wallet.gil(), 200);
        assert_eq!(progress.completions(1), 1);
        assert_eq!(progress.hand_in(1, &mut bag, &mut wallet).unwrap(), None);
        progress = Progress::decode(&progress.encode(), career).unwrap();
        assert!(progress.accept(1).unwrap());
        let before = (progress, bag, wallet);
        assert_eq!(progress.hand_in(1, &mut bag, &mut wallet).unwrap(), None);
        assert_eq!((progress, bag, wallet), before);
        bag.add(Item::BatWing, 1);
        assert_eq!(
            progress.hand_in(1, &mut bag, &mut wallet).unwrap(),
            Some(200)
        );
        assert_eq!(progress.completions(1), 2);
        progress.accept(1).unwrap();
        bag.add(Item::BatWing, 2);
        wallet.credit(crate::currency::MAX_GIL - wallet.gil() - 199);
        let before = (progress, bag, wallet);
        assert_eq!(progress.hand_in(1, &mut bag, &mut wallet).unwrap(), None);
        assert_eq!((progress, bag, wallet), before);
    }
    #[test]
    fn unknown_revisions_and_legacy_campaign_cannot_reinterpret_progress() {
        let career = crate::jobs::Career::start_campaign(
            crate::jobs::Job::Warrior,
            crate::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let mut p = Progress::default();
        p.accept(1).unwrap();
        let mut bytes = p.encode();
        bytes[20] = 255;
        assert!(Progress::decode(&bytes, career).is_err());
        assert!(Progress::decode(&p.encode(), crate::jobs::Career::default()).is_err());
        assert_eq!(Progress::decode(&p.encode(), career).unwrap(), p);
        let bad = SOURCE.replace("\t922\t", "\t65535\t");
        assert!(Catalog::parse(&bad).is_err());
        let bad = SOURCE.replace("\t200\ttrue", "\t0\ttrue");
        assert!(Catalog::parse(&bad).is_err());
    }
}
