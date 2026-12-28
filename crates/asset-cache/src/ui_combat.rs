//! Combat presentation caches from the owned client data.
//!
//! - [`BattleMessages`]: the English battle-message table `ROM/27/72.DAT`
//!   (1024 entries, decoded from its XOR envelope). The viewer renders its chat
//!   log combat lines with these templates (`FFXI_UI_BATTLEMSG`). re768:
//!   version 2 also carries the owned status names (`ROM/180/102.DAT`, slot
//!   55725) of the monster TP move statuses, which the status-name codes of
//!   the status lines read; a version 1 cache still decodes (no names).
//!   re778: version 3 carries the same table with the names of re778's
//!   three new statuses (7 petrification, 37 Stoneskin, 41 Shell) too; a
//!   version 2 cache still decodes with its 21 names (those three statuses'
//!   lines then keep the authored text).
//!   re919: version 4 carries the owned crafting text too ([`CraftText`]):
//!   the nine craft skill names (`ROM/27/66.DAT`, skill ids 48 fishing ..
//!   56 cooking, "leatherworking" for Leathercraft) and the eight synthesis
//!   system lines (the system message table `ROM/165/72.DAT`, rows 9-16:
//!   "Synthesis canceled. ..." / "Synthesis failed. ..."), and the result
//!   lines of the client message table `ROM/27/76.DAT` (160 "You
//!   synthesized <n> <item>.", 164 "<A> <item> was lost.", 169 "You
//!   obtained <n> <item>.") as [`CraftText::results`] templates; a version
//!   3 cache still decodes without them (the log keeps the authored text).
//!   Version 5 also carries the raw rows of the client message table
//!   (`ROM/27/76.DAT`, the system messages 0x053 names) for
//!   [`SYSTEM_MESSAGES`] and the in-text names of [`COMBAT_SKILLS`]
//!   (`ROM/27/66.DAT`); a version 4 cache still decodes without them (the
//!   skill-up lines and those notices keep the engine's text). The same
//!   version 5 form later also carries the status names of
//!   [`LOG_STATUSES`] (buffs, job abilities, weapon-skill effects) and
//!   the system rows 16, 18 and 208 (an enemy's drop); a version 5 cache
//!   baked before them decodes without them.
//!   Version 6 also carries the alter egos' lines of the client's Trust
//!   message table ([`TRUST_SLOT`]): each Trust's called, fell and
//!   released rows ([`TrustLine`]), which message 711 shows. A version 5
//!   cache still decodes without them (those lines keep the engine's
//!   text), and a cache without them keeps its version 5 form.
//! - [`NameColours`]: the `menu ncol` (25 name colours) and `menu hpcol`
//!   (4 HP number colours) sheets of the in-game menu set `ROM/119/51.DAT`
//!   (`FFXI_UI_NAMECOL`). Bytes are RGBA with 0x80 = full intensity. Since
//!   version 2 it also carries the target cursor (`menu anc_l`: six frames of
//!   the `anc` texture, turned to point down, 20 x 32) and the damage-number
//!   glyphs (`menu dmgnum`: 22 rectangles of the `font` texture: digits 0-9,
//!   "Miss!", small digits and a small "Miss!"). Texel bytes are stored as
//!   decoded; their alpha uses the same 0x80 = opaque convention.
//!
//! Neither cache lets the viewer read the install.
use formats::battle_message;
use std::{fs::File, io::Read, path::Path};
use world_core::area::fingerprint;

/// The file-table slots of the sources ([`read_slot`]): the same on every
/// client so far, while the folders they resolve to may move.
pub const MESSAGES_SLOT: usize = 7027;
pub const COLOURS_SLOT: usize = 39542;
/// Message ids the engine's chat log and notices use; each must expand
/// with the handled codes.
pub const USED_MESSAGES: [u16; 88] = [
    1, 2, 3, 4, 6, 7, 8, 9, 15, 16, 24, 25, 28, 29, 30, 31, 32, 33, 34, 38, 42, 44, 49, 50, 53, 67,
    69, 70, 75, 78, 83, 85, 94, 97, 100, 101, 102, 119, 123, 125, 126, 155, 160, 163, 185, 188,
    192, 196, 203, 204, 230, 252, 253, 264, 288, 289, 290, 291, 292, 293, 294, 295, 296, 297, 298,
    299, 300, 301, 324, 327, 352, 354, 356, 371, 372, 451, 452, 521, 529, 532, 536, 560, 700, 711,
    717, 718, 719, 735,
];
/// re768: the status lines of monster TP moves: 242 (`<user> uses <skill>.
/// <target> is <status>.`), 186 (`… gains the effect of <status>.`), 277
/// (`<target> is <status>.`, a following target) and 206 (`<target>'s
/// <status> effect wears off.`), LandSandBoat's SKILL_ENFEEB_IS,
/// SKILL_GAIN_EFFECT and EFFECT_WEARS_OFF ids.
pub const STATUS_MESSAGES: [u16; 4] = [186, 206, 242, 277];
/// re768: the owned status name table.
pub const STATUS_SLOT: usize = 55725;
/// The statuses besides the monster TP moves' whose owned names the log
/// uses (LandSandBoat's `xi.effect` ids, `data/status_effects.yaml`): the
/// enhancing spells' (230 "gains the effect of"), the job abilities' (206
/// when one is cancelled) and the retail weapon skills' added effects
/// (277). A cache baked before them lacks their names; their lines keep
/// the engine's text.
pub const LOG_STATUSES: [u16; 110] = [
    12, 31, 33, 36, 37, 39, 40, 41, 42, 43, 45, 56, 57, 58, 59, 60, 61, 78, 94, 95, 96, 97, 98, 99,
    100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 112, 131, 146, 167, 168, 277, 278,
    279, 280, 281, 282, 286, 298, 404, //
    // What used items and enchantments give (`world_core::item_uses`).
    32, 34, 35, 38, 69, 70, 71, 80, 81, 82, 83, 84, 85, 86, 88, 89, 90, 91, 113, 116, 162, 169, 170,
    176, 249, //
    // The effects of `world_core::job_kit`.
    187, 188, 362, 363, 366, 367, 370, 375, 401, 402, 410, 411, 412, 413, 414, 415, 416, 582, 583,
    599, 619, 621, 178, 179, 180, 181, 182, 183, 184, 185, 274, 288, 407, 432, 581,
];
const MAX_STATUS_NAME: usize = 64;
const MAX_STATUSES: usize = 256;
pub const NAME_COLOURS: usize = 25;
pub const HP_COLOURS: usize = 4;
const MAX_ENTRY: usize = 1024;
const MAX_MESSAGES: usize = 1024 * 1024;
const MAX_COLOURS: usize = 512 * 1024;
/// `menu anc_l` frames and their drawn size (turned 90 degrees).
pub const CURSOR_FRAMES: usize = 6;
pub const CURSOR_W: usize = 20;
pub const CURSOR_H: usize = 32;
const CURSOR_BYTES: usize = CURSOR_W * CURSOR_H * 4;
/// `menu dmgnum` glyphs: 0-9 = digits, 10 = "Miss!" (the ':' glyph).
pub const DIGIT_GLYPHS: usize = 22;
pub const MISS_GLYPH: usize = 10;
const MAX_GLYPH_TEXELS: u8 = 128;
const MESSAGES_VERSION: u32 = 6;
const COLOURS_VERSION: u32 = 2;
const MESSAGES_MAGIC: &[u8; 8] = b"FFXIBTLM";
const COLOURS_MAGIC: &[u8; 8] = b"FFXINCOL";

fn message_rules() -> u64 {
    fingerprint(b"owned-battle-messages-v1:rom27-72:xor80-envelope:1024-offset-table:decoded-entry-bytes:used-ids-render-checked")
}
fn message_rules_v2() -> u64 {
    fingerprint(b"owned-battle-messages-v2:v1-plus-status-names-rom180-102-two-string-rows-noun-predicate-re768")
}
fn message_rules_v3() -> u64 {
    fingerprint(b"owned-battle-messages-v3:v2-plus-status-names-7-37-41-re778")
}
fn message_rules_v4() -> u64 {
    fingerprint(b"owned-battle-messages-v4:v3-plus-craft-skill-names-rom27-66-ids-48-56-and-synthesis-lines-rom165-72-rows-9-16-re919")
}
fn message_rules_v5() -> u64 {
    fingerprint(b"owned-battle-messages-v5:v4-plus-system-message-rows-rom27-76-by-id-raw-bytes")
}
fn message_rules_v6() -> u64 {
    fingerprint(b"owned-battle-messages-v6:v5-plus-trust-message-rows-slot-55693-by-spell-and-offset-raw-bytes")
}
fn colour_rules() -> u64 {
    fingerprint(b"owned-name-colours-v2:rom119-51:sheet-ncol-25:sheet-hpcol-4:first-quad-uniform-vertex-rgba-0x80-full:sheet-anc_l-6-frames-texture-anc-64-bc2-32x20-turned-to-20x32-pointing-down:sheet-dmgnum-22-glyphs-texture-font-256-bc2-raw-texel-rects")
}

