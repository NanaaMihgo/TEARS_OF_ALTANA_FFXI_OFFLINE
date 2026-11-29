//! Owned menu layouts (chunk type 0x30) and sprite sheets (chunk type 0x31).
//!
//! Clean-room: the structure was derived only from the user's owned DAT bytes
//! (study notes: `target/owned-zone-discovery/lobby-layout-r1/NOTES.md`). The
//! parse is strict: every field is bounds-checked and a record whose parse does
//! not end within [`MAX_TAIL`] bytes of its payload length is rejected.
//!
//! Field semantics marked `[HIGH]` held on every menu record in four owned
//! DATs; the others are carried as raw values without assigned meaning.

use crate::error::{FormatError, FormatResult};
use crate::io::u16_at;

/// Chunk type of a menu layout record.
pub const MENU_TYPE: u32 = 0x30;
/// Chunk type of a sprite sheet record.
pub const SHEET_TYPE: u32 = 0x31;
/// The most padding allowed between the parsed end and the payload end.
pub const MAX_TAIL: usize = 16;

const ELEMENT_BYTES: usize = 32;
const REF_BYTES: usize = 20;
const QUAD_BYTES: usize = 61;
/// A nav link that marks the element as not focusable.
pub const NOT_FOCUSABLE: u8 = 0xff;

fn bad(why: &'static str) -> FormatError {
    FormatError::InvalidMenuLayout(why)
}

fn i16_at(b: &[u8], at: usize) -> FormatResult<i16> {
    Ok(u16_at(b, at)? as i16)
}

fn byte(b: &[u8], at: usize) -> FormatResult<u8> {
    b.get(at).copied().ok_or(FormatError::Truncated {
        offset: at as u64,
        wanted: 1,
        had: b.len().saturating_sub(at),
    })
}

fn slice(b: &[u8], at: usize, len: usize) -> FormatResult<&[u8]> {
    b.get(at..at + len).ok_or(FormatError::Truncated {
        offset: at as u64,
        wanted: len,
        had: b.len().saturating_sub(at),
    })
}

/// An 8-byte space/NUL-padded name as stored in the records.
pub type Name = [u8; 8];

fn name_at(b: &[u8], at: usize) -> FormatResult<Name> {
    let mut n = [0u8; 8];
    n.copy_from_slice(slice(b, at, 8)?);
    Ok(n)
}

/// A name with trailing spaces and NULs removed.
pub fn name_str(n: &Name) -> &str {
    let end = n
        .iter()
        .rposition(|c| *c != b' ' && *c != 0)
        .map_or(0, |i| i + 1);
    std::str::from_utf8(&n[..end]).unwrap_or("")
}

/// Pad a name the way the records store it (spaces).
pub fn name(s: &str) -> Name {
    let mut n = [b' '; 8];
    for (d, c) in n.iter_mut().zip(s.bytes()) {
        *d = c;
    }
    n
}

/// One sprite reference of an element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpriteRef {
    /// Visual state: 0 normal, 4 focused, 1 lit/selected `[MED]`; 6 with
    /// category `anc` on a root names the menu's hand cursor.
    pub slot: u16,
    /// Sprite index inside `sheet`.
    pub sprite: u16,
    /// `menu` or `anc`.
    pub category: Name,
    /// The 0x31 sheet name, resolved across containers by name.
    pub sheet: Name,
}

/// One element (element 0 is the root).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    pub flags: u16,
    /// Anchor `[HIGH]`: absolute for the root, relative to the root for a child.
    pub x: i16,
    pub y: i16,
    /// Raw, almost always zero `[LOW]`.
    pub a: i16,
    pub b: i16,
    /// Rect `[HIGH]`: anchor + (`c`, `d`), size `w` x `h`.
    pub w: i16,
    pub h: i16,
    pub c: i16,
    pub d: i16,
    pub index: u16,
    /// Raw 12-byte nav table; see the accessors on [`Element`].
    pub nav: [u8; 12],
    pub refs: Vec<SpriteRef>,
    pub strings: [Vec<u8>; 2],
}

/// Cursor directions in the child nav table `[HIGH]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Prev,
    Next,
    Up,
    Down,
    Right,
    Left,
}

