//! Ordinary controls for the admitted Ninja, Blue Mage, Corsair, Dancer and
//! Scholar runtimes. UI IDs are transient, disjoint from stored/native IDs.
//! Each row projects the same read-only gate the authority uses before payment.
use super::*;
use ui::game::AbilityChoice;
use world_core::{artifact_chains::Piece, jobs::Job};

#[derive(Clone, Debug)]
struct Row {
    id: u16,
    label: String,
    command: Command,
    details: Vec<String>,
}
fn words(value: &str) -> String {
    let chars: Vec<_> = value.chars().collect();
    let mut out = String::new();
    for (i, c) in chars.iter().copied().enumerate() {
        if i > 0
            && c.is_ascii_uppercase()
            && (chars[i - 1].is_ascii_lowercase()
                || chars.get(i + 1).is_some_and(|n| n.is_ascii_lowercase())
                    && chars[i - 1].is_ascii_uppercase())
        {
            out.push(' ');
        }
        out.push(c);
    }
    out
}
/// Whether the support job has this row too: not the SP abilities, the merits
/// and the artifacts.
fn support_row(command: Command) -> bool {
    !matches!(
        command,
        Command::UseMijinGakure
            | Command::UseNinjaStance(_)
            | Command::UseBlueAbility(world_core::blue_set::Ability::AzureLore)
            | Command::WildCard
            | Command::UseTrance
            | Command::UseTabulaRasa
            | Command::CastEmbrava
            | Command::SpendNinjaMerit(_)
            | Command::RespecNinjaMerits
            | Command::ClaimNinjaArtifact(_)
            | Command::SpendBlueMerit(_)
            | Command::RespecBlueMerits
            | Command::ClaimBlueArtifact(_)
            | Command::SpendCorsairMerit(_)
            | Command::RespecCorsairMerits
            | Command::ClaimCorsairArtifact(_)
            | Command::SpendDancerMerit(_)
            | Command::RespecDancerMerits
            | Command::ClaimDancerArtifact(_)
            | Command::SpendScholarMerit(_)
            | Command::RespecScholarMerits
            | Command::ClaimScholarArtifact(_)
    )
}
fn catalogue(job: Job) -> Vec<Row> {
    use world_core::{blue_set as b, corsair_rolls as c, dancer as d, scholar as s};
    let mut rows = Vec::new();
    let mut add = |id, label: String, command, detail: String| {
        rows.push(Row {
            id,
            label,
            command,
            details: vec![detail],
        })
    };
    match job {
        Job::Ninja => {
            for (i, row) in world_core::ninja_catalog::NINJUTSU.iter().enumerate() {
                add(
                    3000 + i as u16,
                    row.name.into(),
                    Command::CastNinjutsu(row.native),
                    format!(
                        "NIN {} | Tool: {} | paid at cast start",
                        row.level,
                        row.family.tool_item().label()
                    ),
                );
                if world_core::ninja_catalog::scroll_item(row).is_some() {
                    add(
                        3100 + i as u16,
                        format!("Learn {}", row.name),
                        Command::LearnNinjutsu(row.native),
                        format!("NIN {} | consumes its carried scroll", row.level),
                    );
                }
            }
            for (i, item) in world_core::ninja_supply::stock().into_iter().enumerate() {
                let offer = world_core::ninja_supply::offer(item).expect("enumerated Ninja stock");
                add(
                    3200 + i as u16,
                    format!("Buy {}", item.label()),
                    Command::BuyNinjaItem(item),
                    format!("{} gil for {} | Valeriano", offer.price, offer.count),
                );
            }
            add(
                3300,
                "Yonin".into(),
                Command::UseNinjaStance(world_core::ninja_runtime::Stance::Yonin),
                "NIN 40 | stance | shared stance recast".into(),
            );
            add(
                3301,
                "Innin".into(),
                Command::UseNinjaStance(world_core::ninja_runtime::Stance::Innin),
                "NIN 40 | stance | shared stance recast".into(),
            );
            add(
                3302,
                "Mijin Gakure".into(),
                Command::UseMijinGakure,
                "Engaged target in 20m | spends shared special | caster is knocked out".into(),
            );
            for (i, m) in world_core::ninja_merits::Merit::ALL.into_iter().enumerate() {
                add(
                    3310 + i as u16,
                    format!("Merit: {}", m.label()),
                    Command::SpendNinjaMerit(m),
                    "NIN 75 | spends one earned merit point".into(),
                );
            }
            add(
                3319,
                "Respec Ninja merits".into(),
                Command::RespecNinjaMerits,
                "Refund earned ranks to the shared merit pool".into(),
            );
            for (i, piece) in Piece::EVERY.into_iter().enumerate() {
                add(
                    3320 + i as u16,
                    format!("Claim Ninja {piece:?}"),
                    Command::ClaimNinjaArtifact(piece),
                    "Complete this artifact's requirements first".into(),
                );
            }
        }
        Job::BlueMage => {
            for (i, row) in world_core::blue_catalog::BLUE_MAGIC.iter().enumerate() {
                add(
                    4000 + i as u16,
                    row.name.into(),
                    Command::CastBlueMagic(row.native),
                    format!(
                        "BLU {} | {} MP | {} set points | cast {}s",
                        row.level,
                        row.mp,
                        row.points,
                        f32::from(row.casting_quarters) / 4.
                    ),
                );
                add(
                    4200 + i as u16,
                    format!("Set {}", row.name),
                    Command::SetBlueSpell(row.native),
                    format!(
                        "BLU {} | learn from defeats | {} set points",
                        row.level, row.points
                    ),
                );
                add(
                    4400 + i as u16,
                    format!("Unset {}", row.name),
                    Command::UnsetBlueSpell(row.native),
                    "Out of an active encounter | retained learned spell".into(),
                );
            }
            for (i, a) in [
                b::Ability::ChainAffinity,
                b::Ability::BurstAffinity,
                b::Ability::AzureLore,
            ]
            .into_iter()
            .enumerate()
            {
                let label = ["Chain Affinity", "Burst Affinity", "Azure Lore"][i];
                add(
                    4600 + i as u16,
                    label.into(),
                    Command::UseBlueAbility(a),
                    format!("BLU {} | job ability", a.level()),
                );
            }
            for (i, m) in b::Merit::ALL.into_iter().enumerate() {
                add(
                    4610 + i as u16,
                    format!("Merit: {}", words(&format!("{m:?}"))),
                    Command::SpendBlueMerit(m),
                    "BLU 75 | spends one earned merit point".into(),
                );
            }
            add(
                4619,
                "Respec Blue Mage merits".into(),
                Command::RespecBlueMerits,
                "Refund ranks; excess set spells are removed from the end".into(),
            );
            for (i, piece) in Piece::EVERY.into_iter().enumerate() {
                add(
                    4620 + i as u16,
                    format!("Claim Blue Mage {piece:?}"),
                    Command::ClaimBlueArtifact(piece),
                    "Complete this artifact's requirements first".into(),
                );
            }
        }
        Job::Corsair => {
            // re788: listed in level order; the id keeps the saved index.
            for i in c::by_level() {
                let row = &c::ROLLS[i];
                add(
                    c_roll_menu(i),
                    row.name.into(),
                    Command::PhantomRoll(i as u8),
                    format!(
                        "COR {} | Lucky {} | Unlucky {} | one active roll",
                        row.level, row.lucky, row.unlucky
                    ),
                );
            }
            for (i, (card, _)) in world_core::corsair_cards::CARDS.into_iter().enumerate() {
                add(
                    5020 + i as u16,
                    format!("Quick Draw: {}", card.label()),
                    Command::QuickDraw(i as u8),
                    "COR 40 | engaged target within 20m | consumes one matching card".into(),
                );
                add(
                    5040 + i as u16,
                    format!("Buy {}", card.label()),
                    Command::BuyCorsairCard(card),
                    format!(
                        "{} gil for {} | Valeriano",
                        world_core::corsair_cards::CARD_SET_PRICE,
                        world_core::corsair_cards::CARD_SET
                    ),
                );
            }
            for (i, (label, command)) in [
                ("Double-Up", Command::DoubleUp),
                ("Random Deal", Command::RandomDeal),
                ("Snake Eye", Command::SnakeEye),
                ("Fold", Command::Fold),
                ("Wild Card", Command::WildCard),
            ]
            .into_iter()
            .enumerate()
            {
                add(
                    5030 + i as u16,
                    label.into(),
                    command,
                    "Uses the saved Corsair roll state and recasts".into(),
                );
            }
            for (i, m) in c::Merit::ALL.into_iter().enumerate() {
                add(
                    5050 + i as u16,
                    format!("Merit: {}", words(&format!("{m:?}"))),
                    Command::SpendCorsairMerit(m),
                    "COR 75 | spends one earned merit point".into(),
                );
            }
            add(
                5059,
                "Respec Corsair merits".into(),
                Command::RespecCorsairMerits,
                "End the active roll before refunding ranks".into(),
            );
            for (i, piece) in Piece::EVERY.into_iter().enumerate() {
                add(
                    5060 + i as u16,
                    format!("Claim Corsair {piece:?}"),
                    Command::ClaimCorsairArtifact(piece),
                    "Complete this artifact's requirements first".into(),
                );
            }
        }
        Job::Dancer => {
            for (i, w) in d::Waltz::ALL.into_iter().enumerate() {
                add(
                    6000 + i as u16,
                    w.label().into(),
                    Command::UseWaltz(w),
                    format!(
                        "DNC {} | {} TP before Trance | self heal {}",
                        w.level(),
                        w.tp(),
                        w.potency()
                    ),
                );
            }
            for (i, a) in d::Samba::ALL.into_iter().enumerate() {
                add(
                    6010 + i as u16,
                    a.label().into(),
                    Command::UseSamba(a),
                    if a.aspir_percent() > 0 {
                        format!("DNC {} | {} TP | landed hits return MP", a.level(), a.tp())
                    } else {
                        format!("DNC {} | {} TP | Drain Samba", a.level(), a.tp())
                    },
                );
            }
            for (i, a) in d::Step::ALL.into_iter().enumerate() {
                add(
                    6020 + i as u16,
                    words(&format!("{a:?}")),
                    Command::UseStep(a),
                    format!(
                        "DNC {} | engaged target within 6m | {} TP before Trance",
                        a.level(),
                        d::STEP_TP
                    ),
                );
            }
            for (i, a) in d::Flourish::ALL.into_iter().enumerate() {
                add(
                    6030 + i as u16,
                    words(&format!("{a:?}")),
                    Command::UseFlourish(a),
                    if a.moves() > 1 {
                        format!(
                            "DNC {} | engaged target within 6m | {} Finishing Moves | readies a skillchain",
                            a.level(),
                            a.moves()
                        )
                    } else {
                        format!(
                            "DNC {} | engaged target within 6m | one Finishing Move",
                            a.level()
                        )
                    },
                );
            }
            add(
                6040,
                "Trance".into(),
                Command::UseTrance,
                "Shared one-hour special | Waltz and Step TP cost waived".into(),
            );
            add(
                6041,
                "Chocobo Jig".into(),
                Command::UseChocoboJig,
                format!("DNC {} | movement-speed effect", d::JIG_LEVEL),
            );
            for (i, m) in d::Merit::ALL.into_iter().enumerate() {
                add(
                    6050 + i as u16,
                    format!("Merit: {}", words(&format!("{m:?}"))),
                    Command::SpendDancerMerit(m),
                    "DNC 75 | spends one earned merit point".into(),
                );
            }
            add(
                6059,
                "Respec Dancer merits".into(),
                Command::RespecDancerMerits,
                "End the active Samba before refunding ranks".into(),
            );
            for (i, piece) in Piece::EVERY.into_iter().enumerate() {
                add(
                    6060 + i as u16,
                    format!("Claim Dancer {piece:?}"),
                    Command::ClaimDancerArtifact(piece),
                    "Complete this artifact's requirements first".into(),
                );
            }
        }
        Job::Scholar => {
            for (i, (label, a)) in [("Light Arts", s::Arts::Light), ("Dark Arts", s::Arts::Dark)]
                .into_iter()
                .enumerate()
            {
                add(
                    7000 + i as u16,
                    label.into(),
                    Command::UseArts(a),
                    "SCH 10 | school-dependent MP cost | shared Arts recast".into(),
                );
            }
            for (i, a) in s::Stratagem::ALL.into_iter().enumerate() {
                add(
                    7010 + i as u16,
                    a.label().into(),
                    Command::UseStratagem(a),
                    match a {
                        s::Stratagem::Rapture => {
                            "SCH 55 | Light Arts | next white healing spell x1.5 | one charge"
                                .into()
                        }
                        s::Stratagem::Ebullience => {
                            "SCH 55 | Dark Arts | next black damage spell x1.2 | one charge".into()
                        }
                        _ => "Requires matching Arts and one Stratagem charge".into(),
                    },
                );
            }
            for (i, a) in s::Ability::ALL.into_iter().enumerate() {
                add(
                    7032 + i as u16,
                    a.label().into(),
                    Command::UseScholarAbility(a),
                    format!(
                        "SCH {} | the engaged target's Helix: double damage, half its time | 3 min recast",
                        a.level()
                    ),
                );
            }
            for (i, (_, level, _)) in s::HELIX.into_iter().enumerate() {
                add(
                    helix_menu_id(i),
                    s::helix_name(i).into(),
                    Command::CastHelix(i as u8),
                    format!("SCH {level} | engaged target | MP paid on cast start"),
                );
            }
            add(
                7030,
                "Tabula Rasa".into(),
                Command::UseTabulaRasa,
                "Shared one-hour special | opens the Tabula Rasa window".into(),
            );
            add(
                7031,
                "Embrava".into(),
                Command::CastEmbrava,
                "Under Tabula Rasa | self Regen, Refresh and Haste | 50 MP".into(),
            );
            for (i, m) in s::Merit::ALL.into_iter().enumerate() {
                add(
                    7050 + i as u16,
                    format!("Merit: {}", words(&format!("{m:?}"))),
                    Command::SpendScholarMerit(m),
                    "SCH 75 | spends one earned merit point".into(),
                );
            }
            add(
                7059,
                "Respec Scholar merits".into(),
                Command::RespecScholarMerits,
                "Refund ranks to the shared merit pool".into(),
            );
            for (i, piece) in Piece::EVERY.into_iter().enumerate() {
                add(
                    7060 + i as u16,
                    format!("Claim Scholar {piece:?}"),
                    Command::ClaimScholarArtifact(piece),
                    "Complete this artifact's requirements first".into(),
                );
            }
        }
        Job::Geomancer | Job::RuneFencer => expansion_rows(job, &mut add),
        _ => {}
    }
    rows
}
/// The abilities of `job` in `world_core::job_kit`, menu ids 9300 + the
/// ability's code.
fn kit_rows(job: Job) -> Vec<Row> {
    use world_core::job_kit::Ability;
    Ability::of(job)
        .into_iter()
        .map(|a| {
            let d = a.definition();
            let mut line = format!("{} {} | recast {}s", job.label(), d.level, d.recast);
            if d.tp > 0 {
                line += &format!(" | {} TP", d.tp);
            }
            if a.moves() > 0 {
                line += " | uses Finishing Moves";
            }
            if let Some((_, seconds)) = a.effect() {
                line += &format!(" | lasts {seconds}s");
            }
            if d.merit.is_some() {
                line += " | learned by a merit";
            }
            Row {
                id: 9300 + u16::from(a.code()),
                label: d.label.into(),
                command: Command::JobKit(a),
                details: vec![line],
            }
        })
        .collect()
}
/// The level 76-99 abilities of `job` (`world_core::post75_abilities`), menu
/// ids 9200 + the ability's record slot (9200-9231).
fn post75_rows(job: Job) -> Vec<Row> {
    world_core::post75_abilities::Ability::of(job)
        .map(|a| {
            let d = a.definition();
            Row {
                id: post75_menu_id(a),
                label: d.label.into(),
                command: Command::Post75Ability(a),
                details: vec![
                    format!(
                        "{} {} | recast {}s{}",
                        job.label(),
                        d.level,
                        d.recast,
                        if d.duration > 0 {
                            format!(" | lasts {}s", d.duration)
                        } else {
                            String::new()
                        }
                    ),
                    a.effect_text().into(),
                ],
            }
        })
        .collect()
}
fn post75_menu_id(a: world_core::post75_abilities::Ability) -> u16 {
    9200 + a.slot() as u16
}
/// re796: the Geomancer's Geomancy spells (9000 + table index) and
/// abilities, and the Rune Fencer's Foil (9100), runes (9110 + rune) and
/// abilities (9120 + ability).
fn expansion_rows(job: Job, add: &mut impl FnMut(u16, String, Command, String)) {
    use world_core::expansion_runtime::{Intent, ROWS};
    if job == Job::Geomancer {
        for (i, s) in world_core::geomancy::spells().iter().enumerate() {
            add(
                9000 + i as u16,
                s.name.into(),
                Command::ExpansionJob(Intent::Cast(i as u8)),
                format!(
                    "GEO {} | {} MP | {} | {}",
                    s.level,
                    s.mp,
                    match s.kind {
                        world_core::geomancy::Kind::Indi => "aura on you, 180s",
                        world_core::geomancy::Kind::Geo => "places a luopan",
                    },
                    if s.effect.hostile() {
                        "enemies"
                    } else {
                        "allies"
                    }
                ),
            );
        }
    } else {
        add(
            9100,
            "Foil".into(),
            Command::ExpansionJob(Intent::Foil),
            format!(
                "RUN {} | {} MP | TP moves may miss you, 30s",
                world_core::rune_fencer::FOIL_LEVEL,
                world_core::rune_fencer::FOIL_MP
            ),
        );
        for r in world_core::rune_fencer::Rune::ALL {
            add(
                9110 + r as u16,
                r.label().into(),
                Command::ExpansionJob(Intent::Rune(r)),
                format!("RUN 5 | resists {} | 300s | 5s recast", r.resists().label()),
            );
        }
    }
    for r in ROWS.iter().filter(|r| r.job == job) {
        add(
            9120 + r.ability as u16,
            r.name.into(),
            Command::ExpansionJob(Intent::Ability(r.ability)),
            format!(
                "{} {} | recast {}s",
                if r.job == Job::Geomancer {
                    "GEO"
                } else {
                    "RUN"
                },
                r.level,
                r.recast
            ),
        );
    }
}
pub(super) fn menu_command(id: u16) -> Option<Command> {
    use world_core::{blue_set as b, corsair_rolls as c, dancer as d, scholar as s};
    Some(match id {
        8000 => Command::UsePartyAbility {
            ability: world_core::party_abilities::Ability::Provoke,
            member: None,
        },
        3000..=3032 => Command::CastNinjutsu(
            world_core::ninja_catalog::NINJUTSU
                .get((id - 3000) as usize)?
                .native,
        ),
        3100..=3132 => {
            let row = world_core::ninja_catalog::NINJUTSU.get((id - 3100) as usize)?;
            world_core::ninja_catalog::scroll_item(row)?;
            Command::LearnNinjutsu(row.native)
        }
        3200..=3299 => {
            Command::BuyNinjaItem(*world_core::ninja_supply::stock().get((id - 3200) as usize)?)
        }
        3300 => Command::UseNinjaStance(world_core::ninja_runtime::Stance::Yonin),
        3301 => Command::UseNinjaStance(world_core::ninja_runtime::Stance::Innin),
        3302 => Command::UseMijinGakure,
        3310..=3317 => Command::SpendNinjaMerit(
            *world_core::ninja_merits::Merit::ALL.get((id - 3310) as usize)?,
        ),
        3319 => Command::RespecNinjaMerits,
        3320..=3329 => Command::ClaimNinjaArtifact(*Piece::EVERY.get((id - 3320) as usize)?),
        4000..=4106 => Command::CastBlueMagic(
            world_core::blue_catalog::BLUE_MAGIC
                .get((id - 4000) as usize)?
                .native,
        ),
        4200..=4306 => Command::SetBlueSpell(
            world_core::blue_catalog::BLUE_MAGIC
                .get((id - 4200) as usize)?
                .native,
        ),
        4400..=4506 => Command::UnsetBlueSpell(
            world_core::blue_catalog::BLUE_MAGIC
                .get((id - 4400) as usize)?
                .native,
        ),
        4600..=4602 => Command::UseBlueAbility(
            *[
                b::Ability::ChainAffinity,
                b::Ability::BurstAffinity,
                b::Ability::AzureLore,
            ]
            .get((id - 4600) as usize)?,
        ),
        4610..=4614 => Command::SpendBlueMerit(*b::Merit::ALL.get((id - 4610) as usize)?),
        4619 => Command::RespecBlueMerits,
        4620..=4629 => Command::ClaimBlueArtifact(*Piece::EVERY.get((id - 4620) as usize)?),
        5000..=5019 => {
            c::ROLLS.get((id - 5000) as usize)?;
            Command::PhantomRoll((id - 5000) as u8)
        }
        // The rolls past 75 (saved indices 20 and up).
        5070..=5079 => {
            c::ROLLS.get((id - 5070 + 20) as usize)?;
            Command::PhantomRoll((id - 5070 + 20) as u8)
        }
        5020..=5027 => Command::QuickDraw((id - 5020) as u8),
        5030..=5034 => *[
            Command::DoubleUp,
            Command::RandomDeal,
            Command::SnakeEye,
            Command::Fold,
            Command::WildCard,
        ]
        .get((id - 5030) as usize)?,
        5040..=5047 => Command::BuyCorsairCard(
            world_core::corsair_cards::CARDS
                .get((id - 5040) as usize)?
                .0,
        ),
        5050..=5054 => Command::SpendCorsairMerit(*c::Merit::ALL.get((id - 5050) as usize)?),
        5059 => Command::RespecCorsairMerits,
        5060..=5069 => Command::ClaimCorsairArtifact(*Piece::EVERY.get((id - 5060) as usize)?),
        6000..=6006 => Command::UseWaltz(*d::Waltz::ALL.get((id - 6000) as usize)?),
        6010..=6013 => Command::UseSamba(*d::Samba::ALL.get((id - 6010) as usize)?),
        6020..=6021 => Command::UseStep(*d::Step::ALL.get((id - 6020) as usize)?),
        6030..=6032 => Command::UseFlourish(*d::Flourish::ALL.get((id - 6030) as usize)?),
        6040 => Command::UseTrance,
        6041 => Command::UseChocoboJig,
        6050..=6052 => Command::SpendDancerMerit(*d::Merit::ALL.get((id - 6050) as usize)?),
        6059 => Command::RespecDancerMerits,
        6060..=6069 => Command::ClaimDancerArtifact(*Piece::EVERY.get((id - 6060) as usize)?),
        7000 => Command::UseArts(s::Arts::Light),
        7001 => Command::UseArts(s::Arts::Dark),
        7010..=7013 => Command::UseStratagem(*s::Stratagem::ALL.get((id - 7010) as usize)?),
        7020..=7028 => Command::CastHelix((id - 7020) as u8),
        7040..=7047 => Command::CastHelix((id - 7040) as u8 + s::HELIX_II as u8),
        7030 => Command::UseTabulaRasa,
        7031 => Command::CastEmbrava,
        7032 => Command::UseScholarAbility(s::Ability::ModusVeritas),
        7050..=7051 => Command::SpendScholarMerit(*s::Merit::ALL.get((id - 7050) as usize)?),
        7059 => Command::RespecScholarMerits,
        7060..=7069 => Command::ClaimScholarArtifact(*Piece::EVERY.get((id - 7060) as usize)?),
        9000..=9059 => {
            world_core::geomancy::spell((id - 9000) as u8)?;
            Command::ExpansionJob(world_core::expansion_runtime::Intent::Cast(
                (id - 9000) as u8,
            ))
        }
        9100 => Command::ExpansionJob(world_core::expansion_runtime::Intent::Foil),
        9110..=9117 => Command::ExpansionJob(world_core::expansion_runtime::Intent::Rune(
            world_core::rune_fencer::Rune::decode((id - 9110) as u8)?,
        )),
        9120..=9147 => Command::ExpansionJob(world_core::expansion_runtime::Intent::Ability(
            world_core::expansion_runtime::Ability::decode((id - 9120) as u8)?,
        )),
        // The level 76-99 abilities (`post75_rows`).
        9300..=9399 => Command::JobKit(world_core::job_kit::Ability::decode((id - 9300) as u8)?),
        9200..=9231 => Command::Post75Ability(world_core::post75_abilities::Ability::decode(
            (id - 9200) as u8,
        )?),
        _ => return None,
    })
}
/// Menu id of a `HELIX` row: 7020-7028 for the tier-I rows and Kaustra,
/// 7040-7047 for Helix II (7030-7032 are already Tabula Rasa, Embrava and
/// Modus Veritas).
fn helix_menu_id(index: usize) -> u16 {
    if index < world_core::scholar::HELIX_II {
        7020 + index as u16
    } else {
        7040 + (index - world_core::scholar::HELIX_II) as u16
    }
}
/// Menu id of a `ROLLS` row: 5000-5019 for the saved indices 0-19, 5070-5079
/// for the rolls past 75 (5020-5069 are Quick Draw and the Corsair menus).
fn c_roll_menu(index: usize) -> u16 {
    if index < 20 {
        5000 + index as u16
    } else {
        5070 + (index - 20) as u16
    }
}
/// Native category: 4 Ninjutsu, 6 Blue Magic, 1 White, 2 Black.
pub(super) fn magic_category(id: u16) -> Option<usize> {
    match id {
        3000..=3032 => Some(4),
        4000..=4106 => Some(6),
        7020..=7028 | 7040..=7047 => Some(2),
        7031 => Some(1),
        9000..=9059 => Some(7),
        // re796: Foil in the White Magic list.
        9100 => Some(1),
        _ => None,
    }
}