/// Splits a sealed payload, checking extent, checksum, magic, version and rules.
fn open<'a>(
    b: &'a [u8],
    max: usize,
    magic: &[u8; 8],
    version: u32,
    rules: u64,
) -> Option<&'a [u8]> {
    if b.len() > max || b.len() < 28 {
        return None;
    }
    let (body, sum) = b.split_at(b.len() - 8);
    (fingerprint(body).to_le_bytes() == sum
        && &body[..8] == magic
        && body[8..12] == version.to_le_bytes()
        && body[12..20] == rules.to_le_bytes())
    .then_some(&body[20..])
}
fn seal(magic: &[u8; 8], version: u32, rules: u64, payload: &[u8]) -> Vec<u8> {
    let mut b = Vec::with_capacity(payload.len() + 28);
    b.extend(magic);
    b.extend(version.to_le_bytes());
    b.extend(rules.to_le_bytes());
    b.extend(payload);
    b.extend(fingerprint(&b).to_le_bytes());
    b
}
fn read_bounded(path: &Path, max: usize, what: &str) -> Result<Vec<u8>, String> {
    let mut b = Vec::new();
    File::open(path)
        .map_err(|e| format!("Open {what} cache: {e}"))?
        .take(max as u64 + 1)
        .read_to_end(&mut b)
        .map_err(|e| format!("Read bounded {what} cache: {e}"))?;
    Ok(b)
}

/// re768: one owned status name row (slot 55725, `ROM/180/102.DAT`): the
/// noun ("sleep") and the predicate ("asleep") the status-name codes of the
/// battle messages take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusName {
    pub id: u16,
    pub noun: Vec<u8>,
    pub predicate: Vec<u8>,
}

/// re919: the owned skill-name table (128 entries, skill id = entry).
pub const SKILL_SLOT: usize = 7021;
/// re919: the owned English system message table (`d_msg`, one string
/// per row; rows 9-16 are the synthesis lines).
pub const SYSTEM_SLOT: usize = 55648;
/// re919: the craft skill ids (48 fishing .. 56 cooking).
pub const CRAFT_SKILLS: std::ops::RangeInclusive<usize> = 48..=56;
/// re919: the synthesis rows of [`SYSTEM_SLOT`].
pub const SYNTHESIS_ROWS: std::ops::RangeInclusive<usize> = 9..=16;
/// re919: the client message table (the zone-dialog envelope).
pub const RESULT_SLOT: usize = 7031;

/// The install's file at `slot` (through its file tables).
pub fn read_slot(root: &Path, slot: usize) -> Result<Vec<u8>, String> {
    let tables = formats::ftable::FileTables::open(root).map_err(|e| e.to_string())?;
    let file = tables
        .resolve(slot)
        .ok_or_else(|| format!("the install does not resolve slot {slot}"))?;
    let path = formats::ftable::FileTables::path_for(root, &file);
    std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
}
/// The system message ids (rows of [`RESULT_SLOT`], the numbers a
/// server's system message 0x053 carries; LandSandBoat's `MsgStd` names
/// them) the engine's notices and log use, in id order: 16 an item found
/// on a defeated enemy, 18 an item obtained from the pool, 180 an item
/// thrown away, 208 an item not obtained (a full bag), 220 one of that
/// item only, 298 the most alter egos called, 299 that alter ego already
/// called, 300 no Trust magic while holding enmity. A cache baked before
/// 16, 18 and 208 were added lacks them (those lines keep the engine's
/// text).
pub const SYSTEM_MESSAGES: [u16; 8] = [16, 18, 180, 208, 220, 298, 299, 300];
const MAX_SYSTEM_ROW: usize = 512;
/// The client's English Trust message table (`d_msg`, one string per row):
/// page `p` of an alter ego holds its lines at rows `100 * p + offset`
/// (the page of each Trust: `world_core::trust::message_page`). Battle
/// message 711 shows a row ("(<alter ego>) <line>"), which the server
/// sends when an alter ego is called, falls or is released.
pub const TRUST_SLOT: usize = 55693;
/// The offsets of the rows version 6 carries for each Trust: called (1),
/// fell (9) and released (11) (LandSandBoat's `xi.trust.messageOffset`).
pub const TRUST_OFFSETS: [u8; 3] = [
    world_core::trust::MESSAGE_CALLED,
    world_core::trust::MESSAGE_FELL,
    world_core::trust::MESSAGE_RELEASED,
];
const MAX_TRUST_LINES: usize = 1024;

/// One alter ego's line of the Trust message table: the Trust's spell id,
/// the line's offset on its page ([`TRUST_OFFSETS`]) and the row's raw
/// bytes (the client's text encoding).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrustLine {
    pub spell: u16,
    pub offset: u8,
    pub text: Vec<u8>,
}

/// The [`TRUST_OFFSETS`] rows of every Trust with a page, from the Trust
/// message table, in (spell, offset) order. A row this install lacks, or
/// holds empty or as a placeholder ("."), is left out (its line keeps the
/// engine's text); a table of another shape is an error.
pub fn convert_trust_lines(table: &[u8]) -> Result<Vec<TrustLine>, String> {
    let file = formats::message::MessageTable::decode(table)
        .map_err(|e| format!("trust messages: {e}"))?;
    let mut lines = Vec::new();
    let mut missing = 0;
    for t in world_core::trust::trusts() {
        let Some(page) = world_core::trust::message_page(t.spell) else {
            continue;
        };
        for offset in TRUST_OFFSETS {
            let row = usize::from(page) * 100 + usize::from(offset);
            match file.strings(row).as_deref() {
                Some([text]) if text.len() > 1 && text.len() <= MAX_SYSTEM_ROW => {
                    lines.push(TrustLine {
                        spell: t.spell,
                        offset,
                        text: text.to_vec(),
                    })
                }
                _ => missing += 1,
            }
        }
    }
    if missing > 0 {
        eprintln!(
            "{}",
            formats::client_profile::compat_line(
                "trust message",
                &format!("{missing} rows"),
                formats::client_profile::CompatStatus::Degraded,
                "not in this client's Trust message table; those lines keep the engine's text",
            )
        );
    }
    if lines.is_empty() {
        return Err("trust messages: none of the alter egos' rows".into());
    }
    lines.sort_by_key(|l| (l.spell, l.offset));
    Ok(lines)
}
/// The combat and magic skill ids whose in-text names (the skill-name
/// table, [`SKILL_SLOT`]: "great sword", "parrying") version 5 carries,
/// for the skill-up lines 38 / 53.
pub const COMBAT_SKILLS: [u16; 33] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 25, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38,
    39, 40, 41, 42, 43, 44, 45,
];
/// re919: its synthesized (160; 161-163 are the same text for the high
/// quality grades), lost (164) and obtained (169) rows.
pub const RESULT_ROWS: [usize; 3] = [160, 164, 169];
/// Template markers in [`CraftText::results`]: the count, the item name
/// and the item's article (lower / capitalised).
pub const MARK_COUNT: &str = "\x01n";
pub const MARK_ITEM: &str = "\x01i";
pub const MARK_ARTICLE: &str = "\x01a";
pub const MARK_ARTICLE_CAP: &str = "\x01A";

/// re919: one owned result row as a template ([`MARK_COUNT`] ..), reading
/// only the codes these rows use: `1F c` style, `01 05 04 <slot>` the
/// count, `01 09 2A <count slot> <item slot>` the item by count, `01 05 27
/// <slot>` the item, `01 01 01` its article and `7F 80 01` capitalising it.
/// Reading of the owned rows: LIKELY (the codes' arguments match the
/// slots the rows' neighbours use).
fn result_template(raw: &[u8]) -> Result<String, String> {
    let bad = || "result row: unexpected code".to_string();
    let mut out = String::new();
    let mut at = 0;
    let mut cap = false;
    while at < raw.len() {
        match raw[at] {
            0 => break,
            0x1f => at += 2,
            0x7f if raw.get(at + 1..at + 3) == Some(&[0x80, 0x01]) => {
                cap = true;
                at += 3;
            }
            0x01 => {
                let len = usize::from(*raw.get(at + 1).ok_or_else(bad)?);
                let seg = raw.get(at + 2..at + 2 + len).ok_or_else(bad)?;
                match seg {
                    [0x01] => out.push_str(if cap { MARK_ARTICLE_CAP } else { MARK_ARTICLE }),
                    [0x04, 0x82, _, 0x80, 0x80] => out.push_str(MARK_COUNT),
                    [0x2a, 0x82, _, 0x80, 0x80, 0x82, _, 0x80, 0x80]
                    | [0x27, 0x82, _, 0x80, 0x80] => out.push_str(MARK_ITEM),
                    _ => return Err(bad()),
                }
                cap = false;
                at += 2 + len;
            }
            c if (0x20..0x7f).contains(&c) => {
                out.push(c as char);
                at += 1;
            }
            _ => return Err(bad()),
        }
    }
    Ok(out)
}
const MAX_CRAFT_TEXT: usize = 160;

/// re919: the owned crafting text (version 4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CraftText {
    /// The in-text skill names of [`CRAFT_SKILLS`] ("woodworking").
    pub names: Vec<Vec<u8>>,
    /// The system lines of [`SYNTHESIS_ROWS`]: 9 bad recipe, 10 and 11
    /// failed (crystal lost), 12 interrupted, 13 skill too low, 14
    /// canceled, 15 too many materials, 16 rare item held.
    pub lines: Vec<Vec<u8>>,
    /// The templates of [`RESULT_ROWS`] (synthesized, lost, obtained).
    pub results: Vec<Vec<u8>>,
}

