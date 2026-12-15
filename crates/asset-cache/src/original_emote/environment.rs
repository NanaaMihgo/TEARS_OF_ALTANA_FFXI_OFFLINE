//! The bake of a mesh particle's environment (reflection-map) layer
//! (`original_emote_particle::ops_i`): the map init 0x55 names (word 3, a
//! type-0x20 chunk of the generator's file, then of the system bank; the
//! system bank's `spec` image, the client's built-in map, when it names
//! none or the name is not found) is copied into a copy of the generator's
//! mesh visual, with the model's own normals, and word 4 points at it.
//! Without the system bank and a named map, or when the map cannot be read,
//! the generator keeps its plain visual and draws without the layer.
use super::{ParticleBake, Scoped, SYSTEM_FILE};
use crate::original_emote_particle::{self as px, ops_i};

/// The tag of the client's built-in environment map in the system bank.
const DEFAULT_MAP: [u8; 4] = *b"spec";

/// A mesh visual with a map: (plain visual, the map's file and chunk).
pub(super) type Key = (u16, (u16, usize));

impl ParticleBake {
    /// The visual of a generator whose create is `create` and whose
    /// init list `init` may hold the environment layer: `visual`, or the
    /// copy of it that carries the layer's map (word 4 of init 0x55 then
    /// set).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn environment(
        &mut self,
        scoped: &Scoped<'_>,
        file: u16,
        scope: &[usize],
        system: Option<&Scoped<'_>>,
        create: &px::Create,
        visual: Option<u16>,
        init: &mut [px::Op],
    ) -> Result<Option<u16>, String> {
        let Some(base) = visual else {
            return Ok(visual);
        };
        if !ops_i::layered_create(create) {
            return Ok(visual);
        }
        let Some(op) = init.iter_mut().find(|o| o.code == 0x55) else {
            return Ok(visual);
        };
        let base_visual = &self.set.visuals[usize::from(base)];
        if base_visual.kind != px::VisualKind::Mesh {
            return Ok(visual);
        }
        let name = op.args.get(3).copied().unwrap_or(0).to_le_bytes();
        let local = (name != [0; 4])
            .then(|| scoped.find(0x20, name, scope))
            .flatten()
            .map(|r| (scoped, file, r));
        let found = local.or_else(|| {
            let system = system?;
            let resident = (name != [0; 4])
                .then(|| system.find(0x20, name, &[]))
                .flatten();
            resident
                .or_else(|| system.find(0x20, DEFAULT_MAP, &[]))
                .map(|r| (system, SYSTEM_FILE, r))
        });
        let Some((provider, source_file, record)) = found else {
            log::debug!(
                "environment map {} unavailable; layer not drawn",
                String::from_utf8_lossy(&name)
            );
            return Ok(visual);
        };
        let image = match provider
            .payload(record)
            .and_then(crate::original_emote_effect::particle_image)
        {
            Ok(image) => image,
            Err(error) => {
                log::debug!("environment map unreadable ({error}); layer not drawn");
                return Ok(visual);
            }
        };
        let clamp = ops_i::clamped(provider.records[record].tag);
        let source = (source_file, record);
        // The model's own normals, from the chunk the base visual was built
        // from (this file or the system bank).
        let model = self
            .visuals
            .iter()
            .find(|(_, i)| *i == base)
            .map(|((f, r, _, _), _)| (*f, *r));
        let normals = model.and_then(|(f, r)| {
            let provider = if f == SYSTEM_FILE { system? } else { scoped };
            let payload = provider.payload(r).ok()?;
            (provider.records.get(r)?.declared & 0x7f == 0x1f)
                .then(|| ops_i::source_normals(payload))
                .flatten()
        });
        let index =
            if let Some((_, i)) = self.environments.iter().find(|(k, _)| *k == (base, source)) {
                *i
            } else {
                let (copy, _) = ops_i::environment_visual(base_visual, image, normals)?;
                let Ok(index) = u16::try_from(self.set.visuals.len()) else {
                    return Ok(visual);
                };
                if self.set.visuals.len() >= px::MAX_VISUALS {
                    log::debug!("environment layer skipped: too many visuals");
                    return Ok(visual);
                }
                self.set.visuals.push(copy);
                self.environments.push(((base, source), index));
                index
            };
        let images = self.set.visuals[usize::from(index)]
            .layer()
            .surface
            .images
            .len();
        ops_i::bake_layer(&mut op.args, images - 1, clamp)?;
        Ok(Some(index))
    }
}
