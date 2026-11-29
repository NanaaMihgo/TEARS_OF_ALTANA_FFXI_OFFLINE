//! Bard earned artifacts. Item identities and levels are native; the routes
//! are an authored offline policy reusing the verified Summoner/Dragoon
//! placements (Endracion quest, Palborough/Giddeus coffers, Demon Knight and
//! Lich encounters), bound to a Bard main job. Original Bard AF quests stay in
//! the full-program inventory.
use crate::{
    artifact_chains::{route_for, Live, Piece},
    bard_rewards::Book,
    inventory::{Bag, Item},
    jobs::{Career, Job},
    practice::{Opponent, Outcome},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub piece: Piece,
    pub item: Item,
    pub level: u8,
    pub area: u16,
    pub actor: u32,
    pub source: &'static str,
    pub key: Option<Item>,
}

pub const STEPS: [Step; 6] = [
    Step {
        piece: Piece::Weapon,
        item: Item::PaperKnife,
        level: 40,
        area: 230,
        actor: 0x010e6061,
        source: "Endracion",
        key: None,
    },
    Step {
        piece: Piece::Head,
        item: Item::ChoralRoundlet,
        level: 54,
        area: 143,
        actor: 0x0108f190,
        source: "Mythril Seam",
        key: Some(Item::PalboroughChestKey),
    },
    Step {
        piece: Piece::Body,
        item: Item::ChoralJstcorps,
        level: 58,
        area: 162,
        actor: 0x010a2007,
        source: "Demon Knight",
        key: None,
    },
    Step {
        piece: Piece::Hands,
        item: Item::ChoralCuffs,
        level: 60,
        area: 143,
        actor: 0x0108f199,
        source: "Refiner Lid",
        key: Some(Item::PalboroughChestKey),
    },
    Step {
        piece: Piece::Legs,
        item: Item::ChoralCannions,
        level: 56,
        area: 195,
        actor: 0x010c3059,
        source: "Lich",
        key: None,
    },
    Step {
        piece: Piece::Feet,
        item: Item::ChoralSlippers,
        level: 52,
        area: 145,
        actor: 0x010911c7,
        source: "Uu Zhoumo",
        key: Some(Item::GiddeusChestKey),
    },
];

pub fn step(piece: Piece) -> &'static Step {
    &STEPS[piece as usize - 1]
}

fn normalized(value: &str) -> String {
    value
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

pub fn blocker(career: Career, bag: Bag, book: Book, piece: Piece) -> Option<&'static str> {
    let row = step(piece);
    if book.claimed(piece) {
        return Some("This Bard artifact is already earned");
    }
    if !crate::campaign::nation_play(career.campaign())
        || career.main() != Some(Job::Bard)
        || !career.equipment_enabled()
    {
        return Some("Bard artifacts require their own campaign main job");
    }
    if crate::melee_skills::career_level(career) < row.level {
        return Some("Main job level is below this Bard artifact");
    }
    if !bag.expanded() {
        return Some("Bard artifacts require the expanded campaign inventory");
    }
    if piece.is_armor() && !book.claimed(Piece::Weapon) {
        return Some("Earn the Bard artifact Paper Knife first");
    }
    if bag.count(row.item) != 0 {
        return Some("This Bard artifact is already owned");
    }
    if row.key.is_some_and(|key| bag.count(key) == 0) {
        return Some("Bring the authored coffer's chest key");
    }
    None
}

pub fn live_blocker(row: &Step, live: Live<'_>) -> Option<&'static str> {
    if live.route() != route_for(row.piece) {
        return Some("This Bard artifact requires a different route");
    }
    let (area, actor) = match live {
        Live::Coffer { area, actor } | Live::Quest { area, actor } => (area, actor),
        Live::Encounter { area, round } => match round.opponent {
            Opponent::Area(actor) if round.outcome == Outcome::Won && round.enemy_hp == 0 => {
                (area, actor)
            }
            _ => return Some("Win the authored Bard artifact encounter first"),
        },
    };
    if crate::landscapes::validate(area).is_err() || area.binding().area_ordinal != row.area {
        return Some("This is not the Bard artifact's verified area");
    }
    let role = route_for(row.piece).role();
    match area.actor(actor) {
        Some(source)
            if source.id == row.actor
                && source.role == role
                && normalized(&source.name) == normalized(row.source) =>
        {
            None
        }
        _ => Some("The authored Bard artifact source is absent"),
    }
}

pub fn claim(
    career: Career,
    bag: &mut Bag,
    book: &mut Book,
    piece: Piece,
    live: Live<'_>,
) -> Result<Option<Item>, String> {
    if book.claimed(piece) {
        return Ok(None);
    }
    if let Some(reason) =
        blocker(career, *bag, *book, piece).or_else(|| live_blocker(step(piece), live))
    {
        return Err(reason.into());
    }
    let mut next_bag = *bag;
    if step(piece).key.is_some_and(|key| !next_bag.remove(key, 1)) {
        return Err("Bring the authored coffer's chest key".into());
    }
    if !next_bag.add(step(piece).item, 1) {
        return Err("No inventory space for this Bard artifact".into());
    }
    let mut next_book = *book;
    if !next_book.claim(piece) {
        return Ok(None);
    }
    next_book.validate()?;
    *bag = next_bag;
    *book = next_book;
    Ok(Some(step(piece).item))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{area::Role, artifact_chains::Route};
    #[test]
    fn bard_artifact_routes_follow_the_shared_chain_and_native_levels() {
        for (i, piece) in Piece::EVERY.into_iter().enumerate() {
            let row = step(piece);
            assert_eq!(row.piece, piece);
            assert_eq!(STEPS[i].piece, piece);
            assert_eq!(route_for(piece) == Route::Coffer, row.key.is_some());
            assert_eq!(
                route_for(piece).role() == Role::Hostile,
                matches!(piece, Piece::Body | Piece::Legs)
            );
        }
        assert_eq!(
            STEPS.map(|s| s.level),
            [40, 54, 58, 60, 56, 52],
            "native Bard AF levels"
        );
    }
}
