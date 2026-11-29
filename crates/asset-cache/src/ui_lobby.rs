//! Small private lobby/creation menu cache (`FFXIUILB`), converted from five
//! explicitly chosen owned containers:
//! - the English lobby set `ROM/119/50.DAT`;
//! - the in-game menu set `ROM/119/51.DAT`;
//! - the English PS2-era lobby set `ROM/118/112.DAT` (its `lobbyps2` buttons
//!   spell English with `font` glyphs; the `ROM/0/2.DAT` copy is Japanese);
//! - the legacy menu set `ROM/0/1.DAT`;
//! - window theme 1 `ROM/0/14.DAT`.
//!
//! The cache holds the owned 0x30 menu records named in [`MENUS`] and the 0x31
//! sprite sheets they reference, both copied byte for byte and re-parsed
//! strictly on load. It also holds the decoded RGBA of exactly the textures
//! those sheets' referenced sprites draw from. Resolution order is engine
//! policy, not decoded client behaviour:
//! - sheets by name: lobby, menu, PS2, legacy;
//! - textures by case-insensitive 16-byte name: the sheet's own container
//!   first, then lobby, menu, PS2, legacy, theme.
//!
//! No owned bytes are embedded here.
use formats::menu_layout::{self, name_str, MenuLayout, SpriteSheet};
use std::{collections::BTreeMap, fs::File, io::Read, path::Path};
use world_core::area::fingerprint;

/// The lobby and creation menus, in cache order. All live in the lobby set.
pub const MENUS: [&str; 33] = [
    "loby1win", "loby2win", "bgnamese", "dbnamese", "acnamese", "chmkrace", "race1", "race2",
    "race3", "race4", "race5", "race6", "race7", "race8", "chmkface", "chmkhair", "chmksize",
    "chmkjobs", "chmktown", "nation1", "nation2", "nation3", "chmkname", "chmkserv", "worldsel",
    "ptc6yesn", "hnyesno", "ptc9dele", "lobyhelp", "ptcbgwin", "hnbackwi", "ptc1prog", "dbaccwin",
];
/// Source roles, in the order the bake takes them.
pub const SOURCES: [&str; 5] = ["lobby", "menu", "ps2", "legacy", "theme"];
const LOBBY: usize = 0;
const THEME: usize = 4;
/// Largest accepted owned source container.
pub const MAX_SOURCE: usize = 8 * 1024 * 1024;
/// Largest accepted cache file.
pub const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_SIDE: u32 = 1024;
const VERSION: u32 = 1;

fn rules() -> u64 {
    fingerprint(b"owned-lobby-v1:menus-119-50:sheets-lobby-menu-ps2-legacy:textures-own-then-lobby-menu-ps2-legacy-theme-nocase:raw-0x30-0x31:rgba")
}

/// A decoded texture referenced by the cached sprites.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Texture {
    /// The stored 16-byte name, lowercased.
    pub name: [u8; 16],
    pub width: u32,
    pub height: u32,
    /// Index into [`SOURCES`] of the container it came from.
    pub source: u8,
    /// Straight RGBA, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
}

/// One cached sprite sheet: the owned payload and its strict parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sheet {
    pub source: u8,
    pub raw: Vec<u8>,
    pub sheet: SpriteSheet,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lobby {
    /// Fingerprints of the five owned source containers, in [`SOURCES`] order.
    pub sources: [u64; 5],
    /// Owned 0x30 payloads in [`MENUS`] order, with their strict parses.
    pub menus: Vec<(Vec<u8>, MenuLayout)>,
    /// Referenced sheets, sorted by name.
    pub sheets: Vec<Sheet>,
    /// Referenced textures, sorted by name.
    pub textures: Vec<Texture>,
}

pub(crate) fn lower16(n: &[u8; 16]) -> [u8; 16] {
    n.map(|c| c.to_ascii_lowercase())
}

impl Lobby {
    pub fn menu(&self, name: &str) -> Option<&MenuLayout> {
        self.menus
            .iter()
            .map(|(_, m)| m)
            .find(|m| name_str(&m.name) == name)
    }
    pub fn sheet(&self, name: &str) -> Option<&SpriteSheet> {
        self.sheets
            .iter()
            .map(|s| &s.sheet)
            .find(|s| name_str(&s.name) == name)
    }
    /// A texture by its stored 16-byte name, ignoring case.
    pub fn texture(&self, name: &[u8; 16]) -> Option<&Texture> {
        let n = lower16(name);
        self.textures.iter().find(|t| t.name == n)
    }

