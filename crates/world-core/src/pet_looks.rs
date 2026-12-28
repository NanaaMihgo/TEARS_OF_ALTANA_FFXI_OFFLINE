//! What a pet looks like and how a jug pet moves in its Ready moves:
//! `content/lsb/pet-looks.tsv`, the client's look model of each called pet's
//! profile and the animation of each Ready move. A charmed monster has no
//! row: it keeps the body it stood with. Presentation only: no save or cache
//! carries a fingerprint of this table.
use crate::beastmaster::MoveId;
use std::collections::BTreeMap;

const SOURCE: &str = include_str!("../content/lsb/pet-looks.tsv");

#[derive(Debug, Default)]
struct Table {
    looks: BTreeMap<u16, u16>,
    moves: BTreeMap<u16, u16>,
}

fn parse(text: &str) -> Result<Table, String> {
    let mut lines = text.lines();
    if lines.next() != Some("FFXI_PET_LOOKS 1") {
        return Err("Unknown pet look table".into());
    }
    let mut out = Table::default();
    for line in lines.filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let bad = || format!("Pet look row: {line}");
        let f: Vec<&str> = line.split('\t').collect();
        let [kind, id, _source, value] = f[..] else {
            return Err(bad());
        };
        let id: u16 = id.parse().map_err(|_| bad())?;
        let value: u16 = value.parse().map_err(|_| bad())?;
        let table = match kind {
            "look" => {
                crate::pets::profile(id)?;
                &mut out.looks
            }
            "move" => {
                MoveId::decode(id)?;
                &mut out.moves
            }
            _ => return Err(bad()),
        };
        if value == 0 || table.insert(id, value).is_some() {
            return Err(bad());
        }
    }
    Ok(out)
}

fn table() -> &'static Table {
    static TABLE: std::sync::OnceLock<Table> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| parse(SOURCE).unwrap_or_default())
}

/// The client's model of the pet with `profile`; `None` for a charmed
/// monster and an automaton (its frame and head make its body).
pub fn model(profile: u16) -> Option<u16> {
    table().looks.get(&profile).copied()
}
/// The animation of a Ready move (an effect file of
/// `monster_skills::CATEGORY`).
pub fn animation(id: MoveId) -> Option<u16> {
    table().moves.get(&(id as u16)).copied()
}
/// Every model with the animations its pet can play, for the bake.
pub fn models() -> BTreeMap<u16, Vec<u16>> {
    let mut out: BTreeMap<u16, Vec<u16>> = table().looks.values().map(|m| (*m, vec![])).collect();
    for jug in crate::beastmaster::JUGS {
        let Some(list) = model(jug.profile).and_then(|m| out.get_mut(&m)) else {
            continue;
        };
        list.extend(
            crate::beastmaster::jug_moves(jug.id)
                .iter()
                .filter_map(|m| animation(*m)),
        );
    }
    for list in out.values_mut() {
        list.sort_unstable();
        list.dedup();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{beastmaster as bst, pets};

    #[test]
    fn every_called_pet_has_a_body_and_every_ready_move_an_animation() {
        parse(SOURCE).unwrap();
        for jug in bst::JUGS {
            let model = model(jug.profile).expect(jug.pet_label);
            assert!(
                bst::jug_moves(jug.id)
                    .iter()
                    .all(|m| models()[&model].contains(&animation(*m).unwrap())),
                "{}",
                jug.pet_label
            );
        }
        for id in 1..=84 {
            let Ok(d) = pets::profile(id) else { continue };
            let own = matches!(d.kind, pets::Kind::Charmed | pets::Kind::Automaton);
            assert_eq!(model(id).is_none(), own, "{}", d.label);
        }
        assert!(parse("FFXI_PET_LOOKS 1\nlook\t2\t22\t0").is_err());
        assert!(parse("FFXI_PET_LOOKS 2").is_err());
    }
}
