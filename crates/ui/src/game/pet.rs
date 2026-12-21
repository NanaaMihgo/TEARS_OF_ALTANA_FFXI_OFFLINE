//! The Classic interface's pet gauge (`crate::pet`): the pet's name, its
//! HP bar and its TP, as the original client draws its pet line, laid out
//! as a party row (HP bar at the row's +26,+7, TP figure ending at +48).
//!
//! ENGINE-AUTHORED: the window around the line. The client draws the line
//! from the party list's own code just above the list, and its UI data has
//! no record of its own for it; which frame (if any) stands under it was
//! not traced. The engine draws it on the client's window theme (the
//! frame its own windows use, `crate::skin`) at the one-row party
//! window's size, 112x34 with the row 3,7 in, untitled (the party
//! windows' own frames carry the "Party" title); without the window
//! theme, on a plain shade of the same size. No HUD cache change is
//! needed. Its place: just above the party list, right-aligned with it; where that
//! would run into the target window (a party of five or six), just above
//! the target window and its title (and, on a screen narrow enough that
//! the hotbar stands over the target window, above the hotbar and the
//! macro palette's place too). The HUD layout editor moves it ("Pet
//! gauge").
use super::*;
use crate::field::FieldArt;
use crate::layout::Transform;
use crate::pet::PetGauge;
use crate::placement::Element;

/// The window (the one-row party window's size) and its row's anchor.
pub(crate) const FRAME: (i32, i32, i32, i32) = (0, 0, 112, 34);
const ROW: (i32, i32) = (3, 7);
/// The gap kept between the pet window and the window under it.
pub(crate) const GAP: i32 = 2;
/// The hotbar's hint line over it.
const HINT: i32 = 16;

fn intersects(a: (i32, i32, i32, i32), b: (i32, i32, i32, i32)) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

impl GameHud {
    /// The pet gauge to draw (`None`: no pet out; Modern draws its own
    /// from the same value).
    pub fn set_pet_gauge(&mut self, pet: Option<PetGauge>) {
        self.pet = pet;
    }

    /// The target window as drawn this frame (with its title), in UI
    /// units: its own place moved by the player's layout.
    fn target_drawn(&self, art: &FieldArt, screen: (u32, u32)) -> Option<(i32, i32, i32, i32)> {
        let menu = art.menu("targetwi")?;
        let t = art.place("targetwi", screen);
        let r = menu.rect(0);
        let (dx, dy) = self.layout.offset(
            Element::ClassicTarget,
            (t.ox + r.0 as f32, t.oy + r.1 as f32),
            (r.2 as f32, r.3 as f32),
            (screen.0 as f32, screen.1 as f32),
        );
        let d = art.drawn_rect("targetwi").unwrap_or(r);
        Some((t.ox as i32 + dx + d.0, t.oy as i32 + dy + d.1, d.2, d.3))
    }

    /// `r` (UI units) moved where the player's layout puts `element`.
    fn moved(&self, element: Element, r: (i32, i32, i32, i32), screen: (u32, u32)) -> (i32, i32) {
        let (dx, dy) = self.layout.offset(
            element,
            (r.0 as f32, r.1 as f32),
            (r.2 as f32, r.3 as f32),
            (screen.0 as f32, screen.1 as f32),
        );
        (r.0 + dx, r.1 + dy)
    }

    /// The hotbar's rect with its hint line over it, when it is shown.
    fn hotbar_drawn(&self, art: &FieldArt, screen: (u32, u32)) -> Option<(i32, i32, i32, i32)> {
        self.hotbar.as_ref()?;
        let (x, y) = Self::hotbar_home(art, screen);
        let bar = super::hotbar::BAR;
        let (x, y) = self.moved(Element::ClassicHotbar, (x, y, bar.0, bar.1), screen);
        Some((x, y - HINT, bar.0, bar.1 + HINT))
    }

    /// The macro palette's place with its tab (it shows while Ctrl or
    /// Alt is held; the pet window keeps clear of it either way).
    fn palette_drawn(&self, art: &FieldArt, screen: (u32, u32)) -> (i32, i32, i32, i32) {
        let (x, y) = Self::palette_home(art, screen);
        let (w, h) = (
            super::palette::WINDOW.0,
            super::palette::WINDOW.1 + super::palette::TAB,
        );
        let (x, y) = self.moved(Element::ClassicMacros, (x, y, w, h), screen);
        (x, y, w, h)
    }

    /// The enemy gauge to draw (`None`: no fight; Modern draws its own from
    /// the same value).
    pub fn set_enemy_gauge(&mut self, enemy: Option<crate::enemy::EnemyGauge>) {
        self.enemy = enemy;
    }

    /// The pet window's own place (its transform before the player's
    /// layout) over the party list drawn with `party` (its record and
    /// transform).
    pub(crate) fn pet_home(
        &self,
        art: &FieldArt,
        party: (&str, Transform),
        screen: (u32, u32),
    ) -> Transform {
        self.stack_home(art, party, None, screen)
    }

