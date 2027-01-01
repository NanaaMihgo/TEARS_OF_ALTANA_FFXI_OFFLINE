//! re820: the Modern interface's windows and HUD pieces.
use super::draw::*;
use super::*;
use crate::field::{ActionList, ItemStage, ItemView, MenuKind, MenuView};

/// The labels of an owned command record's elements, by element index, in
/// the Modern menu's words (engine-authored), its title and page.
fn menu_words(kind: MenuKind) -> (&'static str, Option<u8>, &'static [(usize, &'static str)]) {
    match kind {
        MenuKind::Main => (
            "Commands",
            Some(1),
            &[
                (1, "Status"),
                (2, "Equipment"),
                (3, "Magic"),
                (4, "Items"),
                (10, "Synthesis"),
                (5, "Abilities"),
                (6, "Party"),
                (7, "Trade"),
                (8, "Search"),
                (9, "Linkshell"),
                (11, "Region Info"),
                (12, "Map"),
                (crate::field::KEY_ITEMS_ROW, "Key Items"),
            ],
        ),
        MenuKind::Social => (
            "Commands",
            Some(2),
            &[
                (1, "Missions"),
                (2, "Quests"),
                (3, "Key Items"),
                (4, "Mog House Storage"),
                (5, "Bazaar"),
                (6, "Macros"),
                (7, "Config"),
                (8, "Help Desk"),
                (9, "Emotes"),
                (10, "Clock"),
                (11, "Log Out"),
                (12, "Return to Title"),
            ],
        ),
        MenuKind::Normal => (
            "Actions",
            None,
            &[
                (1, "Chat"),
                (2, "Abilities"),
                (3, "Magic"),
                (4, "Items"),
                (5, "Treasure"),
                (6, "Fish"),
            ],
        ),
        MenuKind::Battle => (
            "Battle",
            None,
            &[
                (1, "Attack"),
                (2, "Abilities"),
                (3, "Magic"),
                (4, "Items"),
                (5, "Treasure"),
                (6, "Check"),
            ],
        ),
        MenuKind::Attack => (
            "Battle",
            None,
            &[
                (1, "Switch Target"),
                (2, "Abilities"),
                (3, "Magic"),
                (4, "Items"),
                (5, "Disengage"),
                (6, "Treasure"),
                (7, "Check"),
            ],
        ),
        MenuKind::Magic => (
            "Magic",
            None,
            &[
                (1, "White Magic"),
                (2, "Black Magic"),
                (3, "Songs"),
                (4, "Ninjutsu"),
                (5, "Summoning Magic"),
                (6, "Blue Magic"),
                (7, "Geomancy"),
                (8, "Trust"),
            ],
        ),
        MenuKind::Abilities => (
            "Abilities",
            None,
            &[
                (1, "Job Traits"),
                (2, "Job Abilities"),
                (3, "Weapon Skills"),
                (4, "Ranged Attack"),
                (5, "Mounts"),
                (6, "Pet Commands"),
            ],
        ),
    }
}

/// The entries of `kind` the cursor reaches in the owned record (from its
/// first one, by the arrow keys) that this style has no words for: they
/// would be selectable without being drawn.
pub fn unnamed_menu_entries(kind: MenuKind, art: &crate::field::FieldArt) -> Vec<usize> {
    use crate::layout::Dir;
    let (_, _, words) = menu_words(kind);
    let Some(menu) = art.menu(kind.record()) else {
        return Vec::new();
    };
    let mut reached: Vec<usize> = menu.first_focus().into_iter().collect();
    let mut at = 0;
    while let Some(&from) = reached.get(at) {
        for dir in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
            let next = menu.step(from, dir);
            if !reached.contains(&next) {
                reached.push(next);
            }
        }
        at += 1;
    }
    reached.retain(|i| words.iter().all(|w| w.0 != *i));
    reached
}

/// The menu's rows in on-screen order: the owned record's focusable
/// elements sorted by their anchors (so Up/Down, which follow the record's
/// own nav links, move the highlight to the neighbouring row), else the
/// words' order.
fn menu_rows(kind: MenuKind, art: Option<&crate::field::FieldArt>) -> Vec<(usize, &'static str)> {
    let (_, _, words) = menu_words(kind);
    let label = |i: usize| words.iter().find(|w| w.0 == i).map(|w| w.1);
    if let Some(menu) = art.and_then(|a| a.menu(kind.record())) {
        let mut ids: Vec<usize> = (1..menu.elements.len())
            .filter(|&i| menu.focusable(i))
            .collect();
        ids.sort_by_key(|&i| {
            let (x, y) = menu.anchor(i);
            (y, x)
        });
        let rows: Vec<_> = ids
            .into_iter()
            .filter_map(|i| label(i).map(|l| (i, l)))
            .collect();
        if !rows.is_empty() {
            return rows;
        }
    }
    words.to_vec()
}

/// A glyph icon's hue for an action list (engine-authored).
pub fn list_hue(title: &str) -> [u8; 3] {
    match title {
        "White Magic" => [226, 226, 210],
        "Black Magic" => [120, 92, 190],
        "Songs" => [214, 120, 170],
        "Ninjutsu" => [96, 104, 124],
        "Summoning Magic" => [92, 170, 214],
        "Blue Magic" => [70, 120, 220],
        "Weapon Skills" => [214, 150, 70],
        "Emotes" => [226, 150, 190],
        "Pet Commands" => [140, 186, 96],
        _ => [200, 92, 70],
    }
}

/// Up to three letters for a glyph icon: initials of the words, else the
/// first letters ("Cure II" -> "CII", "Provoke" -> "Pro").
pub fn initials(label: &str) -> String {
    let words: Vec<&str> = label.split_whitespace().collect();
    if words.len() > 1 {
        words
            .iter()
            .map(|w| {
                if w.chars().all(|c| matches!(c, 'I' | 'V' | 'X')) {
                    w.to_string()
                } else {
                    w.chars().next().unwrap_or(' ').to_string()
                }
            })
            .collect::<String>()
            .chars()
            .take(3)
            .collect()
    } else {
        label.chars().take(3).collect()
    }
}

/// A recast in ticks as the hotbar and lists show it: seconds under two
/// minutes, else minutes.
/// The share of a turn a recast pie shades: `left` of `total` ticks in
/// whole 256ths of a turn (rounded up; a step is about a pixel at the
/// pie's rim), so the pie is drawn again only when it visibly moves.
pub fn pie_turn(left: u32, total: u32) -> f32 {
    pie_steps(left, total) as f32 / PIE_STEPS as f32
}
const PIE_STEPS: u32 = 256;
fn pie_steps(left: u32, total: u32) -> u32 {
    (u64::from(left) * u64::from(PIE_STEPS))
        .div_ceil(u64::from(total.max(1)))
        .min(u64::from(PIE_STEPS)) as u32
}
/// A recast as it is drawn: its whole seconds (what [`recast_label`]
/// shows; 0 when ready) and its pie's steps ([`pie_turn`]).
pub fn recast_shown(left: u32, total: u32) -> (u32, u32) {
    (left.div_ceil(60), pie_steps(left, total))
}

pub fn recast_label(ticks: u32) -> String {
    let secs = ticks.div_ceil(60);
    if secs < 120 {
        secs.to_string()
    } else {
        format!("{}m", secs.div_ceil(60))
    }
}

/// The quick buttons' key labels (re843: the seventh opens the Interface
/// page, Ctrl+I).
pub const QUICK_KEYS: [&str; 8] = ["Num-", "I", "F2", "F3", "F5", "F1", "UI", "T"];

/// re844: the Modern log's rows: the window's most (7, or the log
/// settings' fewer; the full log 20) and how many are open now.
pub(super) fn log_rows(field: &FieldState, state: &ModernState) -> (usize, usize) {
    if field.full_log {
        return (20, 20);
    }
    if state.chat.is_some() {
        // The chat box takes the lowest rows, so there are always a few.
        let most = state.log_rows.map_or(7, |(most, _)| most.clamp(5, 7));
        return (most, most);
    }
    match state.log_rows {
        None => (7, 7),
        // Edit mode opens it to place it.
        Some((most, _)) if state.edit.is_some() => (most.clamp(1, 7), most.clamp(1, 7)),
        Some((most, open)) => {
            let most = most.clamp(1, 7);
            (most, open.min(most))
        }
    }
}

/// The rows the log opens for its last `open` messages, each taking
/// `taken` rows when wrapped: never fewer than `open`, at most `most`.
fn open_rows(taken: &[usize], open: usize, most: usize) -> usize {
    let last: usize = taken.iter().rev().take(open).sum();
    last.max(open).min(most.max(open))
}

#[cfg(test)]
#[test]
fn a_wrapped_message_opens_all_its_rows() {
    // "Learned Army's Paeon. ... F5 saves." wraps to two rows.
    assert_eq!(open_rows(&[1, 1, 2], 1, 7), 2);
    assert_eq!(open_rows(&[1, 1, 2], 2, 7), 3);
    assert_eq!(open_rows(&[3, 3, 3], 3, 7), 7);
    assert_eq!(open_rows(&[2, 2], 7, 7), 7);
    assert_eq!(open_rows(&[], 1, 7), 1);
}

/// The Modern log's width in design units: 330, or the width the HUD
/// layout editor set (its right edge dragged, or `,` and `.`).
pub(super) fn log_width(state: &ModernState) -> f32 {
    state
        .layout
        .extra(crate::placement::Element::ModernLog)
        .width
        .map_or(330., |w| w as f32)
}

/// The status row's icon pitch, row pitch (icon and timer) and icons per
/// row (ENGINE: the Modern layout's own measures).
pub(super) const BUFF_PITCH: f32 = 25.;
pub(super) const BUFF_ROW_PITCH: f32 = 36.;
pub(super) const BUFFS_PER_ROW_MAX: usize = 16;
pub(super) const BUFFS_PER_ROW_MIN: usize = 8;
/// The most status icons the row shows (two full rows).
pub(super) const BUFFS_SHOWN: usize = 2 * BUFFS_PER_ROW_MAX;

/// A party row: name, HP and MP (value, maximum), status icons.
type PartyLine = (String, (u32, u32), (u32, u32), u32, Vec<u16>);

/// From one hotbar row to the next.
const ROW_PITCH: f32 = 58.;
/// How much higher the hotbar stands with its Ctrl and Alt rows.
fn hotbar_rise(state: &ModernState) -> f32 {
    (state.hotbar.len().div_ceil(10).clamp(1, 3) - 1) as f32 * ROW_PITCH
}

/// Where a party row's HP, MP and TP bars stand in its 300 units, and how
/// long they are.
const PARTY_BARS: [(f32, f32); 3] = [(0., 122.), (128., 90.), (224., 76.)];

impl Painter<'_> {
    // re843: each movable element's own place in design units (what its
    // painter below draws there), for the layout's anchoring and the
    // editor's outlines.
    /// The log's rows (its most and those open) as [`log_rows`], and a row's
    /// height at the chosen text size; no more rows than the screen holds.
    fn log_lines(&self, field: &FieldState, state: &ModernState) -> (usize, usize, f32) {
        let (most, open) = log_rows(field, state);
        let row = 18. * state.layout.log_text();
        let room = ((self.h - 40.) / row).floor().max(1.) as usize;
        (most.min(room), open.min(room), row)
    }
    pub(super) fn log_rect(&self, field: &FieldState, state: &ModernState) -> R {
        let (rows, _, row) = self.log_lines(field, state);
        let height = 16. + rows as f32 * row;
        R::new(12., self.h - 12. - height, log_width(state), height)
    }
    pub(super) fn party_rect(&self, field: &FieldState) -> R {
        let rows = field.party.len().max(1) as f32;
        let right = self.w - 14.;
        let x = right - 300.;
        let bottom = self.h - 46.;
        let top = bottom - rows * 36.;
        let icons = field
            .party
            .iter()
            .map(|m| m.statuses.len().min(8))
            .max()
            .unwrap_or(0) as f32;
        let left = if icons > 0. {
            x - 20. - (icons - 1.) * 15. - 2.
        } else {
            x - 6.
        };
        R::new(left, top - 26., right - left, bottom - top + 28.)
    }
    pub(super) fn quick_rect(&self) -> R {
        let (size, gap) = (30., 8.);
        let n = QUICK_KEYS.len() as f32;
        let x0 = self.w - 14. - n * (size + gap) + gap;
        R::new(x0, self.h - 22. - size / 2., n * (size + gap) - gap, size)
    }
    pub(super) fn gauges_rect(&self) -> R {
        let total = 3. * 176. + 2. * 26.;
        let x0 = self.w / 2. - total / 2.;
        let bar_y = self.h - 50.;
        R::new(x0 - 8., bar_y - 34., total + 16., self.h - bar_y + 34.)
    }
    pub(super) fn hotbar_rect(&self, state: &ModernState) -> R {
        let radius = 21.;
        let count = state.hotbar.len().clamp(1, 10) as f32;
        let total = count * 52.;
        let x0 = self.w / 2. - total / 2. + 20.;
        let cy = self.h - 128.;
        // The Ctrl and Alt rows, the cast bar and the hint over the slots
        // move with them.
        let top = cy - radius - 64. - hotbar_rise(state);
        // The set shield stands left of the slots, the padlock right.
        R::new(x0 - 60., top, total + 86., cy + radius + 22. - top)
    }
    pub(super) fn minimap_rect(&self, state: &ModernState) -> R {
        let radius = 74.;
        let cx = self.w - 16. - radius;
        let cy = 46. + radius;
        let mut left = cx - radius - 4.;
        let mut top = cy - radius - 10.;
        if let Some(clock) = &state.clock {
            let tw = self.width(&clock.time, 17., true);
            let dw = self.width(&clock.weekday, 17., false);
            let mw = self.width(&format!("{}%", clock.moon), 14., false);
            left = left.min(self.w - 14. - tw - 14. - dw - 14. - mw - 10. - 27.);
            top = top.min(6.);
        }
        R::new(left, top, self.w - 12. - left, cy + radius + 42. - top)
    }
    /// The player's status row (tester: at the top, where the client's own
    /// `buff` window sits, as Classic draws it): icons in rows from the
    /// top-left corner, left
    /// of the target window when there is room for at least
    /// [`BUFFS_PER_ROW_MIN`] there, else under it, wrapping after
    /// [`BUFFS_PER_ROW_MAX`] (or fewer where the screen is narrow); at most
    /// [`BUFFS_SHOWN`]. Returns the first icon's corner, the icons per row
    /// and how many show.
    pub(super) fn buffs_grid(&self, count: usize) -> (f32, f32, usize, usize) {
        let (x0, pitch) = (14., BUFF_PITCH);
        // Left of the target window (`target_rect`), with a gap.
        let beside = ((self.w / 2. - 170. - 12. - x0) / pitch).floor().max(0.) as usize;
        let (y0, room) = if beside >= BUFFS_PER_ROW_MIN {
            (12., beside)
        } else {
            // Under the target, clear of the round map on the right.
            let room = ((self.w - 260. - x0) / pitch).floor().max(1.) as usize;
            (76., room)
        };
        let per = room.min(BUFFS_PER_ROW_MAX);
        (x0, y0, per, count.min(BUFFS_SHOWN))
    }
    pub(super) fn buffs_rect(&self, field: &FieldState) -> R {
        let (x0, y0, per, shown) = self.buffs_grid(field.statuses.len());
        let lines = shown.div_ceil(per).max(1);
        R::new(
            x0,
            y0,
            per as f32 * BUFF_PITCH,
            lines as f32 * BUFF_ROW_PITCH,
        )
    }
    pub(super) fn target_rect(&self) -> R {
        R::new(self.w / 2. - 170., 10., 340., 48.)
    }
    pub(super) fn trust_rect(&self, rows: usize) -> R {
        let h = 44. + rows.clamp(6, 12) as f32 * 34. + 96.;
        R::new(24., 34., 500., h)
    }

    pub(super) fn log(&mut self, field: &FieldState, model: &Model, state: &ModernState) {
        let lines: Vec<String> = if !field.log.is_empty() {
            field.log.clone()
        } else {
            model.chat.iter().skip(1).cloned().collect()
        };
        // re844: the log settings' rows: the window's most, and how many
        // are open now (it shrinks from the top after the hold; none
        // open: hidden).
        let (most, rows, row) = self.log_lines(field, state);
        if rows == 0 {
            return;
        }
        let bottom = self.h - 12.;
        let k = state.layout.log_text();
        let size = 13. * k;
        let wrapped: Vec<Vec<String>> = lines
            .iter()
            .map(|l| self.wrap(l, size, log_width(state) - 20.))
            .collect();
        // The rows open are the last messages': a long one opens as many
        // as it wraps to.
        let taken: Vec<usize> = wrapped.iter().map(Vec::len).collect();
        let rows = open_rows(&taken, rows, most);
        let height = 16. + rows as f32 * row;
        let (x, y, w) = (12., bottom - height, log_width(state));
        let r = self.r(x, y, w, height);
        let s = self.s;
        fill_round(self.canvas(), r, 5. * s, [10, 9, 8, 120], [10, 9, 8, 150]);
        stroke_round(self.canvas(), r, 5. * s, s.max(1.), [196, 160, 92, 110]);
        let wrapped: Vec<String> = wrapped.into_iter().flatten().collect();
        let rows = rows - self.chat_box(state, (x, y, w, height), row, rows);
        let start = wrapped.len().saturating_sub(rows);
        for (i, line) in wrapped[start..].iter().enumerate() {
            let age = wrapped.len() - start - i;
            let rgb = if age == 1 { TEXT } else { [214, 208, 192] };
            self.text(
                line,
                x + 10.,
                y + 7. + size + i as f32 * row,
                size,
                rgb,
                false,
            );
        }
    }

    /// The chat box at the foot of the log's `area`; returns how many of the
    /// log's `rows` it takes.
    fn chat_box(
        &mut self,
        state: &ModernState,
        (x, y, w, h): (f32, f32, f32, f32),
        row: f32,
        rows: usize,
    ) -> usize {
        let Some(chat) = &state.chat else {
            return 0;
        };
        let k = state.layout.log_text();
        let size = 14. * k;
        let height = 24. * k;
        let (bx, by, bw) = (x + 7., y + h - height - 7., w - 14.);
        let r = self.r(bx, by, bw, height);
        let s = self.s;
        fill_round(self.canvas(), r, 4. * s, [6, 7, 11, 225], [14, 15, 22, 225]);
        stroke_round(self.canvas(), r, 4. * s, 1.3 * s, [226, 190, 112, 235]);
        let base = by + height / 2. + size * 0.35;
        let room = bw - 16.;
        let caret = if chat.draft.is_empty() {
            let hint = self.fit(
                "Chat or /command   Enter: send   Esc: close",
                size * 0.86,
                false,
                room - 6.,
            );
            self.text(&hint, bx + 12., base, size * 0.86, TEXT_DIM, false);
            bx + 8.
        } else {
            // The caret stays in sight: the start of a long line goes, and
            // what follows the caret is cut at the box's edge.
            let (mut shown, after) = chat
                .draft
                .split_at_checked(chat.draft.len().saturating_sub(chat.after))
                .unwrap_or((&chat.draft, ""));
            while self.width(shown, size, false) > room {
                let Some((at, _)) = shown.char_indices().nth(1) else {
                    break;
                };
                shown = &shown[at..];
            }
            let shown = shown.to_owned();
            self.text(&shown, bx + 8., base, size, TEXT, false);
            let at = self.width(&shown, size, false);
            let mut after = after;
            while at + self.width(after, size, false) > room {
                let Some((end, _)) = after.char_indices().next_back() else {
                    break;
                };
                after = &after[..end];
            }
            self.text(after, bx + 11. + at, base, size, TEXT, false);
            bx + 9. + at
        };
        let r = self.r(caret, by + 5. * k, 1.5, height - 10. * k);
        fill_round(
            self.canvas(),
            r,
            0.,
            [240, 214, 150, 255],
            [240, 214, 150, 255],
        );
        let mut taken = 2;
        if let Some(error) = &chat.error {
            // At most two rows, just over the box.
            let small = 13. * k;
            let lines = self.wrap(error, small, w - 20.);
            let count = lines.len().min(2);
            for (i, line) in lines.iter().take(2).enumerate() {
                let up = (count - i) as f32 * row;
                self.text(
                    line,
                    x + 10.,
                    by - up + small,
                    small,
                    [240, 150, 130],
                    false,
                );
            }
            taken += count;
        }
        taken.min(rows)
    }

    pub(super) fn party(&mut self, model: &Model, field: &FieldState) {
        let mut rows: Vec<PartyLine> = field
            .party
            .iter()
            .map(|m| {
                (
                    // re910: the whole name, cut by width below (the
                    // client's seven letters left "Trion t…" in a row
                    // with room for the whole name).
                    m.name.clone(),
                    m.hp,
                    m.mp,
                    m.tp,
                    m.statuses.clone(),
                )
            })
            .collect();
        if rows.is_empty() {
            rows.push((
                model.name.clone(),
                (model.hp.0.into(), model.hp.1.into()),
                (model.mp.0.into(), model.mp.1.into()),
                model.tp.into(),
                Vec::new(),
            ));
        }
        let right = self.w - 14.;
        let x = right - 300.;
        let row_h = 36.;
        let bottom = self.h - 46.;
        let top = bottom - rows.len() as f32 * row_h;
        if rows.len() == 1 {
            let s = self.s;
            let (sx, sy) = (self.u(right - 52.), self.u(top - 14.));
            chevron(self.canvas(), sx - 10. * s, sy - 4. * s, 3. * s, GOLD, 0.9);
            self.text("Solo", right - 50., top - 8., 15., [170, 206, 236], true);
        } else {
            self.text("Party", right - 50., top - 8., 15., [170, 206, 236], true);
        }
        for (i, (name, hp, mp, tp, statuses)) in rows.iter().enumerate() {
            let y = top + i as f32 * row_h;
            // re910: on the figures' baseline (it stood 2 units above),
            // up to the HP figure's column.
            let room = PARTY_BARS[0].1 - 8. - self.numeral_width(&hp.0.to_string(), 15.);
            let size = [16., 14.]
                .into_iter()
                .find(|size| self.width(name, *size, true) <= room)
                .unwrap_or(13.);
            let name = self.fit(name, size, true, room);
            self.text(&name, x, y + 16., size, [150, 196, 240], true);
            // re826: a companion's statuses, small, left of its row (the
            // player's own are the strip above the list).
            for (k, id) in statuses.iter().take(8).enumerate() {
                let ix = x - 20. - k as f32 * 15.;
                self.status_icon(*id, ix, y + 8., 14., 1.);
            }
            // TP is unknown where HP is (`field::Member`).
            let tp = (*tp, if hp.1 == 0 { 0 } else { 3000 });
            for ((at, bw), (v, rgb)) in PARTY_BARS.into_iter().zip([(*hp, HP), (*mp, MP), (tp, TP)])
            {
                let bx = x + at;
                if v.1 == 0 {
                    self.text_right("—", bx + bw, y + 16., 13., TEXT_DIM, false);
                    continue;
                }
                // re912: a plain figure (italic with Figure style = Italic).
                // Gold once a weapon skill can be used.
                let ink = if rgb == TP && v.0 >= 1000 {
                    TEXT_GOLD
                } else if rgb == HP {
                    hp_ink(v.0, v.1, TEXT)
                } else {
                    TEXT
                };
                self.numeral_right(&v.0.to_string(), bx + bw, y + 16., 15., ink);
                let r = self.r(bx, y + 21., bw, 5.);
                let s = self.s;
                gauge(self.canvas(), r, v.0, v.1, rgb, s);
            }
        }
        let r = self.r(x - 6., top - 26., 306., bottom - top + 28.);
        self.bound(r);
    }

    pub(super) fn quick_buttons(&mut self) {
        let keys = QUICK_KEYS;
        let words = [
            "Menu",
            "Items",
            "Map",
            "Log",
            "Save",
            "Help",
            "Interface",
            "Chat",
        ];
        let size = 30.;
        let gap = 8.;
        let x0 = self.w - 14. - keys.len() as f32 * (size + gap) + gap;
        let cy = self.h - 22.;
        for (i, (key, word)) in keys.iter().zip(words).enumerate() {
            let cx = x0 + i as f32 * (size + gap) + size / 2.;
            let (px, py, s) = (self.u(cx), self.u(cy), self.s);
            disc(
                self.canvas(),
                px,
                py,
                size / 2. * s,
                [92, 104, 128, 235],
                [34, 38, 52, 235],
            );
            ring(self.canvas(), px, py, size / 2. * s, 1.3 * s, GOLD);
            // re826: each quick button replays its key.
            self.pick(cx - size / 2., cy - size / 2., size, size, Pick::Quick(i));
            self.text_centre(
                key,
                cx,
                cy + 4.,
                if key.len() > 2 { 9. } else { 12. },
                TEXT,
                false,
            );
            let _ = word;
        }
    }

    pub(super) fn gauges(&mut self, model: &Model, field: &FieldState) {
        let bar_w = 176.;
        let gap = 26.;
        let total = 3. * bar_w + 2. * gap;
        let x0 = self.w / 2. - total / 2.;
        let bar_y = self.h - 50.;
        let values = [
            ("HP", u32::from(model.hp.0), u32::from(model.hp.1), HP),
            ("MP", u32::from(model.mp.0), u32::from(model.mp.1), MP),
            ("TP", u32::from(model.tp), 3000, TP),
        ];
        for (i, (label, v, max, rgb)) in values.into_iter().enumerate() {
            let x = x0 + i as f32 * (bar_w + gap);
            let ink = if i == 0 { hp_ink(v, max, TEXT) } else { TEXT };
            self.figure_right(&v.to_string(), x + bar_w - 4., bar_y - 4., 28., ink);
            let r = self.r(x, bar_y, bar_w, 7.);
            let s = self.s;
            gauge(self.canvas(), r, v, max, rgb, s);
            self.text(label, x + 4., bar_y + 19., 13., TEXT, true);
        }
        // The job line and the EXP bar.
        let (job, level, sub) = split_job(&model.job);
        let me = field.party.first();
        let badge = me
            .and_then(|m| m.job)
            .and_then(|j| job_abbreviation(j.job))
            .map(str::to_string)
            .unwrap_or_else(|| job.chars().take(3).collect::<String>().to_uppercase());
        let line_y = self.h - 14.;
        let b = self.r(x0 + 28., line_y - 15., 34., 18.);
        let s = self.s;
        fill_round(
            self.canvas(),
            b,
            3. * s,
            [170, 40, 34, 240],
            [104, 18, 16, 240],
        );
        stroke_round(self.canvas(), b, 3. * s, s.max(1.), GOLD);
        self.text_centre(&badge, x0 + 45., line_y - 2., 10.5, TEXT, false);
        let mut title = match level {
            Some(l) => format!("{job} Level: {l}"),
            None => job,
        };
        if let Some(sub) = me
            .and_then(|m| m.sub)
            .and_then(|j| job_abbreviation(j.job).map(|a| format!("{a}{}", j.level)))
            .or(sub)
        {
            title.push_str(&format!("  /  {sub}"));
        }
        self.text(&title, x0 + 70., line_y - 1., 15., TEXT, true);
        let next = match model.exp {
            Some((xp, next)) => format!("{xp}/{next}"),
            None => "—".into(),
        };
        let nw = self.numeral_width(&next, 14.);
        self.numeral_right(&next, x0 + total, line_y - 1., 14., TEXT);
        self.text_right(
            "Next",
            x0 + total - nw - 8.,
            line_y - 1.,
            14.,
            TEXT_GOLD,
            true,
        );
        let r = self.r(x0 + 70., line_y + 3., total - 70., 3.);
        let (xp, need) = model.exp.unwrap_or((0, 0));
        gauge(self.canvas(), r, xp, need, [96, 150, 236], s);
        let r = self.r(x0 - 8., bar_y - 34., total + 16., self.h - bar_y + 34.);
        self.bound(r);
    }

    pub(super) fn hotbar(&mut self, state: &ModernState, field: &FieldState) {
        let radius = 21.;
        let step = 52.;
        let count = state.hotbar.len().clamp(1, 10) as f32;
        let total = count * step;
        let x0 = self.w / 2. - total / 2. + 20.;
        let cy = self.h - 128.;
        // The set indicator: a gold-trimmed shield with the set number.
        let (sx, sy, s) = (self.u(x0 - 40.), self.u(cy - 4.), self.s);
        let shield = [
            (sx - 14. * s, sy - 18. * s),
            (sx + 14. * s, sy - 18. * s),
            (sx, sy + 16. * s),
        ];
        triangle(self.canvas(), shield, [120, 170, 84, 235], 1.);
        fill_round(
            self.canvas(),
            R::new(sx - 14. * s, sy - 24. * s, 28. * s, 9. * s),
            2. * s,
            [140, 196, 98, 235],
            [100, 150, 70, 235],
        );
        let set = (state.hotbar_set + 1).to_string();
        self.text_centre(&set, x0 - 40., cy + 26., 15., TEXT_GOLD, true);
        // re826: the set switch: the shield picks the next set, the small
        // arrows either way (Ctrl+1..4 or Right Trigger + Left Trigger too).
        if state.hotbar_sets > 1 {
            let (ax, ay) = (self.u(x0 - 56.), self.u(cy + 21.));
            triangle(
                self.canvas(),
                [(ax, ay - 4. * s), (ax, ay + 4. * s), (ax - 5. * s, ay)],
                GOLD,
                1.,
            );
            let bx = self.u(x0 - 24.);
            chevron(self.canvas(), bx, ay, 4. * s, GOLD, 1.);
            self.pick(x0 - 64., cy + 12., 14., 18., Pick::HotbarSet(false));
            self.pick(x0 - 26., cy + 12., 14., 18., Pick::HotbarSet(true));
            self.pick(x0 - 56., cy - 26., 32., 38., Pick::HotbarSet(true));
        }
        // The padlock right of the slots.
        let (lx, ly, side) = (x0 + total + 6., cy - 8., 13.);
        let r = self.r(lx, ly, side, side);
        padlock(self.canvas(), r.x, r.y, r.w, state.hotbar_locked);
        self.pick(lx - 4., ly - 5., side + 8., side + 10., Pick::HotbarLock);
        // The rail under the slots.
        self.rule_at(x0 - 6., cy + radius + 4., total - 8.);
        let main = cy;
        for (i, slot) in state.hotbar.iter().take(30).enumerate() {
            let cx = x0 + (i % 10) as f32 * step + step / 2. - 4.;
            let cy = main - (i / 10) as f32 * ROW_PITCH;
            let (px, py) = (self.u(cx), self.u(cy));
            let r = radius * s;
            self.pick(
                cx - radius,
                cy - radius,
                2. * radius,
                2. * radius,
                Pick::Hotbar(i),
            );
            // The slot is kept as drawn until what it shows changes.
            let shown = HotbarSlot {
                recast: slot.recast.map(|(l, t)| recast_shown(l, t)),
                ..slot.clone()
            };
            let key = SpriteKey::Slot(i, shown, [px.to_bits(), py.to_bits(), s.to_bits()]);
            self.sprite(key, |p| {
                disc(p.canvas(), px, py, r, [44, 46, 60, 235], [10, 10, 14, 240]);
                match &slot.icon {
                    SlotIcon::Empty => {}
                    SlotIcon::Item(id) => {
                        let icon = p.art.items.and_then(|a| a.get(*id)).map(|e| e.icon.clone());
                        disc(
                            p.canvas(),
                            px,
                            py,
                            r - 2. * s,
                            [120, 104, 80, 240],
                            [52, 44, 34, 240],
                        );
                        match icon {
                            Some(icon) => {
                                let side = r * 1.25;
                                image(
                                    p.canvas(),
                                    &icon.rgba,
                                    (icon.width, icon.height),
                                    R::new(px - side / 2., py - side / 2., side, side),
                                    1.,
                                );
                            }
                            None => {
                                let t = initials(&slot.label);
                                p.text_centre(&t, cx, cy + 5., 13., TEXT, false);
                            }
                        }
                    }
                    SlotIcon::Glyph { text, hue } => {
                        let cooling = slot.recast.is_some_and(|r| r.0 > 0);
                        let centre = with_alpha(hue.map(|c| c.saturating_add(30)), 245);
                        let edge = with_alpha(hue.map(|c| (f32::from(c) * 0.45) as u8), 245);
                        disc(p.canvas(), px, py, r - 2. * s, centre, edge);
                        let dark = hue.iter().map(|c| u32::from(*c)).sum::<u32>() > 560;
                        if !cooling {
                            p.text_centre(
                                text,
                                cx,
                                cy + 5.,
                                if text.chars().count() > 2 { 12. } else { 14. },
                                if dark { [30, 26, 20] } else { TEXT },
                                false,
                            );
                        }
                    }
                }
                if slot.blocked {
                    disc(
                        p.canvas(),
                        px,
                        py,
                        r - 2. * s,
                        [0, 0, 0, 120],
                        [0, 0, 0, 140],
                    );
                }
                if let Some((left, total)) = slot.recast.filter(|r| r.0 > 0) {
                    disc(
                        p.canvas(),
                        px,
                        py,
                        r - 2. * s,
                        [0, 0, 0, 90],
                        [0, 0, 0, 110],
                    );
                    pie(
                        p.canvas(),
                        px,
                        py,
                        r - 2. * s,
                        pie_turn(left, total),
                        [0, 0, 0, 150],
                    );
                    p.numeral_centre(&recast_label(left), cx, cy + 6., 15., TEXT);
                }
                ring(p.canvas(), px, py, r, 1.8 * s, GOLD);
                ring(p.canvas(), px, py, r - 1.8 * s, 1. * s, GOLD_DARK);
                if let Some(count) = slot.count {
                    p.numeral_right(
                        &count.to_string(),
                        cx + radius + 2.,
                        cy + radius - 1.,
                        12.,
                        TEXT,
                    );
                }
            });
            let digit = (i + 1) % 10;
            match i / 10 {
                0 => self.text_centre(
                    &digit.to_string(),
                    cx + 10.,
                    cy + radius + 15.,
                    13.,
                    TEXT,
                    true,
                ),
                row => {
                    let held = if row == 1 { "Ctrl" } else { "Alt" };
                    let key = format!("{held} {digit}");
                    self.text_centre(&key, cx, cy + radius + 12., 11., TEXT, true);
                }
            }
        }
        // What stands over the bar stands over its rows.
        let rise = hotbar_rise(state);
        let cy = main - rise;
        let bounds = self.r(
            x0 - 86.,
            cy - radius - 4.,
            total + 90.,
            2. * radius + 26. + rise,
        );
        self.bound(bounds);
        // The cast bar and the hint over the hotbar.
        if let Some((label, progress)) = &field.cast {
            let w = 240.;
            let x = self.w / 2. - w / 2.;
            let y = cy - radius - 46.;
            self.text_centre(label, self.w / 2., y - 3., 14., TEXT_GOLD, true);
            let r = self.r(x, y + 2., w, 6.);
            gauge(
                self.canvas(),
                r,
                u32::from(*progress),
                1000,
                [236, 196, 110],
                s,
            );
        }
        if let Some(hint) = &state.hotbar_hint {
            self.text_centre(
                hint,
                self.w / 2. + 20.,
                cy - radius - 10.,
                13.,
                TEXT_GOLD,
                true,
            );
        }
    }

    pub(super) fn top_right(&mut self, state: &ModernState) {
        let radius = 74.;
        let cx = self.w - 16. - radius;
        let cy = 46. + radius;
        if let Some(clock) = &state.clock {
            let y = 24.;
            let right = self.w - 14.;
            self.text_right(&clock.time, right, y, 17., TEXT, true);
            let tw = self.width(&clock.time, 17., true);
            let day_right = right - tw - 14.;
            self.text_right(&clock.weekday, day_right, y, 17., TEXT, false);
            let dw = self.width(&clock.weekday, 17., false);
            let moon = format!("{}%", clock.moon);
            let moon_right = day_right - dw - 14.;
            self.numeral_right(&moon, moon_right, y, 14., TEXT);
            let mw = self.numeral_width(&moon, 14.);
            let s = self.s;
            let (mx, my) = (self.u(moon_right - mw - 10.), self.u(y - 5.));
            // The moon: a pale disc, the unlit part shaded from the side.
            disc(
                self.canvas(),
                mx,
                my,
                7. * s,
                [236, 240, 250, 255],
                [150, 170, 210, 255],
            );
            let lit = f32::from(clock.moon.min(100)) / 100.;
            let offset = (1. - lit) * 14. * s * if clock.waxing { -1. } else { 1. };
            if lit < 0.99 {
                disc(
                    self.canvas(),
                    mx + offset,
                    my,
                    7. * s,
                    [24, 26, 40, 220],
                    [24, 26, 40, 220],
                );
            }
            ring(self.canvas(), mx, my, 7. * s, 0.8 * s, [200, 210, 236, 200]);
            let day = with_alpha(day_colour(clock.day), 255);
            let dx = mx - 20. * s;
            disc(
                self.canvas(),
                dx,
                my,
                6. * s,
                mix(day, [255, 255, 255, 255], 0.35),
                day,
            );
            ring(self.canvas(), dx, my, 6. * s, 0.8 * s, [0, 0, 0, 160]);
        }
        // The round map: parchment, the terrain in sepia, marks, the player
        // arrow, the gold ring and the north badge.
        let (px, py, s) = (self.u(cx), self.u(cy), self.s);
        let r = radius * s;
        // The parchment, the terrain and the view cone are kept as drawn
        // until the map's ground, turn or cone changes.
        let ground = state.minimap.as_ref().map(|m| {
            (
                m.rgba.clone(),
                m.size,
                m.rotation.to_bits(),
                m.cone.map(f32::to_bits),
                m.player.map(|(x, y)| (x.to_bits(), y.to_bits())),
            )
        });
        let key = SpriteKey::Ground(ground, [px.to_bits(), py.to_bits(), s.to_bits()]);
        self.sprite(key, |p| {
            disc(
                p.canvas(),
                px,
                py,
                r,
                [226, 204, 150, 245],
                [176, 140, 86, 245],
            );
            if let Some(map) = &state.minimap {
                p.minimap_raster(map, px, py, r - 3. * s);
                if let Some(view) = map.cone {
                    let at = map.player.map_or((px, py), |(x, y)| {
                        (px + x * (r - 8. * s), py + y * (r - 8. * s))
                    });
                    let length = 0.55 * (r - 3. * s);
                    let pale = [255, 252, 240, 190];
                    cone(p.canvas(), at, view, VIEW_HALF, length, pale);
                }
            }
        });
        if let Some(map) = &state.minimap {
            let inner = r - 3. * s;
            for line in map.grid.iter().flat_map(|g| g.lines(map.rotation)) {
                let line = line.map(|(x, y)| (px + x * inner, py + y * inner));
                hairline(self.canvas(), line, [74, 48, 20, 120]);
            }
            for m in &map.marks {
                let (mx, my) = (px + m.x * (r - 8. * s), py + m.y * (r - 8. * s));
                if m.exit {
                    // re896: an exit, a purple square with a dark edge.
                    let d = 3.6 * s;
                    let c = with_alpha(m.color, 255);
                    let b = R::new(mx - d, my - d, 2. * d, 2. * d);
                    fill_round(self.canvas(), b, 1. * s, c, c);
                    stroke_round(self.canvas(), b, 1. * s, 0.9 * s, [40, 20, 50, 220]);
                    continue;
                }
                if m.target {
                    let d = 5. * s;
                    let gold = [230, 170, 40, 255];
                    triangle(
                        self.canvas(),
                        [(mx - d, my), (mx, my - d), (mx + d, my)],
                        gold,
                        1.,
                    );
                    triangle(
                        self.canvas(),
                        [(mx - d, my), (mx + d, my), (mx, my + d)],
                        gold,
                        1.,
                    );
                } else {
                    let c = with_alpha(m.color, 255);
                    disc(self.canvas(), mx, my, 2.6 * s, c, c);
                    ring(self.canvas(), mx, my, 2.6 * s, 0.8 * s, [40, 26, 10, 200]);
                }
            }
            // The player's arrow at the centre (re896: or where the player
            // is in the whole-area view).
            let (ax, ay) = map.player.map_or((px, py), |(x, y)| {
                (px + x * (r - 8. * s), py + y * (r - 8. * s))
            });
            let a = map.heading;
            let (sin, cos) = (a.sin(), a.cos());
            let pt = |fx: f32, fy: f32| {
                (
                    ax + (fx * cos - fy * sin) * s,
                    ay + (fx * sin + fy * cos) * s,
                )
            };
            triangle(
                self.canvas(),
                [pt(0., -9.), pt(6., 6.), pt(0., 2.5)],
                [250, 250, 250, 255],
                1.,
            );
            triangle(
                self.canvas(),
                [pt(0., -9.), pt(0., 2.5), pt(-6., 6.)],
                [190, 200, 220, 255],
                1.,
            );
        }
        ring(self.canvas(), px, py, r, 3. * s, GOLD);
        ring(self.canvas(), px, py, r - 3. * s, 1.2 * s, GOLD_DARK);
        // re896: the range on a small plate over the ring's foot.
        if let Some(range) = state.minimap.as_ref().map(|m| m.range.clone()) {
            if !range.is_empty() {
                let tw = self.width(&range, 11., false);
                let plate = self.r(cx - tw / 2. - 6., cy + radius - 9., tw + 12., 15.);
                fill_round(
                    self.canvas(),
                    plate,
                    7. * s,
                    [30, 24, 16, 235],
                    [14, 11, 8, 235],
                );
                stroke_round(self.canvas(), plate, 7. * s, s.max(1.), GOLD);
                self.text_centre(&range, cx, cy + radius + 2.5, 11., TEXT, false);
            }
        }
        // North badge: on the ring's head, or where north lies on a
        // turned map.
        let rotation = state.minimap.as_ref().map_or(0., |m| m.rotation);
        let (nx, ny) = super::turned(rotation, (0., -1.));
        let (bx, by) = (px + nx * r, py + ny * r - 0.5 * s);
        let b = R::new(bx - 8. * s, by - 7.5 * s, 16. * s, 15. * s);
        fill_round(
            self.canvas(),
            b,
            2. * s,
            [200, 60, 40, 250],
            [130, 30, 20, 250],
        );
        stroke_round(self.canvas(), b, 2. * s, s.max(1.), [250, 220, 140, 255]);
        self.text_centre(
            "N",
            cx + nx * radius,
            cy + ny * radius + 4.,
            11.,
            TEXT,
            false,
        );
        if !state.area.is_empty() {
            let name = self.fit(&state.area, 17., true, 2. * radius + 60.);
            self.text_centre(&name, cx, cy + radius + 20., 17., [244, 226, 176], true);
        }
        if let Some(weather) = state.clock.as_ref().and_then(|c| c.weather.as_ref()) {
            self.text_centre(weather, cx, cy + radius + 38., 12., [214, 206, 190], true);
        }
        let bounds = self.r(
            cx - radius - 4.,
            cy - radius - 10.,
            2. * radius + 8.,
            2. * radius + 52.,
        );
        self.bound(bounds);
    }

    fn minimap_raster(&mut self, map: &Minimap, cx: f32, cy: f32, r: f32) {
        let size = map.size;
        if size == 0 || map.rgba.len() < (size * size * 4) as usize {
            return;
        }
        let c = &mut self.hud.canvas;
        // `super::unturned`, its turn found once.
        let (sin, cos) = (-map.rotation).sin_cos();
        let (x0, x1) = ((cx - r).floor() as i32, (cx + r).ceil() as i32);
        let (y0, y1) = ((cy - r).floor() as i32, (cy + r).ceil() as i32);
        for y in y0.max(0)..y1.min(c.height as i32) {
            for x in x0.max(0)..x1.min(c.width as i32) {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let d = (dx * dx + dy * dy).sqrt();
                let cov = (r - d + 0.5).clamp(0., 1.);
                if cov <= 0. {
                    continue;
                }
                // A turned map samples the north-up raster turned back.
                let (dx, dy) = (dx * cos + dy * sin, dy * cos - dx * sin);
                let u = ((dx / r + 1.) / 2. * size as f32).clamp(0., size as f32 - 1.) as u32;
                let v = ((dy / r + 1.) / 2. * size as f32).clamp(0., size as f32 - 1.) as u32;
                let i = ((v * size + u) * 4) as usize;
                let p = &map.rgba[i..i + 4];
                if p[3] == 0 {
                    continue;
                }
                // Sepia: the raster's brightness on the parchment palette,
                // ground lighter, walls and voids darker ink.
                let l = (0.3 * f32::from(p[0]) + 0.59 * f32::from(p[1]) + 0.11 * f32::from(p[2]))
                    / 255.;
                let ink = mix(
                    [92, 62, 30, 255],
                    [236, 214, 160, 255],
                    (l * 1.9).clamp(0., 1.),
                );
                put(c, x, y, ink, cov * f32::from(p[3]) / 255. * 0.85);
            }
        }
    }

    pub(super) fn target(&mut self, model: &Model) {
        let Some(t) = &model.target else {
            return;
        };
        let w = 340.;
        let x = self.w / 2. - w / 2.;
        // A line more only when there is something to tell.
        let more = if t.note.is_empty() { 0. } else { 13. };
        let r = self.r(x, 10., w, more + if t.hp.is_some() { 48. } else { 30. });
        let s = self.s;
        fill_round(self.canvas(), r, 5. * s, [12, 10, 8, 170], [12, 10, 8, 120]);
        stroke_round(self.canvas(), r, 5. * s, s.max(1.), [196, 160, 92, 140]);
        self.bound(r);
        let colour = if t.hostile {
            [246, 150, 128]
        } else {
            [170, 210, 240]
        };
        let detail = t.detail.split(" | ").next().unwrap_or("").to_string();
        // re915: the name keeps clear of the detail on its line, a long
        // one drawn smaller (to 13 of 17) before it is cut.
        let room = w
            - 24.
            - if detail.is_empty() {
                0.
            } else {
                self.width(&detail, 12., false) + 10.
            };
        // The distance follows the name; its room is that of its widest
        // figure, so the name does not change size as it counts.
        let far = if t.distance.is_empty() {
            0.
        } else {
            self.width("00.0'", 13., false) + 8.
        };
        let room = room - far;
        let lead = if t.notorious { 25. } else { 0. };
        let room = room - lead;
        let size = 17. * crate::field::fit_scale(self.width(&t.name, 17., true), room, 13. / 17.);
        let name = self.fit(&t.name, size, true, room);
        if t.notorious {
            let (px, py, across) = (self.u(x + 21.), self.u(24.5), self.u(23.));
            crate::emblem::paint(self.canvas(), px, py, across);
        }
        self.text(&name, x + 12. + lead, 30., size, colour, true);
        let after = x + 12. + lead + self.width(&name, size, true) + 8.;
        self.text(&t.distance, after, 30., 13., TEXT, false);
        self.text_right(&detail, x + w - 12., 30., 12., TEXT_DIM, false);
        if let Some((hp, max)) = t.hp {
            let r = self.r(x + 12., 39., w - 70., 7.);
            gauge(self.canvas(), r, hp.into(), max.into(), HP, s);
            let pct = u32::from(hp) * 100 / u32::from(max.max(1));
            self.numeral_right(&format!("{pct}%"), x + w - 12., 47., 13., TEXT);
        }
        if more > 0. {
            let y = if t.hp.is_some() { 63. } else { 45. };
            let line = self.fit(&t.note, 12., false, w - 24.);
            self.text(&line, x + 12., y, 12., TEXT_DIM, false);
        }
    }

    pub(super) fn toast(&mut self, message: &str) {
        let w = 420.;
        let lines = self.wrap(message, 14., w - 28.);
        let h = 14. + lines.len().min(3) as f32 * 19.;
        let x = self.w / 2. - w / 2.;
        // Under the target window, its examination line included.
        let y = 76.;
        let r = self.r(x, y, w, h);
        let s = self.s;
        fill_round(self.canvas(), r, 5. * s, [16, 14, 12, 190], [10, 9, 8, 190]);
        stroke_round(self.canvas(), r, 5. * s, s.max(1.), [196, 160, 92, 150]);
        for (i, l) in lines.iter().take(3).enumerate() {
            self.text_centre(l, self.w / 2., y + 20. + i as f32 * 19., 14., TEXT, false);
        }
    }

    pub(super) fn command_menu(&mut self, menu: &MenuView) {
        let rows = menu_rows(menu.kind, self.art.field);
        let (title, page, _) = menu_words(menu.kind);
        let row_h = 25.;
        let w = 236.;
        let h = 40. + rows.len() as f32 * row_h + 10.;
        let x = self.w - 16. - 2. * 74. - 22. - w;
        let y = 34.;
        self.window(x, y, w, h, title);
        if let Some(page) = page {
            let s = self.s;
            let right = x + w - 12.;
            let (ax, ay) = (self.u(right), self.u(y + 16.));
            chevron(self.canvas(), ax - 5. * s, ay, 5. * s, GOLD, 1.);
            self.text_right(&format!("{page}/2"), right - 9., y + 21., 14., TEXT, false);
            let tw = self.width(&format!("{page}/2"), 14., false);
            let lx = self.u(right - 13. - tw);
            triangle(
                self.canvas(),
                [(lx, ay - 5. * s), (lx, ay + 5. * s), (lx - 5.5 * s, ay)],
                GOLD,
                1.,
            );
            self.pick(right - 30. - tw, y + 6., 20., 22., Pick::MenuPage(false));
            self.pick(right - 10., y + 6., 16., 22., Pick::MenuPage(true));
        }
        for (i, (id, label)) in rows.iter().enumerate() {
            let ry = y + 38. + i as f32 * row_h;
            let focused = *id == menu.focus;
            if focused {
                self.selected_row(x + 22., ry, w - 34., row_h - 2.);
            }
            self.pick(x + 22., ry, w - 34., row_h - 2., Pick::Menu(menu.kind, *id));
            let dim = menu.disabled.contains(id);
            let rgb = if dim { TEXT_DIM } else { TEXT };
            self.text(label, x + 34., ry + 17., 15., rgb, false);
        }
    }

    pub(super) fn action_list(&mut self, list: &ActionList, state: &ModernState) {
        let rows_shown = list.rows.len().clamp(6, 12);
        let row_h = 26.;
        let (x, y, w) = (24., 34., 440.);
        let details_h = 92.;
        let h = 40. + rows_shown as f32 * row_h + details_h + 30.;
        self.window(x, y, w, h, &list.title);
        if let Some(target) = &list.target {
            let t = format!("Target: {target}");
            self.text_right(&t, x + w - 14., y + 21., 13., TEXT_GOLD, true);
        }
        let selected = list.selected.min(list.rows.len().saturating_sub(1));
        let top = selected.saturating_sub(rows_shown - 1);
        let hue = list_hue(&list.title);
        for (i, row) in list.rows.iter().enumerate().skip(top).take(rows_shown) {
            let ry = y + 38. + (i - top) as f32 * row_h;
            if i == selected {
                self.selected_row(x + 22., ry, w - 34., row_h - 2.);
            }
            // re826: a click selects the row; on the selected row it uses it.
            self.pick(x + 22., ry, w - 34., row_h - 2., Pick::ListRow(row.id));
            let (cx, cy, s) = (self.u(x + 40.), self.u(ry + row_h / 2. - 1.), self.s);
            let centre = with_alpha(hue, 230);
            let edge = with_alpha(hue.map(|c| (f32::from(c) * 0.5) as u8), 230);
            disc(self.canvas(), cx, cy, 9. * s, centre, edge);
            let recast = state
                .list_recasts
                .iter()
                .find(|r| r.0 == row.id && r.1 > 0)
                .map(|r| (r.1, r.2));
            if let Some((left, total)) = recast {
                pie(
                    self.canvas(),
                    cx,
                    cy,
                    9. * s,
                    pie_turn(left, total),
                    [0, 0, 0, 170],
                );
            }
            ring(self.canvas(), cx, cy, 9. * s, s, GOLD);
            let rgb = if row.blocker.is_some() {
                TEXT_DIM
            } else {
                TEXT
            };
            let label = self.fit(&row.label, 15., false, 230.);
            self.text(&label, x + 56., ry + 18., 15., rgb, false);
            // The live recast, else the engine's reason.
            if let Some((left, _)) = recast {
                let t = format!("Ready in {}", recast_label(left));
                self.text_right(&t, x + w - 18., ry + 17., 12., TEXT_GOLD, true);
            } else if let Some(b) = &row.blocker {
                let b = self.fit(b, 12., true, 130.);
                self.text_right(&b, x + w - 18., ry + 17., 12., TEXT_DIM, true);
            }
        }
        // A longer list than the window shows a thin scroll bar: where the
        // shown rows sit in the whole list.
        if list.rows.len() > rows_shown {
            let s = self.s;
            let (track_y, track_h) = (y + 38., rows_shown as f32 * row_h - 2.);
            let n = list.rows.len() as f32;
            let thumb_h = (track_h * rows_shown as f32 / n).max(12.);
            let thumb_y = track_y + (track_h - thumb_h) * top as f32 / (n - rows_shown as f32);
            let track = self.r(x + w - 9., track_y, 3., track_h);
            fill_round(self.canvas(), track, 1.5 * s, [0, 0, 0, 90], [0, 0, 0, 90]);
            let thumb = self.r(x + w - 9., thumb_y, 3., thumb_h);
            let gold = with_alpha([196, 160, 92], 220);
            fill_round(self.canvas(), thumb, 1.5 * s, gold, gold);
        }
        if list.rows.is_empty() {
            self.text(
                "Nothing to use here yet.",
                x + 34.,
                y + 56.,
                14.,
                TEXT_DIM,
                true,
            );
        }
        let dy = y + 40. + rows_shown as f32 * row_h + 4.;
        self.rule_at(x + 10., dy, w - 20.);
        if let Some(row) = list.rows.get(selected) {
            let mut lines = Vec::new();
            for d in &row.details {
                lines.extend(self.wrap(d, 13., w - 30.));
            }
            for (i, l) in lines.iter().take(4).enumerate() {
                self.text(l, x + 16., dy + 20. + i as f32 * 18., 13., TEXT, false);
            }
        }
        self.text(
            "Enter Use   \u{2190}\u{2192} Target   1\u{2013}0 Hotbar",
            x + 16.,
            y + h - 12.,
            12.,
            TEXT_DIM,
            true,
        );
        self.pick_button("Back", (x + w - 76., y + h - 30., 60., 22.), Pick::Back);
    }

    pub(super) fn inventory(&mut self, model: &Model, field: &FieldState) {
        let view = field.items.clone().or_else(|| items_view_from(model));
        let Some(view) = view else {
            return;
        };
        let rows_n = crate::field::MODERN_ITEM_ROWS;
        let row_h = crate::field::MODERN_ITEM_PITCH;
        let (x, y, w) = (24., 34., 450.);
        let pane_h = 96.;
        let h = 40. + rows_n as f32 * row_h + pane_h + 34.;
        self.window(x, y, w, h, "Inventory");
        self.text_right(
            &format!("{} / {}", view.used, view.capacity),
            x + w - 14.,
            y + 21.,
            15.,
            TEXT,
            false,
        );
        let item_art = self.art.items;
        let top = view.top.min(view.rows.len().saturating_sub(rows_n));
        for (i, row) in view.rows.iter().enumerate().skip(top).take(rows_n) {
            let ry = y + 37. + (i - top) as f32 * row_h;
            if i == view.selected {
                self.selected_row(x + 24., ry, w - 38., row_h - 1.);
            }
            self.hit(x + 24., ry, w - 38., row_h - 1., row.choose);
            let entry = row.item.and_then(|id| item_art.and_then(|a| a.get(id)));
            if let Some(e) = entry {
                let side = self.u(17.);
                let r = R::new(self.u(x + 32.), self.u(ry + 1.), side, side);
                image(
                    self.canvas(),
                    &e.icon.rgba,
                    (e.icon.width, e.icon.height),
                    r,
                    1.,
                );
            }
            let gear = entry.is_some_and(|e| {
                matches!(
                    e.kind,
                    crate::items::ItemKind::Armor | crate::items::ItemKind::Weapon
                )
            }) || row.equipped;
            let name = row
                .item
                .map(|id| item_art.map_or(row.label.as_str(), |a| a.name(id, &row.label)))
                .unwrap_or(row.label.as_str())
                .to_string();
            let rgb = if row.dim {
                TEXT_DIM
            } else if gear {
                TEXT_GEAR
            } else {
                TEXT
            };
            let tags = row
                .item
                .map_or(0., |id| self.rare_ex(id, x + w - 54., ry + 14.));
            let name = self.fit(&name, 13., false, (w - 114. - tags).min(320.));
            self.text(&name, x + 55., ry + 14., 13., rgb, false);
            if row.equipped {
                self.text("E", x + 25., ry + 14., 10., TEXT_GOLD, false);
            }
            let stackable = entry.is_none_or(|e| e.stack > 1) || row.count > 1;
            if stackable && row.count > 0 {
                self.text_right(
                    &row.count.to_string(),
                    x + w - 24.,
                    ry + 14.,
                    13.,
                    TEXT,
                    false,
                );
            }
        }
        if top > 0 {
            self.text_right("\u{25b2}", x + w - 8., y + 48., 10., TEXT_GOLD, false);
        }
        if top + rows_n < view.rows.len() {
            self.text_right(
                "\u{25bc}",
                x + w - 8.,
                y + 37. + rows_n as f32 * row_h - 6.,
                10.,
                TEXT_GOLD,
                false,
            );
        }
        if view.rows.is_empty() {
            self.text("Your bag is empty.", x + 34., y + 60., 14., TEXT_DIM, true);
        }
        // The description pane.
        let dy = y + 40. + rows_n as f32 * row_h + 2.;
        self.rule_at(x + 10., dy, w - 20.);
        let emblem_y = dy;
        self.emblem(x + 16., emblem_y);
        let lines: Vec<String> = match &view.info {
            Some(info) => {
                let owned = info.item.and_then(|id| item_art.and_then(|a| a.get(id)));
                info.help(owned)
            }
            None => Vec::new(),
        };
        let wrapped: Vec<String> = lines
            .iter()
            .flat_map(|l| self.wrap(l, 14., w - 32.))
            .collect();
        for (i, l) in wrapped.iter().take(4).enumerate() {
            self.text(l, x + 16., dy + 24. + i as f32 * 19., 14., TEXT, false);
        }
        // The footer: what the keys do now, or the engine's notice.
        let footer = view.notice.clone().unwrap_or_else(|| match &view.stage {
            ItemStage::Browse => {
                "Enter Use/Drop   Z Sort   1\u{2013}0 Hotbar   Esc Close".to_string()
            }
            ItemStage::Command { .. } => "Choose Use or Drop".to_string(),
            ItemStage::Quantity { count, max } => format!("Quantity {count} / {max}"),
            ItemStage::Confirm { question, .. } => question.clone(),
            ItemStage::Sort { .. } => "Sort: Auto / Manual".to_string(),
            ItemStage::Choose => String::new(),
        });
        let footer = self.fit(&footer, 13., true, w - 120.);
        self.text(&footer, x + 16., y + h - 12., 13., TEXT_DIM, true);
        if let Some(gil) = model.gil {
            self.text_right(
                &format!("{gil} gil"),
                x + w - 14.,
                y + h - 12.,
                13.,
                TEXT_GOLD,
                false,
            );
        }
        // Second-level choices beside the selected row.
        let options: Option<(Vec<&str>, usize, Vec<usize>)> = match &view.stage {
            ItemStage::Command { focus, disabled } => {
                Some((vec!["Use", "Drop"], *focus, disabled.clone()))
            }
            ItemStage::Confirm { yes, .. } => {
                Some((vec!["Yes", "No"], if *yes { 1 } else { 2 }, Vec::new()))
            }
            ItemStage::Sort { focus } => Some((vec!["Auto", "Manual"], *focus, Vec::new())),
            _ => None,
        };
        // re834: the quantity step beside the chosen row.
        if let ItemStage::Quantity { count, max } = view.stage {
            let sel = view.selected.saturating_sub(top).min(rows_n - 1) as f32;
            let question = view
                .help
                .clone()
                .filter(|h| !h.is_empty())
                .unwrap_or_else(|| "Drop how many?".into());
            self.quantity_step(
                count,
                max,
                &question,
                x + w + 8.,
                y + 37. + sel * row_h - 4.,
            );
        } else {
            self.inventory_card(&view, x + w + 8., y);
        }
        if let Some((labels, focus, disabled)) = options {
            let sel = view.selected.saturating_sub(top).min(rows_n - 1) as f32;
            let (px, py) = (x + w + 8., y + 37. + sel * row_h - 4.);
            let r = self.r(px, py, 120., 14. + labels.len() as f32 * 26.);
            let s = self.s;
            panel(self.canvas(), r, s);
            self.bound(r);
            for (i, l) in labels.iter().enumerate() {
                let ry = py + 8. + i as f32 * 26.;
                if i + 1 == focus {
                    self.selected_row(px + 22., ry, 90., 23.);
                }
                let rgb = if disabled.contains(&(i + 1)) {
                    TEXT_DIM
                } else {
                    TEXT
                };
                self.text(l, px + 30., ry + 17., 15., rgb, false);
            }
        }
    }

    pub(super) fn dialogue(&mut self, model: &Model) {
        let Some(Modal::Dialogue {
            actor,
            speaker,
            body,
            reward,
            supplies,
            trade,
            battlefield,
            trial,
            transport,
        }) = &model.modal
        else {
            return;
        };
        let identity = (*actor, speaker.clone(), body.clone());
        if self.hud.dialogue.as_ref() != Some(&identity) {
            self.hud.page = 0;
            self.hud.dialogue = Some(identity);
        }
        let w = (self.w - 80.).min(760.);
        let x = self.w / 2. - w / 2.;
        let rows = 4usize;
        let lines = self.wrap(body, 16., w - 40.);
        self.hud.pages = lines.len().div_ceil(rows).max(1);
        self.hud.page = self.hud.page.min(self.hud.pages - 1);
        let last = self.hud.page + 1 >= self.hud.pages;
        // re826: each offer is clickable when the engine allows it (and,
        // as in Classic, only on the last page for the closing offers).
        let mut offers: Vec<(String, Option<Hit>)> = Vec::new();
        let mut offer = |o: &Option<crate::game::EquipmentReward>,
                         default: &str,
                         hit: Hit,
                         needs_last: bool| {
            if let Some(o) = o {
                offers.push((
                    format!(
                        "{} \u{2014} {}",
                        o.label,
                        o.blocker.as_deref().unwrap_or(default)
                    ),
                    (o.blocker.is_none() && (last || !needs_last)).then_some(hit),
                ));
            }
        };
        let item = |o: &Option<crate::game::EquipmentReward>| o.as_ref().map_or(0, |o| o.item);
        offer(
            reward,
            "Y Claim; then I to equip",
            Hit::ClaimAreaEquipment(item(reward)),
            true,
        );
        offer(supplies, "V Open", Hit::OpenSupplies(item(supplies)), false);
        offer(trade, "G Trade", Hit::DialogueTrade, true);
        offer(battlefield, "V Enter", Hit::BattlefieldEnter, true);
        offer(trial, "B Confirm solo service", Hit::StarsCircle, true);
        offer(transport, "B Travel", Hit::MaatTransport, true);
        let h = 40. + rows as f32 * 22. + offers.len() as f32 * 22. + 40.;
        let y = self.h - 128. - 21. - 24. - h;
        self.window(x, y, w, h, speaker);
        for (i, l) in lines
            .iter()
            .skip(self.hud.page * rows)
            .take(rows)
            .enumerate()
        {
            self.text(l, x + 20., y + 56. + i as f32 * 22., 16., TEXT, false);
        }
        for (i, (o, hit)) in offers.iter().enumerate() {
            let oy = y + 56. + rows as f32 * 22. + i as f32 * 22.;
            let o = self.fit(o, 13., false, w - 50.);
            let s = self.s;
            let (cx, cy) = (self.u(x + 22.), self.u(oy - 5.));
            chevron(self.canvas(), cx, cy, 4. * s, GOLD, 1.);
            let rgb = if hit.is_some() { TEXT_GOLD } else { TEXT_DIM };
            self.text(&o, x + 32., oy, 13., rgb, false);
            if let Some(hit) = hit {
                self.hit(x + 16., oy - 15., w - 32., 20., *hit);
            }
        }
        let more = self.hud.page + 1 < self.hud.pages;
        let hint = if more {
            format!(
                "{}/{}   Enter More   Esc Close",
                self.hud.page + 1,
                self.hud.pages
            )
        } else {
            "E/Enter Continue   Esc Close".to_string()
        };
        self.text(&hint, x + 18., y + h - 12., 12., TEXT_DIM, true);
        let by = y + h - 32.;
        if more {
            self.button(
                "More",
                x + w - 196.,
                by,
                86.,
                24.,
                Some(Hit::DialoguePage(true)),
                false,
            );
        } else {
            self.button(
                "Continue",
                x + w - 196.,
                by,
                86.,
                24.,
                Some(Hit::DialogueContinue),
                false,
            );
        }
        self.button(
            "Close",
            x + w - 102.,
            by,
            86.,
            24.,
            Some(Hit::DialogueClose),
            false,
        );
    }
}

