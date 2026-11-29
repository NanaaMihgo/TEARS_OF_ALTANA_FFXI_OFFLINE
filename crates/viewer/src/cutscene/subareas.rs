//! The zone's sub-area slot in events (private SPEC-event-host-state §6).
//! The client keeps two zone model slots and draws both each frame: the
//! main zone model and a sub-area model, each with its own file's
//! world-space placements and the zone's lighting. Op 0x75 sub 0 loads
//! area W's file (W + 100) into the sub-area slot, releasing the one there.
//! While W is loaded, the main model's placements tagged with W (its
//! stand-ins for that interior) are not drawn. A zone load (an op 0x34 area
//! switch) releases both slots. Collision stays with the main zone.
//!
//! The engine draws the sub-area model from the `FFXI_EVENT_SUBAREAS`
//! cache (`asset_cache::event_subareas`) as one more world-space mesh,
//! under its area's `ev10` environment when the file has one (else the
//! world's light), and hides the stand-ins by collapsing their own
//! triangles in the drawn zone mesh (found by their baked corner
//! positions, as door parts are).
//!
//! In ordinary play the same host follows the player (§6.3,
//! [`SubAreaHost::follow`]): the zone's baked sub-area boxes are tested at
//! the player's position each frame; a box naming another area loads it,
//! a box naming area 0 empties the slot, and outside every box the slot
//! keeps what it holds. An event hands its slot to play when it ends and
//! starts with play's slot ([`SubAreaHost::seed`]).
use asset_cache::event_subareas::{SubAreaCache, SubAreaModel};
use engine::event::{HostOp, HostWrite};
use engine::mesh::MeshData;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

/// `FFXI_EVENT_SUBAREAS`: the baked sub-area cache. Unset: sub-area swaps
/// are recorded only.
pub fn load() -> Option<Result<SubAreaCache, String>> {
    let path = std::env::var_os("FFXI_EVENT_SUBAREAS")?;
    Some(SubAreaCache::open(std::path::Path::new(&path)))
}

/// Report entries kept.
const MAX_NOTES: usize = 32;

pub struct SubAreaHost {
    cache: SubAreaCache,
    zone: Option<u16>,
    seen: usize,
    area: Option<u16>,
    /// The area the slot holds (also when it has no baked model).
    current: Option<u16>,
    drawn: Option<Arc<SubAreaModel>>,
    models: BTreeMap<u16, Result<Arc<SubAreaModel>, String>>,
    /// Per area: the event zone's stand-in vertices in the drawn mesh, or
    /// why they are not hidden.
    bound: BTreeMap<u16, Result<Vec<u32>, String>>,
    model_changed: bool,
    zone_changed: bool,
    /// One entry per op 0x75 sub 0: what the slot shows.
    pub swaps: Vec<String>,
    /// Sub-area models released by an area switch.
    pub released: usize,
    /// Whether stand-ins were ever hidden (a host restores the zone mesh).
    pub hid: bool,
    /// One entry per area the player follow loaded or emptied.
    pub follows: Vec<String>,
    /// Op 0x75 swaps whose model is drawn under its own `ev10`.
    pub environment_swaps: usize,
}

impl SubAreaHost {
    pub fn new(cache: SubAreaCache, zone: u32) -> Self {
        Self {
            cache,
            zone: u16::try_from(zone).ok(),
            seen: 0,
            area: None,
            current: None,
            drawn: None,
            models: BTreeMap::new(),
            bound: BTreeMap::new(),
            model_changed: false,
            zone_changed: false,
            swaps: Vec::new(),
            released: 0,
            hid: false,
            follows: Vec::new(),
            environment_swaps: 0,
        }
    }

    /// The zone this host draws with.
    pub fn zone(&self) -> Option<u16> {
        self.zone
    }

    /// The area the slot holds, also when it has no baked model.
    pub fn current(&self) -> Option<u16> {
        self.current
    }

    /// Whether the cache holds `zone`'s sub-area boxes.
    pub fn follows_zone(&self) -> bool {
        self.zone.and_then(|z| self.cache.lookup(z)).is_some()
    }