    /// The closure invariant: every menu ref resolves to an in-range sprite
    /// of a cached sheet, every quad of those sprites resolves to a cached
    /// texture, and nothing unreferenced is cached.
    fn validate(&self) -> Result<(), String> {
        if self.sources.contains(&0) {
            return Err("Invalid lobby source fingerprints.".into());
        }
        let names: Vec<_> = self.menus.iter().map(|(_, m)| name_str(&m.name)).collect();
        if names != MENUS {
            return Err("Lobby menus are not exactly the selected set in order.".into());
        }
        for (raw, m) in &self.menus {
            if menu_layout::parse_menu(raw).map_err(|e| e.to_string())? != *m {
                return Err("Lobby menu parse does not match its owned bytes.".into());
            }
        }
        let mut sheet_names = Vec::new();
        for s in &self.sheets {
            if s.source as usize >= THEME
                || menu_layout::parse_sheet(&s.raw).map_err(|e| e.to_string())? != s.sheet
            {
                return Err("Lobby sheet source or parse does not match its owned bytes.".into());
            }
            sheet_names.push(s.sheet.name);
        }
        if !sheet_names.windows(2).all(|w| w[0] < w[1]) {
            return Err("Lobby sheets are not unique and sorted.".into());
        }
        let tex_names: Vec<_> = self.textures.iter().map(|t| t.name).collect();
        if !tex_names.windows(2).all(|w| w[0] < w[1]) {
            return Err("Lobby textures are not unique and sorted.".into());
        }
        for t in &self.textures {
            if t.name != lower16(&t.name)
                || t.source as usize >= SOURCES.len()
                || !(1..=MAX_SIDE).contains(&t.width)
                || !(1..=MAX_SIDE).contains(&t.height)
                || t.rgba.len() != (t.width * t.height * 4) as usize
            {
                return Err("Invalid lobby texture identity or size.".into());
            }
        }
        let (used_sheets, used_tex) = closure(&self.menus, |n| self.sheet(name_str(n)))?;
        if used_sheets.len() != self.sheets.len() {
            return Err("Lobby cache holds an unreferenced sheet.".into());
        }
        for n in &used_tex {
            if self.texture(n).is_none() {
                return Err(format!(
                    "Lobby sprite texture {:?} is not cached.",
                    String::from_utf8_lossy(n)
                ));
            }
        }
        if used_tex.len() != self.textures.len() {
            return Err("Lobby cache holds an unreferenced texture.".into());
        }
        Ok(())
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut b = Vec::new();
        b.extend(b"FFXIUILB");
        b.extend(VERSION.to_le_bytes());
        b.extend((SOURCES.len() as u32).to_le_bytes());
        for s in self.sources {
            b.extend(s.to_le_bytes());
        }
        b.extend(rules().to_le_bytes());
        b.extend((self.menus.len() as u32).to_le_bytes());
        for (raw, _) in &self.menus {
            b.extend((raw.len() as u32).to_le_bytes());
            b.extend(raw);
        }
        b.extend((self.sheets.len() as u32).to_le_bytes());
        for s in &self.sheets {
            b.push(s.source);
            b.extend((s.raw.len() as u32).to_le_bytes());
            b.extend(&s.raw);
        }
        b.extend((self.textures.len() as u32).to_le_bytes());
        for t in &self.textures {
            b.extend(t.name);
            b.extend((t.width as u16).to_le_bytes());
            b.extend((t.height as u16).to_le_bytes());
            b.push(t.source);
            b.extend(&t.rgba);
        }
        b.extend(fingerprint(&b).to_le_bytes());
        if b.len() > MAX_BYTES {
            return Err("Lobby cache exceeds its size bound.".into());
        }
        Ok(b)
    }

    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "Invalid lobby cache extent/header/rules/checksum.".to_string();
        if b.len() > MAX_BYTES || b.len() < 8 {
            return Err(bad());
        }
        let (body, sum) = b.split_at(b.len() - 8);
        if fingerprint(body).to_le_bytes() != sum {
            return Err(bad());
        }
        let mut r = Reader { b: body, o: 0 };
        if r.take(8)? != b"FFXIUILB" || r.u32()? != VERSION || r.u32()? != SOURCES.len() as u32 {
            return Err(bad());
        }
        let mut sources = [0u64; 5];
        for s in &mut sources {
            *s = r.u64()?;
        }
        if r.u64()? != rules() {
            return Err(bad());
        }
        let mut menus = Vec::new();
        for _ in 0..r.count(MENUS.len())? {
            let n = r.u32()? as usize;
            let raw = r.take(n)?.to_vec();
            let m = menu_layout::parse_menu(&raw).map_err(|e| e.to_string())?;
            menus.push((raw, m));
        }
        let mut sheets = Vec::new();
        for _ in 0..r.count(64)? {
            let source = r.u8()?;
            let n = r.u32()? as usize;
            let raw = r.take(n)?.to_vec();
            let sheet = menu_layout::parse_sheet(&raw).map_err(|e| e.to_string())?;
            sheets.push(Sheet { source, raw, sheet });
        }
        let mut textures = Vec::new();
        for _ in 0..r.count(256)? {
            let name: [u8; 16] = r.take(16)?.try_into().unwrap();
            let width = r.u16()? as u32;
            let height = r.u16()? as u32;
            let source = r.u8()?;
            if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
                return Err("Invalid lobby texture size.".into());
            }
            let rgba = r.take((width * height * 4) as usize)?.to_vec();
            textures.push(Texture {
                name,
                width,
                height,
                source,
                rgba,
            });
        }
        if r.o != body.len() {
            return Err(bad());
        }
        let lobby = Self {
            sources,
            menus,
            sheets,
            textures,
        };
        lobby.validate()?;
        Ok(lobby)
    }
}