impl Element {
    /// The element linked in direction `dir`; `None` when not focusable.
    /// A link to the element's own index means "stop at the edge".
    pub fn link(&self, dir: Dir) -> Option<u8> {
        let i = match dir {
            Dir::Prev => 1,
            Dir::Next => 2,
            Dir::Up => 3,
            Dir::Down => 4,
            Dir::Right => 5,
            Dir::Left => 6,
        };
        Some(self.nav[i]).filter(|v| *v != NOT_FOCUSABLE)
    }
    /// The sprite for a visual state, if the element has one.
    pub fn sprite(&self, slot: u16) -> Option<&SpriteRef> {
        self.refs.iter().find(|r| r.slot == slot)
    }
}

/// A parsed 0x30 menu record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuLayout {
    pub name: Name,
    /// Raw byte at +16 (1 in every lobby record) `[LOW]`.
    pub b0: u8,
    /// `elements[0]` is the root.
    pub elements: Vec<Element>,
}

impl MenuLayout {
    pub fn root(&self) -> &Element {
        &self.elements[0]
    }
    /// Children in record order (index 1..).
    pub fn children(&self) -> &[Element] {
        &self.elements[1..]
    }
    /// Absolute anchor of element `i` in the record's design space.
    pub fn anchor(&self, i: usize) -> Option<(i32, i32)> {
        let r = self.root();
        let e = self.elements.get(i)?;
        Some(if i == 0 {
            (r.x as i32, r.y as i32)
        } else {
            (r.x as i32 + e.x as i32, r.y as i32 + e.y as i32)
        })
    }
    /// Absolute rect (x, y, w, h) of element `i` in design space.
    pub fn rect(&self, i: usize) -> Option<(i32, i32, i32, i32)> {
        let (ax, ay) = self.anchor(i)?;
        let e = &self.elements[i];
        Some((ax + e.c as i32, ay + e.d as i32, e.w as i32, e.h as i32))
    }
    /// The hand-cursor sheet named by the root (`anc_s`/`anc_l`), if any.
    pub fn cursor_sheet(&self) -> Option<&Name> {
        self.root()
            .refs
            .iter()
            .find(|r| r.slot == 6 && name_str(&r.category) == "anc")
            .map(|r| &r.sheet)
    }
}

fn parse_ref(p: &[u8], o: usize) -> FormatResult<SpriteRef> {
    let r = SpriteRef {
        slot: u16_at(p, o)?,
        sprite: u16_at(p, o + 2)?,
        category: name_at(p, o + 4)?,
        sheet: name_at(p, o + 12)?,
    };
    // Printable ASCII; interior spaces occur (`anc s` on owned `actionm1`).
    let printable =
        |n: &Name| !name_str(n).is_empty() && n.iter().all(|c| (0x20..0x7f).contains(c) || *c == 0);
    if !printable(&r.category) || !printable(&r.sheet) {
        return Err(bad("menu: sprite reference names are not ASCII"));
    }
    Ok(r)
}

fn c_string(p: &[u8], o: &mut usize) -> FormatResult<Vec<u8>> {
    let rest = p.get(*o..).unwrap_or(&[]);
    let z = rest
        .iter()
        .position(|c| *c == 0)
        .ok_or(bad("menu: unterminated element string"))?;
    let s = rest[..z].to_vec();
    *o += z + 1;
    Ok(s)
}

