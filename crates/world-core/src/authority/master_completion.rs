//! Admission and completion evidence for master actions. A missing pending book
//! cancels a receipt; it never implies that an action completed.
use super::{Checkpoint, State};
use crate::{
    dragoon::MasterAction,
    pets::{Recipient, Target},
};

fn pending_books(
    real: crate::real_magic::State,
    dark: crate::dark_magic::State,
    magic: crate::magic::Magic,
    ranged: crate::ranged_weapon_skills::Channel,
    samurai: crate::samurai::State,
    pets: crate::pets::Field,
) -> Option<MasterAction> {
    let binding = |caster| {
        pets.cast_bindings()
            .find(|b| b.caster == caster)
            .map(|b| Target::Friendly(b.recipient))
    };
    if let Some(cast) = real.cast() {
        let target = binding(u32::MAX - 1).or_else(|| {
            cast.target.map(|o| Target::Enemy(o.npc_id())).or_else(|| {
                Some(Target::Friendly(
                    cast.friend.map_or(Recipient::Player, Recipient::Companion),
                ))
            })
        });
        return Some(MasterAction::Spell {
            spell: cast.spell,
            original_target: target,
        });
    }
    if let Some(cast) = dark.cast() {
        return Some(MasterAction::DarkSpell {
            spell: cast.spell,
            original_target: binding(u32::MAX - 3).or_else(|| cast.target.map(Target::Enemy)),
        });
    }
    if magic.casting.is_some() {
        return Some(MasterAction::PrototypeSpell {
            spell: magic.spell,
            original_target: Some(
                magic
                    .target
                    .map_or(Target::Friendly(Recipient::Player), |o| {
                        Target::Enemy(o.npc_id())
                    }),
            ),
        });
    }
    if let Some((id, spent)) = ranged.pending() {
        let payment = samurai.paid_payment();
        let target = binding(u32::MAX - 2);
        // A native projectile stores its actual paid target on the projectile
        // channel; the caller supplies that target below.
        return target.map(|target| MasterAction::WeaponSkill {
            id,
            target,
            paid_tp: payment.map_or(spent, |p| p.cost),
            effective_tp: payment.map_or(spent, |p| p.effective_tp),
        });
    }
    None
}

pub(super) fn pending(s: &State) -> Option<MasterAction> {
    pending_books(
        s.real_magic,
        s.dark_magic,
        s.magic,
        s.ranged_weapon_skill,
        s.samurai,
        s.pets,
    )
    .or_else(|| native_projectile(s.ranged_weapon_skill, s.samurai, s.projectile))
}
fn native_projectile(
    ranged: crate::ranged_weapon_skills::Channel,
    samurai: crate::samurai::State,
    projectile: crate::ranged_combat::State,
) -> Option<MasterAction> {
    let (id, spent) = ranged.pending()?;
    let shot = projectile.pending()?;
    let payment = samurai.paid_payment();
    Some(MasterAction::WeaponSkill {
        id,
        target: Target::Enemy(shot.target),
        paid_tp: payment.map_or(spent, |p| p.cost),
        effective_tp: payment.map_or(spent, |p| p.effective_tp),
    })
}
pub(super) fn admitted(s: &mut State, before: Option<MasterAction>) {
    if before.is_none() && s.career.main() == Some(crate::jobs::Job::Dragoon) {
        if let Some(action) = pending(s) {
            s.dragoon.capture_master(s.pets.player(), action);
        }
    }
    reconcile(s);
}
pub(super) fn reconcile(s: &mut State) {
    if s.dragoon
        .master()
        .is_some_and(|r| Some(r.action) != pending(s))
    {
        s.dragoon.cancel_master();
    }
}
pub(super) fn instant_weapon_skill(
    s: &mut State,
    id: crate::weapon_skills::Id,
    target: Target,
    paid_tp: u16,
    effective_tp: u16,
) -> Result<(), String> {
    if s.career.main() != Some(crate::jobs::Job::Dragoon) {
        return Ok(());
    }
    reconcile(s);
    let action = MasterAction::WeaponSkill {
        id,
        target,
        paid_tp,
        effective_tp,
    };
    s.dragoon.capture_master(s.pets.player(), action);
    super::wyvern_actions::master_completed(s, action)
}
pub(super) fn validate_checkpoint(cp: &Checkpoint) -> Result<(), String> {
    let pending = pending_books(
        cp.real_magic,
        cp.dark_magic,
        cp.magic,
        cp.ranged_weapon_skill,
        cp.samurai,
        cp.pets,
    )
    .or_else(|| native_projectile(cp.ranged_weapon_skill, cp.samurai, cp.projectile));
    if cp
        .dragoon
        .master()
        .is_some_and(|r| Some(r.action) != pending)
    {
        return Err("Dragoon master receipt does not match the paid pending action".into());
    }
    Ok(())
}
