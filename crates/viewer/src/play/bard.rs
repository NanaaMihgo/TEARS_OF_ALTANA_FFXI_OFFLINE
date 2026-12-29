//! Bard rows: Valeriano's authored offline scroll and basic instrument stock,
//! learning a carried scroll, casting known songs, abilities and merits.
//! Transient UI namespace 2000..2320 stays disjoint from every other job block.
use super::*;
use world_core::{
    authority::BardTarget,
    bard_catalog::{self as catalog, Learning, SongId, TargetKind},
    bard_items,
    bard_knowledge::Merit,
    bard_music::Ability,
    inventory::Item,
    pets::{Recipient, Target},
};

const SCROLLS: u16 = 2000;
const LEARN: u16 = 2080;
const INSTRUMENTS: u16 = 2160;
const CASTS: u16 = 2200;
const ABILITIES: u16 = 2300;
const MERITS: u16 = 2310;
const RESPEC: u16 = 2320;
const ARTIFACTS: u16 = 2330;
const BASIC: [Item; 5] = [
    Item::Flute,
    Item::MapleHarp,
    Item::Cornette,
    Item::Piccolo,
    Item::Gemshorn,
];
const AWAY: &str = "Speak with Valeriano in Southern San d'Oria";

fn scroll_songs() -> impl Iterator<Item = (u16, &'static catalog::Definition)> {
    catalog::SONGS
        .iter()
        .filter(|d| d.learning == Learning::Scroll)
        .enumerate()
        .map(|(i, d)| (i as u16, d))
}
/// The known-song cast row `id` of the ability list, if it is one (stage
/// S3m starts a sub-target from it).
pub(super) fn song_row(id: u16) -> Option<SongId> {
    let index = usize::from(id.checked_sub(CASTS)?);
    (id < ABILITIES).then_some(())?;
    catalog::SONGS.get(index).map(|d| d.id)
}
fn song_definition(song: SongId) -> &'static catalog::Definition {
    catalog::definition(song)
}

/// Whether `song` is sung to the whole party: it has no target to choose.
pub(super) fn for_the_party(song: SongId) -> bool {
    song_definition(song).target == TargetKind::PartyArea
}

pub(super) fn menu_command(id: u16) -> Option<Command> {
    if let Some((_, d)) = scroll_songs().find(|(i, _)| SCROLLS + i == id) {
        return Some(Command::BuyBardScroll(d.id));
    }
    if let Some((_, d)) = scroll_songs().find(|(i, _)| LEARN + i == id) {
        return Some(Command::LearnBardSong(d.id));
    }
    BASIC
        .iter()
        .enumerate()
        .find(|(i, _)| INSTRUMENTS + *i as u16 == id)
        .map(|(_, item)| Command::BuyBardInstrument(*item))
}

fn ability_command(id: u16) -> Option<Command> {
    if let Some(a) = Ability::ALL
        .into_iter()
        .find(|a| ABILITIES + a.index() as u16 == id)
    {
        return Some(Command::UseBardAbility(a));
    }
    if let Some((_, m)) = Merit::ALL
        .into_iter()
        .enumerate()
        .find(|(i, _)| MERITS + *i as u16 == id)
    {
        return Some(Command::SpendBardMerit(m));
    }
    if id == RESPEC {
        return Some(Command::RespecBardMerits);
    }
    world_core::artifact_chains::Piece::EVERY
        .into_iter()
        .find(|p| ARTIFACTS + *p as u16 == id)
        .map(Command::ClaimBardArtifact)
}