impl CraftText {
    fn validate(&self) -> bool {
        self.names.len() == CRAFT_SKILLS.count()
            && self.lines.len() == SYNTHESIS_ROWS.count()
            && self.results.len() == RESULT_ROWS.len()
            && self
                .names
                .iter()
                .chain(&self.lines)
                .chain(&self.results)
                .all(|t| !t.is_empty() && t.len() <= MAX_CRAFT_TEXT && t.is_ascii())
            && self.results.iter().all(|t| {
                t.windows(MARK_ITEM.len())
                    .any(|w| w == MARK_ITEM.as_bytes())
            })
    }
    /// A result line: `row` of [`RESULT_ROWS`] with `count` of `item`
    /// (the count shown as the template has it; the article from the
    /// name's first letter).
    pub fn result(&self, row: usize, count: u32, item: &str) -> Option<String> {
        let i = RESULT_ROWS.iter().position(|r| *r == row)?;
        let t = std::str::from_utf8(self.results.get(i)?).ok()?;
        let an = item
            .chars()
            .next()
            .is_some_and(|c| "aeiouAEIOU".contains(c));
        Some(
            t.replace(MARK_COUNT, &count.to_string())
                .replace(MARK_ITEM, item)
                .replace(MARK_ARTICLE_CAP, if an { "An" } else { "A" })
                .replace(MARK_ARTICLE, if an { "an" } else { "a" }),
        )
    }
    /// The owned name of craft skill `skill` (48..=56).
    pub fn name(&self, skill: usize) -> Option<&str> {
        let i = skill.checked_sub(*CRAFT_SKILLS.start())?;
        std::str::from_utf8(self.names.get(i)?).ok()
    }
    /// The owned system line of row `row` (9..=16).
    pub fn line(&self, row: usize) -> Option<&str> {
        let i = row.checked_sub(*SYNTHESIS_ROWS.start())?;
        std::str::from_utf8(self.lines.get(i)?).ok()
    }
}

