//! Authored local passages through the owned static door panels. This uses the
//! existing examine-to-pass convention; animated doors remain presentation work.
use super::{
    super::{Mission, Progress, GUARDIAN_DOOR, PRELATE_DOOR},
    TEMPLE,
};
use glam::Vec3;
pub const GUARDIAN_RETURN: u32 = 0x0109f1d1;
pub const PRELATE_RETURN: u32 = 0x0109f1d2;
#[derive(Clone, Copy, Debug)]
pub struct Door {
    pub front: u32,
    pub back: u32,
    pub panel_x: f32,
    pub floor: f32,
    pub outside: Vec3,
    pub inside: Vec3,
}
pub const DOORS: [Door; 2] = [
    Door {
        front: GUARDIAN_DOOR,
        back: GUARDIAN_RETURN,
        panel_x: -59.,
        floor: 0.,
        outside: Vec3::new(-57., 0., -100.),
        inside: Vec3::new(-63., 0.11, -100.),
    },
    Door {
        front: PRELATE_DOOR,
        back: PRELATE_RETURN,
        panel_x: -62.5,
        floor: 9.,
        outside: Vec3::new(-60.8, 8.94, -100.),
        inside: Vec3::new(-64.5, 9., -100.),
    },
];
pub fn door(scene: u64, actor: u32) -> Option<Door> {
    (scene == TEMPLE)
        .then(|| {
            DOORS
                .into_iter()
                .find(|d| d.front == actor || d.back == actor)
        })
        .flatten()
}
impl Door {
    pub fn destination(self, actor: u32) -> Vec3 {
        if actor == self.front {
            self.inside
        } else {
            self.outside
        }
    }
    pub fn anchor(self, actor: u32) -> Vec3 {
        (if actor == self.front {
            self.outside
        } else {
            self.inside
        }) + Vec3::new(0., 0., -1.2)
    }
    /// Close only the open aperture in the baked collision, not the adjacent
    /// stairs or another floor. The owned static visual panel remains visible.
    pub fn panels(self) -> [[[f32; 3]; 3]; 2] {
        let a = [self.panel_x, self.floor - 0.2, -102.05];
        let b = [self.panel_x, self.floor + 3.9, -102.05];
        let c = [self.panel_x, self.floor + 3.9, -97.95];
        let d = [self.panel_x, self.floor - 0.2, -97.95];
        [[a, b, c], [a, c, d]]
    }
}
pub fn destination(
    progress: Progress,
    scene: u64,
    actor: u32,
) -> Option<Result<Vec3, &'static str>> {
    let d = door(scene, actor)?;
    if actor == d.back {
        return Some(Ok(d.outside));
    }
    let permitted = progress.completed(Mission::Lightbringer)
        || progress.active() == Some(Mission::Lightbringer)
            && progress.stage() >= if actor == GUARDIAN_DOOR { 5 } else { 6 };
    Some(if permitted {
        Ok(d.inside)
    } else {
        Err(if actor == GUARDIAN_DOOR {
            "Defeat the Temple Guardian and examine its door."
        } else {
            "Follow Rahal's instructions and bring a Prelate Key to this door."
        })
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        collision::{CollisionWorld, Player},
        interaction::{Conversation, Npc},
    };
    use glam::Vec2;
    #[test]
    fn closed_panels_block_both_walk_directions_but_each_latch_is_reachable() {
        for d in DOORS {
            let y = d.floor;
            let mut triangles = vec![
                [[-90., y, -104.], [-40., y, -104.], [-40., y, -96.]],
                [[-90., y, -104.], [-40., y, -96.], [-90., y, -96.]],
            ];
            triangles.extend(d.panels());
            let world = CollisionWorld::new(triangles);
            for actor in [d.front, d.back] {
                let start = d.anchor(actor).with_z(-100.).with_y(y);
                let npc = Npc {
                    id: actor,
                    name: "Door".into(),
                    position: d.anchor(actor).with_y(y),
                    pages: vec!["Examine".into()],
                };
                assert_eq!(
                    Conversation::nearest(&world, start, &[npc]).unwrap().id,
                    actor
                );
                let mut p = Player::new(start);
                let input = if actor == d.front {
                    Vec2::NEG_X
                } else {
                    Vec2::X
                };
                for _ in 0..120 {
                    p.tick(&world, input, 0., 1. / 60.);
                }
                assert_eq!(p.position.x > d.panel_x, actor == d.front);
                assert!(world.can_stand(d.destination(actor).with_y(y), 0.3));
                assert_eq!(
                    destination(Progress::default(), TEMPLE, d.back),
                    Some(Ok(d.outside))
                );
                assert!(destination(Progress::default(), TEMPLE, d.front)
                    .unwrap()
                    .is_err());
                assert!(door(super::super::YHOATOR, actor).is_none());
            }
        }
    }
}
