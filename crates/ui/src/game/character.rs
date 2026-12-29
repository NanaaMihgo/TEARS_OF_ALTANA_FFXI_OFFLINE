//! The engine's character screens on the client's board (see `board`):
//! skills, career, party and the ability pages. Engine-authored: which of
//! the engine's lines go in the status window, the middle window and the
//! help line, and the commands' order (each noted below); every target is
//! the engine window's own.
use super::board::{vitals, Board, BoardRow};
use super::retail::{GOLD, GREY, WHITE};
use super::*;

/// The engine's combat line ("ATK 52 | DEF 48 | ACC 40") as status
/// window lines, two figures a line.
fn split_line(line: &str, tint: [f32; 4]) -> Vec<(String, [f32; 4])> {
    let parts: Vec<&str> = line
        .split(" | ")
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    parts
        .chunks(2)
        .map(|pair| (pair.join("  "), tint))
        .collect()
}

/// The combat line without the nation rank at its end, and that rank as a
/// line of its own ("Rank 2 | Rank points | [###-------] 1200/4000"): the
/// engine windows have one line's width for each.
pub(crate) fn split_rank(combat: &str) -> (&str, Option<String>) {
    match combat.find(" | Rank ") {
        Some(i) => (&combat[..i], Some(combat[i + 3..].replace(" | ", "  "))),
        None => (combat, None),
    }
}

/// "Sword 34 / 40" as a row: the name, then the figures right-aligned.
fn skill_row(text: &str) -> BoardRow {
    let split = text
        .char_indices()
        .find(|(i, c)| c.is_ascii_digit() && text[..*i].ends_with(' '))
        .map(|(i, _)| i);
    match split {
        Some(i) => BoardRow {
            label: text[..i].trim_end().to_string(),
            value: text[i..].to_string(),
            tint: WHITE,
            hit: None,
        },
        None => BoardRow::text(text),
    }
}

impl GameHud {
    /// Skills: the attributes and the combat line in the status window,
    /// the page's skills in the middle, the page's commands (weapon
    /// skills, the next page, its two adopt commands) on the right, the
    /// summary and the page's reason on the help line.
    pub(super) fn retail_skills_ready(&self, m: &Model) -> bool {
        matches!(&m.modal, Some(Modal::Skills { .. }))
            && self.field.actions.is_none()
            && self.board_ready()
    }

