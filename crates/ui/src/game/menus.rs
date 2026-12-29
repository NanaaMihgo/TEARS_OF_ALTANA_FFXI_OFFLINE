//! Character/magic and pause panels use the same caller-supplied owned art.
use super::*;

/// re808: rows of the career panel's job list shown at once.
pub(super) const CAREER_JOB_ROWS: usize = 6;

/// The slice of the job list the career panel shows: the page of
/// [`CAREER_JOB_ROWS`] rows holding the selection (the first page without
/// one), never past the list's end.
pub(super) fn career_job_window(selected: Option<u8>, len: usize) -> std::ops::Range<usize> {
    let at = selected.map_or(0, usize::from).min(len.saturating_sub(1));
    let first = (at / CAREER_JOB_ROWS * CAREER_JOB_ROWS).min(len);
    first..(first + CAREER_JOB_ROWS).min(len)
}

/// The job list's content rect, panel-relative (x, y, w, h): inside the
/// list's frame, under its heading and above the Main jobs/Support buttons.
pub(super) fn career_job_content() -> (f32, f32, f32, f32) {
    (20., 117., 236., 182.)
}

/// Panel-relative rect of visible slot `slot`'s row (selection band, hit).
pub(super) fn career_job_slot(slot: usize) -> (f32, f32, f32, f32) {
    (24., 121. + slot as f32 * 28., 228., 26.)
}

/// Panel-relative rect of visible slot `slot`'s text.
pub(super) fn career_job_text(slot: usize) -> (f32, f32, f32, f32) {
    (28., 121. + slot as f32 * 28., 220., 26.)
}

/// `r` cut to `clip` (both x, y, w, h); empty where they do not meet.
pub(super) fn clip_to(r: (f32, f32, f32, f32), clip: (f32, f32, f32, f32)) -> (f32, f32, f32, f32) {
    let x0 = r.0.max(clip.0);
    let y0 = r.1.max(clip.1);
    let x1 = (r.0 + r.2).min(clip.0 + clip.2);
    let y1 = (r.1 + r.3).min(clip.1 + clip.3);
    (x0, y0, (x1 - x0).max(0.), (y1 - y0).max(0.))
}

