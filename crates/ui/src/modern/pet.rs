//! The Modern interface's pet gauge (ENGINE-AUTHORED look, in the Modern
//! windows' own style; what it shows and when follow `crate::pet`): a
//! window just above the party list, right-aligned with it, with the
//! pet's name and TP on its first line and its HP and MP as the party
//! rows draw theirs (MP as a dash for a pet without MP; no TP for a
//! luopan). The HUD layout editor moves it ("Pet gauge").
use super::draw::*;
use super::*;
use crate::pet::PetGauge;

/// The window's width (the party rows' with their margin) and height.
const SIZE: (f32, f32) = (306., 52.);
/// The gap kept over the party list's heading.
const OVER_PARTY: f32 = 6.;
/// The enemy gauge's height.
const ENEMY: f32 = 40.;
/// A gauge column's width and the step to the next.
const COLUMN: f32 = 142.;
const COLUMN_STEP: f32 = 152.;

impl Painter<'_> {
    /// The pet window's own rect: over the party list's heading.
    pub(super) fn pet_rect(&self, field: &FieldState) -> R {
        let party = self.party_rect(field);
        let right = self.w - 14.;
        R::new(
            right - SIZE.0,
            party.y - OVER_PARTY - SIZE.1,
            SIZE.0,
            SIZE.1,
        )
    }

    /// The enemy gauge's rect: over the party list's heading, or over the
    /// pet window while a pet is out.
    pub(super) fn enemy_rect(&self, field: &FieldState) -> R {
        let pet = self.pet_rect(field);
        let bottom = if self.hud.pet.is_some() {
            pet.y - OVER_PARTY
        } else {
            pet.y + pet.h
        };
        R::new(pet.x, bottom - ENEMY, SIZE.0, ENEMY)
    }

    /// The enemy gauge (`crate::enemy`): its name, the percent of its HP
    /// left and the bar.
    pub(super) fn enemy_window(&mut self, enemy: &crate::enemy::EnemyGauge, field: &FieldState) {
        let r = self.enemy_rect(field);
        let s = self.s;
        let px = self.r(r.x, r.y, r.w, r.h);
        panel(self.canvas(), px, s);
        self.bound(px);
        let label = format!("{}%", enemy.percent());
        let room = SIZE.0 - 22. - self.numeral_width(&label, 15.);
        self.numeral_right(&label, r.x + SIZE.0 - 6., r.y + 19., 15., TEXT);
        let name = self.fit(&enemy.name, 15., true, room);
        self.text(&name, r.x + 6., r.y + 19., 15., [246, 150, 128], true);
        let g = self.r(r.x + 6., r.y + 27., SIZE.0 - 12., 6.);
        gauge(self.canvas(), g, enemy.hp.0, enemy.hp.1, HP, s);
    }

    pub(super) fn pet_window(&mut self, pet: &PetGauge, field: &FieldState) {
        let r = self.pet_rect(field);
        let s = self.s;
        let px = self.r(r.x, r.y, r.w, r.h);
        panel(self.canvas(), px, s);
        self.bound(px);
        let x = r.x + 6.;
        let mut room = SIZE.0 - 12.;
        if let Some(tp) = pet.tp {
            let label = format!("TP {tp}");
            let rgb = if tp >= 1000 { TP } else { TEXT_DIM };
            room -= self.numeral_width(&label, 13.) + 10.;
            self.numeral_right(&label, r.x + SIZE.0 - 6., r.y + 18., 13., rgb);
        }
        let name = self.fit(&pet.name, 15., true, room);
        self.text(&name, x, r.y + 18., 15., [150, 196, 240], true);
        let y = r.y + 20.;
        for (j, (label, v, rgb)) in [("HP", pet.hp, HP), ("MP", pet.mp, MP)]
            .into_iter()
            .enumerate()
        {
            let bx = x + j as f32 * COLUMN_STEP;
            self.text(label, bx, y + 15., 11., TEXT_DIM, false);
            if v.1 == 0 {
                self.text_right("—", bx + COLUMN, y + 15., 13., TEXT_DIM, false);
                continue;
            }
            self.numeral_right(&v.0.to_string(), bx + COLUMN, y + 15., 15., TEXT);
            let g = self.r(bx, y + 20., COLUMN, 5.);
            gauge(self.canvas(), g, v.0, v.1, rgb, s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::placement::Element;

    fn font() -> Option<Vec<u8>> {
        [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok())
    }

    fn overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
        a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
    }

    fn party(n: usize) -> FieldState {
        FieldState {
            party: (0..n)
                .map(|i| crate::field::Member {
                    name: format!("Member {i}"),
                    hp: (100, 100),
                    mp: (10, 20),
                    statuses: (0..8).collect(),
                    ..crate::field::Member::default()
                })
                .collect(),
            log: (0..9).map(|i| format!("Line {i}")).collect(),
            ..FieldState::default()
        }
    }

    /// Every member's TP stands in its row, the companions' too.
    #[test]
    fn party_rows_show_every_members_tp() {
        let Some(font) = font() else {
            return;
        };
        let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
        hud.set_modern_fonts(font, None).unwrap();
        hud.set_modern(Some(super::super::tests::state()));
        let mut field = party(3);
        for (m, tp) in field.party.iter_mut().zip([851, 1000, 3000]) {
            m.tp = tp;
        }
        hud.set_field(field);
        hud.update_game(super::super::tests::model(), (1280, 720), 1.)
            .unwrap();
        for tp in ["851", "1000", "3000"] {
            assert!(hud.visible_lines().iter().any(|l| l == tp), "{tp}");
        }
    }

    /// The enemy gauge shows during a fight, with and without a pet, clear
    /// of the other default elements at every party size.
    #[test]
    fn the_modern_enemy_gauge_shows_by_the_party_clear_of_the_hud() {
        let Some(font) = font() else {
            return;
        };
        for screen in [(1280, 720), (1920, 1080), (1024, 768), (2560, 1440)] {
            for (n, pet) in (1..=6).flat_map(|n| [(n, false), (n, true)]) {
                let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
                hud.set_modern_fonts(font.clone(), None).unwrap();
                hud.set_modern(Some(super::super::tests::state()));
                hud.set_field(party(n));
                hud.set_pet_gauge(pet.then(PetGauge::sample));
                let enemy = |hp| {
                    Some(crate::enemy::EnemyGauge {
                        name: "Mandragora".into(),
                        hp: (hp, 100),
                    })
                };
                hud.set_enemy_gauge(enemy(62));
                hud.update_game(super::super::tests::model(), screen, 1.)
                    .unwrap();
                let rects = hud.layout_rects().to_vec();
                let mine = rects
                    .iter()
                    .find(|r| r.element == Element::ModernEnemy)
                    .expect("the enemy gauge is a layout element")
                    .rect;
                for other in rects.iter().filter(|r| r.element != Element::ModernEnemy) {
                    assert!(
                        !overlap(mine, other.rect),
                        "{:?} {:?} under {mine:?} at {screen:?}, {n} in the party, pet {pet}",
                        other.element,
                        other.rect
                    );
                }
                assert!(hud.visible_lines().iter().any(|l| l == "62%"));
                hud.set_enemy_gauge(enemy(41));
                hud.update_game(super::super::tests::model(), screen, 1.)
                    .expect("lost HP repaints");
                assert!(hud.visible_lines().iter().any(|l| l == "41%"));
                hud.set_enemy_gauge(None);
                hud.update_game(super::super::tests::model(), screen, 1.)
                    .expect("the end of the fight repaints");
                assert!(!hud
                    .layout_rects()
                    .iter()
                    .any(|r| r.element == Element::ModernEnemy));
            }
        }
    }

    /// The target bar has a line for what an examination tells, and none
    /// when nothing stands out.
    #[test]
    fn the_target_bar_shows_an_examination_only_when_it_tells_something() {
        let Some(font) = font() else {
            return;
        };
        let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
        hud.set_modern_fonts(font, None).unwrap();
        hud.set_modern(Some(super::super::tests::state()));
        hud.set_field(party(1));
        let mut model = super::super::tests::model();
        model.target = Some(crate::game::Target {
            name: "Tiny Mandragora".into(),
            distance: "4.4'".into(),
            detail: "Easy prey".into(),
            hp: Some((40, 50)),
            hostile: true,
            notorious: false,
            note: String::new(),
        });
        hud.update_game(model.clone(), (1280, 720), 1.).unwrap();
        assert!(!hud.visible_lines().iter().any(|l| l.contains("evasion")));
        model.target.as_mut().unwrap().note = "High evasion, low defense".into();
        hud.update_game(model, (1280, 720), 1.).unwrap();
        let lines = hud.visible_lines();
        for want in ["Easy prey", "High evasion, low defense"] {
            assert!(lines.iter().any(|l| l == want), "{want}: {lines:?}");
        }
    }

    /// Shown only with a pet out, with its name, HP, MP and TP (no TP for
    /// a luopan, a dash for no MP), clear of the other default elements
    /// at every party size; it goes when the pet does.
    #[test]
    fn the_modern_pet_window_shows_with_a_pet_clear_of_the_hud() {
        let Some(font) = font() else {
            return;
        };
        for screen in [(1280, 720), (1920, 1080), (1024, 768), (2560, 1440)] {
            for n in 1..=6 {
                let mut hud = crate::hud::SceneHud::new(font.clone()).unwrap();
                hud.set_modern_fonts(font.clone(), None).unwrap();
                hud.set_modern(Some(super::super::tests::state()));
                hud.set_field(party(n));
                hud.update_game(super::super::tests::model(), screen, 1.)
                    .unwrap();
                assert!(!hud
                    .layout_rects()
                    .iter()
                    .any(|r| r.element == Element::ModernPet));
                hud.set_pet_gauge(Some(PetGauge {
                    name: "Ifrit".into(),
                    hp: (300, 600),
                    mp: (40, 80),
                    tp: Some(1200),
                }));
                hud.update_game(super::super::tests::model(), screen, 1.)
                    .expect("a pet repaints");
                let lines = hud.visible_lines();
                for want in ["Ifrit", "TP 1200", "300", "40"] {
                    assert!(lines.iter().any(|l| l == want), "{want}: {lines:?}");
                }
                let rects = hud.layout_rects().to_vec();
                let mine = rects
                    .iter()
                    .find(|r| r.element == Element::ModernPet)
                    .expect("the pet window is a layout element")
                    .rect;
                assert!(mine.0 >= 0. && mine.0 + mine.2 <= screen.0 as f32);
                assert!(mine.1 >= 0. && mine.1 + mine.3 <= screen.1 as f32);
                for other in rects.iter().filter(|r| r.element != Element::ModernPet) {
                    assert!(
                        !overlap(mine, other.rect),
                        "{:?} {:?} under the pet window {mine:?} at {screen:?}, {n} in the party",
                        other.element,
                        other.rect
                    );
                }
                // A luopan: no TP; no MP: a dash. The values follow.
                hud.set_pet_gauge(Some(PetGauge {
                    name: "Luopan".into(),
                    hp: (900, 1650),
                    mp: (0, 0),
                    tp: None,
                }));
                hud.update_game(super::super::tests::model(), screen, 1.)
                    .expect("new values repaint");
                let lines = hud.visible_lines();
                assert!(lines.iter().any(|l| l == "900"), "{lines:?}");
                assert!(!lines.iter().any(|l| l.starts_with("TP ")), "{lines:?}");
                hud.set_pet_gauge(None);
                hud.update_game(super::super::tests::model(), screen, 1.)
                    .expect("the release repaints");
                assert!(!hud
                    .layout_rects()
                    .iter()
                    .any(|r| r.element == Element::ModernPet));
                assert!(!hud.visible_lines().iter().any(|l| l == "Luopan"));
            }
        }
    }
}
