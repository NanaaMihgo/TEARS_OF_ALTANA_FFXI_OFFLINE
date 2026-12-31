//! The character screens (Classic, owned field art) in the client's
//! arrangement for them: the status window on the left (`statuswi`), the
//! content window in the middle (`btlskill`), the command window on the
//! right (`statcom`, or `statcom2` for more commands) and the help line
//! (`helpwind`), each at its own place in the 512x448 design space.
//!
//! The client's windows give the frames, places, the status window's
//! field labels (HP, MP, TP, then STR to CHR, found at run time as its
//! small glyph quads gathered into lines, top to bottom), the command rows' positions and the
//! hand. Engine-authored (the client draws these windows' contents from
//! its own data): the values beside the status labels and the lines above
//! them; the attribute labels left out on pages that do not carry the
//! attributes, their rows then holding the page's lines; the content
//! window without its own title text, the page's name in gold in its
//! band, rows at the client's 16-unit line pitch with a value
//! right-aligned; the engine's commands as text on the command rows
//! (their pre-drawn labels hidden, the slot bars of unused rows left
//! out), a command the engine refuses grey and
//! without a target, Close as the last command; the engine's status and
//! notice on the help line.
use super::retail::{GOLD, GREY, WHITE};
use super::*;
use crate::field::FieldArt;
use crate::layout::{Menu, Quad, Transform, SLOT_NORMAL};

/// The records the board needs.
pub(super) const BOARD_RECORDS: [&str; 4] = ["statuswi", "btlskill", "statcom2", "helpwind"];
/// The client's text line pitch, and the text's inset in a window.
const LINE: i32 = 16;
const INSET: i32 = 8;
/// The hand's room left of a content row.
const HAND_ROOM: i32 = 22;
/// The status window's field labels: HP, MP, TP, then STR..CHR.
const VITALS: usize = 3;
const ATTRIBUTES: usize = 7;

/// A row of the middle window.
pub(super) struct BoardRow {
    pub label: String,
    pub value: String,
    pub tint: [f32; 4],
    /// The row's target (none: text only).
    pub hit: Option<Hit>,
}

impl BoardRow {
    pub(super) fn text(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: String::new(),
            tint: WHITE,
            hit: None,
        }
    }
}

/// One character screen.
pub(super) struct Board {
    /// The status window's lines: above its HP label, then in the rows
    /// the attributes leave free.
    pub info: Vec<(String, [f32; 4])>,
    /// HP, MP and TP beside the client's labels.
    pub vitals: [String; VITALS],
    /// STR..CHR beside the client's labels (none: those labels hidden).
    pub attributes: Option<Vec<String>>,
    /// The page's name in the middle window's band.
    pub title: String,
    pub rows: Vec<BoardRow>,
    /// The row under the hand (pages by the window's rows).
    pub selected: Option<usize>,
    /// More rows above and below than the engine sent (its own paging).
    pub more: (bool, bool),
    /// The commands: label, target, answers.
    pub commands: Vec<(String, Hit, bool)>,
    pub close: Hit,
    pub status: String,
    pub notice: Option<String>,
}

/// A content row's text width: the content window less its insets, the
/// hand's room and the page mark's.
pub(super) fn row_text_width(art: &FieldArt) -> i32 {
    art.menu("btlskill")
        .map_or(200, |m| m.rect(0).2 - 2 * INSET - HAND_ROOM - 8)
}

/// The rows of the content window below its title band.
pub(super) fn row_count(art: &FieldArt) -> usize {
    art.menu("btlskill").map_or(12, |m| {
        ((m.rect(0).3 - (LINE + INSET) - 4 - INSET) / LINE).max(1) as usize
    })
}

/// The model's HP, MP and TP as the status window shows them.
pub(super) fn vitals(m: &Model) -> [String; VITALS] {
    [
        format!("{}/{}", m.hp.0, m.hp.1),
        format!("{}/{}", m.mp.0, m.mp.1),
        m.tp.to_string(),
    ]
}

