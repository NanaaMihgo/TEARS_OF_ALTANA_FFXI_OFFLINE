//! Complete, bounded references to the 24 converted automaton assemblies.
//! References are a cheap catalog check; only `read` verifies cache bodies.
//! Neither operation certifies raw clip semantics or a runtime ScenePet consumer.
use crate::automaton::Automaton;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::Arc,
};
use world_core::puppetmaster::{self, Frame, Head};

pub const FILE_NAME: &str = "puppetmaster.appearances";
pub const HEADER: &str = "FFXI_PUPPETMASTER_APPEARANCE_V1";
pub const MAX_CACHE_BYTES: usize = 32 * 1024 * 1024;
const MAX_MANIFEST: usize = 16 * 1024;
const MAX_TOTAL: usize = 128 * 1024 * 1024;
const PROFILES: std::ops::RangeInclusive<u16> = 38..=61;

#[derive(Default, Clone)]
pub struct Registry(BTreeMap<u16, Arc<Automaton>>);
impl Registry {
    pub fn profiles(&self) -> impl Iterator<Item = u16> + '_ {
        self.0.keys().copied()
    }
    pub fn get(&self, profile: u16) -> Option<&Arc<Automaton>> {
        self.0.get(&profile)
    }
    pub fn complete(&self) -> bool {
        self.0.len() == 24 && PROFILES.clone().all(|p| self.0.contains_key(&p))
    }
    /// Included metadata must be complete. This checks bounded file metadata,
    /// containment and aliases, but does not decode or certify any cache body.
    pub fn references(path: &Path) -> Result<Vec<(u16, u64, PathBuf)>, String> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| format!("Open PUP appearance registry: {e}"))?
            .take(MAX_MANIFEST as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        resolve(path, &parse(&bytes)?)
    }
    pub fn read(path: &Path) -> Result<Self, String> {
        let mut result = Self::default();
        let mut remaining = MAX_TOTAL;
        for (profile, identity, source) in Self::references(path)? {
            let limit = remaining.min(MAX_CACHE_BYTES);
            let mut bytes = Vec::new();
            std::fs::File::open(&source)
                .map_err(|e| format!("Open PUP assembly cache: {e}"))?
                .take(limit as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| e.to_string())?;
            if bytes.len() > limit {
                return Err("PUP appearance cache exceeds per-cache or total budget".into());
            }
            remaining -= bytes.len();
            // re866: through the opt-in decode memo (`crate::decode_memo`):
            // identical bytes for the same profile and identity, already
            // decoded and checked in this process, are not decoded again.
            static MEMO: std::sync::LazyLock<crate::decode_memo::Memo<Automaton>> =
                std::sync::LazyLock::new(crate::decode_memo::Memo::new);
            let key = crate::decode_memo::key(identity, Some(profile), &bytes);
            let model = MEMO.get_or(&key, || {
                let model = Automaton::decode(&bytes)?;
                validate_assembly(profile, model.head(), model.frame())?;
                if model.profile() != profile || model.identity()? != identity {
                    return Err(format!(
                        "PUP appearance profile {profile} identity mismatch"
                    ));
                }
                Ok(model)
            })?;
            result.0.insert(profile, model);
        }
        if !result.complete() {
            return Err("PUP appearance registry is incomplete".into());
        }
        Ok(result)
    }
    /// Creates a new manifest, never replacing an existing file. Cache files
    /// must already be present beneath the manifest's directory. The baker owns
    /// creation of the fresh private output directory and its cache files.
    pub fn write(path: &Path, rows: &[(u16, u64, String)]) -> Result<(), String> {
        let bytes = encode_rows(rows)?;
        resolve(path, &parse(&bytes)?)?;
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .map_err(|e| format!("Create new PUP appearance registry: {e}"))?;
        file.write_all(&bytes).map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())
    }
}

fn validate_assembly(profile: u16, head: Head, frame: Frame) -> Result<(), String> {
    if puppetmaster::assembly_from_profile(profile) != Some((head, frame))
        || puppetmaster::profile(head, frame) != profile
    {
        return Err("PUP appearance head/frame does not match profile".into());
    }
    Ok(())
}