/// re919: the owned crafting text from the skill-name table and the
/// system message table.
pub fn convert_craft_text(
    skills: &[u8],
    system: &[u8],
    results: &[u8],
) -> Result<CraftText, String> {
    let entries = battle_message::decode_any(skills).map_err(|e| format!("skill names: {e}"))?;
    let trim = |b: &[u8]| -> Vec<u8> {
        let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
        b[..end].to_vec()
    };
    let names = CRAFT_SKILLS
        .map(|i| {
            entries
                .get(i)
                .map(|e| trim(e))
                .ok_or_else(|| format!("skill name {i} missing"))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let table =
        formats::message::MessageTable::decode(system).map_err(|e| format!("system lines: {e}"))?;
    let lines = SYNTHESIS_ROWS
        .map(|row| match table.strings(row).as_deref() {
            Some([one]) => Ok(one.to_vec()),
            _ => Err(format!("system line {row}: not a one-string row")),
        })
        .collect::<Result<Vec<_>, String>>()?;
    let file = formats::event::text::MessageFile::parse(results)
        .map_err(|e| format!("result lines: {e}"))?;
    let results = RESULT_ROWS
        .iter()
        .map(|row| {
            let raw = file
                .get(*row)
                .ok_or_else(|| format!("result line {row} missing"))?;
            result_template(raw).map(String::into_bytes)
        })
        .collect::<Result<Vec<_>, String>>()?;
    let text = CraftText {
        names,
        lines,
        results,
    };
    if !text.validate() {
        return Err("crafting text: unexpected names or lines".into());
    }
    Ok(text)
}

/// The in-text names of [`COMBAT_SKILLS`] from the skill-name table; a
/// placeholder or missing row is left out (its lines keep the engine's
/// name).
pub fn convert_skill_names(skills: &[u8]) -> Result<Vec<(u16, Vec<u8>)>, String> {
    let entries = battle_message::decode_any(skills).map_err(|e| format!("skill names: {e}"))?;
    Ok(COMBAT_SKILLS
        .iter()
        .filter_map(|id| {
            let e = entries.get(usize::from(*id))?;
            let end = e.iter().position(|c| *c == 0).unwrap_or(e.len());
            let name = &e[..end];
            (!name.is_empty()
                && !name.starts_with(b"(")
                && name.len() <= MAX_CRAFT_TEXT
                && name.is_ascii())
            .then(|| (*id, name.to_vec()))
        })
        .collect())
}

/// The rows of [`SYSTEM_MESSAGES`] from the client message table, raw (the
/// log renders them with the battle-message codes). A row this install
/// lacks or leaves empty is left out, with a `compat` line; its text stays
/// the engine's.
pub fn convert_system_rows(table: &[u8]) -> Result<Vec<(u16, Vec<u8>)>, String> {
    let file = formats::event::text::MessageFile::parse(table)
        .map_err(|e| format!("system messages: {e}"))?;
    let mut rows = Vec::new();
    for id in SYSTEM_MESSAGES {
        match file.get(id as usize) {
            Some(raw) if !raw.is_empty() && raw.len() <= MAX_SYSTEM_ROW => {
                rows.push((id, raw.to_vec()))
            }
            _ => eprintln!(
                "{}",
                formats::client_profile::compat_line(
                    "system message",
                    &id.to_string(),
                    formats::client_profile::CompatStatus::Degraded,
                    "not in this client's message table; the engine's text is shown",
                )
            ),
        }
    }
    if rows.is_empty() {
        return Err("system messages: none of the used rows".into());
    }
    Ok(rows)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BattleMessages {
    /// Decoded entry bytes in table order.
    pub entries: Vec<Vec<u8>>,
    /// re768: the owned names of [`status_ids`] (version 2; empty in a
    /// version 1 cache, whose status lines keep the authored text).
    pub statuses: Vec<StatusName>,
    /// re919: the owned crafting text (version 4; `None` before it).
    pub crafting: Option<CraftText>,
    /// The raw rows of the client message table (`ROM/27/76.DAT`, the
    /// system messages a server's 0x053 names by number) for the ids of
    /// [`SYSTEM_MESSAGES`] this install holds, in id order (version 5;
    /// empty before it, when the log keeps the engine's text).
    pub system: Vec<(u16, Vec<u8>)>,
    /// The in-text names of [`COMBAT_SKILLS`] this install holds, in id
    /// order (version 5).
    pub skills: Vec<(u16, Vec<u8>)>,
    /// The alter egos' lines of the Trust message table ([`TrustLine`]),
    /// in (spell, offset) order (version 6; empty before it, when those
    /// lines keep the engine's text).
    pub trust: Vec<TrustLine>,
}

/// re778: the status ids whose owned names a version 3 (and later) cache
/// holds: the statuses of monster TP moves
/// (`world_core::monster_skills::Status`) and [`LOG_STATUSES`], in id
/// order. A cache baked before [`LOG_STATUSES`] holds only the first set
/// (any subset is valid).
pub fn status_ids() -> Vec<u16> {
    let mut ids = monster_status_ids();
    ids.extend(LOG_STATUSES);
    ids.sort_unstable();
    ids.dedup();
    ids
}
/// The statuses of monster TP moves alone (re778's set), in id order.
fn monster_status_ids() -> Vec<u16> {
    let mut ids: Vec<u16> = world_core::monster_skills::Status::ALL
        .iter()
        .map(|s| s.id())
        .collect();
    ids.sort_unstable();
    ids
}
/// re778: the statuses re778 added (a version 2 cache has no names for
/// them).
pub const STATUS_IDS_V3: [u16; 3] = [7, 37, 41];
/// The monster moves' later ailments (no cache version held them alone).
const STATUS_IDS_LATER: [u16; 8] = [9, 12, 13, 14, 16, 28, 31, 144];
/// re768: the status ids a version 2 cache holds (re768's 21, frozen).
pub fn status_ids_v2() -> Vec<u16> {
    monster_status_ids()
        .into_iter()
        .filter(|id| !STATUS_IDS_V3.contains(id) && !STATUS_IDS_LATER.contains(id))
        .collect()
}

impl BattleMessages {
    pub fn validate(&self) -> Result<(), String> {
        // A used template this client words otherwise is not an error: its
        // lines keep the engine's text (`unsupported`, reported at bake).
        if !(battle_message::ENTRIES..=battle_message::MAX_ENTRIES).contains(&self.entries.len())
            || self.entries.iter().any(|e| e.len() > MAX_ENTRY)
        {
            return Err("Invalid battle messages: count or entry bound.".into());
        }
        // The names of some or all of [`status_ids`], in id order (a
        // client without a name row leaves that status out).
        let known = status_ids();
        if !self.statuses.is_empty()
            && (self.statuses.windows(2).any(|p| p[0].id >= p[1].id)
                || self.statuses.iter().any(|s| !known.contains(&s.id))
                || self.statuses.iter().any(|s| {
                    [&s.noun, &s.predicate]
                        .iter()
                        .any(|t| t.is_empty() || t.len() > MAX_STATUS_NAME || !t.is_ascii())
                }))
        {
            return Err(
                "Invalid battle messages: status names are not of the selected set.".into(),
            );
        }
        if self
            .crafting
            .as_ref()
            .is_some_and(|c| !c.validate() || self.statuses.is_empty())
        {
            return Err("Invalid battle messages: crafting text.".into());
        }
        // Some or all of [`SYSTEM_MESSAGES`], in id order, only beside the
        // crafting text (version 5).
        if !self.skills.is_empty()
            && (self.system.is_empty()
                || self.skills.windows(2).any(|p| p[0].0 >= p[1].0)
                || self.skills.iter().any(|(id, name)| {
                    !COMBAT_SKILLS.contains(id)
                        || name.is_empty()
                        || name.len() > MAX_CRAFT_TEXT
                        || !name.is_ascii()
                }))
        {
            return Err("Invalid battle messages: skill names.".into());
        }
        if !self.system.is_empty()
            && (self.crafting.is_none()
                || self.system.windows(2).any(|p| p[0].0 >= p[1].0)
                || self.system.iter().any(|(id, row)| {
                    !SYSTEM_MESSAGES.contains(id) || row.is_empty() || row.len() > MAX_SYSTEM_ROW
                }))
        {
            return Err("Invalid battle messages: system rows.".into());
        }
        // Version 6: only beside the system rows.
        if !self.trust.is_empty()
            && (self.system.is_empty()
                || self.trust.len() > MAX_TRUST_LINES
                || self
                    .trust
                    .windows(2)
                    .any(|p| (p[0].spell, p[0].offset) >= (p[1].spell, p[1].offset))
                || self.trust.iter().any(|l| {
                    world_core::trust::get(l.spell).is_none()
                        || !TRUST_OFFSETS.contains(&l.offset)
                        || l.text.is_empty()
                        || l.text.len() > MAX_SYSTEM_ROW
                }))
        {
            return Err("Invalid battle messages: trust lines.".into());
        }
        Ok(())
    }
    /// The used message ids whose templates do not expand on this client
    /// (their lines keep the engine's own text).
    pub fn unsupported(&self) -> Vec<u16> {
        USED_MESSAGES
            .iter()
            .chain(STATUS_MESSAGES.iter())
            .copied()
            .filter(|id| !self.entry(*id).is_some_and(battle_message::supported))
            .collect()
    }
    pub fn entry(&self, id: u16) -> Option<&[u8]> {
        self.entries.get(id as usize).map(Vec::as_slice)
    }
    /// The owned in-text name of combat or magic skill `id`.
    pub fn skill(&self, id: u16) -> Option<&str> {
        self.skills
            .iter()
            .find(|(i, _)| *i == id)
            .and_then(|(_, n)| std::str::from_utf8(n).ok())
    }
    /// The raw row of system message `id` ([`SYSTEM_MESSAGES`]).
    pub fn system(&self, id: u16) -> Option<&[u8]> {
        self.system
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, row)| row.as_slice())
    }
    /// The raw row of Trust `spell`'s line `offset` ([`TRUST_OFFSETS`]).
    pub fn trust_line(&self, spell: u16, offset: u8) -> Option<&[u8]> {
        self.trust
            .iter()
            .find(|l| l.spell == spell && l.offset == offset)
            .map(|l| l.text.as_slice())
    }
    /// re768: the owned noun and predicate of status `id`.
    pub fn status(&self, id: u16) -> Option<(&str, &str)> {
        let s = self.statuses.iter().find(|s| s.id == id)?;
        Some((
            std::str::from_utf8(&s.noun).ok()?,
            std::str::from_utf8(&s.predicate).ok()?,
        ))
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut p = Vec::new();
        p.extend((self.entries.len() as u32).to_le_bytes());
        for e in &self.entries {
            p.extend((e.len() as u16).to_le_bytes());
            p.extend(e);
        }
        // A cache without status names keeps its version 1 form byte for
        // byte.
        let (version, rules) = if self.statuses.is_empty() {
            (1, message_rules())
        } else {
            p.extend((self.statuses.len() as u32).to_le_bytes());
            for s in &self.statuses {
                p.extend(s.id.to_le_bytes());
                for t in [&s.noun, &s.predicate] {
                    p.push(t.len() as u8);
                    p.extend(t);
                }
            }
            if let Some(c) = &self.crafting {
                for t in c.names.iter().chain(&c.lines).chain(&c.results) {
                    p.push(t.len() as u8);
                    p.extend(t);
                }
                // A cache without system rows keeps its version 4 form.
                if self.system.is_empty() {
                    (4, message_rules_v4())
                } else {
                    p.extend((self.system.len() as u16).to_le_bytes());
                    for (id, row) in &self.system {
                        p.extend(id.to_le_bytes());
                        p.extend((row.len() as u16).to_le_bytes());
                        p.extend(row);
                    }
                    p.extend((self.skills.len() as u16).to_le_bytes());
                    for (id, name) in &self.skills {
                        p.extend(id.to_le_bytes());
                        p.push(name.len() as u8);
                        p.extend(name);
                    }
                    // A cache without Trust lines keeps its version 5 form.
                    if self.trust.is_empty() {
                        (5, message_rules_v5())
                    } else {
                        p.extend((self.trust.len() as u16).to_le_bytes());
                        for l in &self.trust {
                            p.extend(l.spell.to_le_bytes());
                            p.push(l.offset);
                            p.extend((l.text.len() as u16).to_le_bytes());
                            p.extend(&l.text);
                        }
                        (MESSAGES_VERSION, message_rules_v6())
                    }
                }
            } else if self.statuses.len() == status_ids_v2().len() {
                (2, message_rules_v2())
            } else {
                (3, message_rules_v3())
            }
        };
        let b = seal(MESSAGES_MAGIC, version, rules, &p);
        if b.len() > MAX_MESSAGES {
            return Err("Battle message cache exceeds its size bound.".into());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "Invalid battle message cache extent/header/rules/checksum.".to_string();
        // re778: version 1 (no names), 2 (re768's 21) or 3 (all).
        // re919: version 4 adds the crafting text.
        // Version 5 adds the system rows, version 6 the Trust lines.
        let (p, names, crafted, systemed, trusted) = [
            (1, message_rules(), None, false, false, false),
            (
                2,
                message_rules_v2(),
                Some(status_ids_v2()),
                false,
                false,
                false,
            ),
            (
                3,
                message_rules_v3(),
                Some(status_ids()),
                false,
                false,
                false,
            ),
            (
                4,
                message_rules_v4(),
                Some(status_ids()),
                true,
                false,
                false,
            ),
            (5, message_rules_v5(), Some(status_ids()), true, true, false),
            (
                MESSAGES_VERSION,
                message_rules_v6(),
                Some(status_ids()),
                true,
                true,
                true,
            ),
        ]
        .into_iter()
        .find_map(|(version, rules, names, crafted, systemed, trusted)| {
            open(b, MAX_MESSAGES, MESSAGES_MAGIC, version, rules)
                .map(|p| (p, names, crafted, systemed, trusted))
        })
        .ok_or_else(bad)?;
        let v2 = names.is_some();
        let mut at = 0;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let v = p.get(at..at + n).ok_or_else(bad)?;
            at += n;
            Ok(v)
        };
        let count = u32::from_le_bytes(take(4)?.try_into().unwrap()) as usize;
        if !(battle_message::ENTRIES..=battle_message::MAX_ENTRIES).contains(&count) {
            return Err(bad());
        }
        let mut entries = Vec::with_capacity(count);
        for _ in 0..count {
            let n = u16::from_le_bytes(take(2)?.try_into().unwrap()) as usize;
            if n > MAX_ENTRY {
                return Err(bad());
            }
            entries.push(take(n)?.to_vec());
        }
        let mut statuses = Vec::new();
        if v2 {
            let n = u32::from_le_bytes(take(4)?.try_into().unwrap()) as usize;
            if n == 0 || n > MAX_STATUSES {
                return Err(bad());
            }
            for _ in 0..n {
                let id = u16::from_le_bytes(take(2)?.try_into().unwrap());
                let mut text = || -> Result<Vec<u8>, String> {
                    let len = take(1)?[0] as usize;
                    Ok(take(len)?.to_vec())
                };
                let noun = text()?;
                let predicate = text()?;
                statuses.push(StatusName {
                    id,
                    noun,
                    predicate,
                });
            }
        }
        let mut crafting = None;
        if crafted {
            let mut text = || -> Result<Vec<u8>, String> {
                let len = take(1)?[0] as usize;
                Ok(take(len)?.to_vec())
            };
            let names = (0..CRAFT_SKILLS.count())
                .map(|_| text())
                .collect::<Result<Vec<_>, _>>()?;
            let lines = (0..SYNTHESIS_ROWS.count())
                .map(|_| text())
                .collect::<Result<Vec<_>, _>>()?;
            let results = (0..RESULT_ROWS.len())
                .map(|_| text())
                .collect::<Result<Vec<_>, _>>()?;
            crafting = Some(CraftText {
                names,
                lines,
                results,
            });
        }
        let mut system = Vec::new();
        if systemed {
            let n = u16::from_le_bytes(take(2)?.try_into().unwrap()) as usize;
            if n == 0 || n > SYSTEM_MESSAGES.len() {
                return Err(bad());
            }
            for _ in 0..n {
                let id = u16::from_le_bytes(take(2)?.try_into().unwrap());
                let len = u16::from_le_bytes(take(2)?.try_into().unwrap()) as usize;
                if len > MAX_SYSTEM_ROW {
                    return Err(bad());
                }
                system.push((id, take(len)?.to_vec()));
            }
        }
        let mut skills = Vec::new();
        if systemed {
            let n = u16::from_le_bytes(take(2)?.try_into().unwrap()) as usize;
            if n > COMBAT_SKILLS.len() {
                return Err(bad());
            }
            for _ in 0..n {
                let id = u16::from_le_bytes(take(2)?.try_into().unwrap());
                let len = take(1)?[0] as usize;
                skills.push((id, take(len)?.to_vec()));
            }
        }
        let mut trust = Vec::new();
        if trusted {
            let n = u16::from_le_bytes(take(2)?.try_into().unwrap()) as usize;
            if n == 0 || n > MAX_TRUST_LINES {
                return Err(bad());
            }
            for _ in 0..n {
                let spell = u16::from_le_bytes(take(2)?.try_into().unwrap());
                let offset = take(1)?[0];
                let len = u16::from_le_bytes(take(2)?.try_into().unwrap()) as usize;
                if len > MAX_SYSTEM_ROW {
                    return Err(bad());
                }
                trust.push(TrustLine {
                    spell,
                    offset,
                    text: take(len)?.to_vec(),
                });
            }
        }
        if at != p.len() {
            return Err(bad());
        }
        // Some or all of the version's statuses, in id order: `validate`.
        let messages = Self {
            entries,
            statuses,
            crafting,
            system,
            skills,
            trust,
        };
        messages.validate()?;
        Ok(messages)
    }
}

pub fn convert_messages(source: &[u8]) -> Result<BattleMessages, String> {
    let entries = battle_message::decode(source).map_err(|e| e.to_string())?;
    let messages = BattleMessages {
        entries,
        statuses: Vec::new(),
        crafting: None,
        system: Vec::new(),
        skills: Vec::new(),
        trust: Vec::new(),
    };
    messages.validate()?;
    Ok(messages)
}
/// re768: [`convert_messages`] with the owned status names of
/// [`status_ids`] from [`STATUS_SLOT`] (re778: version 3). A status whose
/// row is not a noun and a predicate on this client is left out, with a
/// `compat` row; its lines keep the engine's text.
pub fn convert_messages_with_statuses(
    source: &[u8],
    status_names: &[u8],
) -> Result<BattleMessages, String> {
    let mut messages = convert_messages(source)?;
    let table = formats::message::MessageTable::decode(status_names)
        .map_err(|e| format!("status names: {e}"))?;
    for id in status_ids() {
        let Some([noun, predicate]) =
            table
                .strings(id as usize)
                .as_deref()
                .and_then(|row| match row {
                    [noun, predicate] => Some([*noun, *predicate]),
                    _ => None,
                })
        else {
            eprintln!(
                "{}",
                formats::client_profile::compat_line(
                    "status name",
                    &id.to_string(),
                    formats::client_profile::CompatStatus::Degraded,
                    "not a noun and a predicate on this client; its lines keep the engine's text",
                )
            );
            continue;
        };
        messages.statuses.push(StatusName {
            id,
            noun: noun.to_vec(),
            predicate: predicate.to_vec(),
        });
    }
    messages.validate()?;
    Ok(messages)
}
pub fn read_messages(path: &Path) -> Result<BattleMessages, String> {
    BattleMessages::decode(&read_bounded(path, MAX_MESSAGES, "battle message")?)
}
pub fn write_messages(path: &Path, messages: &BattleMessages) -> Result<(), String> {
    crate::area::write_payload(path, &messages.encode()?)
}

/// One `menu dmgnum` glyph: its drawn size in menu units and its texels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Glyph {
    /// Drawn width and height (menu units).
    pub screen: (u8, u8),
    /// Texel rectangle width and height.
    pub size: (u8, u8),
    /// RGBA texels, row-major, `size.0 * size.1 * 4` bytes.
    pub rgba: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameColours {
    /// `menu ncol` RGBA, 0x80 = 1.0.
    pub names: Vec<[u8; 4]>,
    /// `menu hpcol` RGBA, 0x80 = 1.0.
    pub hp: Vec<[u8; 4]>,
    /// `menu anc_l` frames, each [`CURSOR_W`] x [`CURSOR_H`] RGBA pointing down.
    pub cursor: Vec<Vec<u8>>,
    /// `menu dmgnum` glyphs.
    pub digits: Vec<Glyph>,
}

impl NameColours {
    pub fn validate(&self) -> Result<(), String> {
        if self.names.len() != NAME_COLOURS
            || self.hp.len() != HP_COLOURS
            || self
                .names
                .iter()
                .chain(&self.hp)
                .any(|c| c.iter().any(|v| *v > 0x80))
        {
            return Err("Invalid name colours: counts or intensities.".into());
        }
        if self.cursor.len() != CURSOR_FRAMES
            || self.cursor.iter().any(|f| f.len() != CURSOR_BYTES)
            || self.digits.len() != DIGIT_GLYPHS
            || self.digits.iter().any(|g| {
                [g.screen.0, g.screen.1, g.size.0, g.size.1]
                    .iter()
                    .any(|v| *v == 0 || *v > MAX_GLYPH_TEXELS)
                    || g.rgba.len() != usize::from(g.size.0) * usize::from(g.size.1) * 4
            })
        {
            return Err("Invalid combat art: cursor frames or damage glyphs.".into());
        }
        Ok(())
    }
    /// 8-bit RGB of the HP number colour for `percent` (0..=100): below 25
    /// red (3), below 50 orange (2), below 75 yellow (1), else white (0).
    pub fn hp_rgb(&self, percent: u32) -> [u8; 3] {
        let c = self.hp[hp_colour_index(percent)].map(full);
        [c[0], c[1], c[2]]
    }
    /// 8-bit RGBA of a name colour (0x80 doubled to 255).
    pub fn name_rgba(&self, index: usize) -> Option<[u8; 4]> {
        self.names.get(index).map(|c| c.map(full))
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        let mut p = vec![self.names.len() as u8, self.hp.len() as u8];
        for c in self.names.iter().chain(&self.hp) {
            p.extend(c);
        }
        p.push(self.cursor.len() as u8);
        for f in &self.cursor {
            p.extend(f);
        }
        p.push(self.digits.len() as u8);
        for g in &self.digits {
            p.extend([g.screen.0, g.screen.1, g.size.0, g.size.1]);
            p.extend(&g.rgba);
        }
        let b = seal(COLOURS_MAGIC, COLOURS_VERSION, colour_rules(), &p);
        if b.len() > MAX_COLOURS {
            return Err("Name colour cache exceeds its size bound.".into());
        }
        Ok(b)
    }
    pub fn decode(b: &[u8]) -> Result<Self, String> {
        let bad = || "Invalid name colour cache extent/header/rules/checksum.".to_string();
        let p = open(
            b,
            MAX_COLOURS,
            COLOURS_MAGIC,
            COLOURS_VERSION,
            colour_rules(),
        )
        .ok_or_else(bad)?;
        let mut at = 0;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let v = p.get(at..at + n).ok_or_else(bad)?;
            at += n;
            Ok(v)
        };
        let counts = take(2)?;
        let (n, h) = (counts[0] as usize, counts[1] as usize);
        let quads: Vec<[u8; 4]> = take(4 * (n + h))?.as_chunks::<4>().0.to_vec();
        let (names, hp) = quads.split_at(n);
        let (names, hp) = (names.to_vec(), hp.to_vec());
        let frames = take(1)?[0] as usize;
        if frames != CURSOR_FRAMES {
            return Err(bad());
        }
        let cursor = (0..frames)
            .map(|_| take(CURSOR_BYTES).map(<[u8]>::to_vec))
            .collect::<Result<Vec<_>, _>>()?;
        let glyphs = take(1)?[0] as usize;
        if glyphs != DIGIT_GLYPHS {
            return Err(bad());
        }
        let mut digits = Vec::with_capacity(glyphs);
        for _ in 0..glyphs {
            let d = take(4)?;
            let (screen, size) = ((d[0], d[1]), (d[2], d[3]));
            let rgba = take(usize::from(size.0) * usize::from(size.1) * 4)?.to_vec();
            digits.push(Glyph { screen, size, rgba });
        }
        if at != p.len() {
            return Err(bad());
        }
        let colours = Self {
            names,
            hp,
            cursor,
            digits,
        };
        colours.validate()?;
        Ok(colours)
    }
}