pub(crate) struct Reader<'a> {
    pub(crate) b: &'a [u8],
    pub(crate) o: usize,
}
impl<'a> Reader<'a> {
    pub(crate) fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let s = self
            .b
            .get(
                self.o
                    ..self
                        .o
                        .checked_add(n)
                        .ok_or("Lobby cache length overflow.")?,
            )
            .ok_or("Truncated lobby cache.")?;
        self.o += n;
        Ok(s)
    }
    pub(crate) fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    pub(crate) fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    pub(crate) fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    pub(crate) fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    pub(crate) fn count(&mut self, max: usize) -> Result<usize, String> {
        let n = self.u32()? as usize;
        if n > max {
            return Err("Lobby cache count exceeds its bound.".into());
        }
        Ok(n)
    }
}

type Closure = (Vec<[u8; 8]>, Vec<[u8; 16]>);

/// The sheet names and lowercased texture names the menus reference, both
/// sorted and unique. Fails when a ref names a missing sheet or sprite.
fn closure<'s>(
    menus: &[(Vec<u8>, MenuLayout)],
    sheet: impl Fn(&[u8; 8]) -> Option<&'s SpriteSheet>,
) -> Result<Closure, String> {
    let mut sprites: BTreeMap<[u8; 8], Vec<u16>> = BTreeMap::new();
    for (_, m) in menus {
        for e in &m.elements {
            for r in &e.refs {
                sprites.entry(r.sheet).or_default().push(r.sprite);
            }
        }
    }
    let mut tex = Vec::new();
    for (name, ids) in &sprites {
        let s =
            sheet(name).ok_or_else(|| format!("Lobby sheet {:?} is missing.", name_str(name)))?;
        for id in ids {
            let sp = s
                .sprites
                .get(*id as usize)
                .ok_or_else(|| format!("Lobby sprite {}#{id} is out of range.", name_str(name)))?;
            tex.extend(sp.iter().map(|q| lower16(&q.texture)));
        }
    }
    tex.sort();
    tex.dedup();
    Ok((sprites.into_keys().collect(), tex))
}