fn parse(bytes: &[u8]) -> Result<Vec<(u16, u64, &str)>, String> {
    if bytes.len() > MAX_MANIFEST {
        return Err("PUP appearance manifest exceeds 16 KiB".into());
    }
    let text = std::str::from_utf8(bytes).map_err(|_| "PUP appearance manifest must be UTF-8")?;
    let mut lines = text.lines();
    if lines.next() != Some(HEADER) {
        return Err(format!("Expected {HEADER} header"));
    }
    let mut rows = BTreeMap::new();
    let mut identities = BTreeSet::new();
    let mut files = BTreeSet::new();
    for line in lines.filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let mut fields = line.split('\t');
        let profile_text = fields.next().ok_or("Missing PUP profile")?;
        let hash = fields.next().ok_or("Missing PUP assembly identity")?;
        let file = fields.next().ok_or("Missing PUP assembly path")?;
        let profile = profile_text
            .parse::<u16>()
            .map_err(|_| "Invalid PUP profile")?;
        let identity = u64::from_str_radix(hash, 16).map_err(|_| "Invalid PUP identity")?;
        if fields.next().is_some()
            || !PROFILES.contains(&profile)
            || profile_text != profile.to_string()
            || hash.len() != 16
            || !hash.bytes().all(|b| b.is_ascii_hexdigit())
            || identity == 0
            || rows.contains_key(&profile)
            || !identities.insert(identity)
            || !files.insert(file)
            || !valid_file(file)
        {
            return Err("Invalid or duplicate PUP appearance entry".into());
        }
        rows.insert(profile, (identity, file));
    }
    if rows.len() != 24 || !PROFILES.clone().all(|p| rows.contains_key(&p)) {
        return Err("PUP appearance registry requires exactly profiles 38 through 61".into());
    }
    Ok(rows.into_iter().map(|(p, (i, f))| (p, i, f)).collect())
}

fn valid_file(file: &str) -> bool {
    !file.is_empty()
        && file.len() <= 1024
        && !file.contains('\\')
        && !file.chars().any(char::is_control)
        && Path::new(file)
            .components()
            .all(|p| matches!(p, Component::Normal(_)))
}

fn resolve(path: &Path, rows: &[(u16, u64, &str)]) -> Result<Vec<(u16, u64, PathBuf)>, String> {
    let root = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .canonicalize()
        .map_err(|e| format!("PUP appearance directory: {e}"))?;
    let mut seen = BTreeSet::new();
    let mut total = 0;
    rows.iter()
        .map(|&(profile, identity, file)| {
            let source = root
                .join(file)
                .canonicalize()
                .map_err(|e| format!("PUP cache path: {e}"))?;
            let metadata = source.metadata().map_err(|e| e.to_string())?;
            if !source.starts_with(&root) || !metadata.is_file() || !seen.insert(source.clone()) {
                return Err(
                    "PUP cache path escapes, aliases another cache, or is not a file".into(),
                );
            }
            add_budget(&mut total, metadata.len())?;
            Ok((profile, identity, source))
        })
        .collect()
}

fn add_budget(total: &mut u64, length: u64) -> Result<(), String> {
    if length > MAX_CACHE_BYTES as u64 || length > (MAX_TOTAL as u64).saturating_sub(*total) {
        return Err("PUP appearance references exceed per-cache or total budget".into());
    }
    *total += length;
    Ok(())
}