    /// Load `area` into the slot (the client releases and reloads even the
    /// same area): the note says what it shows.
    fn load(&mut self, area: u16) -> String {
        let previous = self.drawn.take();
        self.current = Some(area);
        let note = match self.model(area) {
            Ok(Some(m)) => {
                let note = format!(
                    "drawn ({} triangles, {} images{})",
                    m.mesh.indices.len() / 3,
                    m.surface.images.len(),
                    if m.environment.is_some() {
                        ", ev10"
                    } else {
                        ""
                    }
                );
                self.drawn = Some(m);
                note
            }
            Ok(None) => "no baked model".into(),
            Err(e) => format!("not drawn ({e})"),
        };
        if previous.is_some() || self.drawn.is_some() {
            self.model_changed = true;
            self.zone_changed = true;
        }
        note
    }

    /// Start with `area` already in the slot (play's slot at an event's
    /// start, or an event's at its end), without a change to report.
    pub fn seed(&mut self, area: Option<u16>) {
        self.current = area;
        self.drawn = area.and_then(|a| self.model(a).ok().flatten());
    }

    /// The per-frame player follow (SPEC-event-host-state §6.3): test the
    /// zone's sub-area boxes at engine-frame `position`. A box naming an
    /// area other than the slot's loads it; a box naming area 0 empties
    /// the slot; outside every box nothing changes. Returns whether the
    /// slot changed.
    pub fn follow(&mut self, position: [f32; 3]) -> bool {
        let Some(lookup) = self.zone.and_then(|z| self.cache.lookup(z)) else {
            return false;
        };
        let Some(area) = lookup.at(position) else {
            return false;
        };
        if Some(area) == self.current || (area == 0 && self.current.is_none()) {
            return false;
        }
        let note = if area == 0 {
            self.current = None;
            if self.drawn.take().is_some() {
                self.model_changed = true;
                self.zone_changed = true;
            }
            "0: emptied".to_string()
        } else {
            format!("{area}: {}", self.load(area))
        };
        if self.follows.len() < MAX_NOTES {
            self.follows.push(note);
        }
        true
    }

    fn model(&mut self, area: u16) -> Result<Option<Arc<SubAreaModel>>, String> {
        if !self.models.contains_key(&area) {
            match self.cache.model(area) {
                Ok(None) => return Ok(None),
                Ok(Some(m)) => {
                    self.models.insert(area, Ok(Arc::new(m)));
                }
                Err(e) => {
                    self.models.insert(area, Err(e));
                }
            }
        }
        self.models[&area].clone().map(Some)
    }

    /// Apply new host writes. `switched` is the event's current switched
    /// area (`Player::area`): a change of it is a zone load, which releases
    /// the slot before the writes of this step are applied.
    pub fn service(&mut self, writes: &[HostWrite], switched: Option<u16>) {
        if switched != self.area {
            self.area = switched;
            self.current = None;
            if self.drawn.take().is_some() {
                self.released += 1;
                self.model_changed = true;
                self.zone_changed = true;
            }
        }
        for w in &writes[self.seen.min(writes.len())..] {
            let HostOp::SubAreaModel { area, .. } = w.what else {
                continue;
            };
            let previous = self.drawn.take();
            self.current = Some(area);
            let note = match self.model(area) {
                Ok(Some(m)) => {
                    let note = format!(
                        "{area} at tick {:.0}: drawn ({} triangles, {} images)",
                        w.tick,
                        m.mesh.indices.len() / 3,
                        m.surface.images.len()
                    );
                    self.environment_swaps += usize::from(m.environment.is_some());
                    self.drawn = Some(m);
                    note
                }
                Ok(None) => format!("{area} at tick {:.0}: no baked model", w.tick),
                Err(e) => format!("{area} at tick {:.0}: not drawn ({e})", w.tick),
            };
            if self.swaps.len() < MAX_NOTES {
                self.swaps.push(note);
            }
            // The client releases and reloads even the same area.
            if previous.is_some() || self.drawn.is_some() {
                self.model_changed = true;
                self.zone_changed = true;
            }
        }
        self.seen = writes.len();
    }

    /// The model the slot shows now.
    pub fn drawn(&self) -> Option<&Arc<SubAreaModel>> {
        self.drawn.as_ref()
    }

    /// Whether the drawn model changed since the last call.
    pub fn take_model_changed(&mut self) -> bool {
        std::mem::take(&mut self.model_changed)
    }

    /// Whether the zone mesh's hidden stand-ins changed since the last call.
    pub fn take_zone_changed(&mut self) -> bool {
        std::mem::take(&mut self.zone_changed)
    }

