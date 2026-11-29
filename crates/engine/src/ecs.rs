//! A minimal, allocation-friendly entity component system.
//!
//! Phase 0 ships just enough to hold renderable entities: dense component
//! storage keyed by `Entity`, with a generation counter so dead entities are
//! detected. This grows into the archetype storage used for zone-scale
//! populations (hundreds of mobs + effect particles) in Phase 3.

use std::collections::HashMap;
use std::marker::PhantomData;

/// Handle to an entity: index into the living slot list + generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Entity {
    index: u32,
    generation: u32,
}

/// Per-entity slot tracking liveness and component storages.
struct Slot {
    generation: u32,
    alive: bool,
}

#[derive(Default)]
pub struct World {
    slots: Vec<Slot>,
    free_list: Vec<u32>,
    stores: HashMap<std::any::TypeId, Box<dyn Storage>>,
}

/// Type-erased component storage.
trait Storage {
    fn remove(&mut self, index: u32);
    fn as_any(&self) -> &dyn std::any::Any;
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any;
}

/// Concrete storage for component type `T`.
struct ComponentStore<T> {
    map: HashMap<u32, T>,
    _marker: PhantomData<T>,
}

impl<T: 'static> Storage for ComponentStore<T> {
    fn remove(&mut self, index: u32) {
        self.map.remove(&index);
    }
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn spawn(&mut self) -> Entity {
        if let Some(index) = self.free_list.pop() {
            let slot = &mut self.slots[index as usize];
            slot.alive = true;
            Entity {
                index,
                generation: slot.generation,
            }
        } else {
            let index = self.slots.len() as u32;
            self.slots.push(Slot {
                generation: 0,
                alive: true,
            });
            Entity {
                index,
                generation: 0,
            }
        }
    }

    pub fn despawn(&mut self, entity: Entity) {
        if !self.is_alive(entity) {
            return;
        }
        self.slots[entity.index as usize].alive = false;
        self.slots[entity.index as usize].generation += 1;
        for store in self.stores.values_mut() {
            store.remove(entity.index);
        }
        self.free_list.push(entity.index);
    }

    pub fn is_alive(&self, entity: Entity) -> bool {
        self.slots
            .get(entity.index as usize)
            .is_some_and(|s| s.alive && s.generation == entity.generation)
    }

    pub fn insert<T: 'static>(&mut self, entity: Entity, component: T) {
        assert!(self.is_alive(entity), "insert on dead entity");
        let index = entity.index;
        let store = self.store_mut::<T>();
        store.map.insert(index, component);
    }

    pub fn get<T: 'static>(&self, entity: Entity) -> Option<&T> {
        if !self.is_alive(entity) {
            return None;
        }
        self.store::<T>()?.map.get(&entity.index)
    }

    pub fn get_mut<T: 'static>(&mut self, entity: Entity) -> Option<&mut T> {
        if !self.is_alive(entity) {
            return None;
        }
        let index = entity.index;
        self.store_mut::<T>().map.get_mut(&index)
    }

    pub fn remove<T: 'static>(&mut self, entity: Entity) -> Option<T> {
        if !self.is_alive(entity) {
            return None;
        }
        let index = entity.index;
        self.store_mut::<T>().map.remove(&index)
    }

    /// Iterate all live entities carrying `T` (read-only).
    pub fn query<T: 'static>(&self) -> impl Iterator<Item = (Entity, &T)> {
        let Some(store) = self.store::<T>() else {
            return Vec::new().into_iter();
        };
        store
            .map
            .iter()
            .filter_map(|(index, value)| {
                let slot = self.slots.get(*index as usize)?;
                slot.alive.then_some((
                    Entity {
                        index: *index,
                        generation: slot.generation,
                    },
                    value,
                ))
            })
            .collect::<Vec<_>>()
            .into_iter()
    }

    fn store<T: 'static>(&self) -> Option<&ComponentStore<T>> {
        self.stores
            .get(&std::any::TypeId::of::<T>())
            .and_then(|s| s.as_any().downcast_ref::<ComponentStore<T>>())
    }

    fn store_mut<T: 'static>(&mut self) -> &mut ComponentStore<T> {
        let id = std::any::TypeId::of::<T>();
        self.stores.entry(id).or_insert_with(|| {
            Box::new(ComponentStore::<T> {
                map: HashMap::new(),
                _marker: PhantomData,
            })
        });
        self.stores
            .get_mut(&id)
            .unwrap()
            .as_any_mut()
            .downcast_mut::<ComponentStore<T>>()
            .unwrap()
    }
}

/// 3D transform component used by the renderer.
#[derive(Debug, Clone, Copy)]
pub struct Transform {
    pub position: glam::Vec3,
    pub rotation: glam::Quat,
    pub scale: f32,
}

impl Transform {
    pub fn to_matrix(&self) -> glam::Mat4 {
        glam::Mat4::from_scale_rotation_translation(
            glam::Vec3::splat(self.scale),
            self.rotation,
            self.position,
        )
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: glam::Vec3::ZERO,
            rotation: glam::Quat::IDENTITY,
            scale: 1.0,
        }
    }
}

/// Tags an entity as renderable geometry with a flat color (Phase 0).
#[derive(Debug, Clone, Copy)]
pub struct VertexColorMesh {
    pub color: [f32; 3],
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_insert_query_roundtrip() {
        let mut world = World::new();
        let e = world.spawn();
        world.insert(
            e,
            VertexColorMesh {
                color: [1.0, 0.0, 0.0],
            },
        );
        let found: Vec<_> = world.query::<VertexColorMesh>().collect();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, e);
    }

    #[test]
    fn despawn_clears_components_and_recycles_slot() {
        let mut world = World::new();
        let a = world.spawn();
        world.insert(a, 42u32);
        world.despawn(a);
        assert!(world.query::<u32>().next().is_none());
        assert!(!world.is_alive(a));
        let b = world.spawn();
        assert!(b.index == a.index && b.generation == a.generation + 1);
        assert_eq!(world.get::<u32>(b), None);
        world.insert(b, 99u32);
        assert!(world.get::<u32>(a).is_none());
        assert!(world.get_mut::<u32>(a).is_none());
        assert!(world.remove::<u32>(a).is_none());
        assert_eq!(world.get::<u32>(b), Some(&99));
    }

    #[test]
    fn transform_matrix_roundtrip() {
        let t = Transform {
            position: glam::Vec3::new(1.0, 2.0, 3.0),
            ..Default::default()
        };
        let m = t.to_matrix();
        let p = m.transform_point3(glam::Vec3::ZERO);
        assert_eq!(p, t.position);
    }
}