pub(super) fn earned_party_ability(
    c: world_core::jobs::Career,
    a: world_core::party_abilities::Ability,
) -> bool {
    let Ok(rules) = world_core::job_content::rules_for(c) else {
        return false;
    };
    c.main().is_some_and(|job| {
        job == a.job()
            && c.progress(job, rules)
                .is_ok_and(|p| p.level >= a.required_level())
    }) || c
        .support_level_for_selected(rules)
        .ok()
        .flatten()
        .is_some_and(|(job, level)| job == a.job() && level >= a.required_level())
}
impl PlayState {
    /// re796: the Geomancer's or Rune Fencer's live row text.
    fn expansion_live(&self, command: Command) -> String {
        use world_core::expansion_runtime::{Intent, Timer};
        let now = self.clock.ticks();
        let rt = &self.expansion;
        let ready = match command {
            Command::ExpansionJob(Intent::Cast(i)) => rt.spell_recast(i, now),
            Command::ExpansionJob(Intent::Ability(a)) => rt.ability_recast(a, now),
            Command::ExpansionJob(Intent::Rune(_)) => rt.rune_ready.saturating_sub(now),
            Command::ExpansionJob(Intent::Foil) => rt.foil_ready.saturating_sub(now),
            _ => 0,
        };
        let luopan = rt
            .luopan
            .map_or("none".to_string(), |l| format!("{}/{} HP", l.hp, l.max_hp));
        let indi = rt.indi.map_or("none", |a| a.spell().name);
        let runes: Vec<&str> = rt.runes(now).iter().map(|r| r.rune.label()).collect();
        let effects: Vec<&str> = Timer::ALL
            .into_iter()
            .filter(|t| rt.active(*t, now))
            .map(|t| t.label())
            .collect();
        format!(
            "Ready in {}s | MP {} | Indi {indi} | Luopan {luopan} | Runes {} | {}",
            ready.div_ceil(60),
            self.magic.mana,
            if runes.is_empty() {
                "none".into()
            } else {
                runes.join(", ")
            },
            effects.join(", ")
        )
    }
    fn admitted_row_blocker(&self, job: Job, command: Command) -> Option<&'static str> {
        if let Command::UsePartyAbility { ability, member } = command {
            return self.party_ability_blocker(ability, member);
        }
        if let Command::Post75Ability(a) = command {
            return self.post75_ability_blocker(a);
        }
        if let Command::JobKit(a) = command {
            return self.job_kit_blocker(a);
        }
        match job {
            Job::Ninja => self.ninja_menu_blocker(command, self.moving),
            Job::BlueMage => self.blue_menu_blocker(command, self.moving),
            Job::Corsair => self.corsair_menu_blocker(command, self.moving),
            Job::Dancer => self.dancer_menu_blocker(command, self.moving),
            Job::Scholar => self.scholar_menu_blocker(command, self.moving),
            _ => match command {
                Command::ExpansionJob(intent) => self.expansion_blocker(intent),
                _ => Some("Wrong job for this action"),
            },
        }
    }
    /// The ticks left before a dance, roll, stance or the like is ready
    /// again; `None` for a row without a recast of its own to show.
    fn admitted_recast(&self, command: Command) -> Option<u32> {
        use world_core::blue_set::Ability as Blue;
        Some(match command {
            Command::JobKit(a) => self.job_kit_recast(a),
            Command::UseWaltz(_) => self.dancer_state.waltz_recast().into(),
            Command::UseSamba(_) => self.dancer_state.samba_recast().into(),
            Command::UseStep(_) => self.dancer_state.step_recast().into(),
            Command::UseChocoboJig => self.dancer_state.jig_recast().into(),
            Command::UseTrance => self.dancer_state.trance_recast(),
            Command::PhantomRoll(_) => self.corsair_roll.recast().into(),
            Command::QuickDraw(_) => self.corsair_roll.draw_recast().into(),
            Command::WildCard => self.corsair_roll.wild_recast(),
            Command::UseArts(_) => self.scholar_state.recast().into(),
            Command::CastHelix(_) => self.scholar_state.helix_recast().into(),
            Command::UseScholarAbility(_) => self.scholar_state.modus_recast().into(),
            Command::UseTabulaRasa => self.scholar_state.tabula_recast(),
            Command::UseNinjaStance(_) => self.ninja_runtime.stance_recast().into(),
            Command::UseMijinGakure => self.ninja_runtime.mijin_recast(),
            Command::UseBlueAbility(Blue::ChainAffinity) => self.blue_book.chain_recast().into(),
            Command::UseBlueAbility(Blue::BurstAffinity) => self.blue_book.burst_recast().into(),
            Command::UseBlueAbility(Blue::AzureLore) => self.blue_book.azure_recast(),
            _ => return None,
        })
    }
    pub(super) fn admitted_job_rows(&self) -> Vec<AbilityChoice> {
        let Some(job) = self.career.main() else {
            return vec![];
        };
        let mut rows = catalogue(job);
        rows.extend(kit_rows(job));
        // Past 75 only: the 1-75 menus stay as they were.
        if world_core::melee_skills::career_level(self.career) > world_core::post75::FROZEN_LEVEL {
            rows.extend(post75_rows(job));
        }
        let support = world_core::job_content::rules_for(self.career)
            .ok()
            .and_then(|rules| self.career.support_level_for_selected(rules).ok().flatten());
        // A support job's level 76-99 abilities, but its SP ability.
        if let Some((sub, level)) = support.filter(|(_, l)| *l > world_core::post75::FROZEN_LEVEL) {
            rows.extend(post75_rows(sub).into_iter().filter(|r| {
                matches!(r.command, Command::Post75Ability(a)
                    if world_core::post75_abilities::learned(None, 0, Some((sub, level)), a))
            }));
        }
        if let Some((sub, level)) = support {
            rows.extend(kit_rows(sub).into_iter().filter(|r| {
                matches!(r.command, Command::JobKit(a)
                    if world_core::authority::kit_level(self.career, a)
                        .is_some_and(|_| level >= a.definition().level))
            }));
        }
        let mut rows: Vec<(Job, Row)> = rows.into_iter().map(|r| (job, r)).collect();
        if let Some(sub) = support.map(|(j, _)| j).filter(|j| *j != job) {
            rows.extend(
                catalogue(sub)
                    .into_iter()
                    .filter(|r| support_row(r.command))
                    .map(|r| (sub, r)),
            );
        }
        let mut out: Vec<AbilityChoice> = rows
            .into_iter()
            .map(|(job, mut r)| {
                match r.command {
                    Command::CastNinjutsu(native) => r.details.push(format!(
                        "Learned {} | Ready in {}s",
                        self.ninja_runtime.knows(native),
                        self.ninja_runtime.recast(native).div_ceil(60)
                    )),
                    Command::CastBlueMagic(native) => r.details.push(format!(
                        "Learned {} | Set {} | Ready in {}s",
                        self.blue_book.knows(native),
                        self.blue_book.is_set(native),
                        self.blue_book.recast(native).div_ceil(60)
                    )),
                    _ => {}
                }
                let live = if let Command::ExpansionJob(_) = r.command {
                    self.expansion_live(r.command)
                } else if let Command::Post75Ability(a) = r.command {
                    format!(
                        "Ready in {}s | Effect {}s",
                        self.post75_abilities.recast(a).div_ceil(60),
                        self.post75_abilities.effect(a).div_ceil(60)
                    )
                } else {
                    match job {
                        _ if matches!(r.command, Command::JobKit(a) if a.effect().is_some()) => {
                            let Command::JobKit(a) = r.command else {
                                unreachable!()
                            };
                            let left = a
                                .effect()
                                .and_then(|(e, _)| self.job_kit.held(0, e))
                                .map_or(0, |h| h.left);
                            format!("Effect {}s", left.div_ceil(60))
                        }
                        Job::Dancer => format!(
                            "TP {} | Waltz ready {}s | Step ready {}s | Finishing Moves {}",
                            self.tactical.amount(),
                            self.dancer_state.waltz_recast().div_ceil(60),
                            self.dancer_state.step_recast().div_ceil(60),
                            self.dancer_state.finishing_moves()
                        ),
                        Job::Corsair => format!(
                            "Roll ready {}s | Quick Draw ready {}s",
                            self.corsair_roll.recast().div_ceil(60),
                            self.corsair_roll.draw_recast().div_ceil(60)
                        ),
                        Job::Scholar => format!(
                            "Arts {:?} | Charges {} | Helix ready {}s",
                            self.scholar_state.arts(),
                            self.scholar_state
                                .charges(world_core::melee_skills::job_level(self.career, job)),
                            self.scholar_state.helix_recast().div_ceil(60)
                        ),
                        _ => format!(
                            "MP {} | Earned merit points {}",
                            self.magic.mana,
                            self.merits.points()
                        ),
                    }
                };
                if let Some(ticks) = self.admitted_recast(r.command) {
                    r.details.push(format!("Ready in {}s", ticks.div_ceil(60)));
                }
                r.details.push(live);
                AbilityChoice {
                    id: r.id,
                    label: r.label,
                    details: r.details,
                    blocker: if self.online() {
                        self.admitted_row_blocker(job, r.command).map(str::to_owned)
                    } else {
                        Some("Connection unavailable".into())
                    },
                    cancel_blocker: Some("No cancellable effect".into()),
                }
            })
            .collect();
        let provoke = world_core::party_abilities::Ability::Provoke;
        if earned_party_ability(self.career, provoke) {
            out.push(AbilityChoice {
                id: 8000,
                label: "Provoke".into(),
                details: vec![
                    "Warrior 5 | Main or earned support".into(),
                    "Choose a hostile target within 15m | Recast 30s".into(),
                    format!(
                        "Ready in {}s",
                        self.party_abilities.cooldown(provoke).div_ceil(60)
                    ),
                ],
                blocker: if self.online() {
                    self.party_ability_blocker(provoke, None).map(str::to_owned)
                } else {
                    Some("Connection unavailable".into())
                },
                cancel_blocker: Some("No cancellable effect".into()),
            });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn admitted_job_menu_ids_are_unique_and_resolve_every_enumerated_command() {
        let mut ids = std::collections::BTreeSet::new();
        for job in [
            Job::Ninja,
            Job::BlueMage,
            Job::Corsair,
            Job::Dancer,
            Job::Scholar,
            Job::Geomancer,
            Job::RuneFencer,
        ] {
            let rows = catalogue(job);
            assert!(!rows.is_empty());
            for row in rows {
                assert!(ids.insert(row.id), "duplicate {}", row.id);
                assert_eq!(menu_command(row.id), Some(row.command));
            }
        }
        assert_eq!(menu_command(2999), None);
        assert_eq!(menu_command(7999), None);
    }
    fn fixture(job: Job) -> PlayState {
        let area = Arc::new(
            world_core::area::Definition::new_with_spawn(
                world_core::area::Binding {
                    scene: 42,
                    area_ordinal: 121,
                    entity_slot: 6820,
                    entity_source: 91,
                    area_source: 92,
                },
                vec![],
                Vec3::ZERO,
            )
            .unwrap(),
        );
        let mut authority = Authority::new_area(
            CollisionWorld::new([
                [[-30., 0., -30.], [30., 0., 30.], [30., 0., -30.]],
                [[-30., 0., -30.], [-30., 0., 30.], [30., 0., 30.]],
            ]),
            Vec2::ZERO,
            42,
            area,
        )
        .unwrap()
        .with_ninja_content(true)
        .unwrap()
        .with_blue_content(true)
        .unwrap()
        .with_corsair_content(true)
        .unwrap()
        .with_dancer_content(true)
        .unwrap()
        .with_scholar_content(true)
        .unwrap();
        let mut cp = authority.checkpoint();
        cp.career = world_core::jobs::Career::start_campaign_encounters(
            job,
            world_core::campaign::Campaign::SanDoria,
        )
        .unwrap();
        let rules = world_core::job_content::rules_for(cp.career).unwrap();
        cp.career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(50)
                    .unwrap(),
                rules,
            )
            .unwrap();
        cp.health.hp = world_core::resources::caps(cp.career).hp;
        cp.magic.mana = world_core::resources::caps(cp.career).mp;
        authority.restore(cp).unwrap();
        PlayState::from_client(Client::diagnostic(authority).unwrap(), None)
    }
    #[test]
    fn admitted_job_rows_preview_and_execute_each_jobs_real_recast_once_without_projection_mutation(
    ) {
        use ui::game::{Hit, Modal};
        for (job, id) in [
            (Job::Ninja, 3300),
            (Job::BlueMage, 4601),
            (Job::Corsair, 5000),
            (Job::Dancer, 6040),
            (Job::Scholar, 7000),
        ] {
            let mut play = fixture(job);
            let before = play.snapshot(42);
            let rows = play.admitted_job_rows();
            assert_eq!(
                play.snapshot(42),
                before,
                "read-only {job:?} row projection"
            );
            assert!(
                rows.iter().find(|r| r.id == id).unwrap().blocker.is_none(),
                "{job:?}"
            );
            play.open_abilities();
            let shown = play.game_modal().unwrap();
            assert!(play.modal_input(&shown, Hit::ChooseAbility(id)));
            let selected = play.game_modal().unwrap();
            assert!(play.modal_input(&selected, Hit::UseAbility(id)), "{job:?}");
            assert!(
                !play.modal_input(&selected, Hit::UseAbility(id)),
                "stale paid {job:?} row"
            );
            let Modal::Abilities { rows, .. } = play.game_modal().unwrap() else {
                panic!("ability menu");
            };
            assert!(
                rows.iter().find(|r| r.id == id).unwrap().blocker.is_some(),
                "{job:?} recast gate"
            );
        }
    }
    #[test]
    fn owned_hud_spell_target_cancel_returns_to_list_and_confirm_pays_once() {
        use world_core::{inventory::Item, spellbook::Scroll};
        let mut play = fixture(Job::WhiteMage);
        let mut cp = play.snapshot(42);
        let career = cp.career;
        cp.real_magic.adopt(career).unwrap();
        assert!(cp.inventory.add(Item::CureScroll, 1));
        cp.health.hp = 1;
        play.restore(cp, 42).unwrap();
        assert!(play.command(Command::LearnRealScroll(Scroll::Cure)));
        play.debug_tools = false;
        play.set_field_art(Some(super::super::tests::field_art()));
        play.key(KeyCode::NumpadSubtract, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::Enter, false);
        let before = play.snapshot(42);
        play.key(KeyCode::Enter, false);
        assert!(play.sub_target().is_some());
        assert_eq!(
            play.magic.mana, before.magic.mana,
            "target selection pays nothing"
        );
        assert!(play.real_magic.cast().is_none());
        play.sub_target_key(KeyCode::Escape, false, false);
        let list = play.field_hud("Tester").actions.unwrap();
        assert_eq!(
            list.rows[list.selected].id, 1,
            "cancel restores selected Cure"
        );
        assert_eq!(play.magic.mana, before.magic.mana);
        play.key(KeyCode::Enter, false);
        assert!(play.sub_target().is_some());
        play.sub_target_key(KeyCode::Enter, false, false);
        assert!(play.real_magic.cast().is_some());
        assert!(play.magic.mana < before.magic.mana);
        assert!(play.field_hud("Tester").actions.is_none());
    }
    #[test]
    fn native_job_abilities_keep_earned_support_actions_and_bind_pointer_confirm_to_selected_id() {
        use ui::game::Hit;
        use world_core::{job_abilities::Ability, jobs::ChangeContext};
        let mut play = fixture(Job::Warrior);
        let mut cp = play.snapshot(42);
        let mut career = cp.career;
        let mut bag = cp.inventory;
        assert!(career.accept_elder_memories().unwrap());
        for item in world_core::support_job::ITEMS {
            assert!(bag.add(item, 1));
            assert_eq!(career.trade_elder_memories(&mut bag), Some(item));
        }
        assert!(career.observe_support_zone());
        let context = ChangeContext {
            at_job_change_location: true,
            alive: true,
            ..Default::default()
        };
        let rules = world_core::job_content::rules_for(career).unwrap();
        assert!(career.change_main(Job::WhiteMage, context, rules).unwrap());
        career
            .award(
                world_core::campaign::progression()
                    .unwrap()
                    .threshold(44)
                    .unwrap(),
                world_core::job_content::rules_for(career).unwrap(),
            )
            .unwrap();
        assert!(career.select_support(Some(Job::Warrior), context).unwrap());
        cp.career = career;
        cp.inventory = bag;
        cp.health.hp = world_core::resources::caps(career).hp;
        cp.magic.mana = world_core::resources::caps(career).mp;
        play.restore(cp, 42).unwrap();
        play.debug_tools = false;
        assert!(play.field_battle_ability_visible(Ability::Berserk as u16));
        assert!(play.field_battle_ability_visible(Ability::DivineSeal as u16));
        assert!(
            !play.field_battle_ability_visible(Ability::Aggressor as u16),
            "a support Warrior is held to the main job's 44"
        );
        assert!(!play.field_battle_ability_visible(Ability::Focus as u16));
        assert!(play
            .admitted_job_rows()
            .iter()
            .any(|row| row.id == 8000 && row.label == "Provoke"));
        play.set_field_art(Some(super::super::tests::field_art()));
        play.key(KeyCode::NumpadSubtract, false);
        for _ in 0..4 {
            play.key(KeyCode::ArrowDown, false);
        }
        play.key(KeyCode::Enter, false);
        play.key(KeyCode::ArrowDown, false);
        play.key(KeyCode::Enter, false);
        let list = play.field_hud("Tester").actions.unwrap();
        assert!(list
            .rows
            .iter()
            .any(|row| row.id == Ability::Berserk as u16));
        assert!(list.rows.iter().any(|row| row.id == 8000));
        assert!(!list.rows.iter().any(|row| row.id == Ability::Focus as u16));
        let shown = play.game_modal().unwrap();
        let before = play.snapshot(42);
        assert_ne!(list.rows[list.selected].id, 8000);
        assert!(
            !play.modal_input(&shown, Hit::FieldMenuConfirm(8000)),
            "old pointer cannot confirm a different selected row"
        );
        assert_eq!(play.snapshot(42), before, "rejected pointer cannot pay");
    }
}