    /// The event zone's stand-in vertices for the drawn area in `base`
    /// (found once per area), when there are any to hide.
    pub fn hidden_vertices(&mut self, base: &MeshData) -> Option<&[u32]> {
        let area = self.drawn.as_ref()?.area;
        let zone = self.zone?;
        let stand_ins = self.cache.stand_ins(zone, area)?;
        let bound = self
            .bound
            .entry(area)
            .or_insert_with(|| bind_stand_ins(base, &stand_ins.corners));
        let hidden = bound.as_deref().ok().filter(|v| !v.is_empty());
        self.hid |= hidden.is_some();
        hidden
    }

    /// The event zone's stand-ins per swapped area, as report entries.
    pub fn stand_in_notes(&self) -> Vec<String> {
        let Some(zone) = self.zone else {
            return Vec::new();
        };
        self.bound
            .iter()
            .map(|(area, b)| {
                let names = self
                    .cache
                    .stand_ins(zone, *area)
                    .map_or(String::new(), |s| s.objects.join(" "));
                match b {
                    Ok(v) if v.is_empty() => format!("{area} [{names}] has no triangles"),
                    Ok(v) => format!("{area} [{names}] hidden ({} vertices)", v.len()),
                    Err(e) => format!("{area} [{names}] not hidden: {e}"),
                }
            })
            .collect()
    }
}

fn key(p: [[f32; 3]; 3]) -> [u32; 9] {
    let mut k = [0; 9];
    for (i, v) in p.iter().flatten().enumerate() {
        k[i] = v.to_bits();
    }
    k
}

/// The vertices of `base`'s triangles that are exactly the stand-ins'
/// baked corners. A vertex another triangle also uses would hide that
/// triangle too, so such stand-ins are refused.
fn bind_stand_ins(base: &MeshData, corners: &[[f32; 3]]) -> Result<Vec<u32>, String> {
    if corners.is_empty() {
        return Ok(Vec::new());
    }
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for c in corners {
        for i in 0..3 {
            lo[i] = lo[i].min(c[i]);
            hi[i] = hi[i].max(c[i]);
        }
    }
    let inside = |p: [f32; 3]| (0..3).all(|i| p[i] >= lo[i] && p[i] <= hi[i]);
    let mut triangles = HashMap::<[u32; 9], Vec<usize>>::new();
    for (t, tri) in base.indices.as_chunks::<3>().0.iter().enumerate() {
        let p = [0, 1, 2].map(|i| base.vertices[tri[i] as usize].position);
        if p.iter().all(|v| inside(*v)) {
            triangles.entry(key(p)).or_default().push(t);
        }
    }
    let mut hidden = HashSet::new();
    let mut found = 0;
    let wanted = corners.len() / 3;
    for c in corners.as_chunks::<3>().0 {
        if let Some(t) = triangles.get_mut(&key(*c)).and_then(|v| v.pop()) {
            found += 1;
            hidden.insert(t);
        }
    }
    if found != wanted {
        return Err(format!(
            "{found} of its {wanted} triangles are in the drawn zone mesh"
        ));
    }
    let mut vertices = HashSet::new();
    for t in &hidden {
        vertices.extend(base.indices[3 * t..3 * t + 3].iter().copied());
    }
    for (t, tri) in base.indices.as_chunks::<3>().0.iter().enumerate() {
        if !hidden.contains(&t) && tri.iter().any(|v| vertices.contains(v)) {
            return Err("a stand-in vertex is shared with zone geometry".into());
        }
    }
    let mut vertices: Vec<u32> = vertices.into_iter().collect();
    vertices.sort_unstable();
    Ok(vertices)
}