/// Parse a 0x30 payload (the bytes after the 16-byte chunk header).
pub fn parse_menu(p: &[u8]) -> FormatResult<MenuLayout> {
    let name = name_at(p, 8)?;
    let b0 = byte(p, 16)?;
    let n = byte(p, 17)? as usize;
    let mut o = 32;
    let mut elements = Vec::with_capacity(n + 1);
    for i in 0..=n {
        let h = slice(p, o, ELEMENT_BYTES)?;
        let f = |k: usize| i16_at(h, 2 * k);
        let mut nav = [0u8; 12];
        nav.copy_from_slice(&h[20..32]);
        let flags = u16_at(h, 0)?;
        // Owned flags are 0x40, 0x50, 0x70 or 0xb0; never zero.
        if flags == 0 {
            return Err(bad("menu: element flags are zero"));
        }
        let mut e = Element {
            flags,
            x: f(1)?,
            y: f(2)?,
            a: f(3)?,
            b: f(4)?,
            w: f(5)?,
            h: f(6)?,
            c: f(7)?,
            d: f(8)?,
            index: u16_at(h, 18)?,
            nav,
            refs: Vec::new(),
            strings: [Vec::new(), Vec::new()],
        };
        o += ELEMENT_BYTES;
        // [HIGH] the reference count is nav[0] on the root and nav[7] on a child.
        let count = if i == 0 { nav[0] } else { nav[7] };
        for _ in 0..count {
            e.refs.push(parse_ref(p, o)?);
            o += REF_BYTES;
        }
        e.strings = [c_string(p, &mut o)?, c_string(p, &mut o)?];
        o = (o + 3) & !3;
        if i < n {
            // Zero dwords separate elements; an element never starts with a
            // zero dword because its flags are never zero.
            while slice(p, o, 4)? == [0, 0, 0, 0] {
                o += 4;
            }
        }
        elements.push(e);
    }
    if o > p.len() || p.len() - o > MAX_TAIL {
        return Err(bad("menu: parse does not end at the record length"));
    }
    Ok(MenuLayout { name, b0, elements })
}

/// One textured quad of a sprite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quad {
    /// Screen vertices TL, TR, BL, BR relative to the element anchor `[HIGH]`.
    pub verts: [(i16, i16); 4],
    /// Source texel rect `[HIGH]`; may tile past the texture edge.
    pub w: i16,
    pub h: i16,
    pub u: i16,
    pub v: i16,
    pub pad: u8,
    /// Vertex colours RGBA, 0x80 = 1.0 `[HIGH]`.
    pub colors: [[u8; 4]; 4],
    /// Raw flags `[MEDIUM]`: enable, then A, B, D of the client's PS2-style
    /// blend (A - B) * As + D, each 0 source, 1 destination, 2 zero
    /// (re821, FUN_1011bc10 of the owned client). Window bodies carry
    /// (1,0,1,1) alpha, frame lines, button faces and bright label text
    /// (1,0,2,1) add, label shadows and title grooves (1,2,0,1) subtract.
    /// `ui::layout::Blend` reads them; S2e's plain-alpha reading predates
    /// this.
    pub flags: [u8; 4],
    /// The texture's 16-byte name as stored.
    pub texture: [u8; 16],
}

impl Quad {
    /// The texture name (the second 8 bytes of the stored 16).
    pub fn texture_name(&self) -> &str {
        let s = &self.texture[8..];
        let end = s
            .iter()
            .rposition(|c| *c != b' ' && *c != 0)
            .map_or(0, |i| i + 1);
        std::str::from_utf8(&s[..end]).unwrap_or("")
    }
    /// Bounding box (x0, y0, x1, y1) of the screen vertices.
    pub fn bounds(&self) -> (i16, i16, i16, i16) {
        let xs = self.verts.map(|v| v.0);
        let ys = self.verts.map(|v| v.1);
        (
            *xs.iter().min().unwrap(),
            *ys.iter().min().unwrap(),
            *xs.iter().max().unwrap(),
            *ys.iter().max().unwrap(),
        )
    }
}

/// A parsed 0x31 sprite sheet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpriteSheet {
    pub name: Name,
    pub textures: Vec<[u8; 16]>,
    /// Each sprite is a list of quads.
    pub sprites: Vec<Vec<Quad>>,
}