/// A quad's box relative to its sprite's anchor.
fn quad_box(q: &Quad) -> (i32, i32, i32, i32) {
    let xs = q.verts.map(|v| i32::from(v.0));
    let ys = q.verts.map(|v| i32::from(v.1));
    let (x0, x1) = (
        xs.into_iter().min().unwrap_or(0),
        xs.into_iter().max().unwrap_or(0),
    );
    let (y0, y1) = (
        ys.into_iter().min().unwrap_or(0),
        ys.into_iter().max().unwrap_or(0),
    );
    (x0, y0, x1 - x0, y1 - y0)
}

/// The root sprite's quads of `menu`.
fn root_quads(art: &FieldArt, menu: &Menu) -> Vec<Quad> {
    menu.elements
        .first()
        .and_then(|e| e.refs.iter().find(|r| r.slot == SLOT_NORMAL))
        .and_then(|r| art.layout.sheets.get(&r.sheet)?.get(r.sprite as usize))
        .cloned()
        .unwrap_or_default()
}

/// How far apart (in y) two glyphs of one label line may sit.
const LINE_SLOP: i32 = 3;

/// The label glyphs' boxes gathered into lines (the client draws a label
/// a glyph a quad), top to bottom, each the union of its glyphs.
fn label_lines(mut glyphs: Vec<(i32, i32, i32, i32)>) -> Vec<(i32, i32, i32, i32)> {
    glyphs.sort_by_key(|b| (b.1, b.0));
    let mut lines: Vec<(i32, i32, i32, i32)> = Vec::new();
    for (x, y, w, h) in glyphs {
        match lines.last_mut() {
            Some(l) if (y - l.1).abs() <= LINE_SLOP => {
                let (x0, y0) = (l.0.min(x), l.1.min(y));
                let (x1, y1) = ((l.0 + l.2).max(x + w), (l.1 + l.3).max(y + h));
                *l = (x0, y0, x1 - x0, y1 - y0);
            }
            _ => lines.push((x, y, w, h)),
        }
    }
    lines
}

/// Whether a quad is a text label: small, inside the window, below `below`
/// (the window's tab and band sit at its top).
fn label_quad(q: &Quad, w: i32, below: i32) -> bool {
    let (x, y, qw, qh) = quad_box(q);
    qw > 0 && qh > 0 && qh <= 16 && qw < w / 2 && x >= 0 && y >= below
}

impl GameHud {
    pub(super) fn board_ready(&self) -> bool {
        self.has_records(&BOARD_RECORDS)
    }

    pub(super) fn retail_board(&mut self, screen: (u32, u32), board: Board) {
        let Some(art) = self.field_art.clone() else {
            return;
        };
        self.dialogue = None;
        self.page = 0;
        self.pages = 1;
        self.board_info(&art, screen, &board);
        self.board_rows(&art, screen, &board);
        self.board_commands(&art, screen, &board.commands, board.close);
        let notice = board.notice.as_deref().filter(|n| *n != board.status);
        self.retail_help(&art, screen, &board.status, notice, None);
    }

    /// `name`'s root sprite without the quads `drop` names, over the
    /// player's theme; its bounds recorded.
    fn board_window(
        &mut self,
        art: &FieldArt,
        name: &str,
        screen: (u32, u32),
        drop: impl Fn(&Quad) -> bool,
    ) -> Option<Transform> {
        let menu = art.menu(name)?;
        let t = art.place(name, screen);
        self.theme_under(t, menu.rect(0));
        let kept: Vec<Quad> = root_quads(art, menu)
            .into_iter()
            .filter(|q| !drop(q))
            .collect();
        art.layout
            .paint_quads(&mut self.canvas, t, &kept, menu.anchor(0), [1.; 4]);
        let bounds = self.rect_px(t, menu.rect(0));
        self.bounds.push(bounds);
        Some(t)
    }