impl GameHud {
    pub(super) fn menu_panel(&mut self, m: &Model, screen: (u32, u32), d: f32) {
        self.dialogue = None;
        self.page = 0;
        self.pages = 1;
        let white = [235, 239, 251];
        let gold = [236, 216, 149];
        let muted = [168, 185, 214];
        match &m.modal {
            Some(Modal::Settings { .. }) => self.settings_panel(m, screen, d),
            Some(Modal::Config {
                selected,
                status,
                rows,
            }) => {
                // Rows past the original seven (the re693 Settings entry)
                // lengthen the window; seven rows keep the exact layout.
                let extra = rows.len().saturating_sub(7) as f32 * 38.;
                let d = d
                    .min(screen.0 as f32 / 600.)
                    .min(screen.1 as f32 / (460. + extra));
                let x = (screen.0 as f32 / d - 560.) / 2.;
                let y = (screen.1 as f32 / d - (434. + extra)) / 2.;
                let window = rect(x, y, 560., 434. + extra, d, screen);
                self.bounds.push(window);
                self.frame(window, d);
                self.text(
                    "Config",
                    rect(x + 16., y + 12., 528., 28., d, screen),
                    20. * d,
                    gold,
                    1,
                );
                self.text(
                    status,
                    rect(x + 16., y + 48., 528., 36., d, screen),
                    13. * d,
                    white,
                    2,
                );
                for row in rows {
                    let top = y + 90. + f32::from(row.id) * 38.;
                    if row.id == *selected {
                        self.selection_hand(rect(x + 14., top + 7., 18., 18., d, screen));
                    }
                    self.button(
                        &row.label,
                        rect(x + 40., top, 504., 32., d, screen),
                        Hit::ConfigChoice(row.id),
                        row.blocker.is_none(),
                        d,
                    );
                    self.visible.push(row.label.clone());
                }
                self.text(
                    "Audio and movement apply to this session.",
                    rect(x + 16., y + 360. + extra, 528., 24., d, screen),
                    12. * d,
                    muted,
                    1,
                );
                self.button(
                    "Close (Esc)",
                    rect(x + 16., y + 392. + extra, 528., 30., d, screen),
                    Hit::ConfigClose,
                    true,
                    d,
                );
                self.visible.extend(["Config".into(), status.clone()]);
                self.heights = (window.y + window.h, 0);
            }
            Some(Modal::ReturnTitle {
                blocker,
                busy,
                message,
            }) => {
                let d = d.min(screen.0 as f32 / 600.).min(screen.1 as f32 / 350.);
                let x = (screen.0 as f32 / d - 560.) / 2.;
                let y = (screen.1 as f32 / d - 320.) / 2.;
                let window = rect(x, y, 560., 320., d, screen);
                self.bounds.push(window);
                self.frame(window, d);
                self.text(
                    "Save and return to title?",
                    rect(x + 16., y + 12., 528., 28., d, screen),
                    20. * d,
                    gold,
                    1,
                );
                self.text(
                    "Your journey stays open until saving succeeds.",
                    rect(x + 16., y + 56., 528., 48., d, screen),
                    15. * d,
                    white,
                    2,
                );
                let detail = message
                    .as_deref()
                    .or(blocker.as_deref())
                    .unwrap_or("Character and exploration will be saved before returning.");
                self.text(
                    detail,
                    rect(x + 16., y + 112., 528., 110., d, screen),
                    14. * d,
                    white,
                    5,
                );
                self.button(
                    "Save & Return to Title",
                    rect(x + 16., y + 230., 528., 32., d, screen),
                    Hit::ReturnTitleConfirm,
                    !busy && blocker.is_none(),
                    d,
                );
                self.button(
                    "Cancel (Esc)",
                    rect(x + 16., y + 274., 528., 32., d, screen),
                    Hit::ReturnTitleCancel,
                    !busy,
                    d,
                );
                self.visible
                    .extend(["Save and return to title?".into(), detail.into()]);
                self.heights = (window.y + window.h, 0);
            }
            Some(Modal::PartyAbilities {
                selected,
                member,
                rows,
                friends,
                summary,
                adoption_blocker,
                ..
            }) => {
                let d = d.min(screen.0 as f32 / 640.).min(screen.1 as f32 / 460.);
                let x = (screen.0 as f32 / d - 616.) / 2.;
                let y = (screen.1 as f32 / d - 436.) / 2.;
                let window = rect(x, y, 616., 436., d, screen);
                self.bounds.push(window);
                self.frame(window, d);
                self.text(
                    "Party Abilities",
                    rect(x + 16., y + 12., 584., 28., d, screen),
                    20. * d,
                    gold,
                    1,
                );
                for (i, row) in rows.iter().take(4).enumerate() {
                    let r = rect(x + 16., y + 58. + i as f32 * 32., 220., 30., d, screen);
                    if row.id == *selected {
                        self.selection_fill(r);
                    }
                    self.text(
                        &row.label,
                        r,
                        16. * d,
                        if row.id == *selected { gold } else { white },
                        1,
                    );
                    self.hits.push((r, Hit::ChoosePartyAbility(row.id)));
                }
                if let Some(row) = rows.iter().find(|r| r.id == *selected) {
                    for (i, line) in row.details.iter().take(6).enumerate() {
                        self.text(
                            line,
                            rect(x + 252., y + 58. + i as f32 * 36., 348., 34., d, screen),
                            13. * d,
                            white,
                            2,
                        );
                    }
                    self.text(
                        row.blocker.as_deref().unwrap_or("Ready to use"),
                        rect(x + 252., y + 280., 348., 44., d, screen),
                        14. * d,
                        gold,
                        2,
                    );
                    self.button(
                        "Use (Enter)",
                        rect(x + 224., y + 384., 190., 36., d, screen),
                        Hit::UsePartyAbility(row.id, *member),
                        row.blocker.is_none(),
                        d,
                    );
                }
                if member.is_some() || !friends.is_empty() {
                    self.text(
                        "Choose ally (Left/Right)",
                        rect(x + 16., y + 194., 220., 24., d, screen),
                        13. * d,
                        gold,
                        1,
                    );
                    for (i, friend) in friends.iter().take(6).enumerate() {
                        let r = rect(x + 16., y + 220. + i as f32 * 23., 220., 22., d, screen);
                        if Some(friend.id) == *member {
                            self.selection_fill(r);
                        }
                        self.text(
                            &friend.label,
                            r,
                            12. * d,
                            if friend.blocker.is_none() {
                                white
                            } else {
                                muted
                            },
                            1,
                        );
                        self.hits.push((r, Hit::PartyAbilityFriend(friend.id)));
                    }
                } else if *selected >= 3 {
                    self.text(
                        "Recruit and invite an ally first",
                        rect(x + 16., y + 220., 220., 48., d, screen),
                        13. * d,
                        muted,
                        2,
                    );
                }
                self.text(
                    summary,
                    rect(x + 252., y + 330., 348., 44., d, screen),
                    12. * d,
                    muted,
                    2,
                );
                self.button(
                    "Adopt party rules",
                    rect(x + 16., y + 384., 194., 36., d, screen),
                    Hit::AdoptPartyAbilities,
                    adoption_blocker.is_none(),
                    d,
                );
                self.button(
                    "Close (;)",
                    rect(x + 430., y + 384., 170., 36., d, screen),
                    Hit::PartyAbilitiesClose,
                    true,
                    d,
                );
            }
            Some(Modal::WeaponSkills {
                selected,
                rows,
                summary,
                adoption_blocker,
            }) => {
                let d = d.min(screen.0 as f32 / 640.).min(screen.1 as f32 / 460.);
                let x = (screen.0 as f32 / d - 616.) / 2.;
                let y = (screen.1 as f32 / d - 436.) / 2.;
                let window = rect(x, y, 616., 436., d, screen);
                self.bounds.push(window);
                self.frame(window, d);
                self.text(
                    "Weapon Skills",
                    rect(x + 16., y + 12., 440., 28., d, screen),
                    20. * d,
                    gold,
                    1,
                );
                let selected_index = rows.iter().position(|r| r.id == *selected).unwrap_or(0);
                let first = selected_index / 6 * 6;
                self.text(
                    &format!("{} / {}", first / 6 + 1, rows.len().div_ceil(6).max(1)),
                    rect(x + 480., y + 12., 112., 28., d, screen),
                    16. * d,
                    gold,
                    1,
                );
                for (i, row) in rows.iter().skip(first).take(6).enumerate() {
                    let r = rect(x + 16., y + 64. + i as f32 * 32., 220., 30., d, screen);
                    if row.id == *selected {
                        self.selection_fill(r);
                    }
                    self.text(
                        &row.label,
                        r,
                        16. * d,
                        if row.id == *selected { gold } else { white },
                        1,
                    );
                    self.hits.push((r, Hit::ChooseWeaponSkill(row.id)));
                }
                if let Some(row) = rows.iter().find(|r| r.id == *selected) {
                    for (i, line) in row.details.iter().take(6).enumerate() {
                        self.text(
                            line,
                            rect(x + 252., y + 64. + i as f32 * 32., 348., 30., d, screen),
                            13. * d,
                            white,
                            2,
                        );
                    }
                    self.text(
                        row.blocker.as_deref().unwrap_or("Ready to use"),
                        rect(x + 16., y + 268., 584., 30., d, screen),
                        14. * d,
                        gold,
                        2,
                    );
                    self.button(
                        "Use (Enter)",
                        rect(x + 224., y + 384., 190., 36., d, screen),
                        Hit::UseWeaponSkill(row.id),
                        row.blocker.is_none(),
                        d,
                    );
                }
                self.text(
                    summary,
                    rect(x + 16., y + 302., 584., 42., d, screen),
                    13. * d,
                    muted,
                    2,
                );
                self.button(
                    "Previous",
                    rect(x + 16., y + 348., 104., 28., d, screen),
                    Hit::WeaponSkillsPage(false),
                    first > 0,
                    d,
                );
                self.button(
                    "Next",
                    rect(x + 132., y + 348., 104., 28., d, screen),
                    Hit::WeaponSkillsPage(true),
                    first + 6 < rows.len(),
                    d,
                );
                self.button(
                    "Skillchains (C)",
                    rect(x + 252., y + 348., 112., 28., d, screen),
                    Hit::SkillchainsOpen,
                    true,
                    d,
                );
                self.button(
                    "Adopt WS rules",
                    rect(x + 16., y + 384., 194., 36., d, screen),
                    Hit::AdoptWeaponSkills,
                    adoption_blocker.is_none(),
                    d,
                );
                self.button(
                    "Close (F12)",
                    rect(x + 430., y + 384., 170., 36., d, screen),
                    Hit::WeaponSkillsClose,
                    true,
                    d,
                );
            }
            Some(Modal::Skillchains { rows, summary }) => {
                let d = d.min(screen.0 as f32 / 640.).min(screen.1 as f32 / 460.);
                let x = (screen.0 as f32 / d - 616.) / 2.;
                let y = (screen.1 as f32 / d - 436.) / 2.;
                let window = rect(x, y, 616., 436., d, screen);
                self.bounds.push(window);
                self.frame(window, d);
                self.text(
                    "Skillchains",
                    rect(x + 16., y + 12., 400., 28., d, screen),
                    20. * d,
                    gold,
                    1,
                );
                for (i, row) in rows.iter().take(14).enumerate() {
                    self.text(
                        if row.discovered {
                            &row.label
                        } else {
                            "Undiscovered"
                        },
                        rect(x + 16., y + 56. + i as f32 * 24., 200., 22., d, screen),
                        14. * d,
                        if row.discovered { white } else { muted },
                        1,
                    );
                    self.text(
                        &row.summary,
                        rect(x + 224., y + 56. + i as f32 * 24., 376., 22., d, screen),
                        12. * d,
                        muted,
                        1,
                    );
                }
                self.text(
                    summary,
                    rect(x + 16., y + 396., 584., 30., d, screen),
                    12. * d,
                    muted,
                    1,
                );
                self.button(
                    "Close (C)",
                    rect(x + 430., y + 8., 170., 28., d, screen),
                    Hit::SkillchainsClose,
                    true,
                    d,
                );
            }
            Some(Modal::MaatTrials { rows, summary }) => {
                let d = d.min(screen.0 as f32 / 640.).min(screen.1 as f32 / 460.);
                let x = (screen.0 as f32 / d - 616.) / 2.;
                let y = (screen.1 as f32 / d - 436.) / 2.;
                let window = rect(x, y, 616., 436., d, screen);
                self.bounds.push(window);
                self.frame(window, d);
                self.text(
                    "Maat Trials",
                    rect(x + 16., y + 12., 400., 28., d, screen),
                    20. * d,
                    gold,
                    1,
                );
                for (i, row) in rows.iter().take(6).enumerate() {
                    let top = y + 60. + i as f32 * 32.;
                    self.fill(
                        rect(x + 16., top, 150., 30., d, screen),
                        if row.ready {
                            [45, 58, 106, 240]
                        } else {
                            [20, 26, 40, 160]
                        },
                    );
                    self.text(
                        &row.label,
                        rect(x + 20., top, 146., 30., d, screen),
                        13. * d,
                        if row.ready { gold } else { white },
                        1,
                    );
                    self.text(
                        &row.gate,
                        rect(x + 174., top, 210., 30., d, screen),
                        11. * d,
                        muted,
                        2,
                    );
                    self.text(
                        &row.readiness,
                        rect(x + 392., top, 210., 30., d, screen),
                        11. * d,
                        if row.ready { gold } else { muted },
                        2,
                    );
                }
                self.text(
                    summary,
                    rect(x + 16., y + 256., 584., 92., d, screen),
                    12. * d,
                    muted,
                    3,
                );
                self.button(
                    "Close (M)",
                    rect(x + 430., y + 384., 170., 36., d, screen),
                    Hit::MaatTrialsClose,
                    true,
                    d,
                );
            }
            Some(Modal::Abilities { selected, rows }) => {
                let d = d.min(screen.0 as f32 / 640.).min(screen.1 as f32 / 460.);
                let x = (screen.0 as f32 / d - 616.) / 2.;
                let y = (screen.1 as f32 / d - 436.) / 2.;
                let window = rect(x, y, 616., 436., d, screen);
                self.bounds.push(window);
                self.frame(window, d);
                self.text(
                    "Job Abilities",
                    rect(x + 16., y + 12., 164., 28., d, screen),
                    20. * d,
                    gold,
                    1,
                );
                self.button(
                    "Party (;)",
                    rect(x + 180., y + 12., 132., 28., d, screen),
                    Hit::PartyAbilitiesOpen,
                    true,
                    d,
                );
                self.button(
                    "Maat trials (M)",
                    rect(x + 320., y + 12., 132., 28., d, screen),
                    Hit::MaatTrialsOpen,
                    true,
                    d,
                );
                let selected_index = rows.iter().position(|r| r.id == *selected).unwrap_or(0);
                let first = selected_index / 6 * 6;
                if rows.len() > 6 {
                    self.text(
                        &format!("{} / {}", first / 6 + 1, rows.len().div_ceil(6)),
                        rect(x + 460., y + 12., 132., 28., d, screen),
                        16. * d,
                        gold,
                        1,
                    );
                    self.button(
                        "Previous",
                        rect(x + 16., y + 348., 104., 28., d, screen),
                        Hit::AbilitiesPage(false),
                        first > 0,
                        d,
                    );
                    self.button(
                        "Next",
                        rect(x + 132., y + 348., 104., 28., d, screen),
                        Hit::AbilitiesPage(true),
                        first + 6 < rows.len(),
                        d,
                    );
                }
                for (i, row) in rows.iter().skip(first).take(6).enumerate() {
                    let r = rect(x + 16., y + 64. + i as f32 * 32., 220., 30., d, screen);
                    if row.id == *selected {
                        self.selection_fill(r);
                    }
                    self.text(
                        &row.label,
                        r,
                        16. * d,
                        if row.id == *selected { gold } else { white },
                        1,
                    );
                    self.hits.push((r, Hit::ChooseAbility(row.id)));
                }
                if let Some(row) = rows.iter().find(|r| r.id == *selected) {
                    for (i, line) in row.details.iter().take(6).enumerate() {
                        self.text(
                            line,
                            rect(x + 252., y + 64. + i as f32 * 34., 348., 32., d, screen),
                            13. * d,
                            white,
                            2,
                        );
                    }
                    self.text(
                        row.blocker.as_deref().unwrap_or("Ready to use"),
                        rect(x + 16., y + 302., 584., 56., d, screen),
                        14. * d,
                        gold,
                        2,
                    );
                    self.button(
                        "Use (Enter)",
                        rect(x + 16., y + 384., 172., 36., d, screen),
                        Hit::UseAbility(row.id),
                        row.blocker.is_none(),
                        d,
                    );
                    self.button(
                        "Remove effect",
                        rect(x + 202., y + 384., 172., 36., d, screen),
                        Hit::CancelAbility(row.id),
                        row.cancel_blocker.is_none(),
                        d,
                    );
                }
                self.button(
                    "Back (K)",
                    rect(x + 430., y + 384., 170., 36., d, screen),
                    Hit::AbilitiesClose,
                    true,
                    d,
                );
            }

            Some(Modal::Skills {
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
            }) => {
                let d = d.min(screen.0 as f32 / 640.).min(screen.1 as f32 / 460.);
                let x = (screen.0 as f32 / d - 616.) / 2.;
                let y = (screen.1 as f32 / d - 436.) / 2.;
                let window = rect(x, y, 616., 436., d, screen);
                self.bounds.push(window);
                self.frame(window, d);
                self.text(
                    match *page {
                        0 => "Attributes & Combat Skills",
                        1 => "Additional Melee Skills",
                        2 => "Defensive Skills",
                        3 => "Ranged Skills",
                        5 => "Crafting Skills",
                        6 => "Magic Skills",
                        _ => "Job Traits",
                    },
                    rect(x + 16., y + 12., 300., 28., d, screen),
                    20. * d,
                    gold,
                    1,
                );
                self.button(
                    "Weapon skills (W)",
                    rect(x + 324., y + 12., 132., 30., d, screen),
                    Hit::WeaponSkillsOpen,
                    true,
                    d,
                );
                self.button(
                    match *page {
                        0 => "More skills",
                        1 => "Defense skills",
                        2 => "Ranged skills",
                        3 => "Base skills",
                        4 => "Crafting skills",
                        5 => "Magic skills",
                        _ => "Base skills",
                    },
                    rect(x + 464., y + 12., 136., 30., d, screen),
                    Hit::SkillsPage(if *page < 6 { *page + 1 } else { 0 }),
                    true,
                    d,
                );
                // re876: the crafting page lists all nine crafts.
                let (count, pitch, size) = match *page {
                    1 => (7, 24., 13.),
                    5 | 6 => (9, 22., 13.),
                    _ => (6, 32., 14.),
                };
                for (i, row) in rows.iter().take(count).enumerate() {
                    self.text(
                        row,
                        rect(x + 20., y + 64. + i as f32 * pitch, 290., pitch, d, screen),
                        size * d,
                        white,
                        2,
                    );
                }
                if !matches!(*page, 0 | 5 | 6) {
                    if let Some(reason) = if *page == 1 {
                        blade_blocker
                    } else if *page == 2 {
                        defense_blocker
                    } else if *page == 4 {
                        trait_blocker
                    } else {
                        fire_blocker
                    } {
                        self.text(
                            reason,
                            rect(
                                x + 20.,
                                y + if *page == 1 { 238. } else { 228. },
                                290.,
                                if *page == 1 { 26. } else { 36. },
                                d,
                                screen,
                            ),
                            12. * d,
                            muted,
                            2,
                        );
                    }
                }
                for (i, row) in attributes.iter().take(8).enumerate() {
                    self.text(
                        row,
                        rect(x + 320., y + 64. + i as f32 * 28., 280., 26., d, screen),
                        14. * d,
                        white,
                        1,
                    );
                }
                let (combat, rank) = super::character::split_rank(combat);
                self.text(
                    combat,
                    rect(x + 20., y + 268., 576., 28., d, screen),
                    16. * d,
                    gold,
                    1,
                );
                let below = if rank.is_some() { 20. } else { 0. };
                if let Some(rank) = &rank {
                    self.text(
                        rank,
                        rect(x + 20., y + 292., 576., 26., d, screen),
                        14. * d,
                        gold,
                        1,
                    );
                }
                self.button(
                    match *page {
                        0 => "Adopt attributes",
                        1 => "Adopt families",
                        2 => "Adopt defenses",
                        3 => "Adopt ranged",
                        5 => "Synthesis",
                        6 => "Combat skills",
                        _ => {
                            if *traits_enabled {
                                "Traits adopted"
                            } else {
                                "Adopt traits"
                            }
                        }
                    },
                    rect(x + 20., y + 384., 200., 36., d, screen),
                    match *page {
                        0 => Hit::AdoptAttributes,
                        1 => Hit::AdoptCombatFamilies,
                        2 => Hit::AdoptDefenses,
                        3 => Hit::AdoptRanged,
                        5 => Hit::SynthesisOpen,
                        6 => Hit::SkillsPage(0),
                        _ => Hit::AdoptJobTraits,
                    },
                    match *page {
                        0 => attribute_blocker.is_none(),
                        1 => family_blocker.is_none(),
                        2 => defense_blocker.is_none(),
                        3 => ranged_blocker.is_none(),
                        5 | 6 => true,
                        _ => trait_blocker.is_none() && !*traits_enabled,
                    },
                    d,
                );
                self.button(
                    if *page == 0 {
                        "Adopt melee"
                    } else if *page == 1 {
                        "Adopt blades"
                    } else if *page == 3 {
                        "Fire (F11)"
                    } else {
                        "Base skills"
                    },
                    rect(x + 230., y + 384., 190., 36., d, screen),
                    if *page == 0 {
                        Hit::AdoptPhysical
                    } else if *page == 1 {
                        Hit::AdoptBladeSkills
                    } else if *page == 3 {
                        Hit::FireRanged
                    } else {
                        Hit::SkillsPage(0)
                    },
                    if *page == 3 {
                        fire_blocker.is_none()
                    } else if *page == 1 {
                        blade_blocker.is_none()
                    } else {
                        *page != 0 || physical_blocker.is_none()
                    },
                    d,
                );
                self.text(
                    summary,
                    rect(x + 20., y + 302. + below, 576., 66. - below / 2., d, screen),
                    13. * d,
                    muted,
                    3,
                );
                self.button(
                    "Close (F8)",
                    rect(x + 430., y + 384., 170., 36., d, screen),
                    Hit::SkillsClose,
                    true,
                    d,
                );
            }

            Some(Modal::Party {
                selected,
                rows,
                order,
                order_enabled,
                toggle_label,
                toggle_blocker,
                recruit_blocker,
                medicine,
                cleanse,
                equipment,
            }) => {
                let extra = if medicine.is_some() { 82. } else { 0. };
                let d = d
                    .min(screen.0 as f32 / 640.)
                    .min(screen.1 as f32 / (460. + extra));
                let x = (screen.0 as f32 / d - 616.) / 2.;
                let y = (screen.1 as f32 / d - 436. - extra) / 2.;
                let window = rect(x, y, 616., 436. + extra, d, screen);
                self.bounds.push(window);
                self.frame(window, d);
                self.text(
                    "Party",
                    rect(x + 16., y + 12., 584., 27., d, screen),
                    20. * d,
                    gold,
                    1,
                );
                self.text(
                    cleanse
                        .as_deref()
                        .unwrap_or("Player + up to five companions"),
                    rect(x + 16., y + 43., 584., 25., d, screen),
                    14. * d,
                    white,
                    1,
                );
                for (i, row) in rows.iter().take(6).enumerate() {
                    let top = y + 76. + i as f32 * 35.;
                    let bounds = rect(x + 16., top, 584., 33., d, screen);
                    if row.id == *selected {
                        self.selection_fill(bounds);
                    }
                    self.hits.push((bounds, Hit::PartyChoose(row.id)));
                    self.text(
                        &format!("{} | {}", row.label, row.status),
                        rect(x + 20., top + 2., 300., 25., d, screen),
                        13. * d,
                        white,
                        1,
                    );
                    bar(
                        &mut self.canvas,
                        rect(x + 320., top + 3., 260., 5., d, screen),
                        u32::from(row.hp),
                        u32::from(row.hp_max),
                        super::percent(row.hp.into(), row.hp_max.into()),
                        [82, 172, 106],
                    );
                    self.text(
                        &format!("HP {}/{}", row.hp, row.hp_max),
                        rect(x + 320., top + 11., 125., 20., d, screen),
                        12. * d,
                        self.hp_colour(row.hp.into(), row.hp_max.into()),
                        1,
                    );
                    self.text(
                        &format!("MP {}/{}", row.mp, row.mp_max),
                        rect(x + 450., top + 11., 130., 20., d, screen),
                        12. * d,
                        muted,
                        1,
                    );
                }
                self.button(
                    toggle_label,
                    rect(x + 16., y + 292., 134., 32., d, screen),
                    Hit::PartyToggle,
                    toggle_blocker.is_none(),
                    d,
                );
                // re875: the selected character companion's equipment.
                self.button(
                    "E Equipment",
                    rect(x + 160., y + 292., 140., 32., d, screen),
                    Hit::PartyEquipment,
                    equipment.as_ref().is_some_and(|e| e.enabled),
                    d,
                );
                self.button(
                    "Recruit roster",
                    rect(x + 310., y + 292., 150., 32., d, screen),
                    Hit::PartyRecruit,
                    recruit_blocker.is_none(),
                    d,
                );
                self.button(
                    "Close",
                    rect(x + 470., y + 292., 130., 32., d, screen),
                    Hit::PartyClose,
                    true,
                    d,
                );
                for (i, label) in ["Follow", "Assist", "Hold", "Retreat"]
                    .into_iter()
                    .enumerate()
                {
                    let r = rect(x + 16. + i as f32 * 148., y + 334., 140., 32., d, screen);
                    self.button(label, r, Hit::PartyOrder(i as u8 + 1), *order_enabled, d);
                    if *order == i as u8 + 1 {
                        // Retail parts draw the label from the box's edge: the
                        // mark goes before it.
                        let mx = if self.parts.is_some() { 4. } else { 20. };
                        self.text(
                            "*",
                            rect(x + mx + i as f32 * 148., y + 338., 12., 24., d, screen),
                            15. * d,
                            gold,
                            1,
                        );
                    }
                }
                if let Some(supply) = medicine {
                    self.text(
                        &format!(
                            "{}: companion {}/12 | bag {}",
                            supply.label, supply.held, supply.carried
                        ),
                        rect(x + 16., y + 375., 448., 24., d, screen),
                        13. * d,
                        white,
                        1,
                    );
                    if supply.cycle_enabled {
                        self.button(
                            "<",
                            rect(x + 480., y + 375., 48., 24., d, screen),
                            Hit::PartyMedicineSelect(false),
                            true,
                            d,
                        );
                        self.button(
                            ">",
                            rect(x + 540., y + 375., 48., 24., d, screen),
                            Hit::PartyMedicineSelect(true),
                            true,
                            d,
                        );
                    }
                    self.button(
                        "G Give1",
                        rect(x + 16., y + 402., 140., 30., d, screen),
                        Hit::PartyMedicine(true),
                        supply.give_blocker.is_none(),
                        d,
                    );
                    self.button(
                        "V Take1",
                        rect(x + 168., y + 402., 140., 30., d, screen),
                        Hit::PartyMedicine(false),
                        supply.take_blocker.is_none(),
                        d,
                    );
                    self.text(
                        supply
                            .give_blocker
                            .as_deref()
                            .or(supply.take_blocker.as_deref())
                            .unwrap_or("Finite supplies; transfer nearby outside combat."),
                        rect(x + 324., y + 399., 276., 48., d, screen),
                        12. * d,
                        muted,
                        2,
                    );
                }
                let reason = toggle_blocker
                    .as_deref()
                    .or(equipment.as_ref().map(|e| e.note.as_str()))
                    .or(recruit_blocker.as_deref())
                    .unwrap_or(
                        "Choose a companion, then invite or dismiss. Orders are live commands.",
                    );
                self.text(
                    reason,
                    rect(x + 16., y + 375. + extra, 584., 37., d, screen),
                    12. * d,
                    muted,
                    2,
                );
                self.text(
                    "N/Esc Close | Up/Down Select | Enter Invite/Dismiss | E Equipment | R Recruit",
                    rect(x + 16., y + 413. + extra, 584., 19., d, screen),
                    11. * d,
                    muted,
                    1,
                );
            }

            Some(Modal::Journal {
                kind,
                page,
                pages,
                title,
                body,
            }) => {
                let x = (screen.0 as f32 / d - 616.) / 2.;
                let y = (screen.1 as f32 / d - 436.) / 2.;
                let window = rect(x, y, 616., 436., d, screen);
                self.bounds.push(window);
                self.frame(window, d);
                self.text(
                    kind.heading().unwrap_or("Missions & Quests"),
                    rect(x + 16., y + 12., 584., 27., d, screen),
                    20. * d,
                    gold,
                    1,
                );
                self.text(
                    title,
                    rect(x + 16., y + 51., 584., 46., d, screen),
                    17. * d,
                    white,
                    2,
                );
                let mut top: f32 = 105.;
                let size = 15. * d;
                let counts: Vec<usize> = body
                    .split('\n')
                    .map(|p| wrap_text(p, 584. * d, |c| self.advance(c, size)).len())
                    .collect();
                // re841: a body taller than the page at the authored 19.5 px
                // rows (the client's font is wider than the old one) takes
                // the text font's own 16 px line.
                let needed: f32 = body
                    .split('\n')
                    .zip(&counts)
                    .map(|(p, n)| if p.is_empty() { 8. } else { *n as f32 * 19.5 })
                    .sum();
                let step = if needed > 347. - top { 16.5 } else { 19.5 };
                for (paragraph, lines) in body.split('\n').zip(counts) {
                    if paragraph.is_empty() {
                        top += 8.;
                        continue;
                    }
                    let height = (347. - top).max(0.);
                    if height < step {
                        self.clip(paragraph, rect(x + 16., y + top, 584., height, d, screen));
                        break;
                    }
                    self.text_step(
                        paragraph,
                        rect(x + 16., y + top, 584., height, d, screen),
                        size,
                        white,
                        lines,
                        step * d,
                    );
                    top += lines as f32 * step;
                }
                self.button(
                    "Previous",
                    rect(x + 16., y + 358., 130., 36., d, screen),
                    Hit::JournalPage(false),
                    *page > 0,
                    d,
                );
                self.text(
                    &format!("{} / {}", page + 1, pages),
                    rect(x + 162., y + 364., 100., 26., d, screen),
                    14. * d,
                    muted,
                    1,
                );
                self.button(
                    "Next",
                    rect(x + 276., y + 358., 130., 36., d, screen),
                    Hit::JournalPage(true),
                    page + 1 < *pages,
                    d,
                );
                if let Some(label) = kind.track_label() {
                    self.button(
                        label,
                        rect(x + 414., y + 358., 90., 36., d, screen),
                        Hit::JournalTrack,
                        true,
                        d,
                    );
                }
                self.button(
                    "Close",
                    rect(x + 512., y + 358., 88., 36., d, screen),
                    Hit::JournalClose,
                    true,
                    d,
                );
                self.text(
                    match kind.track_label() {
                        Some(_) => "F4/Esc Close | Left/Right Pages | Enter Track",
                        None => "F4/Esc Close | Left/Right Pages",
                    },
                    rect(x + 16., y + 407., 584., 22., d, screen),
                    12. * d,
                    muted,
                    1,
                );
            }
            Some(Modal::Career {
                targets,
                selected_target,
                selected,
                spells,
                progress,
                jobs: service,
                title,
            }) => {
                let x = (screen.0 as f32 / d - 616.) / 2.;
                let y = (screen.1 as f32 / d - 436.) / 2.;
                let window = rect(x, y, 616., 436., d, screen);
                self.bounds.push(window);
                self.frame(window, d);
                self.button(
                    "WS (W)",
                    rect(x + 220., y + 12., 70., 26., d, screen),
                    Hit::WeaponSkillsOpen,
                    true,
                    d,
                );
                self.button(
                    "Skills (F8)",
                    rect(x + 514., y + 12., 86., 26., d, screen),
                    Hit::CareerSkills,
                    true,
                    d,
                );
                self.button(
                    "Abilities (A)",
                    rect(x + 298., y + 12., 100., 26., d, screen),
                    Hit::CareerAbilities,
                    true,
                    d,
                );
                self.button(
                    "Party (;)",
                    rect(x + 406., y + 12., 100., 26., d, screen),
                    Hit::PartyAbilitiesOpen,
                    true,
                    d,
                );
                self.text(
                    "Character & Magic",
                    rect(x + 16., y + 12., 198., 27., d, screen),
                    20. * d,
                    gold,
                    1,
                );
                // re846: with a title, the name line and the title under it.
                let name_h = if title.is_some() { 19. } else { 25. };
                self.text(
                    &format!("{} | {}", m.name, m.job),
                    rect(x + 16., y + 43., 244., name_h, d, screen),
                    14. * d,
                    white,
                    1,
                );
                if let Some(title) = title {
                    self.text(
                        title,
                        rect(x + 16., y + 61., 244., 17., d, screen),
                        12. * d,
                        gold,
                        1,
                    );
                }
                if let Some(target) = targets
                    .iter()
                    .find(|t| t.id == *selected_target)
                    .or_else(|| targets.first())
                {
                    self.button(
                        &format!("Target: {} >", target.label),
                        rect(x + 276., y + 43., 324., 26., d, screen),
                        Hit::MagicTarget(true),
                        true,
                        d,
                    );
                }
                let jobs = rect(x + 16., y + 80., 244., 252., d, screen);
                let magic = rect(x + 276., y + 80., 324., 252., d, screen);
                self.frame(jobs, d);
                self.frame(magic, d);
                self.text(
                    if service.as_ref().is_some_and(|s| s.support_mode) {
                        "Support jobs"
                    } else if service.is_some() {
                        "Main jobs | Home service"
                    } else {
                        "Job progress"
                    },
                    rect(x + 28., y + 90., 220., 23., d, screen),
                    15. * d,
                    gold,
                    1,
                );
                // The roster is longer than this panel, so the visible window
                // follows the selection the way the spell list already does.
                // re808: every row (band, hit and text) is placed by its slot
                // in that window and clipped to the list's content rect, so a
                // scrolled list never draws below the panel.
                let shown =
                    career_job_window(service.as_ref().and_then(|s| s.selected), progress.len());
                for row in shown.clone() {
                    let slot = row - shown.start;
                    let (bx, by, bw, bh) = clip_to(career_job_slot(slot), career_job_content());
                    let bounds = rect(x + bx, y + by, bw, bh, d, screen);
                    let locked = service
                        .as_ref()
                        .is_some_and(|s| s.locked.contains(&(row as u8)));
                    if let Some(service) = service {
                        if service.selected == Some(row as u8) {
                            self.selection_fill(bounds);
                        }
                        if !locked {
                            self.hits.push((bounds, Hit::ChooseJob(row as u8)));
                        }
                    }
                    let (tx, ty, tw, th) = clip_to(career_job_text(slot), career_job_content());
                    self.text(
                        &progress[row],
                        rect(x + tx, y + ty, tw, th, d, screen),
                        12. * d,
                        if locked { [132, 132, 132] } else { white },
                        1,
                    );
                }
                self.text(
                    "Scrolls",
                    rect(x + 288., y + 90., 300., 23., d, screen),
                    15. * d,
                    gold,
                    1,
                );
                let at = spells.iter().position(|s| s.id == *selected).unwrap_or(0);
                let first = at / 4 * 4;
                for (i, spell) in spells.iter().skip(first).take(4).enumerate() {
                    let top = y + 120. + i as f32 * 28.;
                    let row = rect(x + 288., top, 300., 26., d, screen);
                    if spell.id == *selected {
                        self.selection_band(row);
                        self.selection_hand(rect(x + 288., top + 2., 18., 18., d, screen));
                    }
                    self.text(
                        &format!(
                            "{} | {} | x{}",
                            spell.label,
                            if spell.learned { "Learned" } else { "Scroll" },
                            spell.scrolls
                        ),
                        rect(x + 312., top, 276., 25., d, screen),
                        13. * d,
                        if spell.id == *selected { gold } else { white },
                        1,
                    );
                    self.hits.push((row, Hit::ChooseSpell(spell.id)));
                }
                if spells.len() > 4 {
                    self.button(
                        "Prev",
                        rect(x + 288., y + 234., 120., 22., d, screen),
                        Hit::ChooseSpell(spells[first.saturating_sub(4)].id),
                        first > 0,
                        d,
                    );
                    self.button(
                        "Next",
                        rect(x + 464., y + 234., 120., 22., d, screen),
                        Hit::ChooseSpell(spells[(first + 4).min(spells.len() - 1)].id),
                        first + 4 < spells.len(),
                        d,
                    );
                }
                if let Some(spell) = spells.iter().find(|s| s.id == *selected) {
                    for (row, line) in spell.details.iter().take(3).enumerate() {
                        self.text(
                            line,
                            rect(x + 288., y + 259. + row as f32 * 22., 300., 22., d, screen),
                            12. * d,
                            white,
                            1,
                        );
                    }
                    self.text(
                        if spell.learned {
                            spell.cast_blocker.as_deref().unwrap_or("Ready to cast")
                        } else {
                            spell
                                .blocker
                                .as_deref()
                                .unwrap_or("Ready to learn; consumes one scroll.")
                        },
                        rect(x + 16., y + 340., 584., 24., d, screen),
                        13. * d,
                        gold,
                        1,
                    );
                    self.button(
                        &format!("Learn {}", spell.label),
                        rect(x + 16., y + 394., 150., 30., d, screen),
                        Hit::LearnSpell(spell.id),
                        spell.blocker.is_none(),
                        d,
                    );
                    if spell.id == 54 {
                        self.button(
                            "Cancel shield",
                            rect(x + 184., y + 394., 146., 30., d, screen),
                            Hit::CancelStoneskin,
                            spell.cancel_blocker.is_none(),
                            d,
                        );
                    }
                    self.button(
                        "Cast (C)",
                        rect(x + 344., y + 394., 146., 30., d, screen),
                        Hit::CastSpell(spell.id),
                        spell.cast_blocker.is_none(),
                        d,
                    );
                }
                if let Some(service) = service {
                    self.button(
                        "Main jobs",
                        rect(x + 24., y + 301., 108., 24., d, screen),
                        Hit::SupportMode(false),
                        service.support_mode,
                        d,
                    );
                    self.button(
                        "Support",
                        rect(x + 140., y + 301., 108., 24., d, screen),
                        Hit::SupportMode(true),
                        !service.support_mode,
                        d,
                    );
                    if service.support_mode {
                        if service.selected.is_none() {
                            self.text(
                                &service.support_status,
                                rect(x + 16., y + 337., 584., 31., d, screen),
                                12. * d,
                                gold,
                                2,
                            );
                        }
                        self.button(
                            "Remove support",
                            rect(x + 178., y + 394., 160., 30., d, screen),
                            Hit::ClearSupport,
                            service.clear_support_blocker.is_none(),
                            d,
                        );
                    }
                    if let Some(index) = service.selected {
                        let status = service.blocker.as_deref().unwrap_or(
                            "Ready. Incompatible gear is unequipped; HP/MP are not refilled.",
                        );
                        self.text(
                            status,
                            rect(x + 16., y + 337., 584., 31., d, screen),
                            12. * d,
                            gold,
                            2,
                        );
                        self.button(
                            if service.support_mode {
                                "Set support"
                            } else {
                                "Change job"
                            },
                            rect(x + 16., y + 394., 150., 30., d, screen),
                            Hit::ChangeJob(index),
                            service.blocker.is_none(),
                            d,
                        );
                        self.visible.push(status.into());
                    }
                }
                let selected_blocker = spells
                    .iter()
                    .find(|s| s.id == *selected)
                    .and_then(|s| s.blocker.as_deref());
                self.text(
                    m.message
                        .as_deref()
                        .filter(|message| Some(*message) != selected_blocker)
                        .unwrap_or(if service.is_some() {
                            "Up/Down choose. Enter learns/changes. C casts. Shift+C chooses target. Left/Right target. K/Esc closes."
                        } else {
                            "Up/Down choose. Enter learns. C casts. Shift+C chooses target. Left/Right target. K/Esc closes."
                        }),
                    rect(x + 16., y + 368., 584., 23., d, screen),
                    12. * d,
                    muted,
                    1,
                );
                self.button(
                    "Close",
                    rect(x + 500., y + 394., 100., 30., d, screen),
                    Hit::CareerClose,
                    true,
                    d,
                );
                self.visible
                    .extend(["Character & Magic".into(), m.job.clone()]);
                self.visible.extend(progress.iter().cloned());
                self.visible.extend(spells.iter().map(|s| {
                    format!(
                        "{} | {} | Scroll x{} | {}",
                        s.label,
                        if s.learned { "Learned" } else { "Not learned" },
                        s.scrolls,
                        s.blocker.as_deref().unwrap_or("Ready to learn")
                    )
                }));
                self.heights = (window.y + window.h, 0);
            }
            Some(Modal::HollaRetreat { offer, busy, yes }) => {
                let x = (screen.0 as f32 / d - 520.) / 2.;
                let y = (screen.1 as f32 / d - 340.) / 2.;
                let window = rect(x, y, 520., 340., d, screen);
                self.bounds.push(window);
                self.frame(window, d);
                self.text(
                    "Withdraw from Holla?",
                    rect(x + 16., y + 16., 488., 30., d, screen),
                    20. * d,
                    gold,
                    1,
                );
                self.text("End this attempt and return beside the Memory Flux. No victory, healing or refunds. You may enter again normally.",rect(x+24.,y+65.,472.,110.,d,screen),16.*d,white,5);
                self.button(
                    if *yes { "Cancel" } else { "> Cancel" },
                    rect(x + 24., y + 205., 220., 38., d, screen),
                    Hit::HollaRetreatCancel,
                    !busy,
                    d,
                );
                self.button(
                    if *yes { "> Withdraw" } else { "Withdraw" },
                    rect(x + 276., y + 205., 220., 38., d, screen),
                    Hit::HollaRetreatConfirm,
                    !busy && offer.blocker.is_none(),
                    d,
                );
                let status = offer
                    .blocker
                    .as_deref()
                    .unwrap_or("Left/Right Select | Enter Choose | Esc Cancel");
                self.text(
                    status,
                    rect(x + 24., y + 267., 472., 55., d, screen),
                    13. * d,
                    white,
                    3,
                );
                self.visible
                    .extend(["Withdraw from Holla?".into(), status.into()]);
                self.heights = (window.y + window.h, 0);
            }
            Some(Modal::Pause {
                selected,
                confirm_exit,
                busy,
                online,
                message,
                error_detail,
                retreat,
            }) => {
                let x = (screen.0 as f32 / d - 520.) / 2.;
                // Tutorial, Settings and Return to Title are the last rows.
                let extra = if retreat.is_some() { 176. } else { 132. };
                let height = 414. + extra;
                let y = (screen.1 as f32 / d - height) / 2.;
                let window = rect(x, y, 520., height, d, screen);
                self.bounds.push(window);
                self.frame(window, d);
                let title = if *confirm_exit {
                    "Exit without saving?"
                } else {
                    "Game Menu"
                };
                self.text(
                    title,
                    rect(x + 16., y + 12., 488., 27., d, screen),
                    20. * d,
                    gold,
                    1,
                );
                self.text(
                    &format!("{} | {} | Paused", m.name, m.job),
                    rect(x + 16., y + 45., 488., 25., d, screen),
                    13. * d,
                    white,
                    1,
                );
                if *confirm_exit {
                    self.text(
                        "Unsaved progress will be discarded.",
                        rect(x + 24., y + 96., 472., 64., d, screen),
                        16. * d,
                        white,
                        3,
                    );
                    self.button(
                        "Exit",
                        rect(x + 24., y + 198., 220., 38., d, screen),
                        Hit::PauseConfirmExit,
                        !busy,
                        d,
                    );
                    self.button(
                        "Cancel",
                        rect(x + 276., y + 198., 220., 38., d, screen),
                        Hit::PauseCancelExit,
                        !busy,
                        d,
                    );
                    self.visible
                        .extend([title.into(), "Unsaved progress will be discarded.".into()]);
                } else {
                    for (i, label) in pause_labels(retreat.is_some()).into_iter().enumerate() {
                        let top = y + 80. + i as f32 * 44.;
                        if i == usize::from(*selected) {
                            self.selection_hand(rect(x + 14., top + 9., 18., 18., d, screen));
                        }
                        let text = if self.art.is_none() && i == usize::from(*selected) {
                            format!("> {label}")
                        } else {
                            label.into()
                        };
                        self.button(
                            &text,
                            rect(x + 40., top, 464., 36., d, screen),
                            Hit::PauseChoice(i as u8),
                            pause_row_ready(i, *busy, *online, retreat),
                            d,
                        );
                    }
                    self.visible.extend([
                        title.into(),
                        "Resume | Save | Save & Exit | Exit without saving | Tutorial | Settings | Return to Title"
                            .into(),
                    ]);
                }
                let status = if *busy {
                    "Saving journey... please wait."
                } else if *confirm_exit {
                    "Cancel returns to the game menu."
                } else if *selected == 4 && retreat.as_ref().is_some_and(|o| o.blocker.is_some()) {
                    retreat.as_ref().and_then(|o| o.blocker.as_deref()).unwrap()
                } else if usize::from(*selected) == pause_settings_row(retreat.is_some()) {
                    "Graphics, audio, controls, gameplay and interface."
                } else {
                    message
                        .as_deref()
                        .unwrap_or("World time is paused until this menu closes.")
                };
                self.visible.push(status.into());
                self.text(
                    status,
                    rect(x + 16., y + 264. + extra, 488., 52., d, screen),
                    13. * d,
                    white,
                    3,
                );
                if let Some(detail) = error_detail.as_ref().filter(|_| !confirm_exit) {
                    self.text(
                        detail,
                        rect(x + 16., y + 318. + extra, 488., 46., d, screen),
                        12. * d,
                        muted,
                        3,
                    );
                }
                self.text(
                    if *confirm_exit {
                        "Enter Exit | Esc Cancel"
                    } else {
                        "Up/Down Select | Enter Choose | Esc Resume | F5 Save"
                    },
                    rect(x + 16., y + 378. + extra, 488., 23., d, screen),
                    12. * d,
                    muted,
                    1,
                );
                self.visible.push(status.into());
                self.heights = (window.y + window.h, 0);
            }
            _ => {}
        }
    }
    pub(super) fn selection_hand(&mut self, r: Rect) {
        if self.parts_hand(r) {
            return;
        }
        if let Some(art) = &self.art {
            art.paint_pointer(&mut self.canvas, r);
        }
    }
}