/// Parse a 0x31 payload (the bytes after the 16-byte chunk header).
pub fn parse_sheet(p: &[u8]) -> FormatResult<SpriteSheet> {
    let name = name_at(p, 8)?;
    let ntex = byte(p, 16)? as usize;
    let mut o = 17;
    let mut textures = Vec::with_capacity(ntex);
    for _ in 0..ntex {
        let mut t = [0u8; 16];
        t.copy_from_slice(slice(p, o, 16)?);
        textures.push(t);
        o += 16;
    }
    let nspr = u16_at(p, o)? as usize;
    o += 2;
    let mut sprites = Vec::with_capacity(nspr.min(4096));
    for _ in 0..nspr {
        let nq = byte(p, o)? as usize;
        o += 1;
        let mut quads = Vec::with_capacity(nq);
        for _ in 0..nq {
            let q = slice(p, o, QUAD_BYTES)?;
            let s = |k: usize| i16_at(q, 2 * k);
            let mut colors = [[0u8; 4]; 4];
            for (i, c) in colors.iter_mut().enumerate() {
                c.copy_from_slice(&q[25 + 4 * i..29 + 4 * i]);
            }
            let mut flags = [0u8; 4];
            flags.copy_from_slice(&q[41..45]);
            let mut texture = [0u8; 16];
            texture.copy_from_slice(&q[45..61]);
            quads.push(Quad {
                verts: [
                    (s(0)?, s(1)?),
                    (s(2)?, s(3)?),
                    (s(4)?, s(5)?),
                    (s(6)?, s(7)?),
                ],
                w: s(8)?,
                h: s(9)?,
                u: s(10)?,
                v: s(11)?,
                pad: q[24],
                colors,
                flags,
                texture,
            });
            o += QUAD_BYTES;
        }
        sprites.push(quads);
    }
    if o > p.len() || p.len() - o > MAX_TAIL {
        return Err(bad("sheet: parse does not end at the record length"));
    }
    Ok(SpriteSheet {
        name,
        textures,
        sprites,
    })
}