    fn board_info(&mut self, art: &FieldArt, screen: (u32, u32), board: &Board) {
        let Some(menu) = art.menu("statuswi") else {
            return;
        };
        let (x, y, w, h) = menu.rect(0);
        let anchor = menu.anchor(0);
        let labels = label_lines(
            root_quads(art, menu)
                .iter()
                .filter(|q| label_quad(q, w, INSET))
                .map(quad_box)
                .collect(),
        );
        // The client's ten field labels, else none used (all hidden).
        let fields = labels.len() == VITALS + ATTRIBUTES;
        let attributes = board.attributes.as_ref().filter(|_| fields);
        let shown = attributes.is_some();
        let hide = |q: &Quad| {
            if !label_quad(q, w, INSET) {
                return false;
            }
            if !fields {
                return true;
            }
            let b = quad_box(q);
            let k = labels
                .iter()
                .position(|l| (l.1 - b.1).abs() <= LINE_SLOP)
                .unwrap_or(0);
            k >= VITALS && !shown
        };
        let Some(t) = self.board_window(art, "statuswi", screen, hide) else {
            return;
        };
        let width = w - 2 * INSET;
        let right = x + w - INSET;
        // Where the lines go: above the first label, then (without the
        // attributes) from below TP.
        let top_end = if fields {
            anchor.1 + labels[0].1
        } else {
            y + h - INSET
        };
        let mut slots: Vec<i32> = (0..)
            .map(|k| y + INSET + LINE * k)
            .take_while(|ly| ly + LINE <= top_end)
            .collect();
        if fields {
            for (k, value) in board.vitals.iter().enumerate() {
                self.board_value(art, t, labels[k], anchor, right, value);
            }
            match attributes {
                Some(values) => {
                    for (k, value) in values.iter().take(ATTRIBUTES).enumerate() {
                        self.board_value(art, t, labels[VITALS + k], anchor, right, value);
                    }
                }
                None => {
                    let tp = labels[VITALS - 1];
                    let start = anchor.1 + tp.1 + tp.3 + 4;
                    slots.extend(
                        (0..)
                            .map(|k| start + LINE * k)
                            .take_while(|ly| ly + LINE <= y + h - INSET / 2),
                    );
                }
            }
        }
        for ((line, tint), ly) in board.info.iter().zip(slots) {
            let line = art.fit_ellipsis(line, width);
            self.owned_text(art, t, &line, (x + INSET, ly), *tint, width);
        }
    }

    /// A value right-aligned beside a status label, on its line.
    fn board_value(
        &mut self,
        art: &FieldArt,
        t: Transform,
        label: (i32, i32, i32, i32),
        anchor: (i32, i32),
        right: i32,
        value: &str,
    ) {
        // An attribute's value only ("STR 14" -> "14").
        let value = value
            .split_once(' ')
            .filter(|(name, _)| name.chars().all(|c| c.is_ascii_uppercase()))
            .map_or(value, |(_, v)| v);
        let left = anchor.0 + label.0 + label.2 + 4;
        let value = art.fit_ellipsis(value, right - left);
        let vw = art.text_width(&value);
        let ty = anchor.1 + label.1 + label.3 / 2 - 6;
        self.owned_text(art, t, &value, (right - vw, ty), WHITE, vw);
    }