    pub(super) fn retail_skills(&mut self, m: &Model, screen: (u32, u32)) {
        let Some(Modal::Skills {
            page,
            family_blocker,
            blade_blocker,
            defense_blocker,
            ranged_blocker,
            fire_blocker,
            attributes,
            combat,
            attribute_blocker,
            physical_blocker,
            trait_blocker,
            traits_enabled,
            rows,
            summary,
        }) = &m.modal
        else {
            return;
        };
        let page = *page;
        // The engine window's names, commands and readiness (menus.rs).
        let title = match page {
            0 => "Combat Skills",
            1 => "Additional Melee Skills",
            2 => "Defensive Skills",
            3 => "Ranged Skills",
            5 => "Crafting Skills",
            6 => "Magic Skills",
            _ => "Job Traits",
        };
        let next = match page {
            0 => "More skills",
            1 => "Defense skills",
            2 => "Ranged skills",
            3 => "Base skills",
            4 => "Crafting skills",
            5 => "Magic skills",
            _ => "Base skills",
        };
        let adopt = match page {
            // Shortened to fit the command window.
            0 => (
                "Adopt stats",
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
            6 => ("Base skills", Hit::SkillsPage(0), true),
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
        let second = match page {
            0 => (
                "Adopt melee",
                Hit::AdoptPhysical,
                physical_blocker.is_none(),
            ),
            1 => (
                "Adopt blades",
                Hit::AdoptBladeSkills,
                blade_blocker.is_none(),
            ),
            3 => ("Fire", Hit::FireRanged, fire_blocker.is_none()),
            _ => ("Base skills", Hit::SkillsPage(0), true),
        };
        let reason = match page {
            1 => blade_blocker,
            2 => defense_blocker,
            3 => fire_blocker,
            4 => trait_blocker,
            _ => &None,
        };
        // The name and job above the fields; the combat figures are in the
        // middle window under the skills.
        let info = vec![(m.name.clone(), WHITE), (m.job.clone(), WHITE)];
        let mut commands = vec![
            ("Weapon skills".to_string(), Hit::WeaponSkillsOpen, true),
            (
                next.to_string(),
                Hit::SkillsPage(if page < 6 { page + 1 } else { 0 }),
                true,
            ),
            (adopt.0.to_string(), adopt.1, adopt.2),
        ];
        // The second command, unless it repeats the next page's.
        if !commands.iter().any(|(_, hit, _)| *hit == second.1) {
            commands.push((second.0.to_string(), second.1, second.2));
        }
        self.retail_board(
            screen,
            Board {
                info,
                vitals: vitals(m),
                attributes: Some(attributes.clone()),
                title: title.into(),
                rows: rows
                    .iter()
                    .map(|r| skill_row(r))
                    .chain(std::iter::once(BoardRow::text("")))
                    .chain(
                        split_line(combat, GOLD)
                            .into_iter()
                            .map(|(l, tint)| BoardRow {
                                tint,
                                ..BoardRow::text(l)
                            }),
                    )
                    .collect(),
                selected: None,
                more: (false, false),
                commands,
                close: Hit::SkillsClose,
                status: summary.clone(),
                notice: reason.clone(),
            },
        );
    }
}

impl GameHud {
    /// Career (character and magic): the name, job and title above the
    /// status fields; the jobs (choosable at a home point, the chosen one
    /// in gold) then the scrolls (each with Learned or Scroll) and the
    /// chosen spell's details in the middle, the hand on the chosen job
    /// when choosing one, else on the chosen spell; Cast, Learn (and
    /// Cancel shield for Stoneskin), the target, the other screens and the
    /// home point's job commands on the right; the engine's message, the
    /// spell's or the job change's readiness on the help line.
    pub(super) fn retail_career_ready(&self, m: &Model) -> bool {
        matches!(&m.modal, Some(Modal::Career { .. }))
            && self.field.actions.is_none()
            && self.board_ready()
    }

    pub(super) fn retail_career(&mut self, m: &Model, screen: (u32, u32)) {
        let Some(Modal::Career {
            targets,
            selected_target,
            selected,
            spells,
            progress,
            jobs: service,
            title,
        }) = &m.modal
        else {
            return;
        };
        let mut info = vec![(m.name.clone(), WHITE), (m.job.clone(), WHITE)];
        if let Some(title) = title {
            info.push((title.clone(), GOLD));
        }
        let heading = |label: &str| BoardRow {
            tint: GOLD,
            ..BoardRow::text(label)
        };
        let mut rows = vec![heading(match service {
            Some(s) if s.support_mode => "Support jobs",
            Some(_) => "Main jobs",
            None => "Job progress",
        })];
        let job_row = rows.len();
        for (i, line) in progress.iter().enumerate() {
            let chosen = service.as_ref().and_then(|s| s.selected) == Some(i as u8);
            let locked = service
                .as_ref()
                .is_some_and(|s| s.locked.contains(&(i as u8)));
            rows.push(BoardRow {
                tint: match (locked, chosen) {
                    (true, _) => GREY,
                    (false, true) => GOLD,
                    (false, false) => WHITE,
                },
                hit: service
                    .as_ref()
                    .filter(|_| !locked)
                    .map(|_| Hit::ChooseJob(i as u8)),
                ..BoardRow::text(line.clone())
            });
        }
        rows.push(BoardRow::text(""));
        rows.push(heading("Scrolls"));
        let spell_row = rows.len();
        for spell in spells {
            rows.push(BoardRow {
                label: spell.label.clone(),
                value: if spell.learned {
                    "Learned".into()
                } else {
                    format!("Scroll x{}", spell.scrolls)
                },
                tint: WHITE,
                hit: Some(Hit::ChooseSpell(spell.id)),
            });
        }
        let current = spells.iter().position(|s| s.id == *selected);
        let spell = current.map(|i| &spells[i]);
        if let Some(spell) = spell {
            rows.push(BoardRow::text(""));
            rows.extend(spell.details.iter().take(3).map(|d| BoardRow {
                tint: GREY,
                ..BoardRow::text(d.clone())
            }));
        }
        let choosing_job = service.as_ref().and_then(|s| s.selected);
        let hand = match choosing_job {
            Some(i) => Some(job_row + usize::from(i)),
            None => current.map(|i| spell_row + i),
        };
        // The engine window's commands and readiness (menus.rs).
        let mut commands = Vec::new();
        if let Some(spell) = spell {
            commands.push((
                "Cast".into(),
                Hit::CastSpell(spell.id),
                spell.cast_blocker.is_none(),
            ));
            commands.push((
                "Learn".into(),
                Hit::LearnSpell(spell.id),
                spell.blocker.is_none(),
            ));
            if spell.id == 54 {
                commands.push((
                    "Cancel shield".into(),
                    Hit::CancelStoneskin,
                    spell.cancel_blocker.is_none(),
                ));
            }
        }
        if let Some(target) = targets
            .iter()
            .find(|t| t.id == *selected_target)
            .or_else(|| targets.first())
        {
            commands.push((
                format!("Target: {}", target.label),
                Hit::MagicTarget(true),
                true,
            ));
        }
        if let Some(service) = service {
            commands.push(if service.support_mode {
                ("Main jobs".into(), Hit::SupportMode(false), true)
            } else {
                ("Support jobs".into(), Hit::SupportMode(true), true)
            });
            if service.support_mode {
                commands.push((
                    "Remove support".into(),
                    Hit::ClearSupport,
                    service.clear_support_blocker.is_none(),
                ));
            }
            if let Some(index) = service.selected {
                commands.push((
                    if service.support_mode {
                        "Set support"
                    } else {
                        "Change job"
                    }
                    .into(),
                    Hit::ChangeJob(index),
                    service.blocker.is_none(),
                ));
            }
        }
        commands.extend([
            ("Weapon skills".to_string(), Hit::WeaponSkillsOpen, true),
            ("Skills".to_string(), Hit::CareerSkills, true),
            ("Abilities".to_string(), Hit::CareerAbilities, true),
            ("Party".to_string(), Hit::PartyAbilitiesOpen, true),
        ]);
        let readiness = match (service, spell) {
            (Some(s), _) if s.selected.is_some() => Some(s.blocker.clone().unwrap_or_else(|| {
                "Ready. Incompatible gear is unequipped; HP/MP are not refilled.".into()
            })),
            (Some(s), _) if s.support_mode => Some(s.support_status.clone()),
            (_, Some(spell)) if spell.learned => Some(
                spell
                    .cast_blocker
                    .clone()
                    .unwrap_or_else(|| "Ready to cast".into()),
            ),
            (_, Some(spell)) => Some(
                spell
                    .blocker
                    .clone()
                    .unwrap_or_else(|| "Ready to learn; consumes one scroll.".into()),
            ),
            _ => None,
        };
        let status = m.message.clone().unwrap_or_default();
        let (status, notice) = if status.is_empty() {
            (readiness.unwrap_or_default(), None)
        } else {
            (status, readiness)
        };
        self.retail_board(
            screen,
            Board {
                info,
                vitals: vitals(m),
                attributes: None,
                title: "Character & Magic".into(),
                rows,
                selected: hand,
                more: (false, false),
                commands,
                close: Hit::CareerClose,
                status,
                notice,
            },
        );
    }
}

impl GameHud {
    /// Party: the name and job above the status fields and the medicine
    /// stock in its free rows; each member (the hand on the chosen one)
    /// with HP and MP under it, then the orders (the current one in gold)
    /// in the middle; invite or dismiss, equipment, recruit and the
    /// medicine commands on the right; the engine's reason and the
    /// cleanse or supply notice on the help line.
    pub(super) fn retail_party_ready(&self, m: &Model) -> bool {
        matches!(&m.modal, Some(Modal::Party { .. }))
            && self.field.actions.is_none()
            && self.board_ready()
    }

    pub(super) fn retail_party(&mut self, m: &Model, screen: (u32, u32)) {
        let Some(Modal::Party {
            selected,
            rows: members,
            order,
            order_enabled,
            toggle_label,
            toggle_blocker,
            recruit_blocker,
            medicine,
            cleanse,
            equipment,
        }) = &m.modal
        else {
            return;
        };
        let mut info = vec![(m.name.clone(), WHITE), (m.job.clone(), WHITE)];
        if let Some(supply) = medicine {
            info.push((supply.label.clone(), GOLD));
            info.push((format!("Held {}/12", supply.held), WHITE));
            info.push((format!("Bag {}", supply.carried), WHITE));
        }
        let mut rows = Vec::new();
        let mut hand = None;
        for member in members.iter().take(6) {
            if member.id == *selected {
                hand = Some(rows.len());
            }
            let [r, g, b] = self.hp_colour(member.hp.into(), member.hp_max.into());
            rows.push(BoardRow {
                label: member.label.clone(),
                value: member.status.clone(),
                tint: WHITE,
                hit: Some(Hit::PartyChoose(member.id)),
            });
            rows.push(BoardRow {
                label: format!("HP {}/{}", member.hp, member.hp_max),
                value: format!("MP {}/{}", member.mp, member.mp_max),
                tint: [r, g, b, 255].map(|v| f32::from(v) / 255.),
                hit: Some(Hit::PartyChoose(member.id)),
            });
        }
        rows.push(BoardRow::text(""));
        rows.push(BoardRow {
            tint: GOLD,
            ..BoardRow::text("Orders")
        });
        for (i, label) in ["Follow", "Assist", "Hold", "Retreat"]
            .into_iter()
            .enumerate()
        {
            let id = i as u8 + 1;
            rows.push(BoardRow {
                label: label.into(),
                value: if *order == id {
                    "Current".into()
                } else {
                    String::new()
                },
                tint: match (*order_enabled, *order == id) {
                    (false, _) => GREY,
                    (true, true) => GOLD,
                    (true, false) => WHITE,
                },
                hit: order_enabled.then_some(Hit::PartyOrder(id)),
            });
        }
        // The engine window's commands and readiness (menus.rs).
        let mut commands = vec![
            (
                toggle_label.clone(),
                Hit::PartyToggle,
                toggle_blocker.is_none(),
            ),
            (
                "Equipment".to_string(),
                Hit::PartyEquipment,
                equipment.as_ref().is_some_and(|e| e.enabled),
            ),
            (
                "Recruit".to_string(),
                Hit::PartyRecruit,
                recruit_blocker.is_none(),
            ),
        ];
        if let Some(supply) = medicine {
            commands.extend([
                (
                    "Give 1".to_string(),
                    Hit::PartyMedicine(true),
                    supply.give_blocker.is_none(),
                ),
                (
                    "Take 1".to_string(),
                    Hit::PartyMedicine(false),
                    supply.take_blocker.is_none(),
                ),
                (
                    "Next supply".to_string(),
                    Hit::PartyMedicineSelect(true),
                    supply.cycle_enabled,
                ),
                (
                    "Prev. supply".to_string(),
                    Hit::PartyMedicineSelect(false),
                    supply.cycle_enabled,
                ),
            ]);
        }
        let reason = toggle_blocker
            .clone()
            .or(equipment.as_ref().map(|e| e.note.clone()))
            .or(recruit_blocker.clone())
            .unwrap_or_else(|| {
                "Choose a companion, then invite or dismiss. Orders are live commands.".into()
            });
        let notice = cleanse.clone().or(medicine
            .as_ref()
            .and_then(|s| s.give_blocker.clone().or(s.take_blocker.clone())));
        self.retail_board(
            screen,
            Board {
                info,
                vitals: vitals(m),
                attributes: None,
                title: "Party".into(),
                rows,
                selected: hand,
                more: (false, false),
                commands,
                close: Hit::PartyClose,
                status: reason,
                notice,
            },
        );
    }
}

/// The engine pages these lists six rows at a time.
const PAGE: usize = 6;

/// One page of a list (its rows from the engine's page of six) and the
/// chosen row's details under it; the hand's row.
fn paged_rows<T>(
    rows: &[T],
    selected: Option<usize>,
    row: impl Fn(&T) -> BoardRow,
    details: impl Fn(&T) -> Vec<String>,
) -> (Vec<BoardRow>, Option<usize>) {
    let first = selected.map_or(0, |s| s / PAGE * PAGE);
    let mut out: Vec<BoardRow> = rows.iter().skip(first).take(PAGE).map(&row).collect();
    let hand = selected.map(|s| s - first);
    if let Some(chosen) = selected.and_then(|s| rows.get(s)) {
        out.push(BoardRow::text(""));
        out.extend(details(chosen).into_iter().take(PAGE).map(|d| BoardRow {
            tint: GREY,
            ..BoardRow::text(d)
        }));
    }
    (out, hand)
}

impl GameHud {
    /// A list page on the board: the name and job above the status
    /// fields, `rows` in the middle, `commands` on the right.
    #[allow(clippy::too_many_arguments)]
    fn list_board(
        &mut self,
        m: &Model,
        screen: (u32, u32),
        title: &str,
        (rows, selected): (Vec<BoardRow>, Option<usize>),
        commands: Vec<(String, Hit, bool)>,
        close: Hit,
        (status, notice): (String, Option<String>),
    ) {
        self.retail_board(
            screen,
            Board {
                info: vec![(m.name.clone(), WHITE), (m.job.clone(), WHITE)],
                vitals: vitals(m),
                attributes: None,
                title: title.into(),
                rows,
                selected,
                more: (false, false),
                commands,
                close,
                status,
                notice,
            },
        );
    }

    /// The ability pages (job abilities, weapon skills, party abilities,
    /// skillchains, Maat trials) on the board, with the engine window's
    /// rows, details, commands and readiness (menus.rs).
    pub(super) fn retail_abilities_ready(&self, m: &Model) -> bool {
        matches!(
            &m.modal,
            Some(
                Modal::Abilities { .. }
                    | Modal::WeaponSkills { .. }
                    | Modal::PartyAbilities { .. }
                    | Modal::Skillchains { .. }
                    | Modal::MaatTrials { .. }
            )
        ) && self.field.actions.is_none()
            && self.board_ready()
    }

    pub(super) fn retail_abilities(&mut self, m: &Model, screen: (u32, u32)) {
        let ready = |b: &Option<String>| b.clone().unwrap_or_else(|| "Ready to use".into());
        // The summary, then "Ready to use" in white or the chosen row's
        // blocker as the gold notice.
        let readiness = |summary: &str, blocker: Option<&Option<String>>| match blocker {
            Some(None) if summary.is_empty() => ("Ready to use".to_string(), None),
            Some(None) => (format!("{summary}  Ready to use"), None),
            Some(Some(b)) => (summary.to_string(), Some(b.clone())),
            None => (summary.to_string(), None),
        };
        match &m.modal {
            Some(Modal::Abilities { selected, rows }) => {
                let at = rows.iter().position(|r| r.id == *selected);
                let first = at.map_or(0, |s| s / PAGE * PAGE);
                let list = paged_rows(
                    rows,
                    at,
                    |r| BoardRow {
                        hit: Some(Hit::ChooseAbility(r.id)),
                        tint: if r.blocker.is_some() { GREY } else { WHITE },
                        ..BoardRow::text(r.label.clone())
                    },
                    |r| r.details.clone(),
                );
                let row = at.map(|i| &rows[i]);
                let mut commands = Vec::new();
                if let Some(r) = row {
                    commands.push(("Use".into(), Hit::UseAbility(r.id), r.blocker.is_none()));
                    commands.push((
                        "Remove effect".into(),
                        Hit::CancelAbility(r.id),
                        r.cancel_blocker.is_none(),
                    ));
                }
                if rows.len() > PAGE {
                    commands.push(("Previous".into(), Hit::AbilitiesPage(false), first > 0));
                    commands.push((
                        "Next".into(),
                        Hit::AbilitiesPage(true),
                        first + PAGE < rows.len(),
                    ));
                }
                commands.push(("Party".into(), Hit::PartyAbilitiesOpen, true));
                commands.push(("Maat trials".into(), Hit::MaatTrialsOpen, true));
                let status = row.map(|r| ready(&r.blocker)).unwrap_or_default();
                self.list_board(
                    m,
                    screen,
                    "Job Abilities",
                    list,
                    commands,
                    Hit::AbilitiesClose,
                    (status, None),
                );
            }
            Some(Modal::WeaponSkills {
                selected,
                rows,
                summary,
                adoption_blocker,
            }) => {
                let at = rows.iter().position(|r| r.id == *selected);
                let first = at.map_or(0, |s| s / PAGE * PAGE);
                let list = paged_rows(
                    rows,
                    at,
                    |r| BoardRow {
                        hit: Some(Hit::ChooseWeaponSkill(r.id)),
                        tint: if r.blocker.is_some() { GREY } else { WHITE },
                        ..BoardRow::text(r.label.clone())
                    },
                    |r| r.details.clone(),
                );
                let row = at.map(|i| &rows[i]);
                let mut commands = Vec::new();
                if let Some(r) = row {
                    commands.push(("Use".into(), Hit::UseWeaponSkill(r.id), r.blocker.is_none()));
                }
                commands.extend([
                    ("Previous".into(), Hit::WeaponSkillsPage(false), first > 0),
                    (
                        "Next".into(),
                        Hit::WeaponSkillsPage(true),
                        first + PAGE < rows.len(),
                    ),
                    ("Skillchains".into(), Hit::SkillchainsOpen, true),
                    (
                        "Adopt WS rules".into(),
                        Hit::AdoptWeaponSkills,
                        adoption_blocker.is_none(),
                    ),
                ]);
                self.list_board(
                    m,
                    screen,
                    "Weapon Skills",
                    list,
                    commands,
                    Hit::WeaponSkillsClose,
                    readiness(summary, row.map(|r| &r.blocker)),
                );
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
                let at = rows.iter().position(|r| r.id == *selected);
                let list = paged_rows(
                    &rows[..rows.len().min(4)],
                    at.filter(|i| *i < 4),
                    |r| BoardRow {
                        hit: Some(Hit::ChoosePartyAbility(r.id)),
                        tint: if r.blocker.is_some() { GREY } else { WHITE },
                        ..BoardRow::text(r.label.clone())
                    },
                    |r| r.details.clone(),
                );
                let row = at.map(|i| &rows[i]);
                let mut commands = Vec::new();
                if let Some(r) = row {
                    commands.push((
                        "Use".into(),
                        Hit::UsePartyAbility(r.id, *member),
                        r.blocker.is_none(),
                    ));
                }
                // The allies to aim at (the chosen one marked).
                for friend in friends.iter().take(6) {
                    let label = if Some(friend.id) == *member {
                        format!("> {}", friend.label)
                    } else {
                        friend.label.clone()
                    };
                    commands.push((
                        label,
                        Hit::PartyAbilityFriend(friend.id),
                        friend.blocker.is_none(),
                    ));
                }
                commands.push((
                    "Adopt rules".into(),
                    Hit::AdoptPartyAbilities,
                    adoption_blocker.is_none(),
                ));
                let (status, notice) = readiness(summary, row.map(|r| &r.blocker));
                let notice = notice.or_else(|| {
                    (member.is_none() && friends.is_empty() && *selected >= 3)
                        .then(|| "Recruit and invite an ally first".into())
                });
                self.list_board(
                    m,
                    screen,
                    "Party Abilities",
                    list,
                    commands,
                    Hit::PartyAbilitiesClose,
                    (status, notice),
                );
            }
            Some(Modal::Skillchains { rows, summary }) => {
                // A discovered chain's summary wrapped under it.
                let wrap = |text: &str| -> Vec<String> {
                    match &self.field_art {
                        Some(art) => art.wrap(text, super::board::row_text_width(art) - 8),
                        None => vec![text.to_string()],
                    }
                };
                let list = rows
                    .iter()
                    .flat_map(|r| {
                        if r.discovered {
                            std::iter::once(BoardRow::text(r.label.clone()))
                                .chain(wrap(&r.summary).into_iter().map(|l| BoardRow {
                                    tint: GREY,
                                    ..BoardRow::text(format!("  {l}"))
                                }))
                                .collect::<Vec<_>>()
                        } else {
                            vec![BoardRow {
                                tint: GREY,
                                ..BoardRow::text("Undiscovered")
                            }]
                        }
                    })
                    .collect();
                self.list_board(
                    m,
                    screen,
                    "Skillchains",
                    (list, None),
                    vec![],
                    Hit::SkillchainsClose,
                    (summary.clone(), None),
                );
            }
            Some(Modal::MaatTrials { rows, summary }) => {
                let list = rows
                    .iter()
                    .take(PAGE)
                    .flat_map(|r| {
                        [
                            BoardRow {
                                value: r.readiness.clone(),
                                tint: if r.ready { GOLD } else { WHITE },
                                ..BoardRow::text(r.label.clone())
                            },
                            BoardRow {
                                tint: GREY,
                                ..BoardRow::text(format!("  {}", r.gate))
                            },
                        ]
                    })
                    .collect();
                self.list_board(
                    m,
                    screen,
                    "Maat Trials",
                    (list, None),
                    vec![],
                    Hit::MaatTrialsClose,
                    (summary.clone(), None),
                );
            }
            _ => {}
        }
    }
}

impl GameHud {
    /// Settings in play on the board: the pages as commands (the current
    /// one marked), the page's rows with their values in the middle (the
    /// hand on the chosen one, the engine's own paging shown by the page
    /// marks), the chosen row's Decrease and Increase as commands, the
    /// row's note and the engine's status on the help line.
    pub(super) fn retail_settings_ready(&self, m: &Model) -> bool {
        matches!(&m.modal, Some(Modal::Settings { .. }))
            && self.field.actions.is_none()
            && self.board_ready()
    }

    pub(super) fn retail_settings(&mut self, m: &Model, screen: (u32, u32)) {
        let Some(Modal::Settings {
            tabs,
            page,
            selected,
            rows,
            more_above,
            more_below,
            note,
            status,
        }) = &m.modal
        else {
            return;
        };
        let list: Vec<BoardRow> = rows
            .iter()
            .map(|r| BoardRow {
                label: r.label.clone(),
                value: r.value.clone(),
                tint: if r.enabled { WHITE } else { GREY },
                hit: r.enabled.then_some(Hit::SettingsRow(r.id)),
            })
            .collect();
        let hand = rows.iter().position(|r| r.id == *selected);
        let mut commands: Vec<(String, Hit, bool)> = tabs
            .iter()
            .enumerate()
            .map(|(i, tab)| {
                let label = if i == usize::from(*page) {
                    format!("> {tab}")
                } else {
                    tab.clone()
                };
                (label, Hit::SettingsTab(i as u8), true)
            })
            .collect();
        if let Some(row) = hand.map(|i| &rows[i]).filter(|r| r.adjustable) {
            commands.push((
                "Decrease".into(),
                Hit::SettingsAdjust(row.id, false),
                row.enabled,
            ));
            commands.push((
                "Increase".into(),
                Hit::SettingsAdjust(row.id, true),
                row.enabled,
            ));
        }
        let title = tabs
            .get(usize::from(*page))
            .map_or("Settings".to_string(), |t| format!("Settings - {t}"));
        self.retail_board(
            screen,
            Board {
                info: vec![(m.name.clone(), WHITE), (m.job.clone(), WHITE)],
                vitals: vitals(m),
                attributes: None,
                title,
                rows: list,
                selected: hand,
                more: (*more_above, *more_below),
                commands,
                close: Hit::SettingsClose,
                status: note.clone(),
                notice: (!status.is_empty()).then(|| status.clone()),
            },
        );
    }
}

impl GameHud {
    /// The inventory (weapons) on the board: the name and job above the
    /// status fields and the owned items in its free rows; the weapons on
    /// the engine's pages of nine (the equipped one marked, the hand on the
    /// chosen one), then the chosen weapon's name and details in the
    /// middle; Equip, Collect, Items, Storage and the page turns on the
    /// right; the engine's status and message on the help line.
    pub(super) fn retail_inventory_ready(&self, m: &Model) -> bool {
        matches!(&m.modal, Some(Modal::Inventory { .. }))
            && self.field.actions.is_none()
            && self.board_ready()
    }

    pub(super) fn retail_inventory(&mut self, m: &Model, screen: (u32, u32)) {
        const WEAPONS: usize = 9;
        let Some(Modal::Inventory {
            storage_available,
            choices,
            selected,
            selected_name,
            status,
            details,
            contents,
            equip_enabled,
            collect_enabled,
            pending,
            pending_details,
        }) = &m.modal
        else {
            return;
        };
        let at = choices.iter().position(|c| c.id == *selected);
        let first = at.map_or(0, |i| i / WEAPONS * WEAPONS);
        let mut rows: Vec<BoardRow> = choices
            .iter()
            .skip(first)
            .take(WEAPONS)
            .map(|c| BoardRow {
                label: c.label.clone(),
                value: if c.equipped {
                    "Equipped".into()
                } else {
                    String::new()
                },
                tint: WHITE,
                hit: Some(Hit::ChooseWeapon(c.id)),
            })
            .collect();
        rows.push(BoardRow::text(""));
        rows.push(BoardRow {
            tint: GOLD,
            ..BoardRow::text(selected_name.clone())
        });
        rows.extend(details.iter().take(3).map(|d| BoardRow {
            tint: GREY,
            ..BoardRow::text(d.clone())
        }));
        let mut info = vec![
            (m.name.clone(), WHITE),
            (m.job.clone(), WHITE),
            (format!("Items {}", contents.len()), GOLD),
        ];
        info.extend(contents.iter().map(|c| (c.clone(), WHITE)));
        let mut commands = vec![
            ("Equip".to_string(), Hit::Equip(*selected), *equip_enabled),
            (
                format!("Collect ({pending})"),
                Hit::Collect,
                *collect_enabled,
            ),
            ("Items".to_string(), Hit::InventoryItems, true),
        ];
        if *storage_available {
            commands.push(("Storage".into(), Hit::InventoryStorage, true));
        }
        if choices.len() > WEAPONS {
            commands.push((
                "Previous".into(),
                Hit::ChooseWeapon(choices[first.saturating_sub(WEAPONS)].id),
                first > 0,
            ));
            commands.push((
                "Next".into(),
                Hit::ChooseWeapon(choices[(first + WEAPONS).min(choices.len() - 1)].id),
                first + WEAPONS < choices.len(),
            ));
        }
        let message = pending_details.clone().or(m.message.clone());
        self.retail_board(
            screen,
            Board {
                info,
                vitals: vitals(m),
                attributes: None,
                title: "Inventory".into(),
                rows,
                selected: at.map(|i| i - first),
                more: (false, false),
                commands,
                close: Hit::InventoryClose,
                status: status.clone(),
                notice: message,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skill_rows_split_the_figures() {
        let r = skill_row("Great Axe 30 / 40");
        assert_eq!(
            (r.label.as_str(), r.value.as_str()),
            ("Great Axe", "30 / 40")
        );
        let r = skill_row("Sword");
        assert_eq!((r.label.as_str(), r.value.as_str()), ("Sword", ""));
        let lines = split_line("ATK 1 | DEF 2 | ACC 3", WHITE);
        assert_eq!(lines[0].0, "ATK 1  DEF 2");
        assert_eq!(lines[1].0, "ACC 3");
    }
}

#[cfg(test)]
mod rank_tests {
    use super::*;

    #[test]
    fn the_rank_bar_takes_its_own_lines() {
        let line = "ATK 1 | DEF 2 | ACC 3 | EVA 4 | Rank 2 | Rank points | [###-------] 1200/4000";
        let (combat, rank) = split_rank(line);
        assert_eq!(combat, "ATK 1 | DEF 2 | ACC 3 | EVA 4");
        assert_eq!(
            rank.as_deref(),
            Some("Rank 2  Rank points  [###-------] 1200/4000")
        );
        let board: Vec<String> = split_line(line, GOLD).into_iter().map(|l| l.0).collect();
        assert_eq!(
            board[2..],
            ["Rank 2  Rank points", "[###-------] 1200/4000"]
        );
        assert_eq!(split_rank("ATK 1"), ("ATK 1", None));
    }
}