/// Every menu layout and sprite sheet in one container, in record order.
/// Any malformed 0x30/0x31 record fails the whole container.
pub fn read_container(bytes: &[u8]) -> FormatResult<(Vec<MenuLayout>, Vec<SpriteSheet>)> {
    let mut menus = Vec::new();
    let mut sheets = Vec::new();
    for r in crate::rom::walk_chunks_raw_tags(bytes)? {
        let p = &bytes[r.payload_at()..r.offset + r.region()];
        match r.declared & 0x7f {
            MENU_TYPE => menus.push(parse_menu(p)?),
            SHEET_TYPE => sheets.push(parse_sheet(p)?),
            _ => {}
        }
    }
    Ok((menus, sheets))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn element(
        flags: u16,
        xy: (i16, i16),
        nav: [u8; 12],
        refs: &[(u16, u16, &str, &str)],
    ) -> Vec<u8> {
        let mut b = Vec::new();
        for v in [flags as i16, xy.0, xy.1, 0, 0, 88, 16, 0, -3, 0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&nav);
        for (slot, sprite, cat, sheet) in refs {
            b.extend_from_slice(&slot.to_le_bytes());
            b.extend_from_slice(&sprite.to_le_bytes());
            b.extend_from_slice(&name(cat));
            b.extend_from_slice(&name(sheet));
        }
        b.extend_from_slice(b"-1\0-1\0");
        while b.len() % 4 != 0 {
            b.push(0);
        }
        b
    }

    fn sample_menu() -> Vec<u8> {
        let mut p = vec![0u8; 32];
        p[8..16].copy_from_slice(&name("testmenu"));
        p[16] = 1;
        p[17] = 2;
        let mut root_nav = [0u8; 12];
        root_nav[0] = 2;
        p.extend(element(
            0x50,
            (32, 32),
            root_nav,
            &[(0, 7, "menu", "comwin"), (6, 0, "anc", "anc_s")],
        ));
        p.extend([0u8; 8]);
        p.extend(element(
            0x40,
            (16, 6),
            [0, 2, 2, 2, 2, 1, 1, 1, 0, 2, 2, 0],
            &[(0, 112, "menu", "windowps")],
        ));
        p.extend(element(
            0x40,
            (16, 22),
            [0, 1, 1, 1, 1, 2, 2, 1, 0, 2, 2, 0],
            &[(0, 113, "menu", "windowps")],
        ));
        p.extend([0u8; 4]);
        p
    }

    #[test]
    fn parses_a_menu_and_its_geometry() {
        let m = parse_menu(&sample_menu()).unwrap();
        assert_eq!(name_str(&m.name), "testmenu");
        assert_eq!(m.elements.len(), 3);
        assert_eq!(m.anchor(2), Some((48, 54)));
        assert_eq!(m.rect(1), Some((48, 35, 88, 16)));
        assert_eq!(m.cursor_sheet().map(name_str), Some("anc_s"));
        let e = &m.elements[1];
        assert_eq!(e.link(Dir::Down), Some(2));
        assert_eq!(e.link(Dir::Right), Some(1));
        assert_eq!(e.sprite(0).unwrap().sprite, 112);
        assert!(e.sprite(4).is_none());
    }

    #[test]
    fn rejects_malformed_menus() {
        let good = sample_menu();
        // Truncation anywhere fails.
        for cut in [10, 40, 70, good.len() - 30] {
            assert!(parse_menu(&good[..cut]).is_err(), "cut {cut}");
        }
        // A trailing tail longer than MAX_TAIL fails.
        let mut long = good.clone();
        long.extend([0u8; MAX_TAIL + 4]);
        assert!(parse_menu(&long).is_err());
        // Zero element flags fail.
        let mut bad = good.clone();
        bad[32] = 0;
        assert!(parse_menu(&bad).is_err());
        // A reference count that overruns into the strings fails.
        let mut bad = good;
        bad[32 + 20] = 5;
        assert!(parse_menu(&bad).is_err());
    }

    #[test]
    fn parses_a_sheet_and_rejects_truncation() {
        let mut p = vec![0u8; 16];
        p[8..16].copy_from_slice(&name("lobbywin"));
        p.push(1);
        p.extend(b"texture lobbywin");
        p.extend(1u16.to_le_bytes());
        p.push(1);
        for v in [0i16, 0, 10, 0, 0, 5, 10, 5, 10, 5, 2, 3] {
            p.extend(v.to_le_bytes());
        }
        p.push(0);
        p.extend([0x80u8; 16]);
        p.extend([0, 0, 2, 0]);
        p.extend(b"texture lobbywin");
        let s = parse_sheet(&p).unwrap();
        let q = &s.sprites[0][0];
        assert_eq!(q.texture_name(), "lobbywin");
        assert_eq!(q.bounds(), (0, 0, 10, 5));
        assert_eq!((q.w, q.h, q.u, q.v), (10, 5, 2, 3));
        assert_eq!(q.flags, [0, 0, 2, 0]);
        assert!(parse_sheet(&p[..p.len() - 1]).is_err());
    }

    /// Owned-data check; runs only with FFXI_DATA_DIR set.
    #[test]
    fn owned_lobby_layouts_parse_exactly() {
        let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
            return;
        };
        let read = |rel: &str| {
            let b = std::fs::read(std::path::Path::new(&root).join(rel)).unwrap();
            read_container(&b).unwrap()
        };
        let mut total = 0;
        for rel in ["ROM/0/1.DAT", "ROM/0/2.DAT", "ROM/119/51.DAT"] {
            total += read(rel).0.len();
        }
        let (menus, sheets) = read("ROM/119/50.DAT");
        total += menus.len();
        assert!(total > 800, "{total} menus");
        let find = |n: &str| menus.iter().find(|m| name_str(&m.name) == n).unwrap();

        let race = find("chmkrace");
        assert_eq!(race.elements.len(), 11);
        assert_eq!(race.cursor_sheet().map(name_str), Some("anc_s"));
        let e = &race.elements[1];
        assert_eq!((e.x, e.y, e.w, e.h), (16, 6, 88, 16));
        assert_eq!(
            (
                e.sprite(0).unwrap().sprite,
                name_str(&e.sprite(0).unwrap().sheet)
            ),
            (112, "windowps")
        );
        // The side arrows are not focusable.
        assert_eq!(race.elements[9].link(Dir::Up), None);

        // Lobby main: Select, Create, Delete, Config, Back in nav order 1-2-3-5-4.
        let lobby = find("loby2win");
        let mut order = vec![1u8];
        while order.len() < 5 {
            let next = lobby.elements[*order.last().unwrap() as usize]
                .link(Dir::Down)
                .unwrap();
            order.push(next);
        }
        assert_eq!(order, [1, 2, 3, 5, 4]);
        assert_eq!(lobby.elements[1].sprite(4).unwrap().sprite, 127);

        let lw = sheets
            .iter()
            .find(|s| name_str(&s.name) == "lobbywin")
            .unwrap();
        assert_eq!(lw.sprites.len(), 229);
    }
}
