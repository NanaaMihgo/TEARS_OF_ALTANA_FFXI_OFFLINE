//! re834: the Modern versions of the career sub-pages that re826 left to
//! Classic: Job Abilities, Party Abilities, Weapon Skills, Skillchains,
//! Maat's trials and the five Skills pages. Each reads the same modal the
//! Classic page reads and registers the same [`Hit`]s (a disabled Classic
//! button is a disabled Modern one), so the pointer and keys drive the
//! existing handlers. Labels, details, blockers and summaries are the
//! engine's own; nothing here decides anything.
use super::draw::*;
use super::*;
use crate::game::{AbilityChoice, ServiceChoice, WeaponSkillChoice};

/// The Skills pages' titles (`Modal::Skills::page`, 0..=6).
pub const SKILL_PAGES: [&str; 7] = [
    "Combat", "Melee", "Defense", "Ranged", "Traits", "Crafts", "Magic",
];

/// The rows of a paged list around `selected` (`per` a page): the first
/// row shown and the page count.
fn page_of<T>(rows: &[T], at: usize, per: usize) -> (usize, usize) {
    (at / per * per, rows.len().div_ceil(per).max(1))
}

impl Painter<'_> {
    /// The common frame of a career page: the window, its title and a
    /// right-aligned page counter. Returns (x, y, w, h).
    fn career_frame(
        &mut self,
        title: &str,
        h: f32,
        counter: Option<String>,
    ) -> (f32, f32, f32, f32) {
        let (x, y, w) = self.place(720., h);
        self.window(x, y, w, h, title);
        if let Some(c) = counter {
            self.text_right(&c, x + w - 16., y + 22., 13., TEXT_DIM, false);
        }
        (x, y, w, h)
    }

    /// A list row with the selection bar; `ready` false draws the label
    /// dimmed (the engine's blocker applies), a trailing tag on the right.
    #[allow(clippy::too_many_arguments)]
    fn career_row(
        &mut self,
        label: &str,
        tag: Option<&str>,
        (x, y, w): (f32, f32, f32),
        selected: bool,
        ready: bool,
        hit: Hit,
    ) {
        let h = 28.;
        if selected {
            self.selected_row(x + 20., y, w - 20., h - 3.);
        }
        self.hit(x + 20., y, w - 20., h - 3., hit);
        let rgb = if selected {
            TEXT_GOLD
        } else if ready {
            TEXT
        } else {
            TEXT_DIM
        };
        let tw = tag.map_or(0., |t| self.width(t, 11., true) + 8.);
        let t = self.fit(label, 15., false, w - 34. - tw);
        self.text(&t, x + 28., y + 19., 15., rgb, false);
        if let Some(tag) = tag {
            self.text_right(tag, x + w - 6., y + 18., 11., TEXT_GOLD, true);
        }
    }

    /// The detail pane of the chosen row: its lines, then the engine's
    /// blocker (or the ready line) in gold. Returns the y after.
    fn career_details(
        &mut self,
        details: &[String],
        blocker: Option<&str>,
        ready: &str,
        (x, y, w): (f32, f32, f32),
        rows: usize,
    ) -> f32 {
        let after = self.paragraph(details, x, y, w, 13., TEXT, rows);
        let (note, rgb) = match blocker {
            Some(b) => (b, [236, 160, 120]),
            None => (ready, TEXT_GEAR),
        };
        self.paragraph(&[note.to_string()], x, after + 8., w, 13., rgb, 3)
    }

    /// The page arrows under a list (`Hit`s only where Classic has them).
    fn career_pager(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        prev: Option<Hit>,
        next: Option<Hit>,
        at: &str,
    ) {
        self.button("\u{2039}", x + 20., y, 34., 24., prev, false);
        self.text_centre(at, x + 20. + (w - 20.) / 2., y + 17., 12., TEXT_DIM, false);
        self.button("\u{203a}", x + w - 34., y, 34., 24., next, false);
    }

    /// `Modal::Abilities`: the job abilities with Use and Remove effect.
    pub(super) fn career_abilities(&mut self, model: &Model) {
        let Some(Modal::Abilities { selected, rows }) = &model.modal else {
            return;
        };
        let at = rows.iter().position(|r| r.id == *selected).unwrap_or(0);
        let (first, pages) = page_of(rows, at, 8);
        let counter = (pages > 1).then(|| format!("{} / {pages}", first / 8 + 1));
        let (x, y, w, h) = self.career_frame("Job Abilities", 460., counter);
        // The related pages, as Classic offers them.
        self.button(
            "Party",
            x + w - 260.,
            y + 38.,
            116.,
            26.,
            Some(Hit::PartyAbilitiesOpen),
            false,
        );
        self.button(
            "Maat's trials",
            x + w - 138.,
            y + 38.,
            120.,
            26.,
            Some(Hit::MaatTrialsOpen),
            false,
        );
        let lw = 270.;
        self.ability_rows(rows, first, *selected, (x + 10., y + 74., lw));
        if rows.len() > 8 {
            self.career_pager(
                x + 10.,
                y + 74. + 8. * 28. + 4.,
                lw,
                (first > 0).then_some(Hit::AbilitiesPage(false)),
                (first + 8 < rows.len()).then_some(Hit::AbilitiesPage(true)),
                &format!("{} / {pages}", first / 8 + 1),
            );
        }
        if rows.is_empty() {
            self.text(
                "No job abilities yet.",
                x + 34.,
                y + 96.,
                14.,
                TEXT_DIM,
                true,
            );
        }
        let (dx, dw) = (x + lw + 34., w - lw - 52.);
        let by = y + h - 44.;
        if let Some(row) = rows.iter().find(|r| r.id == *selected) {
            self.text(
                &self.fit(&row.label, 18., true, dw),
                dx,
                y + 92.,
                18.,
                TEXT_GOLD,
                true,
            );
            self.rule_at(dx - 4., y + 102., dw + 8.);
            self.career_details(
                &row.details,
                row.blocker.as_deref(),
                "Ready to use",
                (dx, y + 124., dw),
                9,
            );
            self.button(
                "Use",
                x + 18.,
                by,
                150.,
                30.,
                row.blocker.is_none().then_some(Hit::UseAbility(row.id)),
                false,
            );
            self.button(
                "Remove effect",
                x + 176.,
                by,
                160.,
                30.,
                row.cancel_blocker
                    .is_none()
                    .then_some(Hit::CancelAbility(row.id)),
                false,
            );
        }
        self.text(
            "Enter Use   K/Esc Back",
            x + 350.,
            by + 20.,
            12.,
            TEXT_DIM,
            true,
        );
        self.button(
            "Back",
            x + w - 138.,
            by,
            120.,
            30.,
            Some(Hit::AbilitiesClose),
            false,
        );
    }

    fn ability_rows(
        &mut self,
        rows: &[AbilityChoice],
        first: usize,
        selected: u16,
        (x, y, w): (f32, f32, f32),
    ) {
        for (slot, row) in rows.iter().skip(first).take(8).enumerate() {
            let tag = row.cancel_blocker.is_none().then_some("Active");
            self.career_row(
                &row.label,
                tag,
                (x, y + slot as f32 * 28., w),
                row.id == selected,
                row.blocker.is_none(),
                Hit::ChooseAbility(row.id),
            );
        }
    }

    /// `Modal::PartyAbilities`: the party abilities, the ally to use them
    /// on and the party rules' adoption.
    pub(super) fn career_party_abilities(&mut self, model: &Model) {
        let Some(Modal::PartyAbilities {
            selected,
            member,
            rows,
            friends,
            summary,
            adoption_blocker,
            ..
        }) = &model.modal
        else {
            return;
        };
        let (x, y, w, h) = self.career_frame("Party Abilities", 460., None);
        let lw = 270.;
        for (slot, row) in rows.iter().take(4).enumerate() {
            self.career_row(
                &row.label,
                None,
                (x + 10., y + 50. + slot as f32 * 28., lw),
                row.id == *selected,
                row.blocker.is_none(),
                Hit::ChoosePartyAbility(row.id),
            );
        }
        let fy = y + 50. + 4. * 28. + 14.;
        if member.is_some() || !friends.is_empty() {
            self.text("Ally", x + 30., fy, 13., TEXT_GOLD, true);
            self.text_right("Left/Right", x + 10. + lw, fy, 11., TEXT_DIM, true);
            self.friend_rows(friends, *member, (x + 10., fy + 8., lw));
        } else if *selected >= 3 {
            self.paragraph(
                &["Recruit and invite an ally first.".into()],
                x + 30.,
                fy,
                lw - 20.,
                13.,
                TEXT_DIM,
                2,
            );
        }
        let (dx, dw) = (x + lw + 34., w - lw - 52.);
        let by = y + h - 44.;
        if let Some(row) = rows.iter().find(|r| r.id == *selected) {
            self.text(
                &self.fit(&row.label, 18., true, dw),
                dx,
                y + 68.,
                18.,
                TEXT_GOLD,
                true,
            );
            self.rule_at(dx - 4., y + 78., dw + 8.);
            let after = self.career_details(
                &row.details,
                row.blocker.as_deref(),
                "Ready to use",
                (dx, y + 100., dw),
                8,
            );
            self.paragraph(
                std::slice::from_ref(summary),
                dx,
                after + 10.,
                dw,
                12.,
                TEXT_DIM,
                3,
            );
            self.button(
                "Use",
                x + w - 278.,
                by,
                132.,
                30.,
                row.blocker
                    .is_none()
                    .then_some(Hit::UsePartyAbility(row.id, *member)),
                false,
            );
        } else {
            self.paragraph(
                std::slice::from_ref(summary),
                dx,
                y + 100.,
                dw,
                12.,
                TEXT_DIM,
                3,
            );
        }
        self.button(
            "Adopt party rules",
            x + 18.,
            by,
            190.,
            30.,
            adoption_blocker
                .is_none()
                .then_some(Hit::AdoptPartyAbilities),
            false,
        );
        self.button(
            "Close",
            x + w - 138.,
            by,
            120.,
            30.,
            Some(Hit::PartyAbilitiesClose),
            false,
        );
    }

    fn friend_rows(
        &mut self,
        friends: &[ServiceChoice],
        member: Option<u8>,
        (x, y, w): (f32, f32, f32),
    ) {
        for (slot, f) in friends.iter().take(6).enumerate() {
            let ry = y + slot as f32 * 24.;
            let chosen = Some(f.id) == member;
            if chosen {
                self.selected_row(x + 20., ry, w - 20., 22.);
            }
            self.hit(x + 20., ry, w - 20., 22., Hit::PartyAbilityFriend(f.id));
            let rgb = if f.blocker.is_none() { TEXT } else { TEXT_DIM };
            let t = self.fit(&f.label, 13., false, w - 34.);
            self.text(&t, x + 28., ry + 16., 13., rgb, false);
        }
    }

    /// `Modal::WeaponSkills`: the weapon skills, Skillchains and the rules'
    /// adoption.
    pub(super) fn career_weapon_skills(&mut self, model: &Model) {
        let Some(Modal::WeaponSkills {
            selected,
            rows,
            summary,
            adoption_blocker,
        }) = &model.modal
        else {
            return;
        };
        // Classic pages by six; the same pages keep the arrows' meaning.
        let at = rows.iter().position(|r| r.id == *selected).unwrap_or(0);
        let (first, pages) = page_of(rows, at, 6);
        let (x, y, w, h) = self.career_frame(
            "Weapon Skills",
            460.,
            Some(format!("{} / {pages}", first / 6 + 1)),
        );
        self.button(
            "Skillchains",
            x + w - 138.,
            y + 38.,
            120.,
            26.,
            Some(Hit::SkillchainsOpen),
            false,
        );
        let lw = 270.;
        self.weapon_skill_rows(rows, first, *selected, (x + 10., y + 74., lw));
        self.career_pager(
            x + 10.,
            y + 74. + 6. * 28. + 6.,
            lw,
            (first > 0).then_some(Hit::WeaponSkillsPage(false)),
            (first + 6 < rows.len()).then_some(Hit::WeaponSkillsPage(true)),
            &format!("{} / {pages}", first / 6 + 1),
        );
        if rows.is_empty() {
            self.text(
                "No weapon skills yet.",
                x + 34.,
                y + 96.,
                14.,
                TEXT_DIM,
                true,
            );
        }
        let (dx, dw) = (x + lw + 34., w - lw - 52.);
        let by = y + h - 44.;
        let after = if let Some(row) = rows.iter().find(|r| r.id == *selected) {
            self.text(
                &self.fit(&row.label, 18., true, dw),
                dx,
                y + 92.,
                18.,
                TEXT_GOLD,
                true,
            );
            self.rule_at(dx - 4., y + 102., dw + 8.);
            self.button(
                "Use",
                x + w - 278.,
                by,
                132.,
                30.,
                row.blocker.is_none().then_some(Hit::UseWeaponSkill(row.id)),
                false,
            );
            self.career_details(
                &row.details,
                row.blocker.as_deref(),
                "Ready to use",
                (dx, y + 124., dw),
                7,
            )
        } else {
            y + 124.
        };
        self.paragraph(
            std::slice::from_ref(summary),
            dx,
            after + 10.,
            dw,
            12.,
            TEXT_DIM,
            3,
        );
        self.button(
            "Adopt WS rules",
            x + 18.,
            by,
            170.,
            30.,
            adoption_blocker.is_none().then_some(Hit::AdoptWeaponSkills),
            false,
        );
        self.text(
            "C Skillchains   F12 Close",
            x + 200.,
            by + 20.,
            12.,
            TEXT_DIM,
            true,
        );
        self.button(
            "Close",
            x + w - 138.,
            by,
            120.,
            30.,
            Some(Hit::WeaponSkillsClose),
            false,
        );
    }

    fn weapon_skill_rows(
        &mut self,
        rows: &[WeaponSkillChoice],
        first: usize,
        selected: u16,
        (x, y, w): (f32, f32, f32),
    ) {
        for (slot, row) in rows.iter().skip(first).take(6).enumerate() {
            self.career_row(
                &row.label,
                None,
                (x, y + slot as f32 * 28., w),
                row.id == selected,
                row.blocker.is_none(),
                Hit::ChooseWeaponSkill(row.id),
            );
        }
    }

    /// `Modal::Skillchains`: every chain, discovered or not, with its
    /// summary (read-only, as Classic).
    pub(super) fn career_skillchains(&mut self, model: &Model) {
        let Some(Modal::Skillchains { rows, summary }) = &model.modal else {
            return;
        };
        let found = rows.iter().filter(|r| r.discovered).count();
        let (x, y, w, h) = self.career_frame(
            "Skillchains",
            500.,
            Some(format!("{found} / {} found", rows.len())),
        );
        let pitch = 24.;
        for (i, row) in rows.iter().take(16).enumerate() {
            let ry = y + 50. + i as f32 * pitch;
            if i % 2 == 0 {
                let r = self.r(x + 14., ry - 16., w - 28., pitch);
                fill_round(
                    self.canvas(),
                    r,
                    0.,
                    [255, 240, 210, 10],
                    [255, 240, 210, 10],
                );
            }
            let s = self.s;
            let (cx, cy) = (self.u(x + 24.), self.u(ry - 4.));
            if row.discovered {
                disc(self.canvas(), cx, cy, 3.5 * s, GOLD, GOLD);
            } else {
                ring(self.canvas(), cx, cy, 3.5 * s, 1. * s, GOLD_DARK);
            }
            let (label, rgb) = if row.discovered {
                (row.label.as_str(), TEXT)
            } else {
                ("Undiscovered", TEXT_DIM)
            };
            self.text(
                &self.fit(label, 14., false, 180.),
                x + 36.,
                ry,
                14.,
                rgb,
                false,
            );
            let t = self.fit(&row.summary, 12., false, w - 260.);
            self.text(&t, x + 230., ry, 12., TEXT_DIM, false);
        }
        let by = y + h - 44.;
        let t = self.fit(summary, 12., true, w - 190.);
        self.text(&t, x + 18., by + 20., 12., TEXT_DIM, true);
        self.button(
            "Close",
            x + w - 138.,
            by,
            120.,
            30.,
            Some(Hit::SkillchainsClose),
            false,
        );
    }

    /// `Modal::MaatTrials`: each trial with its gate and readiness.
    pub(super) fn career_maat(&mut self, model: &Model) {
        let Some(Modal::MaatTrials { rows, summary }) = &model.modal else {
            return;
        };
        let (x, y, w, h) = self.career_frame("Maat's Trials", 460., None);
        for (i, row) in rows.iter().take(6).enumerate() {
            let ry = y + 44. + i as f32 * 44.;
            let r = self.r(x + 16., ry, w - 32., 40.);
            let s = self.s;
            let edge = if row.ready { GOLD } else { [110, 96, 70, 140] };
            fill_round(
                self.canvas(),
                r,
                5. * s,
                [44, 38, 30, 200],
                [20, 17, 13, 200],
            );
            stroke_round(self.canvas(), r, 5. * s, s.max(1.), edge);
            let rgb = if row.ready { TEXT_GOLD } else { TEXT };
            self.text(
                &self.fit(&row.label, 15., false, 150.),
                x + 28.,
                ry + 25.,
                15.,
                rgb,
                false,
            );
            // One line sits on the label's baseline, two straddle it.
            let gate = self.wrap(&row.gate, 12., 230.);
            let top = if gate.len() > 1 { 18. } else { 25. };
            for (k, l) in gate.iter().take(2).enumerate() {
                self.text(l, x + 190., ry + top + k as f32 * 14., 12., TEXT_DIM, false);
            }
            let ready = self.wrap(&row.readiness, 12., w - 470.);
            let top = if ready.len() > 1 { 18. } else { 25. };
            let rgb = if row.ready { TEXT_GEAR } else { TEXT_DIM };
            for (k, l) in ready.iter().take(2).enumerate() {
                self.text(l, x + 434., ry + top + k as f32 * 14., 12., rgb, false);
            }
        }
        let sy = y + 44. + rows.len().min(6) as f32 * 44. + 22.;
        self.paragraph(
            std::slice::from_ref(summary),
            x + 18.,
            sy,
            w - 36.,
            12.,
            TEXT_DIM,
            4,
        );
        let by = y + h - 44.;
        self.text("M/Esc Close", x + 18., by + 20., 12., TEXT_DIM, true);
        self.button(
            "Close",
            x + w - 138.,
            by,
            120.,
            30.,
            Some(Hit::MaatTrialsClose),
            false,
        );
    }

    /// `Modal::Skills`: the pages as tabs, the page's rows, the
    /// attributes column, the combat line and the page's commands.
    pub(super) fn career_skills(&mut self, model: &Model) {
        let Some(Modal::Skills {
            rows,
            page,
            family_blocker,
            blade_blocker,
            defense_blocker,
            ranged_blocker,
            fire_blocker,
            summary,
            attributes,
            combat,
            attribute_blocker,
            physical_blocker,
            trait_blocker,
            traits_enabled,
        }) = &model.modal
        else {
            return;
        };
        let page = (*page).min(6);
        let (x, y, w, h) = self.career_frame("Skills", 440., None);
        // Tabs: every page (Classic steps through them with one button).
        let tw = (w - 36. - 150.) / SKILL_PAGES.len() as f32;
        for (i, label) in SKILL_PAGES.iter().enumerate() {
            let p = i as u8;
            self.button(
                label,
                x + 18. + i as f32 * tw,
                y + 38.,
                tw - 4.,
                26.,
                (p != page).then_some(Hit::SkillsPage(p)),
                p == page,
            );
        }
        self.button(
            "Weapon Skills",
            x + w - 150.,
            y + 38.,
            132.,
            26.,
            Some(Hit::WeaponSkillsOpen),
            false,
        );
        // The page's rows.
        let lw = 360.;
        let (lx, ly) = (x + 22., y + 92.);
        // re876: the crafting page lists all nine crafts.
        let (count, pitch) = match page {
            1 => (7, 22.),
            5 | 6 => (9, 21.),
            _ => (6, 26.),
        };
        let mut after = ly;
        for (i, row) in rows.iter().take(count).enumerate() {
            let ry = ly + i as f32 * pitch;
            let t = self.fit(row, 13.5, false, lw);
            self.text(&t, lx, ry, 13.5, TEXT, false);
            after = ry;
        }
        let reason = match page {
            1 => blade_blocker,
            2 => defense_blocker,
            3 => fire_blocker,
            4 => trait_blocker,
            _ => &None,
        };
        if let Some(reason) = reason {
            self.paragraph(
                std::slice::from_ref(reason),
                lx,
                after + 22.,
                lw,
                12.,
                TEXT_DIM,
                2,
            );
        }
        // The attributes column.
        let ax = x + lw + 56.;
        let aw = w - lw - 74.;
        let r = self.r(ax - 12., y + 74., aw + 12., 8. * 24. + 16.);
        let s = self.s;
        fill_round(
            self.canvas(),
            r,
            5. * s,
            [40, 34, 26, 160],
            [20, 17, 13, 160],
        );
        for (i, row) in attributes.iter().take(8).enumerate() {
            let t = self.fit(row, 13.5, false, aw - 8.);
            self.text(&t, ax, y + 96. + i as f32 * 24., 13.5, TEXT, false);
        }
        let cy = y + 74. + 8. * 24. + 40.;
        self.rule_at(x + 14., cy - 18., w - 28.);
        let (combat, rank) = crate::game::split_rank(combat);
        let t = self.fit(combat, 16., true, w - 40.);
        self.text(&t, x + 20., cy, 16., TEXT_GOLD, true);
        let below = if rank.is_some() { 20. } else { 0. };
        if let Some(rank) = &rank {
            let t = self.fit(rank, 14., false, w - 40.);
            self.text(&t, x + 20., cy + below, 14., TEXT_GOLD, false);
        }
        self.paragraph(
            std::slice::from_ref(summary),
            x + 20.,
            cy + 22. + below,
            w - 40.,
            12.,
            TEXT_DIM,
            if rank.is_some() { 2 } else { 3 },
        );
        // The page's commands (Classic's labels and enabled states).
        let by = y + h - 44.;
        let (adopt, adopt_hit, adopt_ok) = match page {
            0 => (
                "Adopt attributes",
                Hit::AdoptAttributes,
                attribute_blocker.is_none(),
            ),
            1 => (
                "Adopt families",
                Hit::AdoptCombatFamilies,
                family_blocker.is_none(),
            ),
            2 => (
                "Adopt defenses",
                Hit::AdoptDefenses,
                defense_blocker.is_none(),
            ),
            3 => ("Adopt ranged", Hit::AdoptRanged, ranged_blocker.is_none()),
            5 => ("Synthesis", Hit::SynthesisOpen, true),
            6 => ("Combat skills", Hit::SkillsPage(0), true),
            _ => (
                if *traits_enabled {
                    "Traits adopted"
                } else {
                    "Adopt traits"
                },
                Hit::AdoptJobTraits,
                trait_blocker.is_none() && !*traits_enabled,
            ),
        };
        self.button(
            adopt,
            x + 18.,
            by,
            180.,
            30.,
            adopt_ok.then_some(adopt_hit),
            false,
        );
        let second = match page {
            0 => Some((
                "Adopt melee",
                Hit::AdoptPhysical,
                physical_blocker.is_none(),
            )),
            1 => Some((
                "Adopt blades",
                Hit::AdoptBladeSkills,
                blade_blocker.is_none(),
            )),
            3 => Some(("Fire", Hit::FireRanged, fire_blocker.is_none())),
            _ => None,
        };
        if let Some((label, hit, ok)) = second {
            self.button(label, x + 206., by, 160., 30., ok.then_some(hit), false);
        }
        self.text("F8/Esc Close", x + 380., by + 20., 12., TEXT_DIM, true);
        self.button(
            "Close",
            x + w - 138.,
            by,
            120.,
            30.,
            Some(Hit::SkillsClose),
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pages_round_down_to_their_first_row() {
        let rows = [0; 13];
        assert_eq!(page_of(&rows, 0, 6), (0, 3));
        assert_eq!(page_of(&rows, 7, 6), (6, 3));
        assert_eq!(page_of(&rows, 12, 6), (12, 3));
        assert_eq!(page_of::<u8>(&[], 0, 6), (0, 1));
    }
}