    /// The place of a window of the pet window's size over the party list,
    /// clear of `under` too (a window already stacked there).
    fn stack_home(
        &self,
        art: &FieldArt,
        party: (&str, Transform),
        under: Option<(i32, i32, i32, i32)>,
        screen: (u32, u32),
    ) -> Transform {
        let frame = FRAME;
        let (name, pt) = party;
        let (right, top) = match art.menu(name) {
            Some(menu) => {
                let r = menu.rect(0);
                let d = art.drawn_rect(name).unwrap_or(r);
                (pt.ox as i32 + r.0 + r.2, pt.oy as i32 + r.1.min(d.1))
            }
            None => (screen.0 as i32 - 16, screen.1 as i32 - 50),
        };
        let ox = right - (frame.0 + frame.2);
        let mut oy = top - GAP - (frame.1 + frame.3);
        let at = |oy: i32| (ox + frame.0, oy + frame.1, frame.2, frame.3);
        // Up past what stands in the way: the target window, and on a
        // narrow screen the hotbar (with its hint line) and the macro
        // palette's places over it.
        let obstacles = [
            self.target_drawn(art, screen),
            self.hotbar_drawn(art, screen),
            Some(self.palette_drawn(art, screen)),
            under,
        ];
        for _ in 0..obstacles.len() {
            let Some(o) = obstacles.iter().flatten().find(|o| intersects(at(oy), **o)) else {
                break;
            };
            oy = oy.min(o.1 - GAP - (frame.1 + frame.3));
        }
        Transform {
            sx: 1.,
            sy: 1.,
            ox: ox as f32,
            oy: oy as f32,
        }
    }

    /// Paint the pet window over the party list drawn with `party`.
    pub(super) fn classic_pet_gauge(
        &mut self,
        art: &FieldArt,
        party: (&str, Transform),
        screen: (u32, u32),
    ) {
        let Some(pet) = self.pet.clone() else {
            return;
        };
        let home = self.pet_home(art, party, screen);
        let t = self.stacked_window(Element::ClassicPet, home, screen);
        self.pet_row(art, t, ROW, &pet);
    }

    /// Paint the enemy gauge (`crate::enemy`) over the party list drawn with
    /// `party`, above the pet window while a pet is out.
    pub(super) fn classic_enemy_gauge(
        &mut self,
        art: &FieldArt,
        party: (&str, Transform),
        screen: (u32, u32),
    ) {
        let Some(enemy) = self.enemy.clone() else {
            return;
        };
        let pet = self.pet.is_some().then(|| {
            let t = self.pet_home(art, party, screen);
            let r = (t.ox as i32, t.oy as i32, FRAME.2, FRAME.3);
            let (x, y) = self.moved(Element::ClassicPet, r, screen);
            (x, y, FRAME.2, FRAME.3)
        });
        let home = self.stack_home(art, party, pet, screen);
        let t = self.stacked_window(Element::ClassicEnemy, home, screen);
        self.enemy_row(art, t, ROW, &enemy);
    }