/// The lowercased texture names one sheet's referenced sprites draw from.
fn sheet_textures(
    menus: &[(Vec<u8>, MenuLayout)],
    sheet: &SpriteSheet,
) -> Result<Vec<[u8; 16]>, String> {
    let mut tex = Vec::new();
    for (_, m) in menus {
        for r in m.elements.iter().flat_map(|e| &e.refs) {
            if r.sheet == sheet.name {
                let sp = sheet
                    .sprites
                    .get(r.sprite as usize)
                    .ok_or("Lobby sprite is out of range.")?;
                tex.extend(sp.iter().map(|q| lower16(&q.texture)));
            }
        }
    }
    tex.sort();
    tex.dedup();
    Ok(tex)
}

/// Convert the five explicitly selected owned containers, in [`SOURCES`] order.
pub fn convert(sources: [&[u8]; 5]) -> Result<Lobby, String> {
    let mut parsed = Vec::new();
    for (i, b) in sources.iter().enumerate() {
        if b.len() > MAX_SOURCE {
            return Err(format!("The {} source exceeds its size bound.", SOURCES[i]));
        }
        let mut found: Vec<(Vec<u8>, u32)> = Vec::new();
        for r in formats::rom::walk_chunks_raw_tags(b).map_err(|e| e.to_string())? {
            let kind = r.declared & 0x7f;
            if kind == menu_layout::MENU_TYPE || kind == menu_layout::SHEET_TYPE {
                found.push((b[r.payload_at()..r.offset + r.region()].to_vec(), kind));
            }
        }
        parsed.push(found);
    }
    let menu_name = |p: &[u8]| p.get(8..16).map(|n| <[u8; 8]>::try_from(n).unwrap());
    let mut menus = Vec::new();
    for want in MENUS {
        let mut hits = parsed[LOBBY].iter().filter(|(p, k)| {
            *k == menu_layout::MENU_TYPE && menu_name(p) == Some(menu_layout::name(want))
        });
        let raw = hits
            .next()
            .ok_or_else(|| format!("The lobby source has no menu {want:?}."))?
            .0
            .clone();
        if hits.next().is_some() {
            return Err(format!("The lobby source has two menus named {want:?}."));
        }
        let m = menu_layout::parse_menu(&raw).map_err(|e| e.to_string())?;
        menus.push((raw, m));
    }
    // Sheets by name: first container in lobby, menu, PS2, legacy order.
    let mut all_sheets: Vec<Sheet> = Vec::new();
    for (i, found) in parsed.iter().enumerate().take(THEME) {
        for (raw, k) in found {
            if *k != menu_layout::SHEET_TYPE {
                continue;
            }
            let sheet = menu_layout::parse_sheet(raw).map_err(|e| e.to_string())?;
            if !all_sheets.iter().any(|s| s.sheet.name == sheet.name) {
                all_sheets.push(Sheet {
                    source: i as u8,
                    raw: raw.clone(),
                    sheet,
                });
            }
        }
    }
    let lookup = |n: &[u8; 8]| all_sheets.iter().find(|s| s.sheet.name == *n);
    let (used_sheets, _) = closure(&menus, |n| lookup(n).map(|s| &s.sheet))?;
    let mut sheets: Vec<Sheet> = used_sheets
        .iter()
        .map(|n| lookup(n).unwrap().clone())
        .collect();
    sheets.sort_by_key(|s| s.sheet.name);
    // Textures per sheet: the sheet's own container, then the fixed order.
    let mut textures: BTreeMap<[u8; 16], Texture> = BTreeMap::new();
    let decoded: Vec<Vec<formats::texture::Texture>> = sources
        .iter()
        .map(|b| formats::texture::textures(b).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    for s in &sheets {
        let wanted = sheet_textures(&menus, &s.sheet)?;
        let order: Vec<usize> = std::iter::once(s.source as usize)
            .chain(0..SOURCES.len())
            .collect();
        for want in wanted {
            if textures.contains_key(&want) {
                continue;
            }
            let hit = order.iter().find_map(|&i| {
                decoded[i]
                    .iter()
                    .find(|t| lower16(&t.name) == want)
                    .map(|t| (i, t))
            });
            let (i, t) = hit.ok_or_else(|| {
                format!(
                    "No owned texture {:?} for sheet {}.",
                    String::from_utf8_lossy(&want),
                    name_str(&s.sheet.name)
                )
            })?;
            textures.insert(
                want,
                Texture {
                    name: want,
                    width: t.width,
                    height: t.height,
                    source: i as u8,
                    rgba: t.decode_rgba(),
                },
            );
        }
    }
    let lobby = Lobby {
        sources: sources.map(fingerprint),
        menus,
        sheets,
        textures: textures.into_values().collect(),
    };
    lobby.validate()?;
    Ok(lobby)
}

pub fn read(path: &Path) -> Result<Lobby, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open lobby cache: {e}"))?
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded lobby cache: {e}"))?;
    Lobby::decode(&b)
}

