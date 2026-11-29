//! Checked mixed native ownership. Domain records alone admit no new gameplay.
//! Existing formation and ambient lanes retain their own bytes and authority.
use crate::{
    ambient_combat::Roster,
    area::{Definition, Role},
    area_combat::Population,
    battle_group::Group,
    dagger_study::Study,
    enemies::Reference,
    jobs::Career,
    poison::Poison,
    practice::{Opponent, Outcome, Round},
};
use std::sync::Arc;

pub const MAX_NATIVE: usize = 128;
pub const MAX_OVERFLOW: usize = 127;
pub const RECORD_SIZE: usize = 10304;
const HEADER: usize = 64;
const ROW: usize = 80;
pub const SOURCE: &str = "FFXI_NATIVE_OWNERS 1\nrecord FFXINOWN revision1 header64 root80 overflow127x80 extent10304 reservedzero unused-allzero\npolicy world-owned-used-history actual-native-reference parked-player-work-none exact-target-poison\npolicy practice-only-player-owner root-iff-formation-focus-outside ordinary-overflow actor-order no-duplicate union128-including-terminal\npolicy canonical-order practice parked-root Group-saved-slots ambient-saved-slots overflow-actor-order\npolicy explicit-focus-exchange-only one-paid-player-recovery no-tick no-rearm no-reward no-legacy-lane-migration\nscope standalone-domain-only all-runtime-composites-save-admission-Horde-Charm-return-unfinished\n";
pub fn identity() -> u64 {
    crate::area::fingerprint(SOURCE.as_bytes())
}
pub fn validate_definition() -> Result<(), String> {
    if RECORD_SIZE != HEADER + ROW * (MAX_OVERFLOW + 1) {
        return Err("Invalid native owner domain extent".into());
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Body {
    pub round: Round,
    pub poison: Poison,
}
impl Body {
    pub fn actor(self) -> u32 {
        self.round.opponent.npc_id()
    }
    fn validate(self, parked: bool) -> Result<(), String> {
        self.round
            .validate_for_cap(crate::resources::MAX_RESOURCE)?;
        if !matches!(self.round.opponent, Opponent::Area(_))
            || self.round.enemy_reference().is_none()
        {
            return Err("Native owner lacks its actual native definition".into());
        }
        if parked {
            let mut expected = self.round;
            expected.park_player();
            if expected != self.round {
                return Err("Parked native owner contains player work".into());
            }
        }
        Poison::decode_with_area(&self.poison.encode(), true)?;
        if self
            .poison
            .effect()
            .is_some_and(|e| !self.round.active() || e.target != self.round.opponent)
        {
            return Err("Native owner poison belongs to another or terminal body".into());
        }
        Ok(())
    }
    fn parked(mut self) -> Self {
        self.round.park_player();
        self
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Practice,
    FormationPrimary,
    FormationOther(u8),
    AmbientLegacy(u8),
    AmbientOverflow(u8),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnedBody {
    pub owner: Owner,
    pub body: Body,
}
#[derive(Clone, Copy)]
pub struct View<'a> {
    pub primary: Option<Round>,
    pub poison: Poison,
    pub group: &'a Group,
    pub ambient: &'a Roster,
}
/// Loaded content and the already derived full resource cap are authoritative.
/// Geometry/access admission and Control poison exclusion remain distinct
/// caller checks; this context never creates a body or an effect life.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub view: View<'a>,
    pub career: Career,
    pub area: &'a Definition,
    pub population: Population,
    pub hp: u16,
    pub hp_cap: u16,
    pub study: Study,
    pub lease_actors: [Option<u32>; 2],
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Data {
    world: Option<(u64, u64)>,
    root: Option<Body>,
    overflow: Vec<Body>,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Owners {
    data: Arc<Data>,
}

fn ordinary(actor: u32) -> Result<bool, String> {
    crate::enemies::builtin()?.actor(actor)?;
    Ok(!crate::battle_group::scripted_actor(actor)?
        && actor != crate::puppetmaster_trial::MENTOR_ACTOR
        && !crate::jobs::Job::ALL
            .into_iter()
            .any(|job| crate::limit_break::stars::maat_actor(job) == actor))
}
fn write_row(bytes: &mut [u8], body: Body) {
    bytes[..32].copy_from_slice(&Round::encode_saved(Some(body.round)));
    bytes[32..48].copy_from_slice(&body.round.enemy_reference().unwrap().encode());
    bytes[48..80].copy_from_slice(&body.poison.encode());
}
fn read_row(bytes: &[u8], career: Career) -> Result<Body, String> {
    let reference = Reference::decode(&bytes[32..48])?.ok_or("Missing native owner reference")?;
    let round = Round::decode_saved_with_definition(
        &bytes[..32],
        crate::resources::MAX_RESOURCE,
        true,
        false,
        true,
        Some(reference),
    )?
    .ok_or("Missing native owner body")?;
    round.validate_career(career)?;
    let body = Body {
        round,
        poison: Poison::decode_with_area(&bytes[48..80], true)?,
    };
    body.validate(true)?;
    Ok(body)
}

impl Owners {
    pub fn used(&self) -> bool {
        self.data.world.is_some()
    }
    pub fn world(&self) -> Option<(u64, u64)> {
        self.data.world
    }
    pub fn root(&self) -> Option<Body> {
        self.data.root
    }
    pub fn overflow(&self) -> &[Body] {
        &self.data.overflow
    }
    pub fn is_empty(&self) -> bool {
        self.data.root.is_none() && self.data.overflow.is_empty()
    }
    fn canonical(&self) -> Result<(), String> {
        if !self.used() {
            return if self.is_empty() {
                Ok(())
            } else {
                Err("Native owners lack world history".into())
            };
        }
        if self.world().is_some_and(|(s, p)| s == 0 || p == 0)
            || self.data.overflow.len() > MAX_OVERFLOW
        {
            return Err("Invalid native owner world or extent".into());
        }
        if let Some(root) = self.root() {
            root.validate(true)?;
        }
        let mut previous = 0;
        for body in self.overflow() {
            body.validate(true)?;
            if body.actor() <= previous || !ordinary(body.actor())? {
                return Err("Overflow native rows are not sorted unique ordinary bodies".into());
            }
            if self.root().is_some_and(|r| r.actor() == body.actor()) {
                return Err("Native root duplicates an overflow body".into());
            }
            previous = body.actor();
        }
        Ok(())
    }
    fn bind(&mut self, world: (u64, u64)) -> Result<(), String> {
        if world.0 == 0 || world.1 == 0 || self.world().is_some_and(|w| w != world) {
            return Err("Native owner world differs from retained history".into());
        }
        Arc::make_mut(&mut self.data).world = Some(world);
        Ok(())
    }
    pub fn formation_primary(
        &self,
        primary: Option<Round>,
        group: &Group,
    ) -> Result<Option<Round>, String> {
        self.canonical()?;
        if !group.active() {
            return if self.root().is_none() {
                Ok(None)
            } else {
                Err("Parked formation root without its formation".into())
            };
        }
        let actual = primary.ok_or("Active formation lacks the player owner")?;
        if group.member(actual.opponent.npc_id())? {
            if self.root().is_some() {
                return Err("Formation root duplicates actual player focus".into());
            }
            return Ok(Some(actual));
        }
        let root = self
            .root()
            .ok_or("Outsider focus lacks its parked formation root")?;
        if !group.member(root.actor())? {
            return Err("Parked formation primary is not a formation member".into());
        }
        Ok(Some(root.round))
    }
    pub fn formation_rounds(
        &self,
        primary: Option<Round>,
        group: &Group,
    ) -> Result<[Option<Round>; crate::battle_group::MAX_OTHERS + 1], String> {
        let logical = self.formation_primary(primary, group)?;
        Ok(group.rounds(logical))
    }
    /// Complete occupied union, retaining predecessor relative slot/RNG order.
    /// Caller may retain the original sparse projection for the absent path.
    pub fn project(&self, view: View<'_>) -> Result<Vec<OwnedBody>, String> {
        self.formation_primary(view.primary, view.group)?;
        if self
            .world()
            .zip(view.ambient.world())
            .is_some_and(|(a, b)| a != b)
        {
            return Err("Native and legacy ambient world histories differ".into());
        }
        if !self.is_empty() {
            if let Some(primary) = view.primary {
                if !view.group.member(primary.opponent.npc_id())?
                    && !ordinary(primary.opponent.npc_id())?
                {
                    return Err("Outside formation focus is not an ordinary native body".into());
                }
            }
        }
        let mut bodies = Vec::with_capacity(MAX_NATIVE);
        if let Some(round) = view.primary {
            bodies.push(OwnedBody {
                owner: Owner::Practice,
                body: Body {
                    round,
                    poison: view.poison,
                },
            });
        } else if view.poison != Poison::default() {
            return Err("Poison without actual player focus".into());
        }
        if let Some(body) = self.root() {
            bodies.push(OwnedBody {
                owner: Owner::FormationPrimary,
                body,
            });
        }
        for slot in 0..crate::battle_group::MAX_OTHERS {
            if let Some((round, poison)) = view.group.secondary_body(slot) {
                if !view.group.active() || !view.group.member(round.opponent.npc_id())? {
                    return Err("Unowned body in formation lane".into());
                }
                bodies.push(OwnedBody {
                    owner: Owner::FormationOther(slot as u8),
                    body: Body { round, poison },
                });
            }
        }
        for slot in 0..crate::ambient_combat::MAX_OTHERS {
            if let Some((round, poison)) = view.ambient.body(slot) {
                if !ordinary(round.opponent.npc_id())? {
                    return Err("Nonordinary body in legacy ambient lane".into());
                }
                bodies.push(OwnedBody {
                    owner: Owner::AmbientLegacy(slot as u8),
                    body: Body { round, poison },
                });
            }
        }
        for (slot, body) in self.overflow().iter().copied().enumerate() {
            bodies.push(OwnedBody {
                owner: Owner::AmbientOverflow(slot as u8),
                body,
            });
        }
        if bodies.len() > MAX_NATIVE {
            return Err("Complete native owner union exceeds 128 bodies".into());
        }
        for (i, owned) in bodies.iter().enumerate() {
            owned.body.validate(owned.owner != Owner::Practice)?;
            if bodies[..i]
                .iter()
                .any(|old| old.body.actor() == owned.body.actor())
            {
                return Err("Native actor has duplicate actual owners".into());
            }
        }
        Ok(bodies)
    }
    pub fn lookup(&self, view: View<'_>, actor: u32) -> Result<Option<OwnedBody>, String> {
        Ok(self
            .project(view)?
            .into_iter()
            .find(|b| b.body.actor() == actor))
    }
    pub fn insert(
        &mut self,
        body: Body,
        world: (u64, u64),
        view: View<'_>,
    ) -> Result<bool, String> {
        let old = self.project(view)?;
        body.validate(true)?;
        if !ordinary(body.actor())? {
            return Err("Overflow admission requires an ordinary native body".into());
        }
        if self.world().is_some_and(|w| w != world)
            || view.ambient.world().is_some_and(|w| w != world)
            || view.group.scene()?.is_some_and(|s| s != world.0)
            || world.0 == 0
            || world.1 == 0
        {
            return Err("Native admission differs from retained world".into());
        }
        if old.iter().any(|r| r.body.actor() == body.actor()) {
            return Ok(false);
        }
        if old.len() == MAX_NATIVE || self.overflow().len() == MAX_OVERFLOW {
            return Err("Complete native owner capacity exhausted".into());
        }
        let mut next = self.clone();
        next.bind(world)?;
        let rows = &mut Arc::make_mut(&mut next.data).overflow;
        rows.push(body);
        rows.sort_by_key(|r| r.actor());
        next.project(view)?;
        *self = next;
        Ok(true)
    }
    /// Only overflow owners are removed here. A logical formation root is
    /// consumed by the formation lifecycle/explicit focus transaction.
    pub fn retire(&mut self, actor: u32) -> bool {
        let Some(at) = self.overflow().iter().position(|r| r.actor() == actor) else {
            return false;
        };
        Arc::make_mut(&mut self.data).overflow.remove(at);
        true
    }
    pub fn depart(&mut self) {
        let data = Arc::make_mut(&mut self.data);
        data.root = None;
        data.overflow.clear();
    }
    #[allow(clippy::too_many_arguments)]
    pub fn store(
        &mut self,
        primary: &mut Option<Round>,
        poison: &mut Poison,
        group: &mut Group,
        ambient: &mut Roster,
        owner: Owner,
        body: Body,
    ) -> Result<(), String> {
        let old = self
            .project(View {
                primary: *primary,
                poison: *poison,
                group,
                ambient,
            })?
            .into_iter()
            .find(|b| b.owner == owner)
            .ok_or("Missing native writeback owner")?;
        body.validate(owner != Owner::Practice)?;
        if old.body.round.opponent != body.round.opponent
            || old.body.round.enemy_reference() != body.round.enemy_reference()
            || !old.body.round.active() && old.body.round.outcome != body.round.outcome
        {
            return Err("Native writeback changes its actual life".into());
        }
        let mut next = self.clone();
        let mut p = *primary;
        let mut q = *poison;
        let mut g = *group;
        let mut a = *ambient;
        match owner {
            Owner::Practice => {
                p = Some(body.round);
                q = body.poison;
            }
            Owner::FormationPrimary => Arc::make_mut(&mut next.data).root = Some(body),
            Owner::FormationOther(slot) => {
                g.store_secondary_body(slot.into(), body.round, body.poison)?
            }
            Owner::AmbientLegacy(slot) => a.store_body(slot.into(), body.round, body.poison)?,
            Owner::AmbientOverflow(slot) => {
                *Arc::make_mut(&mut next.data)
                    .overflow
                    .get_mut(usize::from(slot))
                    .ok_or("Missing overflow owner")? = body;
            }
        }
        next.project(View {
            primary: p,
            poison: q,
            group: &g,
            ambient: &a,
        })?;
        *self = next;
        *primary = p;
        *poison = q;
        *group = g;
        *ambient = a;
        Ok(())
    }
    /// Atomic exchange between existing bodies only. It never creates native
    /// HP, rewards, counters, spell receipts or a second player recovery.
    #[allow(clippy::too_many_arguments)]
    pub fn focus(
        &mut self,
        primary: &mut Option<Round>,
        poison: &mut Poison,
        group: &mut Group,
        ambient: &mut Roster,
        target: u32,
        world: (u64, u64),
    ) -> Result<bool, String> {
        let bodies = self.project(View {
            primary: *primary,
            poison: *poison,
            group,
            ambient,
        })?;
        let Some(old) = primary.filter(|r| r.active()) else {
            return Ok(false);
        };
        if old.opponent.npc_id() == target {
            return Ok(false);
        }
        if old.player_swing.is_some() {
            return Ok(false);
        }
        let Some(target_body) = bodies
            .into_iter()
            .find(|b| b.body.actor() == target && b.body.round.active())
        else {
            return Ok(false);
        };
        if self.world().is_some_and(|w| w != world)
            || ambient.world().is_some_and(|w| w != world)
            || group.scene()?.is_some_and(|s| s != world.0)
        {
            return Err("Native focus differs from the real world history".into());
        }
        let mut next = self.clone();
        let mut p = old;
        let mut q = *poison;
        let mut g = *group;
        let mut a = *ambient;
        let old_group = g.member(old.opponent.npc_id())?;
        let target_group = g.member(target)?;
        if old_group && target_group {
            if !g.switch(&mut p, &mut q, target) {
                return Ok(false);
            }
        } else if target_group {
            let root = Arc::make_mut(&mut next.data)
                .root
                .take()
                .ok_or("Missing parked formation root")?;
            let old_body = Body {
                round: old,
                poison: q,
            }
            .parked();
            let rows = &mut Arc::make_mut(&mut next.data).overflow;
            if rows.len() == MAX_OVERFLOW {
                return Err("Native focus return capacity exhausted".into());
            }
            rows.push(old_body);
            rows.sort_by_key(|r| r.actor());
            p = root.round;
            p.carry_player_from(old);
            q = root.poison;
            if target != root.actor() && !g.switch(&mut p, &mut q, target) {
                return Err("Formation target could not receive actual player focus".into());
            }
        } else {
            let selected = match target_body.owner {
                Owner::AmbientLegacy(_) => {
                    let (round, poison) = a.take_body(target).ok_or("Missing legacy focus body")?;
                    Body { round, poison }
                }
                Owner::AmbientOverflow(_) => {
                    let body = target_body.body;
                    if !next.retire(target) {
                        return Err("Missing overflow focus body".into());
                    }
                    body
                }
                _ => return Err("Ordinary focus has a formation owner".into()),
            };
            let previous = Body {
                round: old,
                poison: q,
            }
            .parked();
            if old_group {
                if next.root().is_some() {
                    return Err("Duplicate parked formation root".into());
                }
                Arc::make_mut(&mut next.data).root = Some(previous);
            } else {
                match target_body.owner {
                    Owner::AmbientLegacy(_) => {
                        a.insert(previous.round, previous.poison, world)?;
                    }
                    Owner::AmbientOverflow(_) => {
                        let rows = &mut Arc::make_mut(&mut next.data).overflow;
                        rows.push(previous);
                        rows.sort_by_key(|r| r.actor());
                    }
                    _ => unreachable!(),
                }
            }
            p = selected.round;
            p.carry_player_from(old);
            q = selected.poison;
        }
        if next.data != self.data {
            next.bind(world)?;
        }
        next.project(View {
            primary: Some(p),
            poison: q,
            group: &g,
            ambient: &a,
        })?;
        *self = next;
        *primary = Some(p);
        *poison = q;
        *group = g;
        *ambient = a;
        Ok(true)
    }
    /// Promote an existing active body after the caller settles an ordinary
    /// player's terminal focus. This never rewards, ticks, rearms or creates a
    /// body. Target-local clocks and Poison travel with the selected life;
    /// the sole player's paid recovery travels from the settled old focus.
    pub fn advance_primary(
        &mut self,
        primary: &mut Option<Round>,
        poison: &mut Poison,
        group: &mut Group,
        ambient: &mut Roster,
    ) -> Result<bool, String> {
        if !self.used() {
            return Err("Native primary advancement requires its used policy".into());
        }
        let old = primary.ok_or("Native primary advancement lacks its settled old focus")?;
        if !matches!(old.outcome, Outcome::Won | Outcome::Stopped)
            || group.member(old.opponent.npc_id())?
            || !ordinary(old.opponent.npc_id())?
        {
            return Err("Only a settled ordinary Won or Stopped focus can advance".into());
        }
        // A real terminal transition may precede its final Wasp cleanup. Do
        // not let reconciliation conceal a differently targeted/corrupt effect,
        // and keep the caller unchanged when no active successor exists.
        Poison::decode_with_area(&poison.encode(), true)?;
        if poison
            .effect()
            .is_some_and(|effect| effect.target != old.opponent)
        {
            return Err("Settled ordinary Poison belongs to another target".into());
        }
        let mut q = *poison;
        q.reconcile(Some(old));
        let candidates = self.project(View {
            primary: Some(old),
            poison: q,
            group,
            ambient,
        })?;
        let Some(selected) = candidates
            .into_iter()
            .find(|row| row.owner != Owner::Practice && row.body.round.active())
        else {
            return Ok(false);
        };
        let mut next = self.clone();
        let mut a = *ambient;
        let selected_body = match selected.owner {
            Owner::FormationPrimary => Arc::make_mut(&mut next.data)
                .root
                .take()
                .ok_or("Missing actual parked formation successor")?,
            Owner::FormationOther(_) => {
                return Err(
                    "Settle and promote the logical formation root before ordinary advancement"
                        .into(),
                );
            }
            Owner::AmbientLegacy(_) => {
                let (round, poison) = a
                    .take_body(selected.body.actor())
                    .ok_or("Missing actual legacy ambient successor")?;
                Body { round, poison }
            }
            Owner::AmbientOverflow(_) => {
                if !next.retire(selected.body.actor()) {
                    return Err("Missing actual overflow successor".into());
                }
                selected.body
            }
            Owner::Practice => {
                return Err("Native successor aliases the settled player focus".into())
            }
        };
        let mut round = selected_body.round;
        round.carry_player_from(old);
        q = selected_body.poison;
        q.reconcile(Some(round));
        next.project(View {
            primary: Some(round),
            poison: q,
            group,
            ambient: &a,
        })?;
        *self = next;
        *primary = Some(round);
        *poison = q;
        *ambient = a;
        Ok(true)
    }

    /// Stage a real formation operation (phase, promotion or synchronization)
    /// against its logical primary/Poison. An outsider's actual player work is
    /// never substituted. The caller retains exact formation context validation
    /// and settles real rewards/population before terminal promotion.
    pub fn formation_transition<T>(
        &mut self,
        primary: &mut Option<Round>,
        poison: &mut Poison,
        group: &mut Group,
        ambient: &Roster,
        operation: impl FnOnce(&mut Group, &mut Round, &mut Poison) -> Result<T, String>,
    ) -> Result<T, String> {
        self.project(View {
            primary: *primary,
            poison: *poison,
            group,
            ambient,
        })?;
        let mut logical = self
            .formation_primary(*primary, group)?
            .ok_or("No logical formation primary")?;
        let parked = self.root().is_some();
        let mut q = self.root().map_or(*poison, |r| r.poison);
        let mut next = self.clone();
        let mut g = *group;
        let result = operation(&mut g, &mut logical, &mut q)?;
        let mut actual = *primary;
        let mut actual_poison = *poison;
        if parked {
            Arc::make_mut(&mut next.data).root = g.active().then_some(Body {
                round: logical,
                poison: q,
            });
        } else {
            actual = Some(logical);
            actual_poison = q;
        }
        next.project(View {
            primary: actual,
            poison: actual_poison,
            group: &g,
            ambient,
        })?;
        *self = next;
        *primary = actual;
        *poison = actual_poison;
        *group = g;
        Ok(result)
    }

    /// Shared HP/explicit global withdrawal only. An ordinary focus's individual
    /// Stopped outcome must not stop a parked formation or unrelated peers.
    pub fn synchronize(
        &mut self,
        career: Career,
        hp: u16,
        stop: Option<Outcome>,
    ) -> Result<(), String> {
        self.canonical()?;
        if hp > crate::resources::MAX_RESOURCE
            || stop.is_some_and(|o| !matches!(o, Outcome::Stopped | Outcome::Lost))
            || stop == Some(Outcome::Lost) && hp != 0
            || stop == Some(Outcome::Stopped) && hp == 0
        {
            return Err("Invalid shared native synchronization cause/HP".into());
        }
        let mut next = self.clone();
        let data = Arc::make_mut(&mut next.data);
        for body in data.root.iter_mut().chain(data.overflow.iter_mut()) {
            if body.round.active() {
                body.round.sync_character(career, hp)?;
                if let Some(outcome) = stop {
                    body.round.finish(outcome);
                }
            }
            body.poison.reconcile(Some(body.round));
        }
        next.canonical()?;
        *self = next;
        Ok(())
    }
    /// Tick only this record's target-local Wasp work; original lanes have their
    /// own once-per-frame ticks. Returns actual positive HP packets and wins.
    pub fn poison_ticks(&mut self) -> Vec<(Owner, Opponent, u16, Option<Round>)> {
        let data = Arc::make_mut(&mut self.data);
        let mut events = Vec::new();
        let rows = data
            .root
            .iter_mut()
            .map(|b| (Owner::FormationPrimary, b))
            .chain(
                data.overflow
                    .iter_mut()
                    .enumerate()
                    .map(|(i, b)| (Owner::AmbientOverflow(i as u8), b)),
            );
        for (owner, body) in rows {
            body.poison.reconcile(Some(body.round));
            if let Some((opponent, amount)) = body.poison.tick() {
                if let Some(actual) = body.round.poison(amount) {
                    if actual > 0 {
                        events.push((
                            owner,
                            opponent,
                            actual,
                            (body.round.outcome == Outcome::Won).then_some(body.round),
                        ));
                    }
                }
            }
            body.poison.reconcile(Some(body.round));
        }
        events
    }
    pub fn validate(&self, context: Context<'_>) -> Result<(), String> {
        let view = context.view;
        let bodies = self.project(view)?;
        let world = (context.area.binding().scene, context.area.identity());
        if self.world().is_some_and(|w| w != world)
            || view.ambient.world().is_some_and(|w| w != world)
            || context.hp_cap == 0
            || context.hp_cap > crate::resources::MAX_RESOURCE
            || context.hp > context.hp_cap
        {
            return Err("Native owners differ from actual world or resource cap".into());
        }
        context
            .career
            .validate(crate::job_content::rules_for(context.career)?)?;
        if !context.career.encounters_enabled() && !bodies.is_empty() {
            return Err("Native ownership requires the actual encounter career".into());
        }
        crate::enemies::builtin()?.validate_area(context.area)?;
        context.population.validate_definition(context.area, None)?;
        let logical = self.formation_primary(view.primary, view.group)?;
        view.group.validate_owned_for_cap(
            logical,
            context.career,
            world.0,
            world.1,
            &context.population,
            context.hp_cap,
        )?;
        for owned in bodies {
            let body = owned.body;
            let actor = context
                .area
                .actor(body.actor())
                .filter(|a| a.role == Role::Hostile)
                .ok_or("Native owner is not an actual loaded hostile")?;
            if context.lease_actors.contains(&Some(actor.id)) {
                return Err("Native combat body aliases an actual pet lease".into());
            }
            body.round.validate_for_cap(context.hp_cap)?;
            body.round.validate_career(context.career)?;
            context.population.validate(world.1, Some(body.round))?;
            if body.round.active() && body.round.player_hp != context.hp {
                return Err("Native owners disagree about shared player HP".into());
            }
            body.poison
                .validate_context(context.study, Some(body.round))?;
        }
        Ok(())
    }
    /// The expanded Control view supplies the actual cross-lane poison
    /// exclusion. No legacy-only Field can silently stand in for that view.
    pub fn validate_poison_with(
        &self,
        view: View<'_>,
        mut exclusion: impl FnMut(Poison) -> Result<(), String>,
    ) -> Result<(), String> {
        for owned in self.project(view)? {
            exclusion(owned.body.poison)?;
        }
        Ok(())
    }
    pub fn encode(&self) -> Result<[u8; RECORD_SIZE], String> {
        validate_definition()?;
        self.canonical()?;
        let mut bytes = [0; RECORD_SIZE];
        let Some((scene, population)) = self.world() else {
            return Ok(bytes);
        };
        bytes[..8].copy_from_slice(b"FFXINOWN");
        bytes[8..12].copy_from_slice(&1u32.to_le_bytes());
        bytes[12..14].copy_from_slice(&(self.overflow().len() as u16).to_le_bytes());
        bytes[14..16].copy_from_slice(&1u16.to_le_bytes());
        bytes[16..24].copy_from_slice(&identity().to_le_bytes());
        bytes[24..32].copy_from_slice(&scene.to_le_bytes());
        bytes[32..40].copy_from_slice(&population.to_le_bytes());
        if let Some(root) = self.root() {
            bytes[40] = 1;
            write_row(&mut bytes[HEADER..HEADER + ROW], root);
        }
        for (i, body) in self.overflow().iter().copied().enumerate() {
            write_row(
                &mut bytes[HEADER + ROW + i * ROW..HEADER + ROW + (i + 1) * ROW],
                body,
            );
        }
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8], career: Career) -> Result<Self, String> {
        if bytes.len() != RECORD_SIZE {
            return Err("Invalid native owner record extent".into());
        }
        if bytes.iter().all(|b| *b == 0) {
            return Ok(Self::default());
        }
        let count = usize::from(u16::from_le_bytes(bytes[12..14].try_into().unwrap()));
        if &bytes[..8] != b"FFXINOWN"
            || bytes[8..12] != 1u32.to_le_bytes()
            || bytes[14..16] != 1u16.to_le_bytes()
            || count > MAX_OVERFLOW
            || u64::from_le_bytes(bytes[16..24].try_into().unwrap()) != identity()
            || bytes[40] > 1
            || bytes[41..HEADER].iter().any(|b| *b != 0)
            || bytes[HEADER + ROW + count * ROW..].iter().any(|b| *b != 0)
            || bytes[40] == 0 && bytes[HEADER..HEADER + ROW].iter().any(|b| *b != 0)
        {
            return Err("Unknown or noncanonical native owner record".into());
        }
        career.validate(crate::job_content::rules_for(career)?)?;
        if !career.encounters_enabled() {
            return Err("Native owner history requires encounter career".into());
        }
        let root = (bytes[40] == 1)
            .then(|| read_row(&bytes[HEADER..HEADER + ROW], career))
            .transpose()?;
        let mut overflow = Vec::with_capacity(count);
        for i in 0..count {
            overflow.push(read_row(
                &bytes[HEADER + ROW + i * ROW..HEADER + ROW + (i + 1) * ROW],
                career,
            )?);
        }
        let result = Self {
            data: Arc::new(Data {
                world: Some((
                    u64::from_le_bytes(bytes[24..32].try_into().unwrap()),
                    u64::from_le_bytes(bytes[32..40].try_into().unwrap()),
                )),
                root,
                overflow,
            }),
        };
        result.canonical()?;
        if result.encode()?.as_slice() != bytes {
            return Err("Noncanonical native owner bytes".into());
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod lifecycle_tests;