    /// The empty window of a gauge over the party list; its transform.
    fn stacked_window(
        &mut self,
        element: Element,
        home: Transform,
        screen: (u32, u32),
    ) -> Transform {
        let t = self.placed_at(element, home, FRAME, screen);
        let px = self.rect_px(t, FRAME);
        if self.skin.is_some() {
            self.theme_under(t, FRAME);
        } else {
            let w = self.canvas.width as usize;
            for y in px.y..px.y + px.h {
                for x in px.x..px.x + px.w {
                    let i = (y as usize * w + x as usize) * 4;
                    crate::hud::blend(&mut self.canvas.pixels[i..i + 4], [16, 14, 24], 0.7);
                }
            }
        }
        self.bounds.push(px);
        t
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::field::{FieldState, Member, RetailField};
    use crate::placement::{Layout, Placement};

    pub(crate) fn gauge(tp: Option<u32>) -> PetGauge {
        PetGauge {
            name: "Carbuncle".into(),
            hp: (40, 80),
            mp: (25, 50),
            tp,
        }
    }

    fn party(n: usize) -> FieldState {
        FieldState {
            party: (0..n)
                .map(|i| Member {
                    name: format!("Member{i}"),
                    hp: (100, 100),
                    mp: (10, 20),
                    tp: 7,
                    ..Member::default()
                })
                .collect(),
            log: vec!["Hello".into()],
            ..FieldState::default()
        }
    }

    fn rect(hud: &GameHud, e: Element) -> Option<(f32, f32, f32, f32)> {
        hud.layout_rects()
            .iter()
            .find(|r| r.element == e)
            .map(|r| r.rect)
    }

    fn apart(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1
    }

    /// Shown only with a pet out, with its name and TP (not a luopan's);
    /// above the party list, or above the target window when the list is
    /// too tall; movable.
    #[test]
    fn the_pet_window_shows_with_a_pet_above_the_party_list() {
        let Some(mut hud) = super::super::field::tests::hud_with_art() else {
            return;
        };
        let screen = (1280, 720);
        hud.set_retail_field(Some(RetailField {
            log_rows: crate::field::LOG_LINES,
            ui_percent: 100,
        }));
        hud.set_field(party(2));
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        assert!(rect(&hud, Element::ClassicPet).is_none());
        assert!(!hud.visible_lines().iter().any(|l| l.contains("Carbuncle")));
        hud.set_pet_gauge(Some(gauge(Some(1450))));
        hud.update(super::super::field::tests::model(), screen, 1.)
            .expect("a new pet repaints");
        let pet = rect(&hud, Element::ClassicPet).expect("the pet window is placed");
        let list = rect(&hud, Element::ClassicParty).unwrap();
        assert!(pet.1 + pet.3 <= list.1, "{pet:?} over {list:?}");
        assert!(
            (pet.0 + pet.2 - (list.0 + list.2)).abs() <= 1.,
            "{pet:?} {list:?}"
        );
        let lines = hud.visible_lines();
        for want in ["Carbuncle", "1450"] {
            assert!(lines.iter().any(|l| l.contains(want)), "{want}: {lines:?}");
        }
        // A luopan: HP only.
        hud.set_pet_gauge(Some(PetGauge {
            name: "Luopan".into(),
            tp: None,
            ..gauge(None)
        }));
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        let lines = hud.visible_lines();
        assert!(lines.iter().any(|l| l.contains("Luopan")), "{lines:?}");
        assert!(!lines.iter().any(|l| l == "0" || l == "1450"), "{lines:?}");
        // The same values do not repaint; the pet's TP does.
        assert!(hud
            .update(super::super::field::tests::model(), screen, 1.)
            .is_none());
        hud.set_pet_gauge(Some(gauge(Some(1460))));
        assert!(hud
            .update(super::super::field::tests::model(), screen, 1.)
            .is_some());
        // Released: gone.
        hud.set_pet_gauge(None);
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        assert!(rect(&hud, Element::ClassicPet).is_none());
        assert!(!hud.visible_lines().iter().any(|l| l.contains("Carbuncle")));
        // A party list too tall for the room under the target window (here
        // the list moved up to just under it): above the target window.
        hud.set_pet_gauge(Some(gauge(Some(0))));
        let mut layout = Layout::default();
        layout.set(
            Element::ClassicParty,
            Placement::from_rect((1152., 575.), (112., 48.), (1280., 720.), 100),
        );
        hud.set_layout(layout, None);
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        let pet = rect(&hud, Element::ClassicPet).unwrap();
        let list = rect(&hud, Element::ClassicParty).unwrap();
        assert!(apart(pet, list), "{pet:?} {list:?}");
        // The test target window: (384, 252, 112, 44) from the bottom right.
        let target = (1152., 524., 112., 44.);
        assert!(apart(pet, target), "{pet:?} {target:?}");
        assert_eq!(pet.1 + pet.3 + GAP as f32, target.1, "{pet:?}");
        // Moved with the layout editor.
        let mut layout = Layout::default();
        layout.set(
            Element::ClassicPet,
            Placement::from_rect((40., 300.), (pet.2, pet.3), (1280., 720.), 100),
        );
        hud.set_layout(layout, None);
        hud.update(super::super::field::tests::model(), screen, 1.)
            .unwrap();
        let moved = rect(&hud, Element::ClassicPet).unwrap();
        assert_eq!((moved.0, moved.1), (40., 300.));
    }

    /// The enemy gauge stands over the party list, clear of the pet window
    /// and the target window at every party size; it repaints as the enemy
    /// loses HP and goes when the fight ends.
    #[test]
    fn the_enemy_gauge_stacks_clear_of_the_pet_and_the_target() {
        let Some(mut hud) = super::super::field::tests::hud_with_art() else {
            return;
        };
        let screen = (1280, 720);
        hud.set_retail_field(Some(RetailField {
            log_rows: crate::field::LOG_LINES,
            ui_percent: 100,
        }));
        let enemy = |hp| {
            Some(crate::enemy::EnemyGauge {
                name: "Mandragora".into(),
                hp: (hp, 100),
            })
        };
        let model = super::super::field::tests::model;
        for n in 1..=6 {
            for pet in [false, true] {
                hud.set_field(party(n));
                hud.set_pet_gauge(pet.then(|| gauge(Some(100))));
                hud.set_enemy_gauge(enemy(62));
                hud.update(model(), screen, 1.).expect("an enemy repaints");
                let mine = rect(&hud, Element::ClassicEnemy).expect("placed");
                for other in [
                    Element::ClassicParty,
                    Element::ClassicPet,
                    Element::ClassicTarget,
                ] {
                    if let Some(r) = rect(&hud, other) {
                        assert!(apart(mine, r), "{mine:?} {other:?} {r:?} {n} {pet}");
                    }
                }
                let lines = hud.visible_lines();
                for want in ["Mandragora", "62%"] {
                    assert!(lines.iter().any(|l| l.contains(want)), "{want}: {lines:?}");
                }
                hud.set_enemy_gauge(enemy(40));
                assert!(hud.update(model(), screen, 1.).is_some());
                hud.set_enemy_gauge(None);
                hud.update(model(), screen, 1.).unwrap();
                assert!(rect(&hud, Element::ClassicEnemy).is_none());
            }
        }
    }
}