pub fn write(path: &Path, lobby: &Lobby) -> Result<(), String> {
    crate::area::write_payload(path, &lobby.encode()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owned() -> Option<Lobby> {
        let root = std::env::var_os("FFXI_DATA_DIR")?;
        let read = |rel: &str| std::fs::read(Path::new(&root).join(rel)).unwrap();
        let b = [
            "ROM/119/50.DAT",
            "ROM/119/51.DAT",
            "ROM/118/112.DAT",
            "ROM/0/1.DAT",
            "ROM/0/14.DAT",
        ]
        .map(read);
        Some(convert([&b[0], &b[1], &b[2], &b[3], &b[4]]).unwrap())
    }

    /// Owned-data checks; run only with FFXI_DATA_DIR set.
    #[test]
    fn owned_lobby_cache_is_closed_exact_and_sealed() {
        let Some(lobby) = owned() else {
            return;
        };
        let b = lobby.encode().unwrap();
        assert_eq!(Lobby::decode(&b).unwrap(), lobby);
        let sheets: Vec<_> = lobby
            .sheets
            .iter()
            .map(|s| name_str(&s.sheet.name))
            .collect();
        assert_eq!(
            sheets,
            ["anc_s", "comwin", "frames", "lobbyps2", "lobbywin", "windowps"]
        );
        // The window-theme textures come from the theme container.
        let newtex = lobby.texture(b"menu    newtex  ").unwrap();
        assert_eq!((newtex.width, newtex.source as usize), (128, THEME));
        assert!(lobby.texture(b"menu    titlwin ").is_some());
        assert!(lobby.texture(b"MENU    KEYTOPHD").is_some());
        assert_eq!(lobby.menu("loby2win").unwrap().elements.len(), 6);

        // Truncation, an extra byte and a broken checksum all fail.
        for end in (0..b.len()).step_by(100_003).chain([b.len() - 1]) {
            assert!(Lobby::decode(&b[..end]).is_err());
        }
        let mut extra = b.clone();
        extra.push(0);
        assert!(Lobby::decode(&extra).is_err());
        let mut flipped = b.clone();
        flipped[b.len() / 2] ^= 1;
        assert!(Lobby::decode(&flipped).is_err());

        // Resealed corruption of the closure fails too.
        let mut missing = lobby.clone();
        missing.textures.pop();
        assert!(missing.encode().is_err(), "missing texture");
        let mut extra_tex = lobby.clone();
        let mut t = extra_tex.textures[0].clone();
        t.name = *b"menu    zzzzzzzz";
        extra_tex.textures.push(t);
        assert!(extra_tex.encode().is_err(), "unreferenced texture");
        let mut no_sheet = lobby.clone();
        no_sheet.sheets.remove(0);
        assert!(no_sheet.encode().is_err(), "missing sheet");
        let mut reordered = lobby.clone();
        reordered.menus.swap(0, 1);
        assert!(reordered.encode().is_err(), "menu order");
        let mut forged = lobby.clone();
        forged.menus[1].1.elements[1].x += 1;
        assert!(forged.encode().is_err(), "parse not bound to bytes");
        let mut zero = lobby;
        zero.sources[2] = 0;
        assert!(zero.encode().is_err(), "source fingerprint");
    }

    #[test]
    fn rejects_wrong_and_oversized_sources() {
        let empty: &[u8] = &[];
        assert!(convert([empty; 5]).is_err());
        let big = vec![0u8; MAX_SOURCE + 1];
        assert!(convert([&big, empty, empty, empty, empty]).is_err());
        assert!(Lobby::decode(b"FFXIUILB").is_err());
    }
}
