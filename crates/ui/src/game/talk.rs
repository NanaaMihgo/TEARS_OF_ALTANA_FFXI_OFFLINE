//! NPC talk on the client's event message window (Classic, retail field).
//!
//! Retail: the event message window (`logwindo`, the window cutscene text
//! already uses), with its owned text and the client's "Name : text" line.
//! Engine-authored: the engine's offers (claim, supplies, trade, battle,
//! trial, transport) as choice rows at the window's foot, each with the
//! engine's notice after its label when it is not available; the text
//! paged to the rows the offers leave; a click on the text turns the page,
//! and on the last page continues (retail advances on the confirm key);
//! the page count and a Close mark on the help line.
use super::retail::{GOLD, GREY};
use super::*;
use crate::field::FieldState;
use crate::field::{EventWindow, LINE, LOG_LINES};
use crate::layout::Transform;

/// An offer's indent in its row (design units, authored).
const OFFER_X: i32 = 16;

/// Text rows kept on every page (the offers take the rest).
const MIN_TEXT_ROWS: usize = 2;
/// The event window's width inside the UI viewport: the field log's
/// (`W - 160`), its text 8 px narrower.
const LOG_MARGIN: i32 = 160;

impl GameHud {
    pub(super) fn retail_dialogue_ready(&self, m: &Model) -> bool {
        !self.engine_windows
            && matches!(&m.modal, Some(Modal::Dialogue { .. }))
            && self.has_records(&["logwindo", "helpwind"])
    }

    /// The owned field's event window with the talk, then its targets.
    pub(super) fn retail_dialogue(
        &mut self,
        m: &Model,
        screen: (u32, u32),
        shown: [i32; 4],
    ) -> (u32, u32) {
        let (
            Some(Modal::Dialogue {
                actor,
                speaker,
                body,
                reward,
                supplies,
                trade,
                battlefield,
                trial,
                transport,
            }),
            Some(art),
        ) = (&m.modal, self.field_art.clone())
        else {
            return (0, 0);
        };
        let identity = (*actor, speaker.clone(), body.clone());
        if self.dialogue.as_ref() != Some(&identity) {
            self.page = 0;
            self.dialogue = Some(identity);
        }
        // The offers: label, hit, ready (and on the last page only).
        let mut offers: Vec<(String, Hit, Option<String>, bool)> = Vec::new();
        let mut add = |offer: &Option<EquipmentReward>, label: String, hit: Hit, last: bool| {
            if let Some(o) = offer {
                offers.push((label, hit, o.blocker.clone(), last));
            }
        };
        if let Some(r) = reward {
            add(
                reward,
                format!("Claim {}", r.label),
                Hit::ClaimAreaEquipment(r.item),
                true,
            );
        }
        if let Some(s) = supplies {
            add(supplies, s.label.clone(), Hit::OpenSupplies(s.item), false);
        }
        if let Some(o) = trade {
            add(
                trade,
                format!("Trade: {}", o.label),
                Hit::DialogueTrade,
                false,
            );
        }
        if let Some(o) = battlefield {
            add(
                battlefield,
                format!("Enter battle: {}", o.label),
                Hit::BattlefieldEnter,
                true,
            );
        }
        if let Some(o) = trial {
            add(
                trial,
                format!("Shattering Stars: {}", o.label),
                Hit::StarsCircle,
                true,
            );
        }
        if let Some(o) = transport {
            add(
                transport,
                format!("Travel to arena: {}", o.label),
                Hit::MaatTransport,
                true,
            );
        }
        let text_w = (screen.0 as i32 - LOG_MARGIN).max(64) - 8;
        let text_rows = LOG_LINES.saturating_sub(offers.len()).max(MIN_TEXT_ROWS);
        let said = if speaker.is_empty() {
            body.clone()
        } else {
            format!("{speaker} : {body}")
        };
        let lines: Vec<String> = said.split('\n').flat_map(|p| art.wrap(p, text_w)).collect();
        self.pages = lines.len().div_ceil(text_rows).max(1);
        self.page = self.page.min(self.pages - 1);
        let last = self.page + 1 == self.pages;
        let page: Vec<String> = lines
            .iter()
            .skip(self.page * text_rows)
            .take(text_rows)
            .cloned()
            .collect();
        let options: Vec<String> = offers
            .iter()
            .map(|(label, _, blocker, _)| {
                let row = match blocker {
                    Some(b) => format!("{label} - {b}"),
                    None => label.clone(),
                };
                art.fit_ellipsis(&row, text_w - OFFER_X)
            })
            .collect();
        let event = EventWindow {
            position: (None, None),
            lines: page.clone(),
            options: vec![],
            items: vec![],
            selected: 0,
        };
        // The event window in the owned field's own path (only it shows).
        let saved: FieldState = self.field.clone();
        self.field.event = Some(EventWindow {
            // The offers' rows are kept in the window and drawn below.
            lines: page
                .iter()
                .cloned()
                .chain(options.iter().map(|_| " ".to_string()))
                .collect(),
            ..event
        });
        let quiet = Model {
            modal: None,
            ..m.clone()
        };
        let b = self.bounds.len();
        let heights = self.owned_field(&quiet, screen, shown);
        self.field = saved;
        let Some(window) = self.bounds.get(b..).and_then(|r| r.last().copied()) else {
            return heights;
        };
        // The rows from the window's foot: text, then the offers.
        let t = art.place("logwindo", screen);
        let row_h = (LINE as f32 * t.sy).round() as u32;
        let bottom = window.y + window.h;
        let n = (page.len() + options.len()) as u32;
        let row = |i: u32| Rect {
            x: window.x,
            y: bottom.saturating_sub(row_h * (n - i)),
            w: window.w,
            h: row_h,
        };
        let text = Rect {
            h: row_h * page.len() as u32,
            ..row(0)
        };
        let advance = if last {
            Hit::DialogueContinue
        } else {
            Hit::DialoguePage(true)
        };
        self.hits.push((text, advance));
        for (k, (_, hit, blocker, final_only)) in offers.iter().enumerate() {
            let r = row(page.len() as u32 + k as u32);
            let ready = blocker.is_none() && (last || !final_only);
            let rt = Transform {
                ox: r.x as f32,
                oy: r.y as f32,
                ..t
            };
            let tint = if ready { GOLD } else { GREY };
            self.owned_text(
                &art,
                rt,
                &options[k],
                (4 + OFFER_X, 0),
                tint,
                text_w - OFFER_X,
            );
            if ready {
                self.hits.push((r, *hit));
            }
        }
        let count = if self.pages > 1 {
            format!("{}/{}", self.page + 1, self.pages)
        } else {
            String::new()
        };
        self.retail_help(&art, screen, &count, None, Some(Hit::DialogueClose));
        if self.page > 0 {
            // Back a page: the help line's left (authored).
            if let Some(menu) = art.menu("helpwind") {
                let ht = art.place("helpwind", screen);
                let (hx, hy, _, hh) = menu.rect(0);
                let r = self.rect_px(ht, (hx, hy, 48, hh));
                self.hits.push((r, Hit::DialoguePage(false)));
            }
        }
        heights
    }
}