impl PlayState {
    /// Live default recipient: Party for party songs, the singer for single
    /// friendly songs, the current attack target for hostile songs.
    fn bard_target(&self, kind: TargetKind) -> Option<BardTarget> {
        match kind {
            TargetKind::PartyArea => Some(BardTarget::Party),
            TargetKind::FriendlySingle => Some(BardTarget::Friendly(Recipient::Player)),
            TargetKind::EnemySingle | TargetKind::EnemyArea => self
                .attack_target()
                .map(|id| BardTarget::Hostile(Target::Enemy(id))),
        }
    }
    /// Sings a party song at once and says so, or why not.
    pub(super) fn sing_to_the_party(&mut self, song: SongId) -> bool {
        let target = BardTarget::Party;
        let blocker = self.bard_song_blocker(song, target);
        let accepted = self.command(Command::CastBardSong { song, target });
        let name = song_definition(song).name;
        self.set_notice(Some(match blocker {
            _ if accepted => format!("Singing {name}"),
            Some(reason) => format!("{name}: {reason}"),
            None => format!("{name} cannot be sung now"),
        }));
        accepted
    }
    /// Every Bard row's command, including state-aware song casting.
    pub(super) fn bard_command(&self, id: u16) -> Option<Command> {
        if let Some(command) = menu_command(id).or_else(|| ability_command(id)) {
            return Some(command);
        }
        let d = catalog::SONGS
            .iter()
            .enumerate()
            .find(|(i, _)| CASTS + *i as u16 == id)?
            .1;
        Some(Command::CastBardSong {
            song: d.id,
            target: self.bard_target(d.target)?,
        })
    }
    fn bard_blocker(&self, reason: Option<&str>) -> Option<String> {
        if self.online() {
            reason.map(str::to_owned)
        } else {
            Some("Connection unavailable".into())
        }
    }
    pub(super) fn bard_rows(&self) -> Vec<ui::game::AbilityChoice> {
        if !self.bard_available {
            return Vec::new();
        }
        let mut rows = Vec::new();
        // Purchase rows appear only at the supplier, like a shop counter.
        let at_supplier = self.bard_instrument_buy_blocker(Item::Flute) != Some(AWAY);
        if at_supplier {
            for (i, d) in scroll_songs() {
                if self.bard_knowledge.knows(d.id) {
                    continue;
                }
                rows.push(ui::game::AbilityChoice {
                    id: SCROLLS + i,
                    label: format!("Buy {} scroll", d.name),
                    details: vec![
                        format!(
                            "Valeriano | {} gil | BRD {}",
                            bard_items::scroll_price(d.id),
                            d.level
                        ),
                        "Authored offline supplier and price".into(),
                    ],
                    blocker: self.bard_blocker(self.bard_scroll_buy_blocker(d.id)),
                    cancel_blocker: None,
                });
            }
            for (i, item) in BASIC.iter().enumerate() {
                let price = bard_items::basic_instrument_price(*item).unwrap_or(0);
                rows.push(ui::game::AbilityChoice {
                    id: INSTRUMENTS + i as u16,
                    label: format!("Buy {}", item.label()),
                    details: vec![
                        format!("Valeriano | {price} gil | basic instrument"),
                        "Quest, crafted and relic instruments are never stock".into(),
                    ],
                    blocker: self.bard_blocker(self.bard_instrument_buy_blocker(*item)),
                    cancel_blocker: None,
                });
            }
        }
        // Known songs, cast at their live default recipient.
        for (i, d) in catalog::SONGS.iter().enumerate() {
            if !self.bard_knowledge.knows(d.id) {
                continue;
            }
            let target = self.bard_target(d.target);
            rows.push(ui::game::AbilityChoice {
                id: CASTS + i as u16,
                label: format!("Sing {}", d.name),
                details: vec![
                    format!("BRD {}", d.level),
                    format!(
                        "Ready in {}s",
                        self.bard_runtime
                            .song_recast(world_core::bard_music::Source::Player, d.id)
                            .div_ceil(60)
                    ),
                ],
                blocker: self.bard_blocker(match target {
                    Some(target) => self.bard_song_blocker(d.id, target),
                    None => Some("Select a hostile target first"),
                }),
                cancel_blocker: None,
            });
        }
        if self.career.main() == Some(world_core::jobs::Job::Bard) {
            for a in Ability::ALL {
                rows.push(ui::game::AbilityChoice {
                    id: ABILITIES + a.index() as u16,
                    label: a.label().into(),
                    details: vec![
                        "Bard job ability".into(),
                        format!(
                            "Ready in {}s",
                            self.bard_runtime
                                .ability_recast(world_core::bard_music::Source::Player, a)
                                .div_ceil(60)
                        ),
                    ],
                    blocker: self.bard_blocker(self.bard_ability_blocker(a)),
                    cancel_blocker: None,
                });
            }
            for (i, m) in Merit::ALL.into_iter().enumerate() {
                rows.push(ui::game::AbilityChoice {
                    id: MERITS + i as u16,
                    label: format!("Bard merit: {m:?}"),
                    details: vec![format!("Unspent {}", self.merits.points())],
                    blocker: self.bard_blocker(self.bard_merit_blocker(m)),
                    cancel_blocker: Some("Use Respec Bard merits".into()),
                });
            }
            for piece in world_core::artifact_chains::Piece::EVERY {
                let step = world_core::bard_artifacts::step(piece);
                if self.bard_rewards.claimed(piece) {
                    continue;
                }
                rows.push(ui::game::AbilityChoice {
                    id: ARTIFACTS + piece as u16,
                    label: format!("Earn {}", step.item.label()),
                    details: vec![
                        format!(
                            "{} | area {} | level {}",
                            step.source, step.area, step.level
                        ),
                        "Authored offline artifact route".into(),
                    ],
                    blocker: self.bard_blocker(self.bard_artifact_blocker(piece)),
                    cancel_blocker: None,
                });
            }
            rows.push(ui::game::AbilityChoice {
                id: RESPEC,
                label: "Respec Bard merits".into(),
                details: vec!["Refunds earned allocations".into()],
                blocker: self.bard_blocker(self.bard_merit_respec_blocker()),
                cancel_blocker: None,
            });
        }
        for (i, d) in scroll_songs() {
            let Some(item) = bard_items::scroll(d.id) else {
                continue;
            };
            if self.inventory.count(item) == 0 || self.bard_knowledge.knows(d.id) {
                continue;
            }
            rows.push(ui::game::AbilityChoice {
                id: LEARN + i,
                label: format!("Learn {}", song_definition(d.id).name),
                details: vec![format!("Consumes one scroll | BRD {}", d.level)],
                blocker: self.bard_blocker(self.bard_scroll_learning_blocker(d.id)),
                cancel_blocker: None,
            });
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Minuet, Paeon and the like go to the party; a cursor would find no
    /// target for them. An Elegy or a Lullaby asks for one.
    #[test]
    fn party_songs_ask_for_no_target() {
        let party = |name: &str| {
            let d = catalog::SONGS.iter().find(|d| d.name == name).unwrap();
            for_the_party(d.id)
        };
        assert!(party("Valor Minuet") && party("Army's Paeon"));
        assert!(!party("Foe Lullaby"));
    }
    #[test]
    fn song_rows_name_their_songs_only() {
        for (i, d) in catalog::SONGS.iter().enumerate() {
            assert_eq!(song_row(CASTS + i as u16), Some(d.id));
        }
        assert_eq!(song_row(CASTS - 1), None);
        assert_eq!(song_row(ABILITIES), None);
    }
    #[test]
    fn bard_menu_ids_are_disjoint_and_map_to_their_commands() {
        let scrolls: Vec<_> = scroll_songs().collect();
        assert_eq!(scrolls.len(), 76);
        assert!(SCROLLS + scrolls.len() as u16 <= LEARN);
        assert!(LEARN + scrolls.len() as u16 <= INSTRUMENTS);
        for (i, d) in &scrolls {
            assert_eq!(
                menu_command(SCROLLS + i),
                Some(Command::BuyBardScroll(d.id))
            );
            assert_eq!(menu_command(LEARN + i), Some(Command::LearnBardSong(d.id)));
        }
        for (i, item) in BASIC.iter().enumerate() {
            assert_eq!(
                menu_command(INSTRUMENTS + i as u16),
                Some(Command::BuyBardInstrument(*item))
            );
        }
        for (i, m) in Merit::ALL.into_iter().enumerate() {
            assert_eq!(
                ability_command(MERITS + i as u16),
                Some(Command::SpendBardMerit(m))
            );
        }
        for a in Ability::ALL {
            assert_eq!(
                ability_command(ABILITIES + a.index() as u16),
                Some(Command::UseBardAbility(a))
            );
        }
        assert_eq!(ability_command(RESPEC), Some(Command::RespecBardMerits));
        for piece in world_core::artifact_chains::Piece::EVERY {
            assert_eq!(
                ability_command(ARTIFACTS + piece as u16),
                Some(Command::ClaimBardArtifact(piece))
            );
        }
        assert!(CASTS + catalog::SONGS.len() as u16 <= ABILITIES);
        assert!(MERITS + Merit::ALL.len() as u16 <= RESPEC);
        for id in SCROLLS..=ARTIFACTS + 6 {
            if menu_command(id).or_else(|| ability_command(id)).is_some() {
                assert!(super::super::summoner::menu_command(id).is_none());
                assert!(super::super::puppetmaster::menu_command(id).is_none());
                assert!(super::super::dragoon::menu_command(id).is_none());
                assert!(super::super::beastmaster::menu_command(id).is_none());
            }
        }
        assert_eq!(menu_command(1999), None);
    }
}