    fn board_rows(&mut self, art: &FieldArt, screen: (u32, u32), board: &Board) {
        let Some(menu) = art.menu("btlskill") else {
            return;
        };
        let (x, y, w, h) = menu.rect(0);
        // Without the window's own title text (its band stays).
        let band = LINE + INSET;
        let Some(t) = self.board_window(art, "btlskill", screen, |q| {
            let (qx, qy, qw, qh) = quad_box(q);
            qh <= LINE && qw < w - 2 * INSET && qx > 0 && qy < band
        }) else {
            return;
        };
        let title = art.fit_ellipsis(&board.title, w - 2 * INSET);
        self.owned_text(art, t, &title, (x + INSET, y + 2), GOLD, w - 2 * INSET);
        let first = y + band + 4;
        let n = ((y + h - INSET - first) / LINE).max(1) as usize;
        let top = board.selected.map_or(0, |s| s / n * n);
        let left = x + INSET + HAND_ROOM;
        let right = x + w - INSET - 8;
        for (k, row) in board.rows.iter().skip(top).take(n).enumerate() {
            let ry = first + LINE * k as i32;
            // A long value keeps at most half the row (the label first).
            let value = art.fit_ellipsis(&row.value, (right - left) / 2);
            let value_w = art.text_width(&value);
            let gap = if value.is_empty() { 0 } else { 8 };
            let label = art.fit_ellipsis(&row.label, right - left - value_w - gap);
            self.owned_text(art, t, &label, (left, ry), row.tint, right - left);
            if !value.is_empty() {
                self.owned_text(art, t, &value, (right - value_w, ry), row.tint, value_w);
            }
            if board.selected == Some(top + k) && art.layout.sheets.contains_key("anc_s") {
                art.layout
                    .paint_sprite(&mut self.canvas, t, "anc_s", 0, (left - 2, ry - 1));
            }
            if let Some(hit) = row.hit {
                let r = self.rect_px(t, (x + INSET, ry, w - 2 * INSET, LINE));
                self.hits.push((r, hit));
            }
        }
        self.retail_page_marks(
            art,
            t,
            (x, first - 4, w, y + h - first + 4),
            (
                top > 0 || board.more.0,
                top + n < board.rows.len() || board.more.1,
            ),
        );
    }

    fn board_commands(
        &mut self,
        art: &FieldArt,
        screen: (u32, u32),
        commands: &[(String, Hit, bool)],
        close: Hit,
    ) {
        let rows_of = |m: &Menu| {
            let mut slots: Vec<usize> = (1..m.elements.len())
                .filter(|&i| m.rect(i).3 >= 12)
                .collect();
            // Top to bottom (the record lists them out of order; its small
            // title tab is not a row).
            slots.sort_by_key(|&i| (m.rect(i).1, m.rect(i).0));
            slots
        };
        // The six-row window when the commands fit it, else the twelve.
        let short = art
            .menu("statcom")
            .is_some_and(|m| commands.len() < rows_of(m).len());
        let name = if short { "statcom" } else { "statcom2" };
        let Some(menu) = art.menu(name) else {
            return;
        };
        let slots = rows_of(menu);
        let rows: Vec<(String, Hit, bool)> = commands
            .iter()
            .take(slots.len().saturating_sub(1))
            .cloned()
            .chain([("Close".to_string(), close, true)])
            .collect();
        // The frame alone (the record's rows carry the client's pre-drawn
        // labels), without the slot bars of the rows left unused.
        let anchor = menu.anchor(0);
        let unused: Vec<(i32, i32, i32, i32)> = slots
            .iter()
            .skip(rows.len())
            .map(|&i| menu.rect(i))
            .collect();
        let Some(t) = self.board_window(art, name, screen, |q| {
            let (qx, qy, qw, qh) = quad_box(q);
            let (qx, qy) = (anchor.0 + qx, anchor.1 + qy);
            unused.iter().any(|&(x, y, w, h)| {
                qx >= x - 4 && qy >= y - 2 && qx + qw <= x + w + 4 && qy + qh <= y + h + 2
            })
        }) else {
            return;
        };
        // A label may use the window's width past its row's slot.
        let (wx, _, ww, _) = menu.rect(0);
        for ((label, hit, ready), &slot) in rows.iter().zip(&slots) {
            let (rx, ry, rw, rh) = menu.rect(slot);
            let room = wx + ww - 4 - (rx + 2);
            let label = art.fit_ellipsis(label, room);
            let tint = match (ready, *hit == close) {
                (false, _) => GREY,
                (true, true) => GOLD,
                (true, false) => WHITE,
            };
            self.owned_text(art, t, &label, (rx + 2, ry), tint, room);
            if *ready {
                let r = self.rect_px(t, (rx, ry, rw.max(room), rh));
                self.hits.push((r, *hit));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_glyphs_gather_into_lines() {
        let lines = label_lines(vec![(14, 10, 9, 11), (5, 11, 9, 11), (5, 24, 9, 11)]);
        assert_eq!(lines, vec![(5, 10, 18, 12), (5, 24, 9, 11)]);
    }
}