#[cfg(test)]
mod career_tests {
    use super::*;

    const LEN: usize = 22;

    /// re808: the job list's window holds the selection, at most six rows,
    /// and every visible slot's band and text sit inside the list's content
    /// rect (inside its frame, above the Main jobs/Support buttons).
    #[test]
    fn career_job_rows_stay_inside_the_list_when_it_scrolls() {
        assert_eq!(career_job_window(None, LEN), 0..6);
        assert_eq!(career_job_window(Some(5), LEN), 0..6);
        assert_eq!(career_job_window(Some(6), LEN), 6..12);
        assert_eq!(
            career_job_window(Some(21), LEN),
            18..22,
            "Geomancer/Rune Fencer page"
        );
        assert_eq!(
            career_job_window(Some(200), LEN),
            18..22,
            "a stale index stays in range"
        );
        assert_eq!(career_job_window(Some(3), 0), 0..0);
        let (cx, cy, cw, ch) = career_job_content();
        let frame = (16., 80., 244., 252.);
        assert!(cx >= frame.0 && cy >= frame.1 + 33. && cx + cw <= frame.0 + frame.2);
        assert!(cy + ch <= 301., "above the Main jobs/Support buttons");
        for selected in 0..LEN as u8 {
            let shown = career_job_window(Some(selected), LEN);
            assert!(shown.contains(&usize::from(selected)) && shown.len() <= CAREER_JOB_ROWS);
            for row in shown.clone() {
                for r in [
                    career_job_slot(row - shown.start),
                    career_job_text(row - shown.start),
                ] {
                    assert_eq!(clip_to(r, career_job_content()), r, "row {row} unclipped");
                }
            }
        }
        assert_eq!(
            clip_to(career_job_text(21), career_job_content()).3,
            0.,
            "a row index used as a slot is cut away entirely"
        );
    }

