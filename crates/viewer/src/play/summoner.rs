//! Summoner controls show the same earned sources, MP and clocks as the host.
use super::*;
use world_core::{
    artifact_chains::Piece,
    summoner::{Ability, Summon},
    summoner_gear as gear,
    summoner_pacts::{self as pacts, Effect, Group},
    summoner_rewards::Merit,
};
pub(super) fn menu_command(id: u16) -> Option<Command> {
    // Transient UI namespace1000..1199 stays disjoint from legacy DRK scroll600..610.
    if let Some(s) = Summon::ALL.into_iter().find(|s| 1000 + *s as u16 == id) {
        return Some(Command::SummonAvatar(s));
    }
    if let Some(a) = Ability::ALL.into_iter().find(|a| 1019 + *a as u16 == id) {
        return Some(Command::UseSummonerAbility(a));
    }
    if let Some((_, p)) = pacts::Id::ALL
        .into_iter()
        .enumerate()
        .find(|(i, _)| 1030 + *i as u16 == id)
    {
        return Some(Command::UseBloodPact(p));
    }
    if let Some(m) = Merit::EVERY.into_iter().find(|m| 1109 + *m as u16 == id) {
        return Some(Command::SpendSummonerMerit(m));
    }
    if id == 1121 {
        return Some(Command::RespecSummonerMerits);
    }
    if let Some(row) = gear::ACQUISITIONS
        .iter()
        .find(|r| 1122 + r.summon as u16 == id)
    {
        return Some(Command::AcquireSummon(row.summon));
    }
    if let Some((_, s)) = gear::supplies()
        .iter()
        .enumerate()
        .find(|(i, _)| 1142 + *i as u16 == id)
    {
        return Some(Command::BuySpiritPact(s.item));
    }
    if let Some((_, s)) = gear::supplies()
        .iter()
        .enumerate()
        .find(|(i, _)| 1150 + *i as u16 == id)
    {
        return Some(Command::LearnSpiritPact(s.item));
    }
    if let Some(p) = Piece::EVERY.into_iter().find(|p| 1159 + *p as u16 == id) {
        return Some(Command::ClaimSummonerArtifact(p));
    }
    (id == 1166).then_some(Command::LearnSummonerQuestedStaff)
}
fn place(area: u16) -> &'static str {
    match area {
        230 => "Southern San d'Oria",
        101 => "East Ronfaure",
        111 => "Beaucedine Glacier",
        112 => "Xarcabard",
        118 => "Buburimu Peninsula",
        120 => "Sauromugue Champaign",
        126 => "Qufim Island",
        143 => "Palborough Mines",
        145 => "Giddeus",
        150 => "Monastic Cavern",
        151 => "Castle Oztroja",
        162 => "Castle Zvahl Keep",
        166 => "Ranguemont Pass",
        195 => "The Eldieme Necropolis",
        _ => "the marked source area",
    }
}
fn merit_label(m: Merit) -> &'static str {
    match m {
        Merit::PhysicalAccuracy => "Pet physical acc.",
        Merit::PhysicalAttack => "Pet physical atk.",
        Merit::MagicAccuracy => "Pet magic acc.",
        Merit::MagicAttack => "Pet magic atk.",
        Merit::CastTime => "Summoning cast",
        _ => m.label(),
    }
}
fn own_ward_detail(field: world_core::summoner_wards::Field, preferred: Option<Effect>) -> String {
    let effects = [
        (Effect::Stoneskin, "Stoneskin"),
        (Effect::Blink, "Blink"),
        (Effect::PerfectDefense, "Perfect Defense"),
        (Effect::Haste, "Haste"),
        (Effect::Phalanx, "Phalanx"),
        (Effect::Defense, "Defense"),
        (Effect::Attack, "Attack"),
        (Effect::AccuracyEvasion, "Accuracy/Evasion"),
        (Effect::MagicStats, "Magic"),
        (Effect::IceSpikes, "Ice Spikes"),
        (Effect::ShockSpikes, "Shock Spikes"),
        (Effect::Enthunder, "Enthunder"),
    ];
    let active = effects
        .into_iter()
        .filter(|(effect, _)| field.effect(0, *effect).remaining > 0)
        .collect::<Vec<_>>();
    let selected = active
        .iter()
        .copied()
        .find(|(effect, _)| Some(*effect) == preferred)
        .or_else(|| active.first().copied());
    let Some((effect, name)) = selected else {
        return "Own Ward: none".into();
    };
    let b = field.effect(0, effect);
    let power = if matches!(effect, Effect::Stoneskin | Effect::Blink) {
        format!("{}/{}", b.pool, b.power)
    } else {
        format!("+{}", b.power)
    };
    format!(
        "Own {name}: {power} | {}s{}",
        b.remaining.div_ceil(60),
        if active.len() > 1 {
            format!(" | {} Wards", active.len())
        } else {
            String::new()
        }
    )
}
impl PlayState {
    pub(super) fn summoner_rows_available(&self) -> bool {
        self.career.main() == Some(world_core::jobs::Job::Summoner)
            || self.career.support().selected() == Some(world_core::jobs::Job::Summoner)
    }
    pub(super) fn summoner_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.summoner_rows_available() {
            return Vec::new();
        }
        let online = |reason: Option<&'static str>| {
            if self.online() {
                reason.map(str::to_owned)
            } else {
                Some("Connection unavailable".into())
            }
        };
        let pet = self.pets.player();
        let bound = pet
            .profile()
            .ok()
            .and_then(|p| Summon::from_profile(p.reference.id));
        let status = if let Some(s) = bound.filter(|_| pet.alive()) {
            format!(
                "{} HP {}/{} | TP {} | Upkeep {} MP / 3s",
                s.label(),
                pet.hp(),
                pet.caps().hp,
                pet.tp(),
                self.summoner.perpetuation_cost(self.career, pet)
            )
        } else {
            "No living avatar or spirit".into()
        };
        let own_ward = own_ward_detail(self.summoner_wards, None);
        let favor = if let Some(s) = bound.filter(|s| self.summoner_favor_bonus(0, *s) > 0) {
            let label = match s.favor() {
                Some(world_core::summoner::Favor::Regeneration) => "Regen",
                Some(world_core::summoner::Favor::Refresh) => "Refresh",
                Some(world_core::summoner::Favor::DoubleAttack) => "Double Attack",
                Some(world_core::summoner::Favor::MagicAttack) => "Magic Attack",
                Some(world_core::summoner::Favor::Evasion) => "Evasion",
                Some(world_core::summoner::Favor::Defense) => "Defense",
                Some(world_core::summoner::Favor::Critical) => "Critical",
                Some(world_core::summoner::Favor::MagicAccuracy) => "Magic Accuracy",
                Some(world_core::summoner::Favor::MagicEvasion) => "Magic Evasion",
                None => "Inactive",
            };
            format!(
                "Favor {label}: +{} | {}s",
                self.summoner_favor_bonus(0, s),
                self.summoner.favor_remaining().div_ceil(60)
            )
        } else {
            format!(
                "Favor: no own bonus | {}s",
                self.summoner.favor_remaining().div_ceil(60)
            )
        };
        let mut rows: Vec<_> = Summon::ALL
            .into_iter()
            .map(|s| ui::game::AbilityChoice {
                id: 1000 + s as u16,
                label: format!("Summon {}", s.label()),
                blocker: online(self.summoner_summon_blocker(s)),
                cancel_blocker: Some("No active effect".into()),
                details: vec![
                    format!(
                        "{} | Level {} | {}",
                        s.label(),
                        s.level(),
                        if self.summoner_rewards.learned(s) {
                            "Learned"
                        } else {
                            "Not learned"
                        }
                    ),
                    if s.terminal() {
                        "Astral Flow required; spend all current master MP for one terminal pact"
                            .into()
                    } else {
                        format!(
                            "Master MP {} | Cost {} | Cast {}s",
                            self.magic.mana,
                            s.mp(),
                            u32::from(s.casting_ticks(self.summoner_rewards.merits())).div_ceil(60)
                        )
                    },
                    format!(
                        "Ready in {}s | Summoning skill {}",
                        self.effective_master_recast(
                            world_core::bard_tempo::Channel::Summon(s),
                            self.summoner.summon_recast(s),
                        )
                        .div_ceil(60),
                        self.summoner.summoning_skill()
                    ),
                    status.clone(),
                    own_ward.clone(),
                    favor.clone(),
                ],
            })
            .collect();
        rows.extend(Ability::ALL.into_iter().map(|a| ui::game::AbilityChoice {
            id: 1019 + a as u16,
            label: a.label().into(),
            blocker: online(self.summoner_ability_blocker(a)),
            cancel_blocker: Some("Use Release to dismiss your pet".into()),
            details: vec![
                    format!(
                        "Level {} | Ready in {}s",
                        a.level(),
                        self.summoner.recast(a).div_ceil(60)
                    ),
                    match a {
                        Ability::AstralFlow => {
                            "Three minutes of Astral pacts; shares the two-hour recast"
                        }
                        Ability::Release => {
                            "Release your avatar or spirit; paid MP and clocks remain spent"
                        }
                        Ability::Assault => {
                            "Order your avatar or spirit to attack the selected enemy"
                        }
                        Ability::Retreat => "Order your avatar or spirit to follow you",
                        Ability::ElementalSiphon => {
                            "Restore actual master MP from your living elemental spirit"
                        }
                        Ability::AvatarsFavor => {
                            "Sustain your avatar's growing party aura; reduces pact power"
                        }
                    }
                    .into(),
                    format!(
                        "Astral Flow {}s | Favor {}s",
                        self.summoner.astral_remaining().div_ceil(60),
                        self.summoner.favor_remaining().div_ceil(60)
                    ),
                    status.clone(),
                    own_ward.clone(),
                    favor.clone(),
                ],
        }));
        if let Some(s) = bound {
            rows.extend(
                pacts::Id::ALL
                    .into_iter()
                    .enumerate()
                    .filter(|(_, id)| id.definition().summon == s)
                    .map(|(i, id)| {
                        let d = id.definition();
                        ui::game::AbilityChoice {
                            id: 1030 + i as u16,
                            label: d.label.into(),
                            blocker: online(self.summoner_pact_blocker(id)),
                            cancel_blocker: Some("Paid pact MP and timer remain spent".into()),
                            details: vec![
                                format!(
                                    "{} | {} | Level {}",
                                    s.label(),
                                    if d.group == Group::Rage {
                                        "Rage"
                                    } else {
                                        "Ward"
                                    },
                                    d.level
                                ),
                                format!(
                                    "Master MP {} | Cost {} | {}",
                                    self.magic.mana,
                                    if d.flow { self.magic.mana } else { d.mp },
                                    if d.area {
                                        "Nearby party or enemy area"
                                    } else {
                                        "Captured target"
                                    }
                                ),
                                format!(
                                    "Ready in {}s",
                                    if d.group == Group::Rage {
                                        self.summoner.rage_recast()
                                    } else {
                                        self.summoner.ward_recast()
                                    }
                                    .div_ceil(60)
                                ),
                                if d.merit {
                                    "Earn this avatar's Group2 pact rank first".into()
                                } else if d.flow {
                                    "Astral Flow and actual MP required".into()
                                } else {
                                    status.clone()
                                },
                                own_ward_detail(self.summoner_wards, Some(d.effect)),
                                favor.clone(),
                            ],
                        }
                    }),
            );
        }
        if self.career.main() == Some(world_core::jobs::Job::Summoner) {
            rows.extend(Merit::EVERY.into_iter().map(|m| ui::game::AbilityChoice {
                id: 1109 + m as u16,
                label: format!("{} {}/5", merit_label(m), self.summoner_rewards.rank(m)),
                blocker: online(self.summoner_merit_blocker(m)),
                cancel_blocker: Some("No active effect".into()),
                details: vec![
                    m.label().into(),
                    format!(
                        "Main75 | Group{} {}/10 | Unspent {}",
                        m.group(),
                        self.summoner_rewards.spent_group(m.group()),
                        self.merits.points()
                    ),
                    "Spend one earned merit point at the home job station".into(),
                ],
            }));
            if self.summoner_rewards.spent() > 0 {
                rows.push(ui::game::AbilityChoice{id:1121,label:"Respec Summoner merits".into(),blocker:online(self.summoner_merit_respec_blocker()),cancel_blocker:Some("No active effect".into()),details:vec!["Refund actual spent merit points; keep learned summons, artifacts and recasts".into()]});
            }
            rows.extend(gear::ACQUISITIONS.iter().map(|r|ui::game::AbilityChoice{id:1122+r.summon as u16,label:format!("Earn {}",r.summon.label()),blocker:online(self.summoner_acquisition_blocker(r.summon)),cancel_blocker:Some("No active effect".into()),details:vec![format!("Main SMN{} | {} gil",r.level,r.price),format!("{} | {}",place(r.area),r.label),if r.ruby{"Bring Carbuncle's Ruby from the authored Blade Bat route in Ranguemont Pass".into()}else{"Win this source's actual encounter, then claim the pact here".into()},"One earned unlock; source routes and fees are authored".into()]}));
            for (i, s) in gear::supplies().iter().enumerate() {
                let spirit = Summon::decode(i as u8).expect("eight spirit sources");
                rows.push(ui::game::AbilityChoice {
                    id: 1142 + i as u16,
                    label: format!("Buy {} pact", spirit.label()),
                    blocker: online(self.summoner_supply_blocker(s.item)),
                    cancel_blocker: Some("No active effect".into()),
                    details: vec![
                        format!(
                            "Valeriano | {} gil | Owned {}",
                            s.price,
                            self.inventory.count(s.item)
                        ),
                        "Single-use native pact; consume it to learn its spirit summon".into(),
                    ],
                });
                rows.push(ui::game::AbilityChoice {
                    id: 1150 + i as u16,
                    label: format!("Learn {}", spirit.label()),
                    blocker: online(self.summoner_contract_blocker(s.item)),
                    cancel_blocker: Some("No active effect".into()),
                    details: vec![
                        s.item.label().into(),
                        "Consumes the actual pact from your bag; learned summons remain available"
                            .into(),
                    ],
                });
            }
            rows.extend(gear::tables().iter().map(|s| ui::game::AbilityChoice {
                id: 1159 + s.piece as u16,
                label: format!("Earn {}", s.item.label()),
                blocker: online(self.summoner_artifact_blocker(s.piece)),
                cancel_blocker: Some("No active effect".into()),
                details: vec![
                    s.item.label().into(),
                    format!("Main SMN{} | {}", s.level, place(s.area)),
                    format!(
                        "{} | {}",
                        s.source,
                        if s.key.is_some() {
                            "Bring the matching chest key"
                        } else if s.route == world_core::artifact_chains::Route::Encounter {
                            "Win the actual encounter"
                        } else {
                            "Speak with this quest source"
                        }
                    ),
                    "Earned once; plain stats, no hidden retail bonuses".into(),
                ],
            }));
            rows.push(ui::game::AbilityChoice {
                id: 1166,
                label: "Study quested Staff".into(),
                blocker: online(self.summoner_quested_staff_blocker()),
                cancel_blocker: Some("No active effect".into()),
                details: vec![
                    "Main SMN75 | Staff230 | 12000 gil".into(),
                    "Earn the shared quested Staff skill at the home job station".into(),
                ],
            });
        }
        rows
    }
    pub(super) fn summoner_artifact_line(&self) -> Option<String> {
        (self.career.main() == Some(world_core::jobs::Job::Summoner)).then(|| {
            gear::next(self.summoner_rewards).map_or_else(
                || "Evoker artifacts complete".into(),
                |s| format!("Next: {} at {}", s.item.label(), place(s.area)),
            )
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn summoner_native_menu_intents_are_unique_typed_and_never_contain_payment_payloads() {
        let mut ids = std::collections::BTreeSet::new();
        for s in Summon::ALL {
            let id = 1000 + s as u16;
            assert!(ids.insert(id));
            assert_eq!(menu_command(id), Some(Command::SummonAvatar(s)));
        }
        for a in Ability::ALL {
            let id = 1019 + a as u16;
            assert!(ids.insert(id));
            assert_eq!(menu_command(id), Some(Command::UseSummonerAbility(a)));
        }
        for (i, p) in pacts::Id::ALL.into_iter().enumerate() {
            let id = 1030 + i as u16;
            assert!(ids.insert(id));
            assert_eq!(menu_command(id), Some(Command::UseBloodPact(p)));
        }
        for m in Merit::EVERY {
            let id = 1109 + m as u16;
            assert!(ids.insert(id));
            assert_eq!(menu_command(id), Some(Command::SpendSummonerMerit(m)));
        }
        for r in gear::ACQUISITIONS {
            let id = 1122 + r.summon as u16;
            assert!(ids.insert(id));
            assert_eq!(menu_command(id), Some(Command::AcquireSummon(r.summon)));
        }
        for (i, s) in gear::supplies().iter().enumerate() {
            assert!(ids.insert(1142 + i as u16));
            assert!(ids.insert(1150 + i as u16));
            assert_eq!(
                menu_command(1142 + i as u16),
                Some(Command::BuySpiritPact(s.item))
            );
            assert_eq!(
                menu_command(1150 + i as u16),
                Some(Command::LearnSpiritPact(s.item))
            );
        }
        for p in Piece::EVERY {
            assert!(ids.insert(1159 + p as u16));
            assert_eq!(
                menu_command(1159 + p as u16),
                Some(Command::ClaimSummonerArtifact(p))
            );
        }
        assert_eq!(menu_command(1121), Some(Command::RespecSummonerMerits));
        assert_eq!(menu_command(1166), Some(Command::LearnSummonerQuestedStaff));
        for id in 0..1000 {
            assert_eq!(menu_command(id), None, "intercepted existing UI{id}");
        }
        for bad in [999, 1019, 1026, 1109, 1122, 1129, 1141, 1158, 1167, 1269] {
            assert_eq!(menu_command(bad), None, "accepted {bad}");
        }
    }
    #[test]
    fn summoner_ward_details_use_actual_own_remaining_and_consumed_pools() {
        let mut f = world_core::summoner_wards::Field::default();
        assert_eq!(own_ward_detail(f, None), "Own Ward: none");
        assert!(f.apply(1, Effect::Stoneskin, 300, 1200));
        assert_eq!(own_ward_detail(f, None), "Own Ward: none");
        assert!(f.apply(0, Effect::Stoneskin, 300, 1200));
        assert_eq!(f.absorb(0, 37), 0);
        assert_eq!(
            own_ward_detail(f, Some(Effect::Stoneskin)),
            "Own Stoneskin: 263/300 | 20s"
        );
        let restored = world_core::summoner_wards::Field::decode(&f.encode()).unwrap();
        assert_eq!(own_ward_detail(restored, None), own_ward_detail(f, None));
    }
}