/// The `menu hpcol` entry for an HP percent: < 25 red (3), 25..49 orange
/// (2), 50..74 yellow (1), >= 75 white (0).
pub fn hp_colour_index(percent: u32) -> usize {
    match percent {
        0..25 => 3,
        25..50 => 2,
        50..75 => 1,
        _ => 0,
    }
}

/// A 0x80 = 1.0 channel as 8-bit.
pub fn full(v: u8) -> u8 {
    (u16::from(v) * 2).min(255) as u8
}

/// The single texture named `name` (second 8 bytes) of the menu set.
fn texture<'a>(
    source: &'a [u8],
    name: &str,
    size: u32,
) -> Result<formats::texture::Texture<'a>, String> {
    let mut found = None;
    for r in formats::rom::walk_chunks(source).map_err(|e| e.to_string())? {
        let p = &source[r.payload_at()..r.offset + r.region()];
        if p.first() != Some(&0xa1)
            || p.get(1..17).is_none_or(|n| {
                !n[..8].eq_ignore_ascii_case(&formats::menu_layout::name(name))
                    || n[8..] != formats::menu_layout::name(name)
            })
        {
            continue;
        }
        if found.is_some() {
            return Err(format!("menu set has two {name} textures"));
        }
        let t = formats::texture::parse(p).map_err(|e| e.to_string())?;
        if (t.width, t.height, t.compression) != (size, size, formats::texture::Compression::Bc2) {
            return Err(format!("{name}: unexpected texture size or compression"));
        }
        found = Some(t);
    }
    found.ok_or(format!("menu set has no {name} texture"))
}