    fn model(progress: Vec<String>) -> Model {
        Model {
            gil: None,
            modal: Some(Modal::Career {
                targets: vec![],
                selected_target: 0,
                selected: 1,
                spells: vec![],
                progress,
                title: None,
                jobs: Some(JobService {
                    support_mode: false,
                    support_status: String::new(),
                    clear_support_blocker: None,
                    selected: Some(21),
                    blocker: None,
                    locked: vec![],
                }),
            }),
            name: "Tester".into(),
            job: "Warrior".into(),
            hp: (50, 100),
            mp: (10, 20),
            tp: 0,
            exp: None,
            status: String::new(),
            message: None,
            target: None,
            objective: String::new(),
            objective_detail: String::new(),
            chat: vec![],
        }
    }

    /// re808: with the selection on Rune Fencer (row 21), the job rows'
    /// pixels and hits all land inside the list's content rect.
    #[test]
    fn scrolled_career_panel_draws_job_rows_only_inside_its_list() {
        let Some(font) = [
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        ]
        .iter()
        .find_map(|p| std::fs::read(p).ok()) else {
            return;
        };
        let screen = (1280, 1440); // tall, so rows drawn below the panel land on the canvas
        let draw = |lines: Vec<String>| {
            let mut hud = GameHud::new(font.clone()).unwrap();
            hud.update(model(lines), screen, 1.).unwrap();
            hud
        };
        let full = draw((0..LEN).map(|i| format!("Job {i} Lv 1 | EXP 0")).collect());
        let blank = draw(vec![String::new(); LEN]);
        let d = scale(screen, 1.);
        let x = (screen.0 as f32 / d - 616.) / 2.;
        let y = (screen.1 as f32 / d - 436.) / 2.;
        let (cx, cy, cw, ch) = career_job_content();
        let content = rect(x + cx, y + cy, cw, ch, d, screen);
        let (a, b) = (full.canvas(), blank.canvas());
        let mut changed = 0;
        for py in 0..a.height {
            for px in 0..a.width {
                let o = ((py * a.width + px) * 4) as usize;
                if a.pixels[o..o + 4] != b.pixels[o..o + 4] {
                    changed += 1;
                    assert!(
                        content.contains((px as f32, py as f32)),
                        "job text at {px},{py}"
                    );
                }
            }
        }
        assert!(changed > 0, "the visible rows are drawn");
        let rows: Vec<_> = full
            .hits
            .iter()
            .filter_map(|(r, hit)| match hit {
                Hit::ChooseJob(row) => Some((*r, *row)),
                _ => None,
            })
            .collect();
        assert_eq!(
            rows.iter().map(|(_, row)| *row).collect::<Vec<_>>(),
            vec![18, 19, 20, 21]
        );
        for (r, row) in rows {
            assert!(
                r.x >= content.x
                    && r.y >= content.y
                    && r.x + r.w <= content.x + content.w
                    && r.y + r.h <= content.y + content.h,
                "row {row} hit {r:?} outside {content:?}"
            );
        }
    }
}