/// `mesh` with `hidden` vertices collapsed onto one point, so their
/// triangles (and only theirs, see [`bind_stand_ins`]) have no area.
pub fn collapse(mesh: &MeshData, hidden: &[u32]) -> MeshData {
    let mut out = mesh.clone();
    if let Some(&first) = hidden.first() {
        let p = mesh.vertices[first as usize].position;
        for &v in hidden {
            out.vertices[v as usize].position = p;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use asset_cache::event_subareas::{encode, StandIns};
    use engine::surface::{AlphaMode, MeshSurface, RgbaImage, SurfaceVertex};

    fn model(area: u16) -> SubAreaModel {
        let mut mesh = MeshData::new();
        mesh.push_triangle(
            [0., 0., 0.],
            [1., 0., 0.],
            [0., 1., 0.],
            [0., 0., 1.],
            [1.; 3],
        );
        SubAreaModel {
            area,
            file: formats::event::sub_area_file(area),
            source: [0; 32],
            surface: MeshSurface {
                repeat: true,
                vertices: vec![
                    SurfaceVertex {
                        uv: [0.; 2],
                        layer: 0,
                        alpha_cutoff: 0.,
                        alpha_mode: AlphaMode::OPAQUE,
                        opacity: 1.,
                    };
                    mesh.vertices.len()
                ],
                images: vec![RgbaImage {
                    width: 1,
                    height: 1,
                    pixels: vec![255; 4],
                }],
            },
            environment: None,
            mesh,
        }
    }

    /// A zone mesh of two unshared triangles; the second is the stand-in.
    fn zone() -> MeshData {
        let mut m = MeshData::new();
        m.push_triangle(
            [0., 0., 0.],
            [2., 0., 0.],
            [0., 2., 0.],
            [0., 0., 1.],
            [1.; 3],
        );
        m.push_triangle(
            [5., 0., 0.],
            [6., 0., 0.],
            [5., 1., 0.],
            [0., 0., 1.],
            [1.; 3],
        );
        m
    }

    fn write(tick: f32, what: HostOp) -> HostWrite {
        HostWrite {
            tick,
            op: 0x75,
            what,
        }
    }

    fn swap(area: u16) -> HostOp {
        HostOp::SubAreaModel {
            area,
            file: formats::event::sub_area_file(area),
        }
    }

    fn host() -> SubAreaHost {
        let stand_ins = [StandIns {
            zone: 242,
            area: 428,
            source: [0; 32],
            objects: vec!["wi_t_dai02".into()],
            corners: vec![[5., 0., 0.], [6., 0., 0.], [5., 1., 0.]],
        }];
        let bytes = encode(&[model(427), model(428)], &stand_ins).unwrap();
        SubAreaHost::new(SubAreaCache::decode(bytes).unwrap(), 242)
    }

    #[test]
    fn an_op_75_swap_draws_the_area_model_and_hides_only_its_stand_ins() {
        let mut h = host();
        let base = zone();
        let writes = vec![
            write(3., swap(428)),
            write(3., HostOp::SubAreaWait),
            write(90., swap(427)),
            write(95., swap(300)),
        ];
        h.service(&writes[..2], None);
        assert_eq!(h.drawn().unwrap().area, 428);
        assert!(h.take_model_changed() && h.take_zone_changed());
        assert!(!h.take_model_changed());
        // 428's stand-in is the zone's second triangle: it collapses, the
        // first keeps its corners.
        let hidden = h.hidden_vertices(&base).unwrap().to_vec();
        assert_eq!(hidden, [3, 4, 5]);
        let drawn = collapse(&base, &hidden);
        assert_eq!(drawn.vertices[..3], base.vertices[..3]);
        assert!(drawn.vertices[3..]
            .iter()
            .all(|v| v.position == [5., 0., 0.]));
        // 427 has no stand-in in zone 242: the zone mesh is drawn whole.
        h.service(&writes[..3], None);
        assert_eq!(h.drawn().unwrap().area, 427);
        assert!(h.hidden_vertices(&base).is_none());
        // An area without a baked model empties the slot.
        h.service(&writes, None);
        assert!(h.drawn().is_none());
        assert_eq!(
            h.swaps,
            [
                "428 at tick 3: drawn (1 triangles, 1 images)",
                "427 at tick 90: drawn (1 triangles, 1 images)",
                "300 at tick 95: no baked model",
            ]
        );
        assert_eq!(h.stand_in_notes(), ["428 [wi_t_dai02] hidden (3 vertices)"]);
    }

    #[test]
    fn an_area_switch_releases_the_sub_area_slot() {
        let mut h = host();
        let writes = vec![write(3., swap(427))];
        h.service(&writes, None);
        assert!(h.drawn().is_some());
        h.take_model_changed();
        h.service(&writes, Some(169));
        assert!(h.drawn().is_none());
        assert_eq!(h.released, 1);
        assert!(h.take_model_changed());
        // A later swap in the switched area loads it again.
        let writes = vec![write(3., swap(427)), write(40., swap(427))];
        h.service(&writes, Some(169));
        assert_eq!(h.drawn().unwrap().area, 427);
    }

    #[test]
    fn stand_ins_sharing_a_vertex_with_zone_geometry_are_not_hidden() {
        let mut base = zone();
        // The stand-in's first corner is also the zone triangle's.
        base.indices[0] = 3;
        let r = bind_stand_ins(&base, &[[5., 0., 0.], [6., 0., 0.], [5., 1., 0.]]);
        assert!(r.unwrap_err().contains("shared"));
        let r = bind_stand_ins(&zone(), &[[9., 0., 0.], [6., 0., 0.], [5., 1., 0.]]);
        assert!(r.unwrap_err().contains("0 of its 1"));
    }

    fn sub_box(area: u16, x: f32) -> formats::sub_area::SubAreaBox {
        formats::sub_area::SubAreaBox {
            tag: *b"m6q5",
            area,
            position: [x, -2., 0.],
            yaw: 0.,
            scale: [2., 2., 2.],
        }
    }

    /// Zone 242 with boxes for 428 (x 0), 427 (x 10) and area 0 (x 20).
    fn follow_host() -> SubAreaHost {
        let stand_ins = [StandIns {
            zone: 242,
            area: 428,
            source: [0; 32],
            objects: vec!["wi_t_dai02".into()],
            corners: vec![[5., 0., 0.], [6., 0., 0.], [5., 1., 0.]],
        }];
        let lookup = asset_cache::event_subareas::ZoneLookup {
            zone: 242,
            source: [0; 32],
            boxes: vec![sub_box(428, 0.), sub_box(427, 10.), sub_box(0, 20.)],
        };
        let bytes = asset_cache::event_subareas::encode_with(
            &[model(427), model(428)],
            &stand_ins,
            &[lookup],
        )
        .unwrap();
        SubAreaHost::new(SubAreaCache::decode(bytes).unwrap(), 242)
    }

    #[test]
    fn the_player_follow_loads_the_box_area_and_keeps_it_outside_every_box() {
        let mut h = follow_host();
        assert!(h.follows_zone());
        let base = zone();
        // Outside every box: nothing is requested.
        assert!(!h.follow([50., 2., 0.]));
        assert!(h.drawn().is_none() && h.current().is_none());
        // Into the 428 box (engine y 2 is client y -2): loaded, stand-in hidden.
        assert!(h.follow([0.5, 2., 0.]));
        assert_eq!(h.drawn().unwrap().area, 428);
        assert!(h.take_model_changed() && h.take_zone_changed());
        assert_eq!(h.hidden_vertices(&base).unwrap(), [3, 4, 5]);
        // Staying in the box or leaving it changes nothing.
        assert!(!h.follow([0., 2., 0.]));
        assert!(!h.follow([50., 2., 0.]));
        assert_eq!(h.current(), Some(428));
        assert!(!h.take_model_changed());
        // The 427 box replaces it; 427 has no stand-in in 242.
        assert!(h.follow([10., 2., 0.]));
        assert_eq!(h.drawn().unwrap().area, 427);
        assert!(h.hidden_vertices(&base).is_none());
        // An area-0 box empties the slot.
        assert!(h.follow([20., 2., 0.]));
        assert!(h.drawn().is_none() && h.current().is_none());
        assert!(!h.follow([20., 2., 0.]));
        assert_eq!(
            h.follows,
            [
                "428: drawn (1 triangles, 1 images)",
                "427: drawn (1 triangles, 1 images)",
                "0: emptied"
            ]
        );
        // A zone without boxes never follows.
        let mut other = SubAreaHost::new(h.cache.clone(), 230);
        assert!(!other.follows_zone() && !other.follow([0.5, 2., 0.]));
    }

    #[test]
    fn a_seeded_slot_is_drawn_without_a_change_and_an_event_swap_replaces_it() {
        let mut h = follow_host();
        h.seed(Some(428));
        assert_eq!(h.drawn().unwrap().area, 428);
        assert!(!h.take_model_changed());
        // The player is still in 428's box: no reload.
        assert!(!h.follow([0., 2., 0.]));
        h.service(&[write(5., swap(427))], None);
        assert_eq!(h.current(), Some(427));
        assert!(h.take_model_changed());
        h.seed(None);
        assert!(h.drawn().is_none());
    }
}