fn encode_rows(rows: &[(u16, u64, String)]) -> Result<Vec<u8>, String> {
    use std::fmt::Write;
    if rows.len() != 24 || rows.iter().any(|r| !valid_file(&r.2)) {
        return Err("PUP appearance manifest needs 24 bounded relative cache paths".into());
    }
    let mut ordered: Vec<_> = rows.iter().collect();
    ordered.sort_by_key(|r| r.0);
    let mut text = format!("{HEADER}\n");
    for (profile, identity, file) in ordered {
        writeln!(text, "{profile}\t{identity:016x}\t{file}").map_err(|e| e.to_string())?;
        if text.len() > MAX_MANIFEST {
            return Err("PUP appearance manifest exceeds 16 KiB".into());
        }
    }
    parse(text.as_bytes())?;
    Ok(text.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rows() -> Vec<(u16, u64, String)> {
        PROFILES
            .clone()
            .map(|p| (p, u64::from(p), format!("models/{p}.automaton")))
            .collect()
    }
    #[test]
    fn puppetmaster_appearance_exact_complete_set_and_stable_order() {
        let mut source = rows();
        let canonical = encode_rows(&source).unwrap();
        source.reverse();
        assert_eq!(encode_rows(&source).unwrap(), canonical);
        assert_eq!(
            parse(&canonical)
                .unwrap()
                .iter()
                .map(|r| r.0)
                .collect::<Vec<_>>(),
            PROFILES.clone().collect::<Vec<_>>()
        );
        let empty = Registry::default();
        assert!(!empty.complete());
        assert!(empty.profiles().next().is_none());
        assert!(empty.clone().get(38).is_none());
        assert!(encode_rows(&rows()[..23]).is_err());
        source.push((62, 62, "extra".into()));
        assert!(encode_rows(&source).is_err());
    }
    #[test]
    fn puppetmaster_appearance_rejects_ambiguous_identities_profiles_and_paths() {
        for replacement in [
            "",
            "../escape",
            "/absolute",
            "./relative",
            "models/../escape",
            "a\\b",
            "a\tb",
            "a\nb",
            "a\n# comment injection",
        ] {
            let mut source = rows();
            source[0].2 = replacement.into();
            assert!(encode_rows(&source).is_err(), "{replacement:?}");
        }
        for index in 0..3 {
            let mut source = rows();
            match index {
                0 => source[0].0 = source[1].0,
                1 => source[0].1 = source[1].1,
                _ => source[0].2 = source[1].2.clone(),
            }
            assert!(encode_rows(&source).is_err());
        }
        let text = String::from_utf8(encode_rows(&rows()).unwrap()).unwrap();
        for changed in [
            text.replacen("38\t", "038\t", 1),
            text.replacen("0000000000000026", "0000000000000000", 1),
            text.replacen(HEADER, "FFXI_CREATURES_V1", 1),
        ] {
            assert!(parse(changed.as_bytes()).is_err());
        }
        assert!(parse(&vec![b' '; MAX_MANIFEST + 1]).is_err());
        assert!(parse(b"\xff").is_err());
    }
    #[test]
    fn puppetmaster_appearance_profile_is_an_exact_head_and_frame_binding() {
        for head in Head::ALL {
            for frame in Frame::ALL {
                let profile = puppetmaster::profile(head, frame);
                validate_assembly(profile, head, frame).unwrap();
                let wrong = Head::ALL[(head as usize + 1) % Head::ALL.len()];
                assert!(validate_assembly(profile, wrong, frame).is_err());
                let wrong = Frame::ALL[(frame as usize + 1) % Frame::ALL.len()];
                assert!(validate_assembly(profile, head, wrong).is_err());
            }
        }
        assert!(validate_assembly(37, Head::Harlequin, Frame::Harlequin).is_err());
        assert!(validate_assembly(62, Head::Harlequin, Frame::Harlequin).is_err());
    }
    #[test]
    fn puppetmaster_appearance_budgets_are_per_cache_and_aggregate() {
        let mut total = 0;
        assert!(add_budget(&mut total, MAX_CACHE_BYTES as u64 + 1).is_err());
        assert!(add_budget(&mut total, u64::MAX).is_err());
        assert_eq!(total, 0);
        for _ in 0..4 {
            add_budget(&mut total, MAX_CACHE_BYTES as u64).unwrap();
        }
        assert_eq!(total, MAX_TOTAL as u64);
        assert!(add_budget(&mut total, 1).is_err());
        assert_eq!(total, MAX_TOTAL as u64);
    }
}