/// A texel rectangle of a decoded square texture, or `None` past its edge.
fn rect(rgba: &[u8], side: usize, (u, v, w, h): (usize, usize, usize, usize)) -> Option<Vec<u8>> {
    if u + w > side || v + h > side {
        return None;
    }
    let mut out = Vec::with_capacity(w * h * 4);
    for y in v..v + h {
        out.extend(&rgba[(y * side + u) * 4..(y * side + u + w) * 4]);
    }
    Some(out)
}

/// One `anc_l` frame: the 32 x 20 texel rectangle turned so its top edge is
/// the right side and its left edge the top (screen quad TL (10,-32),
/// TR (10,0), BL (-10,-32), BR (-10,0)): a 20 x 32 hand pointing down.
pub fn turn_cursor(texels: &[u8]) -> Vec<u8> {
    let mut out = vec![0; CURSOR_BYTES];
    for py in 0..CURSOR_H {
        for px in 0..CURSOR_W {
            let (u, v) = (py, CURSOR_W - 1 - px);
            let from = (v * CURSOR_H + u) * 4;
            out[(py * CURSOR_W + px) * 4..][..4].copy_from_slice(&texels[from..from + 4]);
        }
    }
    out
}

/// Reads `ncol`, `hpcol`, the `anc_l` cursor and the `dmgnum` glyphs from the
/// owned in-game menu set.
pub fn convert_colours(source: &[u8]) -> Result<NameColours, String> {
    let (_, sheets) = formats::menu_layout::read_container(source).map_err(|e| e.to_string())?;
    let find = |name: &str| {
        sheets
            .iter()
            .find(|s| formats::menu_layout::name_str(&s.name) == name)
            .ok_or(format!("menu set has no {name} sheet"))
    };
    let anc = texture(source, "anc", 64)?.decode_rgba();
    let cursor = find("anc_l")?
        .sprites
        .iter()
        .map(|s| match s.as_slice() {
            [q] if q.texture_name() == "anc"
                && q.verts == [(10, -32), (10, 0), (-10, -32), (-10, 0)]
                && (q.w, q.h) == (CURSOR_H as i16, CURSOR_W as i16)
                && q.u >= 0
                && q.v >= 0 =>
            {
                rect(&anc, 64, (q.u as usize, q.v as usize, CURSOR_H, CURSOR_W))
                    .map(|t| turn_cursor(&t))
                    .ok_or("anc_l: frame outside the anc texture".to_string())
            }
            _ => Err("anc_l: frame is not one turned 32 x 20 anc quad".into()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let font = texture(source, "font", 256)?.decode_rgba();
    let digits = find("dmgnum")?
        .sprites
        .iter()
        .map(|s| match s.as_slice() {
            [q] if q.texture_name() == "font"
                && q.verts[0] == (0, 0)
                && q.verts[1] == (q.verts[3].0, 0)
                && q.verts[2] == (0, q.verts[3].1)
                && [q.verts[3].0, q.verts[3].1, q.w, q.h]
                    .iter()
                    .all(|v| (1..=i16::from(MAX_GLYPH_TEXELS)).contains(v))
                && q.u >= 0
                && q.v >= 0 =>
            {
                let (w, h) = (q.w as usize, q.h as usize);
                Ok(Glyph {
                    screen: (q.verts[3].0 as u8, q.verts[3].1 as u8),
                    size: (w as u8, h as u8),
                    rgba: rect(&font, 256, (q.u as usize, q.v as usize, w, h))
                        .ok_or("dmgnum: glyph outside the font texture")?,
                })
            }
            _ => Err("dmgnum: glyph is not one upright font quad".to_string()),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let sheet = |name: &str, count: usize| -> Result<Vec<[u8; 4]>, String> {
        let s = find(name)?;
        let v: Vec<[u8; 4]> = s
            .sprites
            .iter()
            .take(count)
            .map(|q| {
                let q = q.first().ok_or(format!("{name}: sprite without quad"))?;
                if q.colors.iter().any(|c| *c != q.colors[0]) {
                    return Err(format!("{name}: non-uniform vertex colours"));
                }
                Ok(q.colors[0])
            })
            .collect::<Result<_, String>>()?;
        if v.len() != count {
            return Err(format!("{name}: {} of {count} colours", v.len()));
        }
        Ok(v)
    };
    let colours = NameColours {
        names: sheet("ncol", NAME_COLOURS)?,
        hp: sheet("hpcol", HP_COLOURS)?,
        cursor,
        digits,
    };
    colours.validate()?;
    Ok(colours)
}
pub fn read_colours(path: &Path) -> Result<NameColours, String> {
    NameColours::decode(&read_bounded(path, MAX_COLOURS, "name colour")?)
}
pub fn write_colours(path: &Path, colours: &NameColours) -> Result<(), String> {
    crate::area::write_payload(path, &colours.encode()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn messages() -> BattleMessages {
        let mut entries = vec![b"plain text\x07".to_vec(); battle_message::ENTRIES];
        entries[1] = b"\x01\x01\x10 hits \x01\x01\x11 for \x12\x01.\x7f\x31\x00\x07".to_vec();
        BattleMessages {
            entries,
            statuses: Vec::new(),
            crafting: None,
            system: Vec::new(),
            skills: Vec::new(),
            trust: Vec::new(),
        }
    }

    /// re919: a version 4 cache carries the crafting text and round-trips;
    /// a version 3 one still decodes without it.
    #[test]
    fn crafting_text_rides_in_version_four() {
        let mut m = messages();
        m.statuses = status_ids()
            .into_iter()
            .map(|id| StatusName {
                id,
                noun: format!("s{id}").into_bytes(),
                predicate: format!("is s{id}").into_bytes(),
            })
            .collect();
        let v3 = m.encode().unwrap();
        assert_eq!(v3[8..12], 3u32.to_le_bytes());
        assert_eq!(BattleMessages::decode(&v3).unwrap().crafting, None);
        m.crafting = Some(CraftText {
            names: CRAFT_SKILLS
                .map(|i| format!("craft{i}").into_bytes())
                .collect(),
            lines: SYNTHESIS_ROWS
                .map(|i| format!("line {i}.").into_bytes())
                .collect(),
            results: RESULT_ROWS
                .iter()
                .map(|i| format!("r{i} {MARK_COUNT} {MARK_ARTICLE} {MARK_ITEM}.").into_bytes())
                .collect(),
        });
        let v4 = m.encode().unwrap();
        assert_eq!(v4[8..12], 4u32.to_le_bytes());
        let back = BattleMessages::decode(&v4).unwrap();
        assert_eq!(back, m);
        let c = back.crafting.unwrap();
        assert_eq!(c.name(53), Some("craft53"));
        assert_eq!(c.line(10), Some("line 10."));
        assert_eq!(c.name(47), None);
        assert_eq!(
            c.result(164, 2, "Ash Log").as_deref(),
            Some("r164 2 an Ash Log.")
        );
        assert_eq!(c.result(165, 2, "Ash Log"), None);
        // Crafting text without the status names is refused.
        let mut bad = m.clone();
        bad.statuses.clear();
        assert!(bad.encode().is_err());
        let mut bad = m.clone();
        bad.crafting.as_mut().unwrap().lines.pop();
        assert!(bad.encode().is_err());
        // Version 5: the system rows ride after the crafting text.
        m.system = vec![
            (180, b"\x1f{Thrown.\x7f1\x00\x07".to_vec()),
            (220, b"One.\x00\x07".to_vec()),
        ];
        let v5 = m.encode().unwrap();
        assert_eq!(v5[8..12], 5u32.to_le_bytes());
        let back = BattleMessages::decode(&v5).unwrap();
        assert_eq!(back, m);
        m.skills = vec![(3, b"sword".to_vec()), (29, b"evasion".to_vec())];
        let back = BattleMessages::decode(&m.encode().unwrap()).unwrap();
        assert_eq!(back.skill(29), Some("evasion"));
        assert_eq!(back.skill(13), None);
        let mut b = m.clone();
        b.skills = vec![(13, b"x".to_vec())];
        assert!(b.encode().is_err());
        let back = BattleMessages::decode(&m.encode().unwrap()).unwrap();
        assert_eq!(back.system(220), Some(&b"One.\x00\x07"[..]));
        assert_eq!(back.system(39), None);
        // Out of order, outside the list, or without crafting text: refused.
        for bad in [
            vec![(220, b"a".to_vec()), (180, b"b".to_vec())],
            vec![(37, b"a".to_vec())],
            vec![(38, Vec::new())],
        ] {
            let mut b = m.clone();
            b.system = bad;
            assert!(b.encode().is_err());
        }
        let mut b = m;
        b.crafting = None;
        assert!(b.encode().is_err());
    }

    /// The install-first pass: the log's status names ([`LOG_STATUSES`])
    /// and system rows 16, 18 and 208 ride in the same version 5 form; a
    /// version 5 cache baked before them (monster statuses only, five
    /// system rows) still decodes and simply lacks them.
    #[test]
    fn log_statuses_and_drop_rows_ride_in_version_five() {
        let crafting = CraftText {
            names: CRAFT_SKILLS.map(|i| format!("c{i}").into_bytes()).collect(),
            lines: SYNTHESIS_ROWS
                .map(|i| format!("l{i}").into_bytes())
                .collect(),
            results: RESULT_ROWS
                .iter()
                .map(|i| format!("r{i} {MARK_ITEM}").into_bytes())
                .collect(),
        };
        let named = |ids: Vec<u16>| -> Vec<StatusName> {
            ids.into_iter()
                .map(|id| StatusName {
                    id,
                    noun: format!("s{id}").into_bytes(),
                    predicate: format!("is s{id}").into_bytes(),
                })
                .collect()
        };
        let mut old = messages();
        old.statuses = named(monster_status_ids());
        old.crafting = Some(crafting);
        old.system = [180, 220, 298, 299, 300]
            .map(|id| (id, format!("x{id}").into_bytes()))
            .to_vec();
        let b = old.encode().unwrap();
        assert_eq!(b[8..12], 5u32.to_le_bytes());
        let back = BattleMessages::decode(&b).unwrap();
        assert_eq!(back.status(40), None);
        assert_eq!(back.system(16), None);
        assert_eq!(back.status(3), Some(("s3", "is s3")));
        let mut new = old;
        new.statuses = named(status_ids());
        new.system = SYSTEM_MESSAGES
            .map(|id| (id, format!("x{id}").into_bytes()))
            .to_vec();
        assert!(new.statuses.len() > 64 && new.statuses.len() <= MAX_STATUSES);
        let back = BattleMessages::decode(&new.encode().unwrap()).unwrap();
        assert_eq!(back, new);
        for id in LOG_STATUSES {
            assert_eq!(back.status(id).unwrap().0, format!("s{id}"));
        }
        assert_eq!(back.system(16), Some(&b"x16"[..]));
        assert_eq!(back.system(208), Some(&b"x208"[..]));
        // The log's statuses are LandSandBoat `xi.effect` ids, none twice.
        let mut once = LOG_STATUSES.to_vec();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), LOG_STATUSES.len());
        assert_eq!(status_ids().len(), {
            let mut all = monster_status_ids();
            all.extend(LOG_STATUSES);
            all.sort_unstable();
            all.dedup();
            all.len()
        });
    }

    /// Version 6: the alter egos' Trust lines ride after the skill names
    /// and round-trip; the same table without them keeps its version 5
    /// form (and a version 5 cache decodes without them); lines out of
    /// order, of an unknown Trust or offset, or without system rows are
    /// refused.
    #[test]
    fn trust_lines_ride_in_version_six() {
        let mut m = messages();
        m.statuses = status_ids()
            .into_iter()
            .map(|id| StatusName {
                id,
                noun: b"n".to_vec(),
                predicate: b"p".to_vec(),
            })
            .collect();
        m.crafting = Some(CraftText {
            names: CRAFT_SKILLS.map(|i| format!("c{i}").into_bytes()).collect(),
            lines: SYNTHESIS_ROWS
                .map(|i| format!("l{i}").into_bytes())
                .collect(),
            results: RESULT_ROWS
                .iter()
                .map(|i| format!("r{i} {MARK_ITEM}").into_bytes())
                .collect(),
        });
        m.system = vec![(180, b"x".to_vec())];
        let v5 = m.encode().unwrap();
        assert_eq!(v5[8..12], 5u32.to_le_bytes());
        assert!(BattleMessages::decode(&v5).unwrap().trust.is_empty());
        let line = |spell, offset, text: &[u8]| TrustLine {
            spell,
            offset,
            text: text.to_vec(),
        };
        m.trust = vec![
            line(896, 1, b"Called."),
            line(896, 11, b"Released."),
            line(898, 9, b"Fell."),
        ];
        let v6 = m.encode().unwrap();
        assert_eq!(v6[8..12], 6u32.to_le_bytes());
        let back = BattleMessages::decode(&v6).unwrap();
        assert_eq!(back, m);
        assert_eq!(back.trust_line(896, 11), Some(&b"Released."[..]));
        assert_eq!(back.trust_line(898, 1), None);
        for bad in [
            vec![line(898, 9, b"a"), line(896, 1, b"b")],
            vec![line(896, 1, b"a"), line(896, 1, b"b")],
            vec![line(895, 1, b"a")],
            vec![line(896, 2, b"a")],
            vec![line(896, 1, b"")],
        ] {
            let mut b = m.clone();
            b.trust = bad;
            assert!(b.encode().is_err());
        }
        let mut b = m;
        b.system.clear();
        b.skills.clear();
        assert!(b.encode().is_err());
    }

    /// The Trust message table (contract: any install at or above the
    /// minimum client) holds the called, fell and released lines of the
    /// first alter egos on their pages, as text without control codes.
    #[test]
    fn owned_trust_table_holds_the_alter_egos_lines() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let lines = convert_trust_lines(&read_slot(root.as_ref(), TRUST_SLOT).unwrap()).unwrap();
        for spell in [896, 897, 898, 899, 900, 901, 902, 903, 904] {
            for offset in TRUST_OFFSETS {
                let text = formats::event::text::plain(
                    lines
                        .iter()
                        .find(|l| l.spell == spell && l.offset == offset)
                        .map(|l| l.text.as_slice())
                        .unwrap_or_else(|| panic!("{spell} {offset}")),
                );
                assert!(
                    text.len() > 3 && !text.contains('\u{1}'),
                    "{spell} {offset}"
                );
            }
        }
        // A cache with them round-trips.
        let mut m = messages();
        m.statuses = status_ids()
            .into_iter()
            .map(|id| StatusName {
                id,
                noun: b"n".to_vec(),
                predicate: b"p".to_vec(),
            })
            .collect();
        m.crafting = Some(CraftText {
            names: CRAFT_SKILLS.map(|i| format!("c{i}").into_bytes()).collect(),
            lines: SYNTHESIS_ROWS
                .map(|i| format!("l{i}").into_bytes())
                .collect(),
            results: RESULT_ROWS
                .iter()
                .map(|i| format!("r{i} {MARK_ITEM}").into_bytes())
                .collect(),
        });
        m.system = vec![(180, b"x".to_vec())];
        m.trust = lines;
        assert_eq!(BattleMessages::decode(&m.encode().unwrap()).unwrap(), m);
    }

    /// re919 (owned): the craft skill names and the synthesis lines.
    #[test]
    fn owned_crafting_text_names_the_crafts_and_synthesis_lines() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let read = |slot: usize| read_slot(root.as_ref(), slot).unwrap();
        let c =
            convert_craft_text(&read(SKILL_SLOT), &read(SYSTEM_SLOT), &read(RESULT_SLOT)).unwrap();
        // The install's wording stays out of the tree: the checks are the
        // filled count, item and article, and how the lines relate.
        let made = c.result(160, 3, "Arrowwood Lumber").unwrap();
        let lost = c.result(164, 1, "Arrowwood Log").unwrap();
        let got = c.result(169, 2, "Lauan Lumber").unwrap();
        assert!(made.contains(" 3 Arrowwood Lumber"), "{made}");
        assert!(lost.starts_with("An Arrowwood Log "), "{lost}");
        assert!(got.contains(" 2 Lauan Lumber"), "{got}");
        for l in [&made, &lost, &got] {
            assert!(l.ends_with('.') && !l.contains('\u{1}'), "{l}");
        }
        assert_ne!(made.replace("3 Arrowwood", "2 Lauan"), got);
        let names: Vec<&str> = CRAFT_SKILLS.map(|i| c.name(i).unwrap()).collect();
        assert_eq!(
            names,
            [
                "fishing",
                "woodworking",
                "smithing",
                "goldsmithing",
                "clothcraft",
                "leatherworking",
                "bonecraft",
                "alchemy",
                "cooking"
            ]
        );
        // Rows 9, 13 and 16 open with one cancel sentence; 10 (a failure)
        // opens with another; each goes on with its own reason.
        let first = |row| {
            let l = c.line(row).unwrap();
            assert!(l.ends_with('.') && l.len() > 20, "{row}: {l}");
            l.split_once(". ").unwrap_or_else(|| panic!("{row}: {l}")).0
        };
        assert_eq!(first(9), first(13));
        assert_eq!(first(9), first(16));
        assert_ne!(first(9), first(10));
        let reasons: std::collections::BTreeSet<_> =
            [9, 10, 13, 16].map(|r| c.line(r).unwrap()).into();
        assert_eq!(reasons.len(), 4);
    }

    /// re768: a version 2 cache carries the selected status names and
    /// round-trips; version 1 stays byte for byte; a wrong set refuses.
    #[test]
    fn status_names_ride_in_version_two() {
        let v1 = messages().encode().unwrap();
        assert_eq!(v1[8..12], 1u32.to_le_bytes());
        let mut m = messages();
        m.statuses = status_ids()
            .into_iter()
            .map(|id| StatusName {
                id,
                noun: format!("s{id}").into_bytes(),
                predicate: format!("is s{id}").into_bytes(),
            })
            .collect();
        let b = m.encode().unwrap();
        assert_eq!(b[8..12], 3u32.to_le_bytes());
        let back = BattleMessages::decode(&b).unwrap();
        assert_eq!(back, m);
        assert_eq!(back.status(2), Some(("s2", "is s2")));
        assert_eq!(back.status(7), Some(("s7", "is s7")));
        // re778: re768's version 2 (its 21 names) still encodes and decodes
        // as version 2, without the new statuses' names.
        let mut v2 = m.clone();
        v2.statuses.retain(|s| status_ids_v2().contains(&s.id));
        assert_eq!(v2.statuses.len(), 21);
        let b2 = v2.encode().unwrap();
        assert_eq!(b2[8..12], 2u32.to_le_bytes());
        let back2 = BattleMessages::decode(&b2).unwrap();
        assert_eq!(back2, v2);
        assert_eq!(back2.status(7), None);
        assert_eq!(BattleMessages::decode(&v1).unwrap().status(2), None);
        // A client without a status's name row leaves that status out.
        let mut fewer = m.clone();
        let last = fewer.statuses.pop().unwrap().id;
        let back = BattleMessages::decode(&fewer.encode().unwrap()).unwrap();
        assert_eq!(
            (back.status(last), back.status(2)),
            (None, Some(("s2", "is s2")))
        );
        // Out of order or not of the set is refused.
        let mut bad = m.clone();
        bad.statuses.swap(0, 1);
        assert!(bad.encode().is_err());
        let mut bad = m.clone();
        bad.statuses[0].id = 9999;
        assert!(bad.encode().is_err());
        let mut bad = m;
        bad.statuses[0].noun.clear();
        assert!(bad.encode().is_err());
    }

    /// re768 (owned): the status names of the monster TP move statuses are
    /// two-string rows of slot 55725 (`ROM/180/102.DAT`); the status lines'
    /// templates render with them.
    #[test]
    fn owned_status_names_join_the_battle_messages() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::PathBuf::from(root);
        let read = |slot: usize| read_slot(root.as_ref(), slot).unwrap();
        let m = convert_messages_with_statuses(&read(MESSAGES_SLOT), &read(STATUS_SLOT)).unwrap();
        assert_eq!(m.status(2), Some(("sleep", "asleep")));
        assert_eq!(m.status(10), Some(("stun", "stunned")));
        assert_eq!(m.status(93), Some(("Defense Boost", "defense-boosted")));
        assert_eq!(m.status(141), Some(("MND Down", "afflicted with MND Down")));
        // re778: Baleful Gaze's, Bubble Curtain's and Metallic Body's.
        assert_eq!(m.status(7), Some(("petrification", "petrified")));
        assert_eq!(m.status(41), Some(("Shell", "Shell")));
        assert_eq!(m.status(37), Some(("Stoneskin", "Stoneskin")));
        let e = |name, article| battle_message::Entity {
            name,
            article,
            plural: false,
            female: false,
        };
        let (noun, predicate) = m.status(2).unwrap();
        let cx = battle_message::Context {
            actor: e("Mandragora", true),
            target: e("Aldric", false),
            params: [
                battle_message::Param::Name("Dream Flower"),
                battle_message::Param::Status(noun, predicate),
                battle_message::Param::None,
                battle_message::Param::None,
            ],
        };
        assert_eq!(
            battle_message::render(m.entry(242).unwrap(), &cx).unwrap(),
            ["The Mandragora uses Dream Flower.", "Aldric is asleep."]
        );
        let round = BattleMessages::decode(&m.encode().unwrap()).unwrap();
        assert_eq!(round, m);
    }

    #[test]
    fn battle_message_cache_round_trips_and_rejects_tampering() {
        let m = messages();
        let b = m.encode().unwrap();
        assert_eq!(BattleMessages::decode(&b).unwrap(), m);
        for at in [0, 9, 14, 20, 24, b.len() / 2, b.len() - 1] {
            let mut bad = b.clone();
            bad[at] ^= 1;
            assert!(BattleMessages::decode(&bad).is_err(), "byte {at}");
        }
        // A used template another client words otherwise is kept and
        // listed; its lines keep the engine's text.
        assert!(m.unsupported().is_empty());
        let mut unsupported = m.clone();
        unsupported.entries[6] = b"\x01\x05\x00".to_vec();
        assert_eq!(unsupported.unsupported(), [6]);
        let round = BattleMessages::decode(&unsupported.encode().unwrap()).unwrap();
        assert_eq!(round, unsupported);
        // A later client's appended entries are kept; fewer is refused.
        let mut longer = m.clone();
        longer.entries.push(b"later".to_vec());
        assert_eq!(
            BattleMessages::decode(&longer.encode().unwrap()).unwrap(),
            longer
        );
        let mut short = m;
        short.entries.pop();
        assert!(short.encode().is_err());
    }

    #[test]
    fn name_colour_cache_round_trips_and_rejects_tampering() {
        let c = NameColours {
            names: (0..NAME_COLOURS as u8)
                .map(|i| [i, 0x7f, 0x60, 0x7f])
                .collect(),
            hp: vec![
                [0x7f, 0x7f, 0x7f, 0x7f],
                [0x7f, 0x7f, 0x40, 0x7f],
                [0x7f, 0x60, 0x40, 0x7f],
                [0x7f, 0x40, 0x40, 0x7f],
            ],
            cursor: (0..CURSOR_FRAMES as u8)
                .map(|i| vec![i; CURSOR_BYTES])
                .collect(),
            digits: (0..DIGIT_GLYPHS as u8)
                .map(|i| Glyph {
                    screen: (10, 18),
                    size: (2, i + 1),
                    rgba: vec![i; 8 * (usize::from(i) + 1)],
                })
                .collect(),
        };
        let b = c.encode().unwrap();
        assert_eq!(NameColours::decode(&b).unwrap(), c);
        assert_eq!(c.name_rgba(5), Some([10, 254, 192, 254]));
        for at in [0, 9, 14, 20, 21, 130, b.len() / 2, b.len() - 9, b.len() - 1] {
            let mut bad = b.clone();
            bad[at] ^= 1;
            assert!(NameColours::decode(&bad).is_err(), "byte {at}");
        }
        assert!(NameColours::decode(&b[..b.len() - 1]).is_err());
        // HP thresholds: < 25 red, 25-49 orange, 50-74 yellow, >= 75 white.
        for (percent, index) in [
            (0, 3),
            (24, 3),
            (25, 2),
            (49, 2),
            (50, 1),
            (74, 1),
            (75, 0),
            (100, 0),
        ] {
            assert_eq!(hp_colour_index(percent), index, "{percent}%");
        }
        assert_eq!(c.hp_rgb(10), [254, 128, 128]);
        assert_eq!(c.hp_rgb(30), [254, 192, 128]);
        assert_eq!(c.hp_rgb(60), [254, 254, 128]);
        assert_eq!(c.hp_rgb(80), [254, 254, 254]);
        let mut bright = c.clone();
        bright.hp[0][0] = 0x81;
        assert!(bright.encode().is_err());
        let mut short = c.clone();
        short.cursor.pop();
        assert!(short.encode().is_err());
        let mut glyph = c;
        glyph.digits[3].rgba.pop();
        assert!(glyph.encode().is_err());
    }

    #[test]
    fn cursor_frame_turns_to_point_down() {
        // Texel (u, v) of the 32 x 20 rectangle holds u + 32 v.
        let texels: Vec<u8> = (0..20u32 * 32)
            .flat_map(|i| (i as u16).to_le_bytes().into_iter().chain([0, 0]))
            .collect();
        let out = turn_cursor(&texels);
        let at = |px: usize, py: usize| {
            u16::from_le_bytes([
                out[(py * CURSOR_W + px) * 4],
                out[(py * CURSOR_W + px) * 4 + 1],
            ])
        };
        // TL texel (0,0) -> screen (10,-32): right column, top row.
        assert_eq!(at(19, 0), 0);
        // TR texel (31,0) -> (10,0): right column, bottom row.
        assert_eq!(at(19, 31), 31);
        // BL texel (0,19) -> (-10,-32): left column, top row.
        assert_eq!(at(0, 0), 19 * 32);
        assert_eq!(at(0, 31), 19 * 32 + 31);
    }

    #[test]
    fn owned_sources_hold_the_spec_templates_and_colours() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = Path::new(&root);
        let m = convert_messages(&read_slot(root, MESSAGES_SLOT).unwrap()).unwrap();
        assert_eq!(BattleMessages::decode(&m.encode().unwrap()).unwrap(), m);
        let c = convert_colours(&read_slot(root, COLOURS_SLOT).unwrap()).unwrap();
        assert_eq!(c.names[4], [0x60, 0x7f, 0x60, 0x7f]);
        assert_eq!(c.names[6], [0x7f, 0x40, 0x40, 0x7f]);
        assert_eq!(c.hp[3], [0x7f, 0x40, 0x40, 0x7f]);
        assert_eq!(NameColours::decode(&c.encode().unwrap()).unwrap(), c);
        assert!(c.cursor.iter().all(|f| f.chunks(4).any(|p| p[3] > 0)));
        assert_eq!(c.digits[0].screen, (10, 18));
        assert_eq!(c.digits[MISS_GLYPH].screen, (34, 15));
        // The English UI set holds the same cursor and glyph art.
        let english = std::fs::read(root.join("ROM/176/75.DAT")).unwrap();
        let e = convert_colours(&english).unwrap();
        assert_eq!((e.cursor, e.digits), (c.cursor, c.digits));
    }
}
