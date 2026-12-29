//! Which baked rig an actor of a zone event is drawn with.
//!
//! An event names its cast by entity id. The look of each is decided by the
//! tables of `world_core` (`lsb_npcs::cast_model`, `lsb_npcs::appearance`,
//! `npc_look`) and the rig of a model by the three baked shelves' tables.
//! The viewer (`npc_body::cast_creature`) draws the first rig its build
//! holds; the `event_cast_audit` example lists what has none.

use crate::monster_models::{self, Row};
use crate::{npc_models, trust_models};

/// The baked shelf a row's rig is kept in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shelf {
    /// `FFXI_EVENT_CREATURES`.
    Event,
    /// `FFXI_NPC_MODELS`.
    Npc,
    /// `FFXI_TRUST_MODELS`.
    Trust,
}

/// The rig tables of the three shelves.
pub struct Tables {
    pub monsters: Vec<Row>,
    pub npcs: Vec<Row>,
    pub trusts: Vec<Row>,
}

/// What draws an event's cast member.
#[derive(Debug)]
pub enum Cast<'a> {
    /// These rigs, the best first: a build that lacks one takes the next.
    Rig(Vec<(Shelf, &'a Row)>),
    /// A dressed player-race body.
    Dressed,
    /// No body of its own: a door, gate or lift of the zone, an invisible
    /// marker, or a Home Point (the area draws its crystal).
    Bodiless,
    /// The client's model is known, but no table row gives its rig.
    NoRig(u16),
    /// No table says what it looks like.
    Unknown,
}

impl Tables {
    pub fn load() -> Result<Self, String> {
        Ok(Self {
            monsters: monster_models::table()?,
            npcs: npc_models::table()?,
            trusts: trust_models::table()?,
        })
    }

    /// The rows that draw the client's model `model`.
    pub fn rigs(&self, model: u16) -> Vec<(Shelf, &Row)> {
        let npc = npc_models::lookup(&self.npcs, model).map(|r| (Shelf::Npc, r));
        let trust = trust_models::lookup(&self.trusts, model).map(|r| (Shelf::Trust, r));
        let monsters = self
            .monsters
            .iter()
            .filter(|r| r.model == Some(model))
            .map(|r| (Shelf::Event, r));
        npc.into_iter().chain(trust).chain(monsters).collect()
    }

    /// What draws event actor `entity` (`name`): its own `entity:` row, the
    /// rig of its own model, its dressed look, else its name's row (a
    /// monster an event names).
    pub fn cast(&self, entity: u32, name: &str) -> Cast<'_> {
        use world_core::{lsb_npcs, npc_look};
        let own = monster_models::lookup(&self.monsters, &format!("entity:{entity:08x}"));
        if let Some(row) = own {
            return Cast::Rig(vec![(Shelf::Event, row)]);
        }
        let model = lsb_npcs::cast_model(entity);
        let rigs = model.map(|m| self.rigs(m)).unwrap_or_default();
        if !rigs.is_empty() {
            return Cast::Rig(rigs);
        }
        if lsb_npcs::appearance(entity).is_some() {
            return Cast::Dressed;
        }
        if let Some(row) = monster_models::lookup(&self.monsters, name) {
            return Cast::Rig(vec![(Shelf::Event, row)]);
        }
        if npc_look::look(entity)
            .is_some_and(|e| !matches!(e.appearance, npc_look::Appearance::Generic(_)))
        {
            return Cast::Dressed;
        }
        match model {
            Some(model) => Cast::NoRig(model),
            None if lsb_npcs::cast_bodiless(entity) => Cast::Bodiless,
            None => Cast::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rig(cast: Cast<'_>) -> Option<(Shelf, Option<u16>)> {
        match cast {
            Cast::Rig(rows) => rows.first().map(|(shelf, row)| (*shelf, row.model)),
            _ => None,
        }
    }

    /// The people testers saw as a blond Hume man have their own rig.
    #[test]
    fn event_cast_is_drawn_with_its_own_model() {
        let t = Tables::load().unwrap();
        // Iroha of the Rhapsodies opening.
        assert_eq!(
            rig(t.cast(0x0112_0236, "Iroha")),
            Some((Shelf::Npc, Some(2449)))
        );
        // The Moogle with the letter in Bastok, a Cardian of Port Windurst.
        assert_eq!(
            rig(t.cast(0x010e_a0c2, "Moogle")),
            Some((Shelf::Npc, Some(82)))
        );
        assert_eq!(
            rig(t.cast(0x010f_000f, "Ten of Clubs")),
            Some((Shelf::Npc, Some(252)))
        );
        // A door has no body, an unknown entity has none either.
        assert!(matches!(t.cast(0x010f_c032, "Oaken Door"), Cast::Bodiless));
        assert!(matches!(t.cast(0x01ff_ffff, "nobody"), Cast::Unknown));
    }

    /// Every model of the cast table has a rig, but for the ones whose files
    /// no export rule reads yet.
    #[test]
    fn cast_models_without_a_rig_are_the_known_ones() {
        let t = Tables::load().unwrap();
        let mut missing: Vec<u16> = world_core::lsb_npcs::cast_ids()
            .filter_map(world_core::lsb_npcs::cast_model)
            .filter(|m| t.rigs(*m).is_empty())
            .collect();
        missing.sort_unstable();
        missing.dedup();
        assert_eq!(missing, UNREAD);
    }
    /// Two rigs in one file (the Chebukki trio), a mesh past the bounds,
    /// no idle of its own and the like.
    const UNREAD: [u16; 25] = [
        33, 34, 36, 57, 322, 323, 324, 972, 996, 1443, 1444, 1445, 1551, 1584, 1619, 1658, 1711,
        1805, 2250, 2297, 2298, 2304, 2451, 2454, 2718,
    ];
}