/// The inventory rows from the engine's own item modal (no owned windows).
fn items_view_from(model: &Model) -> Option<ItemView> {
    let Some(Modal::Items {
        bag_capacity,
        choices,
        selected,
        label,
        details,
        confirmation,
        ..
    }) = &model.modal
    else {
        return None;
    };
    let index = selected
        .and_then(|id| choices.iter().position(|c| c.id == id))
        .unwrap_or(0);
    let rows_n = crate::field::ITEM_ROWS;
    Some(ItemView {
        screen: ItemScreen::Items,
        bag: "Inventory".into(),
        used: choices.len(),
        capacity: *bag_capacity,
        rows: choices
            .iter()
            .map(|c| crate::field::ItemRow {
                item: Some(c.id & 0xffff),
                label: c.label.clone(),
                count: c.count,
                equipped: c.equipped,
                dim: false,
                choose: Hit::ChooseItem(c.id),
            })
            .collect(),
        selected: index,
        top: index.saturating_sub(rows_n - 1),
        stage: match confirmation {
            Some(c) => ItemStage::Confirm {
                question: format!("Drop {} x{}?", c.label, c.count),
                yes: c.yes,
            },
            None => ItemStage::Browse,
        },
        info: selected.map(|id| crate::field::ItemInfo {
            item: Some(id),
            label: label.clone(),
            lines: details.clone(),
            note: None,
        }),
        slots: Vec::new(),
        slot: 0,
        stats: (None, None),
        sheet: Vec::new(),
        combat: Vec::new(),
        resists: Vec::new(),
        help: None,
        notice: None,
        hotkeys: String::new(),
        frame: 0,
        focus_ticks: 0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn glyph_initials_keep_roman_numerals() {
        assert_eq!(initials("Cure II"), "CII");
        assert_eq!(initials("Provoke"), "Pro");
        assert_eq!(initials("Fast Blade"), "FB");
        assert_eq!(initials(""), "");
    }
    #[test]
    fn menu_rows_without_owned_records_use_the_original_order() {
        let rows = menu_rows(MenuKind::Main, None);
        let labels: Vec<_> = rows.iter().map(|r| r.1).collect();
        assert_eq!(
            labels,
            [
                "Status",
                "Equipment",
                "Magic",
                "Items",
                "Synthesis",
                "Abilities",
                "Party",
                "Trade",
                "Search",
                "Linkshell",
                "Region Info",
                "Map",
                // ENGINE: after the original twelve.
                "Key Items"
            ]
        );
        assert_eq!(menu_words(MenuKind::Social).1, Some(2));
    }
}
