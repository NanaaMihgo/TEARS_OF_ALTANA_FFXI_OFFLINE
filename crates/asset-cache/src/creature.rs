//! Complete owned creature assembly through the independently decoded rig formats.
//! Literal bat/wasp candidates observed in ROM/4/103 and111.DAT;
//! selections are authored, without a decoded retail encounter/model mapping.
use crate::character::{AnimatedCharacter, CharacterError};
use engine::{mesh::MeshData, surface::MeshSurface};
pub const MAX_CACHE_BYTES: usize = 32 * 1024 * 1024;

/// Which owned clip fills a candidate's Downed slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Defeat {
    /// The rig's own `ded0` (the ordinary rule).
    Clip,
    /// The owned `dft0` defeat clip, explicitly selected.
    Owned,
    /// A stationary alias of the owned idle, for a rig with no death clip
    /// whose opponent is hidden at defeat (never drawn).
    HiddenIdle,
    /// The rig's own `ded0`, with its single owned `atm*` attack variant as
    /// the strike: a beastman body file (the Movalpolos moblins, `mova`) that
    /// carries one attack variant but not the family's shared `at00` bank.
    AttackVariant,
    /// The rig's own full-rig `ded0`, alone: a rig whose `ded1` is not a
    /// complementary track but an overlay of the same small bone layer that
    /// its `idl1` and `run1` also carry (the Khimaira `chim` rig, 28F). The
    /// cache presents every other slot from its full-rig track alone and
    /// leaves that layer out, so Downed does the same.
    LayeredDeath,
    /// re778: the rig's own full-rig `ded0`, alone: a rig whose `ded1` is an
    /// overlay of the small bone layer its corpse overlay `cor1` also
    /// carries, while its `idl1`/`run1` are full-rig variants (the gnat,
    /// later-range model 2012: a 4-bone `ded1` and `cor1` over bones 3, 4,
    /// 21 and 22 of 45). Downed leaves that layer out, as the Khimaira's.
    DeathOverlay,
    /// The rig's own `ded0`, with a stationary alias of its owned idle as
    /// Move: a burrowing rig that never walks (the worm `mimi` rigs, models
    /// 424-427, carry idle, attack and death tracks but no run or walk).
    Stationary,
    /// Mammet body: its owned partial-rig `ded5` is the death clip.
    MammetDeath,
    /// re756: a town NPC's own model (LandSandBoat `standard` look), the
    /// friendly NPC export with more owned shapes (`npc_motions`): three
    /// idle layers walking on three walk layers (the Elvaan shop owners'
    /// fixed models), one idle and one run or walk leaving a few bones
    /// untracked, or an idle that never walks.
    Npc,
    /// re767: a hostile body split into three disjoint bone layers like a
    /// PC body (the shadow `ROM/6/32-53` rigs: 16 + 73 + 10 of 99 bones).
    /// Each slot is its three owned layers joined (`idl0-2`, `run0-2` else
    /// `wlk0-2`, `at00-02`, `ded0-2`); nothing is invented or blended.
    Layered,
    /// re767: a hostile rig that carries no strike clip at all (the
    /// elementals, models 436-443: idle, move, battle stance and death
    /// only). Strike is the rig's own battle stance `btl0`; Idle, Move and
    /// Downed are its own first-variant clips (`idl0`, `run0`, `ded0`);
    /// second variants (`*1`) are left out.
    BattleStance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motion {
    Idle,
    Move,
    Strike,
    Downed,
    /// The corpse loop `cor0` the client's `dead` routine plays after the
    /// death clip. Only a version-2 creature cache carries it
    /// ([`Creature::has_corpse`]); an older cache holds the death clip's
    /// last frame instead.
    Corpse,
}
/// The corpse loop's tag.
pub const CORPSE: [u8; 4] = *b"cor0";
impl Motion {
    fn tag(self) -> [u8; 4] {
        match self {
            Self::Idle => *b"idl0",
            Self::Move => *b"run0",
            Self::Strike => *b"at00",
            Self::Downed => *b"ded0",
            Self::Corpse => CORPSE,
        }
    }
    pub(crate) fn looping(self) -> bool {
        matches!(self, Self::Idle | Self::Move | Self::Corpse)
    }
}

/// The clip rule for an assembled look's base rig
/// (`Creature::load_owned_assembled`): the hostile exports of an ordinary
/// owned rig, applied to the base model's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssembledRule {
    /// The base rig's own idle, run, strike and death clips.
    Owned,
    /// A base rig that never walks; Move is its owned idle.
    Stationary,
    /// A base rig without a death clip; the defeated actor is hidden.
    HiddenDefeat,
    /// A base body split into three PC-style bone layers.
    Layered,
    /// A base rig with no strike clip; its battle stance is the strike.
    BattleStance,
    /// A base rig whose `ded1` is a death overlay of its corpse layer.
    DeathOverlay,
}

/// ENGINE-AUTHORED clip choices that fit a hostile rig the four-slot cache
/// cannot otherwise present, written after an export's name in the monster
/// and rig tables (`owned-hidden-defeat+surfaced`, `owned+strike-at30`).
/// Each picks clips the owned file already holds; nothing is blended or
/// invented, and the export's own rule then runs on the chosen clips.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fit {
    /// `+strike-<tag>`: the owned clip that fills the Strike slot of a rig
    /// with no `at00`: one of its own full-rig attack clips (`at10`,
    /// `at30`, `atb0`: the Euvhi, the per-job Aern, the Detector), or its
    /// battle stance `btl0` when every attack is a partial layer (the
    /// Yovra's ten-bone `at?5` clips), which presents no swing.
    pub strike: Option<[u8; 4]>,
    /// `+surfaced`: a burrowing rig whose `idl0`, `run0`, `wlk0` and `btl0`
    /// hold its body under the ground (the Phuabo 1154 and Hpemde 1151: in
    /// the owned file their first idle pose lies wholly below the origin,
    /// while their strike and death clips stand above it). Idle, Move and
    /// the battle stance come from the same file's first numbered stance
    /// set instead (`1dl0`, `1un0` else `1lk0`, `1tl0`: the set's number in
    /// place of the tag's first letter), the surfaced body their
    /// non-burrowing kin (1155, 1152) use as their own `idl0` and `run0`.
    /// Measured at conversion: refused unless the owned `idl0` lies wholly
    /// below the origin and `1dl0` does not. The rig never burrows.
    pub surfaced: bool,
    /// Not a table suffix: set only for the rider's mounts
    /// ([`Creature::load_owned_mount`]). A face corner whose texture
    /// coordinate overshoots an edge by no more than
    /// [`EDGE_OVERSHOOT`] is drawn at the edge; the past areas' mount
    /// has a dozen such corners, a sixty-fourth past the edge.
    pub edge_overshoot: bool,
}
/// The overshoot [`Fit::edge_overshoot`] takes back to the edge.
pub const EDGE_OVERSHOOT: f32 = 1. / 32.;

impl Fit {
    /// Split a table's export column into the export name and its fit.
    pub fn split(column: &str) -> Option<(&str, Fit)> {
        let mut parts = column.split('+');
        let name = parts.next().filter(|n| !n.is_empty())?;
        let mut fit = Fit::default();
        for part in parts {
            if part == "surfaced" && !fit.surfaced {
                fit.surfaced = true;
                continue;
            }
            let tag: [u8; 4] = part.strip_prefix("strike-")?.as_bytes().try_into().ok()?;
            if fit.strike.is_some() || !Self::strike_tag(tag) {
                return None;
            }
            fit.strike = Some(tag);
        }
        Some((name, fit))
    }
    /// The column's suffix (`+surfaced+strike-at10`), empty for no fit.
    pub fn suffix(self) -> String {
        let mut out = String::new();
        if self.surfaced {
            out.push_str("+surfaced");
        }
        if let Some(tag) = self.strike {
            out.push_str("+strike-");
            out.push_str(&String::from_utf8_lossy(&tag));
        }
        out
    }
    pub fn is_empty(self) -> bool {
        self == Fit::default()
    }
    /// An attack clip's tag (`at` and two ASCII alphanumerics, not `at00`)
    /// or the battle stance `btl0`.
    fn strike_tag(tag: [u8; 4]) -> bool {
        tag == *b"btl0"
            || (tag[..2] == *b"at"
                && tag[2..].iter().all(u8::is_ascii_alphanumeric)
                && tag != *b"at00")
    }
    /// Apply the fit to a rig's owned clips before its export's rule.
    fn apply(
        self,
        clips: &mut Vec<formats::motion::Motion>,
        skeleton: &formats::skeleton::Skeleton,
        parts: &[formats::skinned::CharacterMesh],
    ) -> Result<(), CharacterError> {
        let bones = skeleton.bones.len();
        let one = |clips: &[formats::motion::Motion], tag: [u8; 4]| {
            let found: Vec<_> = clips.iter().filter(|c| c.tag == tag).collect();
            (found.len() == 1 && found[0].bones.len() == bones).then(|| found[0].clone())
        };
        if self.surfaced {
            let top = |clip: &formats::motion::Motion| -> Result<f32, CharacterError> {
                let pose = crate::character::sample_creature_pose(skeleton, &[clip], 0., true)?;
                crate::character::pose_mesh(parts, &pose)?
                    .bounds()
                    .map(|b| b.max[1])
                    .ok_or(CharacterError::Invalid("creature has no mesh"))
            };
            let burrowed = one(clips, *b"idl0").ok_or(CharacterError::Invalid(
                "surfaced fit needs one full-rig idl0",
            ))?;
            let idle = one(clips, *b"1dl0").ok_or(CharacterError::Invalid(
                "surfaced fit needs one full-rig 1dl0",
            ))?;
            if top(&burrowed)? >= 0. || top(&idle)? <= 0. {
                return Err(CharacterError::Invalid(
                    "surfaced fit needs a burrowed idl0 and a surfaced 1dl0",
                ));
            }
            let mut set = vec![idle];
            match (one(clips, *b"1un0"), one(clips, *b"1lk0")) {
                (Some(run), walk) => set.extend([Some(run), walk].into_iter().flatten()),
                (None, Some(walk)) => set.push(walk),
                (None, None) => {
                    return Err(CharacterError::Invalid(
                        "surfaced fit needs a full-rig 1un0 or 1lk0",
                    ))
                }
            }
            set.extend(one(clips, *b"1tl0"));
            clips.retain(|c| ![*b"idl0", *b"run0", *b"wlk0", *b"btl0"].contains(&c.tag));
            for mut clip in set {
                clip.tag[0] = match &clip.tag[1..] {
                    b"dl0" => b'i',
                    b"un0" => b'r',
                    b"lk0" => b'w',
                    _ => b'b',
                };
                clips.push(clip);
            }
        }
        if let Some(tag) = self.strike {
            if clips.iter().any(|c| c.tag == *b"at00") {
                return Err(CharacterError::Invalid(
                    "strike fit conflicts with an owned at00",
                ));
            }
            let mut strike = one(clips, tag).ok_or(CharacterError::Invalid(
                "strike fit needs one full-rig clip of its tag",
            ))?;
            strike.tag = *b"at00";
            clips.push(strike);
        }
        Ok(())
    }
}

/// The one rig of an owned creature file. A file may repeat its skeleton
/// record: the Zdei and Jailer of Temperance files (models 1157, 1158) hold
/// two `tote` records with identical bones, one before their mesh records
/// and one before their motions, so they are one rig, drawn with the first.
/// Refused when the file holds no skeleton or two that differ.
fn single_rig(bytes: &[u8]) -> Result<formats::skeleton::Skeleton, CharacterError> {
    let mut skeletons = formats::skeleton::collect(bytes)?;
    if skeletons.is_empty()
        || skeletons
            .iter()
            .any(|s| s.bones != skeletons[0].bones || s.tag != skeletons[0].tag)
    {
        return Err(CharacterError::Invalid("expected one owned creature rig"));
    }
    Ok(skeletons.remove(0))
}

/// The file-table slot of the chocobo model the install keeps for riders
/// (the client's model kind 1, number 0).
pub const MOUNT_FILE: u32 = 39275;
/// The rider's mount's clips kept beside its still (`chi0`, the idle) and
/// running (`run0`) ones: walking, the back step and getting off (part of
/// its `coff`), the same names as the rider's.
pub const MOUNT_EXTRA_CLIPS: [[u8; 4]; 3] = [*b"wlk0", *b"mvb0", *b"ch10"];

/// Whether the client asks for the second rider's mount in a zone: the
/// Wings of the Goddess past areas (zone ids 80 to 99, 136 and 137).
pub fn mount_of_the_past(zone: u16) -> bool {
    matches!(zone, 80..=99 | 136 | 137)
}

/// Creature-specific presentation; this does not grant Hume gesture/wrist APIs.
pub struct Creature {
    pub(crate) character: AnimatedCharacter,
    /// [`Self::identity`], worked out once: it encodes the whole model, and
    /// every body built from the rig asks for it.
    identity: std::sync::OnceLock<u64>,
}
impl Creature {
    /// The character does not change after this.
    pub(crate) fn of(character: AnimatedCharacter) -> Self {
        Self {
            character,
            identity: Default::default(),
        }
    }
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        crate::bundle::encode_creature(self)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        crate::bundle::decode_creature(bytes)
    }
    pub fn read(path: &std::path::Path) -> Result<Self, String> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| format!("Open creature cache: {e}"))?
            .take(MAX_CACHE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Read bounded creature cache: {e}"))?;
        Self::decode(&bytes)
    }
    pub fn write(&self, path: &std::path::Path) -> Result<(), String> {
        crate::area::write_payload(path, &self.encode()?)
    }
    /// The rider's mount's cache ([`Self::load_owned_mount`]): the four
    /// presented clips and [`MOUNT_EXTRA_CLIPS`].
    pub fn write_mount(&self, path: &std::path::Path) -> Result<(), String> {
        crate::area::write_payload(path, &crate::bundle::encode_mount(self)?)
    }
    /// Read a mount cache ([`Self::write_mount`]); an older four-clip
    /// creature cache of the mount is read too (it has no extra clips).
    pub fn read_mount(path: &std::path::Path) -> Result<Self, String> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .map_err(|e| format!("Open mount cache: {e}"))?
            .take(MAX_CACHE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|e| format!("Read bounded mount cache: {e}"))?;
        if bytes.starts_with(b"FFXIMOUN") {
            crate::bundle::decode_mount(&bytes)
        } else {
            Self::decode(&bytes)
        }
    }
    /// Fingerprint of the canonical converted rig/parts/images and four selected
    /// presentation clips (idle, run, strike and downed).
    /// This checks an explicit presentation choice, not a retail actor mapping.
    pub fn identity(&self) -> Result<u64, String> {
        if let Some(identity) = self.identity.get() {
            return Ok(*identity);
        }
        let identity = crate::bundle::creature_identity(self)?;
        Ok(*self.identity.get_or_init(|| identity))
    }
    pub fn load_bat(root: &std::path::Path) -> Result<Self, CharacterError> {
        Self::load_candidate(root, "ROM/4/103.DAT", 12, false)
    }
    /// Independently inspected owned bee-shaped candidate. The selection is
    /// authored; this does not decode a retail Huge Wasp/model association.
    pub fn load_wasp(root: &std::path::Path) -> Result<Self, CharacterError> {
        Self::load_candidate(root, "ROM/4/111.DAT", 30, true)
    }
    /// Owned rabbit-shaped candidate, with 52-bone idle/run/attack/death tracks.
    /// Population-to-model association remains an explicit authored selection.
    pub fn load_rabbit(root: &std::path::Path) -> Result<Self, CharacterError> {
        Self::load_candidate(root, "ROM/4/108.DAT", 52, false)
    }
    /// Load an explicitly selected, bounded owned rig file. This decodes its
    /// shape and supported motions but does not infer species or actor mapping.
    pub fn load_owned_candidate(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<Self, CharacterError> {
        Self::load_owned_with_defeat(root, relative, false)
    }
    /// Explicit Mammet body export: retain its own strike and alias its
    /// 91-track ded5 death to the four-slot cache's Downed name. This does
    /// not model the later corpse hold or weapon-form transitions.
    pub fn load_owned_mammet(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<Self, CharacterError> {
        let root = root.canonicalize()?;
        let path = root.join(relative).canonicalize()?;
        if !path.starts_with(&root) {
            return Err(CharacterError::Invalid("owned creature path escaped root"));
        }
        let size = std::fs::metadata(&path)?.len();
        if !(64..=16 * 1024 * 1024).contains(&size) {
            return Err(CharacterError::Invalid(
                "owned creature size outside bounds",
            ));
        }
        let bytes = std::fs::read(path)?;
        let mut skeletons = formats::skeleton::collect(&bytes)?;
        if skeletons.len() != 1 || skeletons[0].bones.len() != 94 {
            return Err(CharacterError::Invalid("expected Mammet 94-bone rig"));
        }
        Self::assemble_candidate(
            &bytes,
            skeletons.remove(0),
            Some(94),
            false,
            false,
            Defeat::MammetDeath,
        )
    }
    /// Explicit authoring selection: use the owned dft0 defeat clip for Downed.
    /// Remaining missing tracks keep their owned bind pose; no idle/death invention.
    pub fn load_owned_with_defeat(
        root: &std::path::Path,
        relative: &std::path::Path,
        defeat: bool,
    ) -> Result<Self, CharacterError> {
        let root = root.canonicalize()?;
        let path = root.join(relative).canonicalize()?;
        if !path.starts_with(&root) {
            return Err(CharacterError::Invalid("owned creature path escaped root"));
        }
        let size = std::fs::metadata(&path)?.len();
        if !(64..=16 * 1024 * 1024).contains(&size) {
            return Err(CharacterError::Invalid(
                "owned creature size outside bounds",
            ));
        }
        let bytes = std::fs::read(path)?;
        let skeleton = single_rig(&bytes)?;
        Self::assemble_candidate(
            &bytes,
            skeleton,
            None,
            false,
            false,
            if defeat { Defeat::Owned } else { Defeat::Clip },
        )
    }
    /// Explicit battlefield-opponent export for an owned rig that carries no
    /// death or defeat clip at all (the `diab` Diabolos rig has idle, move and
    /// attack tracks only). Such an opponent is hidden the moment it is
    /// defeated, so its Downed slot is never drawn; the cache's required slot
    /// is a stationary alias of the owned idle track, exactly as the friendly
    /// NPC export aliases its unused slots. Refused when the rig has any death
    /// or defeat clip, so it cannot replace a real one.
    pub fn load_owned_hidden_defeat(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<Self, CharacterError> {
        let root = root.canonicalize()?;
        let path = root.join(relative).canonicalize()?;
        if !path.starts_with(&root)
            || !(64..=16 * 1024 * 1024).contains(&std::fs::metadata(&path)?.len())
        {
            return Err(CharacterError::Invalid("owned creature path or size"));
        }
        let bytes = std::fs::read(path)?;
        let skeleton = single_rig(&bytes)?;
        Self::assemble_candidate(&bytes, skeleton, None, false, false, Defeat::HiddenIdle)
    }
    /// Explicit hostile export for an owned beastman body that carries its
    /// own death, idle and move tracks and exactly one `atm*` attack variant
    /// but no `at00` strike (the Movalpolos moblin `mova` files, 27H). The
    /// strike slot is that owned attack clip under the cache's `at00` tag; no
    /// motion is invented. Refused when the rig has an `at00` of its own, no
    /// or several `atm*` variants, or no death clip.
    pub fn load_owned_attack_variant(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<Self, CharacterError> {
        let root = root.canonicalize()?;
        let path = root.join(relative).canonicalize()?;
        if !path.starts_with(&root)
            || !(64..=16 * 1024 * 1024).contains(&std::fs::metadata(&path)?.len())
        {
            return Err(CharacterError::Invalid("owned creature path or size"));
        }
        let bytes = std::fs::read(path)?;
        let skeleton = single_rig(&bytes)?;
        Self::assemble_candidate(&bytes, skeleton, None, false, false, Defeat::AttackVariant)
    }
    /// Explicit hostile export for an owned rig whose `ded0` already covers
    /// every bone and whose `ded1` is an overlay layer, not a complement: the
    /// Khimaira `chim` rig (`ROM/250/64.DAT`, 28F) has a 115-bone `ded0` and
    /// an 8-bone `ded1` (bones 69-72 and 85-88) with the same frame count and
    /// timing, the same layer its `idl1`, `run1`, `wlk1`, `btl1` and `cor1`
    /// carry. The ordinary export refuses it ("death clips must have matching
    /// timing and complementary bones": the overlap, not the timing). Here
    /// Downed is the owned `ded0` alone, as Idle and Move are the owned
    /// `idl0` and `run0` alone; no motion is invented or blended. Refused
    /// unless `ded0` covers the whole rig and `ded1`, `idl1` and `run1` each
    /// exist once over exactly the same strict subset of bones, with `ded1`
    /// sharing `ded0`'s frame count and timing.
    pub fn load_owned_layered_death(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<Self, CharacterError> {
        let root = root.canonicalize()?;
        let path = root.join(relative).canonicalize()?;
        if !path.starts_with(&root)
            || !(64..=16 * 1024 * 1024).contains(&std::fs::metadata(&path)?.len())
        {
            return Err(CharacterError::Invalid("owned creature path or size"));
        }
        let bytes = std::fs::read(path)?;
        let skeleton = single_rig(&bytes)?;
        Self::assemble_candidate(&bytes, skeleton, None, false, false, Defeat::LayeredDeath)
    }
    /// Explicit hostile export for an owned rig that never walks: it carries
    /// its own idle, strike and death tracks but no `run0`/`wlk0` (the worm
    /// rigs, Gate M1). Move is a stationary alias of the owned idle; no
    /// motion is invented. Refused when the rig has any run or walk track.
    pub fn load_owned_stationary(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<Self, CharacterError> {
        let root = root.canonicalize()?;
        let path = root.join(relative).canonicalize()?;
        if !path.starts_with(&root)
            || !(64..=16 * 1024 * 1024).contains(&std::fs::metadata(&path)?.len())
        {
            return Err(CharacterError::Invalid("owned creature path or size"));
        }
        let bytes = std::fs::read(path)?;
        let skeleton = single_rig(&bytes)?;
        Self::assemble_candidate(&bytes, skeleton, None, false, false, Defeat::Stationary)
    }
    /// Explicit friendly NPC export. Its owned idle/run layers cover the full
    /// rig; stationary aliases satisfy the cache's unused strike/death slots.
    /// This must not be used to present a hostile combatant.
    pub fn load_owned_interactable(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<Self, CharacterError> {
        let root = root.canonicalize()?;
        let path = root.join(relative).canonicalize()?;
        if !path.starts_with(&root)
            || !(64..=16 * 1024 * 1024).contains(&std::fs::metadata(&path)?.len())
        {
            return Err(CharacterError::Invalid("owned NPC path or size"));
        }
        let bytes = std::fs::read(path)?;
        let mut skeletons = formats::skeleton::collect(&bytes)?;
        if skeletons.len() != 1 {
            return Err(CharacterError::Invalid("expected one owned NPC rig"));
        }
        Self::assemble_candidate(&bytes, skeletons.remove(0), None, false, true, Defeat::Clip)
    }
    /// re756: a town NPC's own model (`Defeat::Npc`, `npc_motions`): the
    /// friendly NPC export, also accepting walk layers in place of run
    /// layers, a single idle that leaves a few bones untracked and a model
    /// that never walks (Move is its idle). A file holding several skeleton
    /// records of one bone count is drawn with the first. Never a hostile
    /// export (its strike and death slots are idle aliases).
    pub fn load_owned_npc(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<Self, CharacterError> {
        let root = root.canonicalize()?;
        let path = root.join(relative).canonicalize()?;
        if !path.starts_with(&root)
            || !(64..=16 * 1024 * 1024).contains(&std::fs::metadata(&path)?.len())
        {
            return Err(CharacterError::Invalid("owned NPC path or size"));
        }
        let bytes = std::fs::read(path)?;
        let mut skeletons = formats::skeleton::collect(&bytes)?;
        if skeletons.is_empty()
            || skeletons
                .iter()
                .any(|s| s.bones.len() != skeletons[0].bones.len())
        {
            return Err(CharacterError::Invalid("expected one owned NPC rig"));
        }
        Self::assemble_candidate(&bytes, skeletons.remove(0), None, false, true, Defeat::Npc)
    }
    /// The rider's own mount (`MOUNT_FILE`): the chocobo model the install
    /// keeps for riders, whose clips carry the rider's clip names. It is
    /// presented as a town NPC model is (`Defeat::Npc`), with its still
    /// clip `chi0` in the idle slot and its `run0` in the move slot: the
    /// clip record is relabelled in a copy of the file, nothing else is
    /// changed. Refused when the file already holds an `idl0`.
    ///
    /// `past` picks the second of the install's two rider's mounts, the
    /// armoured chocobo the client asks for in the Wings of the Goddess
    /// past areas ([`mount_of_the_past`]). With no look sent for the
    /// mount the client adds no further parts, so the file's own meshes
    /// are what is drawn.
    pub fn load_owned_mount(root: &std::path::Path, past: bool) -> Result<Self, CharacterError> {
        let root = root.canonicalize()?;
        let tables = formats::ftable::FileTables::open(&root)
            .map_err(|_| CharacterError::Invalid("owned file tables"))?;
        let relative = tables
            .resolve((MOUNT_FILE + u32::from(past)) as usize)
            .ok_or(CharacterError::Invalid(
                "the mount file is not in the install",
            ))?
            .relative_path();
        let path = root.join(relative).canonicalize()?;
        if !path.starts_with(&root)
            || !(64..=16 * 1024 * 1024).contains(&std::fs::metadata(&path)?.len())
        {
            return Err(CharacterError::Invalid("owned mount path or size"));
        }
        let mut bytes = std::fs::read(path)?;
        let clips: Vec<(usize, [u8; 4])> = formats::rom::walk_chunks(&bytes)?
            .iter()
            .filter(|r| r.declared & 0x7f == 0x2b)
            .map(|r| (r.offset, bytes[r.offset..r.offset + 4].try_into().unwrap()))
            .collect();
        if clips.iter().any(|(_, tag)| tag == b"idl0") {
            return Err(CharacterError::Invalid("the mount file holds an idle clip"));
        }
        let mut still = clips.iter().filter(|(_, tag)| tag == b"chi0");
        let (Some((offset, _)), None) = (still.next(), still.next()) else {
            return Err(CharacterError::Invalid(
                "the mount file lacks one still clip",
            ));
        };
        bytes[*offset..*offset + 4].copy_from_slice(b"idl0");
        let mut skeletons = formats::skeleton::collect(&bytes)?;
        if skeletons.len() != 1 {
            return Err(CharacterError::Invalid("expected one mount rig"));
        }
        let mut mount = Self::assemble_with(
            &bytes,
            None,
            skeletons.remove(0),
            None,
            false,
            true,
            Defeat::Npc,
            Fit {
                edge_overshoot: true,
                ..Fit::default()
            },
        )?;
        // The rider's walking, back-step and getting-off clips, kept by
        // their own tags beside the presented slots (`Creature::tagged`).
        let all = formats::motion::collect(&bytes)?;
        let bones = mount.bone_count();
        for tag in MOUNT_EXTRA_CLIPS {
            let mut found = all.iter().filter(|c| c.tag == tag);
            let (Some(clip), None) = (found.next(), found.next()) else {
                return Err(CharacterError::Invalid(
                    "the mount file lacks one of the rider's clips",
                ));
            };
            if clip.frame_count < 2 || clip.bones.iter().any(|b| b.bone_index as usize >= bones) {
                return Err(CharacterError::Invalid("a mount clip does not fit its rig"));
            }
            mount.character.clips.push(clip.clone());
        }
        mount.tagged_mesh(MOUNT_EXTRA_CLIPS[0], 0., true)?;
        Ok(mount)
    }
    /// re767: explicit hostile export for an owned body split into three
    /// disjoint bone layers like a PC body (`Defeat::Layered`: the shadow
    /// rigs). Refused unless each of the four slots has exactly its three
    /// owned layers, sharing frame count and timing and together covering
    /// every bone once.
    pub fn load_owned_layered(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<Self, CharacterError> {
        let (bytes, skeleton) = Self::read_one_rig(root, relative)?;
        Self::assemble_candidate(&bytes, skeleton, None, false, false, Defeat::Layered)
    }
    /// re767: explicit hostile export for an owned rig with no strike clip
    /// (`Defeat::BattleStance`: the elementals). Refused when the rig has
    /// any `at*` clip, or lacks one `idl0`, `btl0` and `ded0`, or both
    /// `run0` and `wlk0` (`battle_stance_motions`).
    pub fn load_owned_battle_stance(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<Self, CharacterError> {
        let (bytes, skeleton) = Self::read_one_rig(root, relative)?;
        Self::assemble_candidate(&bytes, skeleton, None, false, false, Defeat::BattleStance)
    }
    /// re778: explicit hostile export for an owned rig whose `ded1` is a
    /// death overlay of the bone layer its corpse overlay `cor1` carries
    /// (`Defeat::DeathOverlay`: the gnat 2012). Refused unless `ded0` covers
    /// the whole rig, `ded1` and `cor1` each exist once over exactly the same
    /// strict subset of bones, `ded1` shares `ded0`'s frame count and timing,
    /// and no idle or move clip is an overlay of that layer (that rig is the
    /// layered-death export's).
    pub fn load_owned_death_overlay(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<Self, CharacterError> {
        let (bytes, skeleton) = Self::read_one_rig(root, relative)?;
        Self::assemble_candidate(&bytes, skeleton, None, false, false, Defeat::DeathOverlay)
    }
    /// An ordinary owned hostile export (`owned`, `owned-stationary` or
    /// `owned-hidden-defeat`: `rule` names it) with an ENGINE-AUTHORED
    /// [`Fit`] applied to the rig's clips first. An empty fit gives exactly
    /// that export's rig.
    pub fn load_owned_fitted(
        root: &std::path::Path,
        relative: &std::path::Path,
        rule: AssembledRule,
        fit: Fit,
    ) -> Result<Self, CharacterError> {
        let defeat = match rule {
            AssembledRule::Owned => Defeat::Clip,
            AssembledRule::Stationary => Defeat::Stationary,
            AssembledRule::HiddenDefeat => Defeat::HiddenIdle,
            _ => return Err(CharacterError::Invalid("export takes no fit")),
        };
        let (bytes, skeleton) = Self::read_one_rig(root, relative)?;
        Self::assemble_with(&bytes, None, skeleton, None, false, false, defeat, fit)
    }
    /// An owned DAT under `root` (bounded size) holding one rig.
    fn read_one_rig(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<(Vec<u8>, formats::skeleton::Skeleton), CharacterError> {
        let root = root.canonicalize()?;
        let path = root.join(relative).canonicalize()?;
        if !path.starts_with(&root)
            || !(64..=16 * 1024 * 1024).contains(&std::fs::metadata(&path)?.len())
        {
            return Err(CharacterError::Invalid("owned creature path or size"));
        }
        let bytes = std::fs::read(path)?;
        let skeleton = single_rig(&bytes)?;
        Ok((bytes, skeleton))
    }
    fn load_candidate(
        root: &std::path::Path,
        relative: &str,
        bones: usize,
        complementary_death: bool,
    ) -> Result<Self, CharacterError> {
        let root = root.canonicalize()?;
        let path = root.join(relative).canonicalize()?;
        if !path.starts_with(&root) || std::fs::metadata(&path)?.len() > 16 * 1024 * 1024 {
            return Err(CharacterError::Invalid("owned creature path or size"));
        }
        let bytes = std::fs::read(path)?;
        let mut skeletons = formats::skeleton::collect(&bytes)?;
        if skeletons.len() != 1 || skeletons[0].bones.len() != bones {
            return Err(CharacterError::Invalid("expected observed creature rig"));
        }
        Self::assemble_candidate(
            &bytes,
            skeletons.remove(0),
            Some(bones),
            complementary_death,
            false,
            Defeat::Clip,
        )
    }
    /// An assembled look's base model: the model id its owned part file
    /// names (`formats::assembly`) and that model's owned file, or `None`
    /// for an ordinary model file (one with a rig of its own or no base).
    /// Refused when the part file carries motion clips of its own.
    pub fn assembled_base(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<Option<(u16, String)>, CharacterError> {
        let root = root.canonicalize()?;
        let bytes = Self::read_owned(&root, relative)?;
        Self::base_of(&root, &bytes)
    }
    fn base_of(
        root: &std::path::Path,
        look: &[u8],
    ) -> Result<Option<(u16, String)>, CharacterError> {
        if !formats::skeleton::collect(look)?.is_empty() {
            return Ok(None);
        }
        let Some(base) = formats::assembly::base_model(look)? else {
            return Ok(None);
        };
        if !formats::motion::collect(look)?.is_empty() {
            return Err(CharacterError::Invalid(
                "assembled look carries motion clips of its own",
            ));
        }
        let tables = formats::ftable::FileTables::open(root)?;
        let file = tables
            .resolve(formats::ftable::model_slot(base) as usize)
            .ok_or(CharacterError::Invalid(
                "assembled look's base model has no file",
            ))?;
        Ok(Some((base, file.relative_path())))
    }
    /// An assembled look (`formats::assembly`): an owned part file with no
    /// rig of its own, drawn on the rig of the base model its `init`
    /// routine names. The skeleton and every motion clip are the base
    /// file's, chosen by `rule` exactly as for that file alone; the parts
    /// and images are the base file's and the part file's together. Refused
    /// when the part file names no base, when the base file holds no single
    /// rig, or when a part of the look repeats a part name of its base.
    pub fn load_owned_assembled(
        root: &std::path::Path,
        relative: &std::path::Path,
        rule: AssembledRule,
    ) -> Result<Self, CharacterError> {
        let root = root.canonicalize()?;
        let look = Self::read_owned(&root, relative)?;
        let (_, base) =
            Self::base_of(&root, &look)?.ok_or(CharacterError::Invalid("not an assembled look"))?;
        let (bytes, skeleton) = Self::read_one_rig(&root, std::path::Path::new(&base))?;
        let defeat = match rule {
            AssembledRule::Owned => Defeat::Clip,
            AssembledRule::Stationary => Defeat::Stationary,
            AssembledRule::HiddenDefeat => Defeat::HiddenIdle,
            AssembledRule::Layered => Defeat::Layered,
            AssembledRule::BattleStance => Defeat::BattleStance,
            AssembledRule::DeathOverlay => Defeat::DeathOverlay,
        };
        Self::assemble_with(
            &bytes,
            Some(&look),
            skeleton,
            None,
            false,
            false,
            defeat,
            Fit::default(),
        )
    }
    /// An owned DAT under the canonical `root` (bounded size).
    fn read_owned(
        root: &std::path::Path,
        relative: &std::path::Path,
    ) -> Result<Vec<u8>, CharacterError> {
        let path = root.join(relative).canonicalize()?;
        if !path.starts_with(root)
            || !(64..=16 * 1024 * 1024).contains(&std::fs::metadata(&path)?.len())
        {
            return Err(CharacterError::Invalid("owned creature path or size"));
        }
        Ok(std::fs::read(path)?)
    }
    fn assemble_candidate(
        bytes: &[u8],
        skeleton: formats::skeleton::Skeleton,
        expected_bones: Option<usize>,
        complementary_death: bool,
        interactable: bool,
        defeat: Defeat,
    ) -> Result<Self, CharacterError> {
        Self::assemble_with(
            bytes,
            None,
            skeleton,
            expected_bones,
            complementary_death,
            interactable,
            defeat,
            Fit::default(),
        )
    }
    /// `bytes` gives the rig, the clips, parts and images; `look` (an
    /// assembled look's part file) adds its parts and images.
    #[allow(clippy::too_many_arguments)]
    fn assemble_with(
        bytes: &[u8],
        look: Option<&[u8]>,
        skeleton: formats::skeleton::Skeleton,
        expected_bones: Option<usize>,
        complementary_death: bool,
        interactable: bool,
        defeat: Defeat,
        fit: Fit,
    ) -> Result<Self, CharacterError> {
        let bones = skeleton.bones.len();
        if expected_bones.is_some_and(|expected| expected != bones) {
            return Err(CharacterError::Invalid("expected observed creature rig"));
        }
        let mut parts = formats::skinned::collect(bytes)?;
        if fit.edge_overshoot {
            for uv in parts
                .iter_mut()
                .flat_map(|part| part.faces.iter_mut())
                .filter_map(|face| face.uv.as_mut())
                .flat_map(|corners| corners.iter_mut())
                .flat_map(|corner| corner.iter_mut())
            {
                if (-EDGE_OVERSHOOT..0.).contains(uv) {
                    *uv = 0.;
                } else if *uv > 1. && *uv <= 1. + EDGE_OVERSHOOT {
                    *uv = 1.;
                }
            }
        }
        if let Some(look) = look {
            let added = formats::skinned::collect(look)?;
            if added
                .iter()
                .any(|part| parts.iter().any(|base| base.tag == part.tag))
            {
                return Err(CharacterError::Invalid(
                    "assembled look repeats a part of its base",
                ));
            }
            parts.extend(added);
        }
        if parts.is_empty() {
            return Err(CharacterError::Invalid("creature has no mesh"));
        }
        let mut clips = formats::motion::collect(bytes)?;
        fit.apply(&mut clips, &skeleton, &parts)?;
        if defeat == Defeat::MammetDeath {
            if clips.iter().any(|c| c.tag == *b"ded0") {
                return Err(CharacterError::Invalid("Mammet alias conflicts with ded0"));
            }
            let found = clips
                .iter()
                .filter(|c| c.tag == *b"ded5")
                .collect::<Vec<_>>();
            if found.len() != 1 || found[0].bones.len() != 91 {
                return Err(CharacterError::Invalid("missing Mammet ded5 death"));
            }
            let mut down = found[0].clone();
            down.tag = *b"ded0";
            clips.push(down);
        }
        if defeat == Defeat::HiddenIdle {
            if clips
                .iter()
                .any(|c| [*b"ded0", *b"ded1", *b"dft0"].contains(&c.tag))
            {
                return Err(CharacterError::Invalid(
                    "hidden-defeat alias conflicts with an owned death clip",
                ));
            }
            let idle = clips
                .iter()
                .filter(|c| c.tag == *b"idl0")
                .collect::<Vec<_>>();
            if idle.len() != 1 {
                return Err(CharacterError::Invalid("missing/duplicate owned idle clip"));
            }
            let mut down = idle[0].clone();
            down.tag = *b"ded0";
            clips.push(down);
        }
        if defeat == Defeat::AttackVariant {
            if clips.iter().any(|c| c.tag == *b"at00") {
                return Err(CharacterError::Invalid(
                    "attack-variant alias conflicts with an owned strike clip",
                ));
            }
            if !clips.iter().any(|c| c.tag == *b"ded0") {
                return Err(CharacterError::Invalid(
                    "attack-variant export needs an owned death clip",
                ));
            }
            let variants = clips
                .iter()
                .filter(|c| c.tag[..3] == *b"atm")
                .collect::<Vec<_>>();
            if variants.len() != 1 {
                return Err(CharacterError::Invalid(
                    "missing/duplicate owned attack variant",
                ));
            }
            let mut strike = variants[0].clone();
            strike.tag = *b"at00";
            clips.push(strike);
        }
        if defeat == Defeat::Stationary {
            if clips
                .iter()
                .any(|c| c.tag[..3] == *b"run" || c.tag[..3] == *b"wlk")
            {
                return Err(CharacterError::Invalid(
                    "stationary alias conflicts with an owned move clip",
                ));
            }
            let idle = clips
                .iter()
                .filter(|c| c.tag == *b"idl0")
                .collect::<Vec<_>>();
            if idle.len() != 1 {
                return Err(CharacterError::Invalid("missing/duplicate owned idle clip"));
            }
            let mut stay = idle[0].clone();
            stay.tag = *b"run0";
            clips.push(stay);
        }
        if defeat == Defeat::LayeredDeath {
            validate_layered_death(&clips, bones)?;
            clips.retain(|c| c.tag != *b"ded1");
        }
        if defeat == Defeat::DeathOverlay {
            validate_death_overlay(&clips, bones)?;
            clips.retain(|c| c.tag != *b"ded1");
        }
        if defeat == Defeat::Owned {
            if clips.iter().any(|c| c.tag == *b"ded0") {
                return Err(CharacterError::Invalid(
                    "explicit defeat alias conflicts with death clip",
                ));
            }
            let found = clips
                .iter()
                .filter(|c| c.tag == *b"dft0")
                .collect::<Vec<_>>();
            if found.len() != 1 {
                return Err(CharacterError::Invalid(
                    "missing/duplicate owned defeat clip",
                ));
            }
            let mut down = found[0].clone();
            down.tag = *b"ded0";
            clips.push(down);
        }
        if defeat == Defeat::Layered {
            clips = layered_motions(&clips, bones)?;
        }
        if defeat == Defeat::BattleStance {
            clips = battle_stance_motions(&clips, bones)?;
        }
        if interactable {
            let combine = |tags: [[u8; 4]; 3]| -> Result<formats::motion::Motion, CharacterError> {
                let mut layers = Vec::new();
                for tag in tags {
                    let selected: Vec<_> = clips.iter().filter(|clip| clip.tag == tag).collect();
                    if selected.len() != 1 {
                        return Err(CharacterError::Invalid(
                            "missing or duplicate NPC motion layer",
                        ));
                    }
                    layers.push(selected[0]);
                }
                merge_npc_layers(&layers, bones)
            };
            // Maat's owned NPC file has complete idl0/wlk0 tracks instead of
            // Zeid's three disjoint body layers. Retain the actual walk clip;
            // the cache's Move slot uses the common run0 tag.
            let full = |tag| {
                let found = clips.iter().filter(|c| c.tag == tag).collect::<Vec<_>>();
                (found.len() == 1 && found[0].bones.len() == bones).then(|| found[0].clone())
            };
            let (idle, run) = if defeat == Defeat::Npc {
                npc_motions(&clips, bones)?
            } else if let Some(idle) = full(*b"idl0") {
                if clips
                    .iter()
                    .any(|c| [*b"idl1", *b"idl2", *b"run1", *b"run2"].contains(&c.tag))
                {
                    return Err(CharacterError::Invalid(
                        "ambiguous full/layered NPC motions",
                    ));
                }
                // Non-PC NPCs can own both full-rig walk and run tracks.
                // Prefer the actual run for Move; a walk-only NPC keeps its
                // walk as before. Neither is a split PC body layer.
                let mut run = full(*b"run0")
                    .or_else(|| full(*b"wlk0"))
                    .ok_or(CharacterError::Invalid("missing full-body NPC locomotion"))?;
                run.tag = *b"run0";
                (idle, run)
            } else {
                (
                    combine([*b"idl0", *b"idl1", *b"idl2"])?,
                    combine([*b"run0", *b"run1", *b"run2"])?,
                )
            };
            let mut strike = idle.clone();
            strike.tag = *b"at00";
            let mut down = idle.clone();
            down.tag = *b"ded0";
            clips = vec![idle, run, strike, down];
        }
        let death_clips = |tag| {
            clips
                .iter()
                .enumerate()
                .filter_map(|(i, clip)| (clip.tag == tag).then_some(i))
                .collect::<Vec<_>>()
        };
        let death = death_clips(*b"ded0");
        let extra = death_clips(*b"ded1");
        if complementary_death || (!death.is_empty() && !extra.is_empty()) {
            // Owned ded0 covers 28 bones; ded1 contains the other two (14/15).
            // Preserve disjoint tracks when both are present in this rig.
            if death.len() != 1 || extra.len() != 1 {
                return Err(CharacterError::Invalid(
                    "missing or repeated complementary death clips",
                ));
            }
            let extra = clips[extra[0]].clone();
            merge_complementary(&mut clips[death[0]], &extra, bones)?;
        }
        // The corpse loop follows the death clip only where Downed is the
        // rig's own `ded0` (not an alias of another clip or a rebuilt set).
        let own_death = !interactable
            && matches!(
                defeat,
                Defeat::Clip
                    | Defeat::AttackVariant
                    | Defeat::Stationary
                    | Defeat::LayeredDeath
                    | Defeat::DeathOverlay
            );
        select_corpse(&mut clips, bones, own_death);
        let mut images = Vec::new();
        let mut textures = formats::texture::textures(bytes)?;
        if let Some(look) = look {
            textures.extend(formats::texture::textures(look)?);
        }
        for texture in textures {
            let image = engine::surface::RgbaImage {
                width: texture.width,
                height: texture.height,
                pixels: texture.decode_rgba(),
            };
            if let Some((_, existing)) = images.iter().find(|(id, _)| *id == texture.name) {
                if existing != &image {
                    return Err(CharacterError::Invalid("conflicting creature image"));
                }
            } else {
                images.push((texture.name, image));
            }
        }
        let creature = Self::of(AnimatedCharacter {
            binding: Default::default(),
            skeleton,
            parts,
            clips,
            images,
            alternate_surface: None,
            original: None,
        });
        creature.validate()?;
        Ok(creature)
    }

    pub(crate) fn clip(&self, motion: Motion) -> Result<&formats::motion::Motion, CharacterError> {
        let mut matching = self
            .character
            .clips
            .iter()
            .filter(|clip| clip.tag == motion.tag());
        let clip = matching
            .next()
            .ok_or(CharacterError::Invalid("missing creature motion"))?;
        if matching.next().is_some() {
            return Err(CharacterError::Invalid("duplicate creature motion"));
        }
        Ok(clip)
    }
    /// Whether the creature carries its corpse loop ([`Motion::Corpse`]).
    pub fn has_corpse(&self) -> bool {
        self.character.clips.iter().any(|c| c.tag == CORPSE)
    }
    pub fn period(&self, motion: Motion) -> Result<f32, CharacterError> {
        Ok(f32::from(
            self.clip(motion)?.frame_count.saturating_sub(1).max(1),
        ))
    }
    /// re891: the clip's own rate, in clip frames per 60 Hz tick at
    /// playback 1 (SPEC-motion-blend §0.1: `timing` × 0.5). Owned creature
    /// clips store different rates (a rarab's `idl0` 0.5, `btl0` 0.4,
    /// `run0` 1; a lion's `idl0` 0.25), so a clock that steps every clip
    /// at one fixed rate plays most of them several times too fast.
    pub fn frames_per_tick(&self, motion: Motion) -> Result<f32, CharacterError> {
        let timing = self.clip(motion)?.timing;
        if !timing.is_finite() || timing <= 0. {
            return Err(CharacterError::Invalid("invalid creature clip rate"));
        }
        Ok(timing * crate::original_blend::FRAMES_PER_TICK)
    }
    pub fn mesh(&self, motion: Motion, frame: f32) -> Result<MeshData, CharacterError> {
        self.posed(self.clip(motion)?, frame, motion.looping())
    }
    /// A clip of the rig by its own tag, when it holds exactly one (the
    /// rider's mount's walking, back-step and getting-off clips, which no
    /// [`Motion`] names).
    pub fn tagged(&self, tag: [u8; 4]) -> Option<&formats::motion::Motion> {
        let mut matching = self.character.clips.iter().filter(|c| c.tag == tag);
        let clip = matching.next()?;
        matching.next().is_none().then_some(clip)
    }
    /// The last frame of the tagged clip (its period when it loops).
    pub fn tagged_period(&self, tag: [u8; 4]) -> Option<f32> {
        Some(f32::from(
            self.tagged(tag)?.frame_count.saturating_sub(1).max(1),
        ))
    }
    /// The tagged clip's own rate, in clip frames per 60 Hz tick.
    pub fn tagged_frames_per_tick(&self, tag: [u8; 4]) -> Option<f32> {
        let timing = self.tagged(tag)?.timing;
        (timing.is_finite() && timing > 0.)
            .then_some(timing * crate::original_blend::FRAMES_PER_TICK)
    }
    /// The rig posed at `frame` of the tagged clip.
    pub fn tagged_mesh(
        &self,
        tag: [u8; 4],
        frame: f32,
        looping: bool,
    ) -> Result<MeshData, CharacterError> {
        let clip = self
            .tagged(tag)
            .ok_or(CharacterError::Invalid("missing creature clip"))?;
        self.posed(clip, frame, looping)
    }
    /// Whether the creature is built on the bone tree of `body` (the same
    /// bones under the same parents): an alter ego's own model stands on its
    /// race's skeleton, so that race's owned clips play on it.
    pub fn stands_on(&self, body: &AnimatedCharacter) -> bool {
        body.same_bone_tree(&self.character.skeleton)
    }
    pub fn bone_count(&self) -> usize {
        self.character.skeleton.bones.len()
    }

    /// Source-bone frames of this creature pose for effects attached to this
    /// target. Semantic point numbers are a separate model-specific lookup.
    pub fn bone_frames(
        &self,
        motion: Motion,
        frame: f32,
    ) -> Result<Vec<glam::Mat4>, CharacterError> {
        crate::character::sample_creature_pose(
            &self.character.skeleton,
            &[self.clip(motion)?],
            frame,
            motion.looping(),
        )
    }

    /// re717: the ordinary clip with an owned action clip (a monster TP
    /// move's op 0x05 body clip, bounded by this skeleton) mixed over it at
    /// `weight` (0 = the ordinary pose, 1 = the action clip alone).
    pub fn action_bone_frames(
        &self,
        motion: Motion,
        frame: f32,
        action: &[(&formats::motion::Motion, f32)],
        weight: f32,
    ) -> Result<Vec<glam::Mat4>, CharacterError> {
        if action.is_empty()
            || action.iter().any(|(_, at)| !at.is_finite() || *at < 0.)
            || !weight.is_finite()
        {
            return Err(CharacterError::Invalid("invalid creature action layer"));
        }
        let skeleton = &self.character.skeleton;
        if action
            .iter()
            .flat_map(|(clip, _)| &clip.bones)
            .any(|b| b.bone_index as usize >= skeleton.bones.len())
        {
            return Err(CharacterError::Invalid(
                "action clip does not fit this creature's skeleton",
            ));
        }
        let base = crate::character::sample_creature_locals(
            skeleton,
            &[self.clip(motion)?],
            frame,
            motion.looping(),
        )?;
        let clip = crate::character::sample_creature_layers(skeleton, action)?;
        let mixed = base.mix_original(&clip, weight)?;
        crate::character::original_global_pose(skeleton, &mixed, &[])
    }
    /// The pose `weight` of the way from `from` (a motion at a frame) to
    /// `to` (0 = `from` alone, 1 = `to` alone): the cross-fade between two
    /// of the creature's own clips when it changes motion.
    pub fn blended_mesh(
        &self,
        from: (Motion, f32),
        to: (Motion, f32),
        weight: f32,
    ) -> Result<MeshData, CharacterError> {
        let skeleton = &self.character.skeleton;
        let sample = |(motion, frame): (Motion, f32)| {
            crate::character::sample_creature_locals(
                skeleton,
                &[self.clip(motion)?],
                frame,
                motion.looping(),
            )
        };
        let mixed = sample(from)?.mix_original(&sample(to)?, weight)?;
        let pose = crate::character::original_global_pose(skeleton, &mixed, &[])?;
        let mut mesh = crate::character::pose_mesh(&self.character.parts, &pose)?;
        for vertex in &mut mesh.vertices {
            vertex.color = [1.; 3];
        }
        Ok(mesh)
    }
    pub fn action_mesh(
        &self,
        motion: Motion,
        frame: f32,
        action: &[(&formats::motion::Motion, f32)],
        weight: f32,
    ) -> Result<MeshData, CharacterError> {
        let pose = self.action_bone_frames(motion, frame, action, weight)?;
        let mut mesh = crate::character::pose_mesh(&self.character.parts, &pose)?;
        for vertex in &mut mesh.vertices {
            vertex.color = [1.; 3];
        }
        Ok(mesh)
    }
    /// Bone frames of the same composition `event_controllers_mesh` draws:
    /// the ordinary owned clip with the event body controllers layered on top.
    /// Event actor effects attach to these, never to the bare ordinary pose.
    /// Full selected bind/track identity for the actor-owned named scheduler.
    pub fn event_character(&self) -> &AnimatedCharacter {
        &self.character
    }
    /// Local pose of the strict event composition: the ordinary owned clip, or
    /// an event-selected ordinary family `base` (79), then the event body
    /// controllers. A looping base family keeps its own clock from `frame`.
    pub(crate) fn event_locals(
        &self,
        motion: Motion,
        frame: f32,
        base: Option<&formats::motion::Motion>,
        controllers: &crate::original_emote::event_motion::BodyControllers,
    ) -> Result<crate::character::LocalPose, CharacterError> {
        let (clip, looping) = match base {
            Some(clip) => (clip, true),
            None => (self.clip(motion)?, motion.looping()),
        };
        let local = crate::character::sample_creature_locals(
            &self.character.skeleton,
            &[clip],
            frame,
            looping,
        )?;
        self.character.event_controllers_local(controllers, &local)
    }
    pub fn event_controllers_bone_frames(
        &self,
        motion: Motion,
        frame: f32,
        controllers: &crate::original_emote::event_motion::BodyControllers,
    ) -> Result<Vec<glam::Mat4>, CharacterError> {
        self.event_controllers_bone_frames_with_base(motion, frame, None, controllers)
    }
    pub fn event_controllers_bone_frames_with_base(
        &self,
        motion: Motion,
        frame: f32,
        base: Option<&formats::motion::Motion>,
        controllers: &crate::original_emote::event_motion::BodyControllers,
    ) -> Result<Vec<glam::Mat4>, CharacterError> {
        let local = self.event_locals(motion, frame, base, controllers)?;
        crate::character::original_global_pose(&self.character.skeleton, &local, &[])
    }
    pub fn event_controllers_mesh(
        &self,
        motion: Motion,
        frame: f32,
        controllers: &crate::original_emote::event_motion::BodyControllers,
    ) -> Result<MeshData, CharacterError> {
        self.event_controllers_mesh_with_base(motion, frame, None, controllers)
    }
    pub fn event_controllers_mesh_with_base(
        &self,
        motion: Motion,
        frame: f32,
        base: Option<&formats::motion::Motion>,
        controllers: &crate::original_emote::event_motion::BodyControllers,
    ) -> Result<MeshData, CharacterError> {
        let pose =
            self.event_controllers_bone_frames_with_base(motion, frame, base, controllers)?;
        let mut mesh = crate::character::pose_mesh(&self.character.parts, &pose)?;
        for vertex in &mut mesh.vertices {
            vertex.color = [1.; 3];
        }
        Ok(mesh)
    }
    /// An event scheduler layered over this creature's ordinary owned pose.
    pub fn event_mesh(
        &self,
        motion: Motion,
        frame: f32,
        routine: &crate::original_emote::EventRoutine,
        ticks: f32,
    ) -> Result<MeshData, CharacterError> {
        let local = crate::character::sample_creature_locals(
            &self.character.skeleton,
            &[self.clip(motion)?],
            frame,
            motion.looping(),
        )?;
        let local = self.character.event_local_rig(routine, &local, ticks)?;
        let pose = crate::character::original_global_pose(&self.character.skeleton, &local, &[])?;
        let mut mesh = crate::character::pose_mesh(&self.character.parts, &pose)?;
        for vertex in &mut mesh.vertices {
            vertex.color = [1.; 3];
        }
        Ok(mesh)
    }
    /// One clip posed through the client's motion · bind composition.
    fn posed(
        &self,
        clip: &formats::motion::Motion,
        frame: f32,
        looping: bool,
    ) -> Result<MeshData, CharacterError> {
        let pose = crate::character::sample_creature_pose(
            &self.character.skeleton,
            &[clip],
            frame,
            looping,
        )?;
        let mut mesh = crate::character::pose_mesh(&self.character.parts, &pose)?;
        for vertex in &mut mesh.vertices {
            vertex.color = [1.; 3];
        }
        Ok(mesh)
    }
    pub fn surface(&self) -> Result<MeshSurface, CharacterError> {
        let mut surface = self.character.surface()?;
        // Own opaque silhouette policy for this candidate: preserve both observed
        // nonzero BC2 alpha levels (119/136), discard only transparent texels.
        // The Hume threshold would cut alternating wing texels. This does not
        // establish retail blending semantics or rewrite decoded image bytes.
        for vertex in &mut surface.vertices {
            vertex.alpha_cutoff = 1. / 255.;
        }
        Ok(surface)
    }
    pub(crate) fn validate(&self) -> Result<(), CharacterError> {
        let surface = self.surface()?;
        if surface.images.len() <= 1 || surface.images.len() > 256 {
            return Err(CharacterError::Invalid("invalid creature image count"));
        }
        if surface.images.iter().any(|image| {
            image.width == 0
                || image.height == 0
                || u64::from(image.width) * u64::from(image.height) * 4 != image.pixels.len() as u64
        }) {
            return Err(CharacterError::Invalid("invalid creature image dimensions"));
        }
        let corpse = self.has_corpse().then_some(Motion::Corpse);
        for motion in [Motion::Idle, Motion::Move, Motion::Strike, Motion::Downed]
            .into_iter()
            .chain(corpse)
        {
            let clip = self.clip(motion)?;
            if clip.frame_count == 0 || clip.frame_count > 4096 || clip.bones.is_empty() {
                return Err(CharacterError::Invalid("invalid creature motion counts"));
            }
            for frame in 0..clip.frame_count {
                // Validate even the stored closing frame before loop wrapping.
                let mesh = self.posed(clip, f32::from(frame), false)?;
                if mesh.is_empty() || mesh.vertices.len() != surface.vertices.len() {
                    return Err(CharacterError::Invalid(
                        "invalid creature mesh/surface size",
                    ));
                }
            }
        }
        if surface.vertices.iter().any(|v| {
            v.layer as usize >= surface.images.len()
                || v.uv
                    .iter()
                    .any(|n| !n.is_finite() || !(0. ..=1.).contains(n))
        }) {
            return Err(CharacterError::Invalid("invalid creature surface"));
        }
        Ok(())
    }
}

/// re756: the idle and move clips of a town NPC's own model
/// (`Defeat::Npc`): a full-rig idle, else three idle layers, else one idle
/// leaving at most [`NPC_UNTRACKED`] bones at their bind pose; the move is
/// the same shape's run, else its walk, else (a model that never walks) the
/// idle itself. Only owned clips; nothing is invented or blended.
fn npc_motions(
    clips: &[formats::motion::Motion],
    bones: usize,
) -> Result<(formats::motion::Motion, formats::motion::Motion), CharacterError> {
    let found = |tag: [u8; 4]| clips.iter().filter(|c| c.tag == tag).collect::<Vec<_>>();
    let one = |tag| {
        let f = found(tag);
        (f.len() == 1).then(|| f[0].clone())
    };
    let tracked = |clip: &formats::motion::Motion| {
        let set: std::collections::BTreeSet<u32> =
            clip.bones.iter().map(|b| b.bone_index).collect();
        (set.len() == clip.bones.len() && set.iter().all(|&i| (i as usize) < bones))
            .then_some(set.len())
    };
    let near_full = |clip: &formats::motion::Motion| {
        tracked(clip).is_some_and(|n| n + NPC_UNTRACKED >= bones && n > 0)
    };
    let layered = |tags: [[u8; 4]; 3]| -> Option<formats::motion::Motion> {
        let mut layers = Vec::new();
        for tag in tags {
            let f = found(tag);
            if f.len() != 1 {
                return None;
            }
            layers.push(f[0]);
        }
        merge_npc_layers(&layers, bones).ok()
    };
    let single = |tag| one(tag).filter(|c| near_full(c));
    let (idle, layers) = match single(*b"idl0").filter(|_| found(*b"idl1").is_empty()) {
        Some(idle) => (idle, false),
        None => (
            layered([*b"idl0", *b"idl1", *b"idl2"])
                .ok_or(CharacterError::Invalid("missing owned NPC idle"))?,
            true,
        ),
    };
    let moving = if layers {
        layered([*b"run0", *b"run1", *b"run2"]).or_else(|| layered([*b"wlk0", *b"wlk1", *b"wlk2"]))
    } else {
        single(*b"run0").or_else(|| single(*b"wlk0"))
    };
    let mut run = moving.unwrap_or_else(|| idle.clone());
    run.tag = *b"run0";
    Ok((idle, run))
}

/// re767: the four slots of a three-layer hostile body (`Defeat::Layered`),
/// each its three owned layers joined (`merge_npc_layers`: same frame count
/// and timing, disjoint, every bone once). Move is the run layers, else the
/// walk layers. A rig whose `idl0` already covers every bone is refused
/// (it is an ordinary rig, not a layered one).
fn layered_motions(
    clips: &[formats::motion::Motion],
    bones: usize,
) -> Result<Vec<formats::motion::Motion>, CharacterError> {
    let join = |base: [u8; 3], tag: [u8; 4]| -> Result<formats::motion::Motion, CharacterError> {
        let mut layers = Vec::new();
        for part in *b"012" {
            let want = [base[0], base[1], base[2], part];
            let found: Vec<_> = clips.iter().filter(|c| c.tag == want).collect();
            if found.len() != 1 {
                return Err(CharacterError::Invalid(
                    "layered export needs each slot's three owned layers once",
                ));
            }
            layers.push(found[0]);
        }
        let mut merged = merge_npc_layers(&layers, bones)?;
        merged.tag = tag;
        Ok(merged)
    };
    if clips
        .iter()
        .any(|c| c.tag == *b"idl0" && c.bones.len() == bones)
    {
        return Err(CharacterError::Invalid(
            "layered export refuses a full-rig idle",
        ));
    }
    let idle = join(*b"idl", *b"idl0")?;
    let run = join(*b"run", *b"run0").or_else(|_| join(*b"wlk", *b"run0"))?;
    let strike = join(*b"at0", *b"at00")?;
    let down = join(*b"ded", *b"ded0")?;
    Ok(vec![idle, run, strike, down])
}

/// re767: the four slots of a hostile rig with no strike clip
/// (`Defeat::BattleStance`): its own `idl0`, `run0` (else `wlk0`) and
/// `ded0`, and its own battle stance `btl0` as Strike, each leaving at most
/// [`NPC_UNTRACKED`] bones at their bind pose (the Air and Thunder
/// elementals' body clips track 14 of 15). Refused when the rig carries any
/// `at*` clip (it has a strike of its own) or any of those clips is
/// missing, repeated or tracks a bone twice or outside the rig.
fn battle_stance_motions(
    clips: &[formats::motion::Motion],
    bones: usize,
) -> Result<Vec<formats::motion::Motion>, CharacterError> {
    if clips.iter().any(|c| c.tag[..2] == *b"at") {
        return Err(CharacterError::Invalid(
            "battle-stance export refuses a rig with a strike clip",
        ));
    }
    let full = |tag: [u8; 4]| {
        let found: Vec<_> = clips.iter().filter(|c| c.tag == tag).collect();
        let set: std::collections::BTreeSet<usize> = found
            .first()
            .map(|c| c.bones.iter().map(|b| b.bone_index as usize).collect())
            .unwrap_or_default();
        (found.len() == 1
            && set.len() == found[0].bones.len()
            && set.iter().all(|&b| b < bones)
            && set.len() + NPC_UNTRACKED >= bones
            && !set.is_empty())
        .then(|| found[0].clone())
    };
    let missing = || CharacterError::Invalid("battle-stance export needs its own body clips");
    let idle = full(*b"idl0").ok_or_else(missing)?;
    let mut run = full(*b"run0")
        .or_else(|| full(*b"wlk0"))
        .ok_or_else(missing)?;
    run.tag = *b"run0";
    let mut strike = full(*b"btl0").ok_or_else(missing)?;
    strike.tag = *b"at00";
    let down = full(*b"ded0").ok_or_else(missing)?;
    Ok(vec![idle, run, strike, down])
}

/// re756: the most bones a town NPC's single idle may leave untracked (the
/// face bones its `eye*`/`mou*` clips move, a tail or a held prop).
const NPC_UNTRACKED: usize = 8;

fn merge_npc_layers(
    layers: &[&formats::motion::Motion],
    bones: usize,
) -> Result<formats::motion::Motion, CharacterError> {
    let mut merged = (*layers
        .first()
        .ok_or(CharacterError::Invalid("no NPC motion layers"))?)
    .clone();
    merged.bones = layers
        .iter()
        .flat_map(|clip| clip.bones.iter().cloned())
        .collect();
    merged.bones.sort_by_key(|bone| bone.bone_index);
    if layers
        .iter()
        .any(|clip| clip.frame_count != merged.frame_count || clip.timing != merged.timing)
        || merged.bones.len() != bones
        || merged
            .bones
            .iter()
            .enumerate()
            .any(|(i, bone)| bone.bone_index as usize != i)
    {
        return Err(CharacterError::Invalid(
            "NPC motion layers must share timing and cover disjoint rig bones",
        ));
    }
    Ok(merged)
}

/// The `LayeredDeath` rule: one full-rig `ded0`; one `ded1` over a strict
/// subset of bones with `ded0`'s frame count and timing; and one `idl1` and
/// one `run1` over exactly the same bones (the rig's own overlay layer).
fn validate_layered_death(
    clips: &[formats::motion::Motion],
    bones: usize,
) -> Result<(), CharacterError> {
    let one = |tag: [u8; 4]| {
        let found = clips.iter().filter(|c| c.tag == tag).collect::<Vec<_>>();
        (found.len() == 1).then(|| found[0])
    };
    let indices = |clip: &formats::motion::Motion| {
        let mut i = clip.bones.iter().map(|b| b.bone_index).collect::<Vec<_>>();
        i.sort_unstable();
        i
    };
    let (Some(death), Some(layer), Some(idle), Some(run)) =
        (one(*b"ded0"), one(*b"ded1"), one(*b"idl1"), one(*b"run1"))
    else {
        return Err(CharacterError::Invalid(
            "layered-death export needs one ded0, ded1, idl1 and run1",
        ));
    };
    let full = indices(death);
    let overlay = indices(layer);
    if full.len() != bones
        || full.iter().enumerate().any(|(i, b)| *b as usize != i)
        || overlay.is_empty()
        || overlay.len() >= bones
        || overlay.windows(2).any(|w| w[0] == w[1])
        || layer.frame_count != death.frame_count
        || layer.timing != death.timing
        || indices(idle) != overlay
        || indices(run) != overlay
    {
        return Err(CharacterError::Invalid(
            "layered-death export needs a full-rig ded0 and the rig's own overlay ded1",
        ));
    }
    Ok(())
}

/// re778: the `DeathOverlay` rule: one full-rig `ded0`; one `ded1` over a
/// strict subset of bones with `ded0`'s frame count and timing; one `cor1`
/// over exactly the same bones; no `idl*`, `run*` or `wlk*` over them alone.
fn validate_death_overlay(
    clips: &[formats::motion::Motion],
    bones: usize,
) -> Result<(), CharacterError> {
    let one = |tag: [u8; 4]| {
        let found = clips.iter().filter(|c| c.tag == tag).collect::<Vec<_>>();
        (found.len() == 1).then(|| found[0])
    };
    let indices = |clip: &formats::motion::Motion| {
        let mut i = clip.bones.iter().map(|b| b.bone_index).collect::<Vec<_>>();
        i.sort_unstable();
        i
    };
    let (Some(death), Some(layer), Some(corpse)) = (one(*b"ded0"), one(*b"ded1"), one(*b"cor1"))
    else {
        return Err(CharacterError::Invalid(
            "death-overlay export needs one ded0, ded1 and cor1",
        ));
    };
    let full = indices(death);
    let overlay = indices(layer);
    let moving_overlay = clips.iter().any(|c| {
        (c.tag[..3] == *b"idl" || c.tag[..3] == *b"run" || c.tag[..3] == *b"wlk")
            && indices(c) == overlay
    });
    if full.len() != bones
        || full.iter().enumerate().any(|(i, b)| *b as usize != i)
        || overlay.is_empty()
        || overlay.len() >= bones
        || overlay.windows(2).any(|w| w[0] == w[1])
        || layer.frame_count != death.frame_count
        || layer.timing != death.timing
        || indices(corpse) != overlay
        || moving_overlay
    {
        return Err(CharacterError::Invalid(
            "death-overlay export needs a full-rig ded0 and a ded1 over its cor1 layer",
        ));
    }
    Ok(())
}

/// Keep the rig's corpse loop `cor0` (the clip the client's `dead` routine
/// loops after `ded?`) when `own_death` holds and it fits the death clip:
/// one `cor0`, joined with its complementary `cor1` where the death clip was
/// joined with `ded1`, tracking exactly the bones the death clip tracks.
/// Otherwise every `cor0` is dropped and the cache holds the death clip's
/// last frame, as before.
fn select_corpse(clips: &mut Vec<formats::motion::Motion>, bones: usize, own_death: bool) {
    let indices = |clip: &formats::motion::Motion| {
        let mut i: Vec<u32> = clip.bones.iter().map(|b| b.bone_index).collect();
        i.sort_unstable();
        i
    };
    let one = |clips: &[formats::motion::Motion], tag: [u8; 4]| {
        let found: Vec<usize> = (0..clips.len()).filter(|i| clips[*i].tag == tag).collect();
        (found.len() == 1).then(|| found[0])
    };
    let corpse = (|| {
        if !own_death {
            return None;
        }
        let death = one(clips, *b"ded0")?;
        let mut corpse = clips[one(clips, CORPSE)?].clone();
        if one(clips, *b"ded1").is_some() && clips[death].bones.len() == bones {
            if let Some(layer) = one(clips, *b"cor1") {
                if corpse.bones.len() < bones {
                    let layer = clips[layer].clone();
                    merge_complementary(&mut corpse, &layer, bones).ok()?;
                }
            }
        }
        let rate = corpse.timing;
        (corpse.frame_count > 0
            && corpse.frame_count <= 4096
            && rate.is_finite()
            && rate > 0.
            && indices(&corpse) == indices(&clips[death]))
        .then_some(corpse)
    })();
    clips.retain(|c| c.tag != CORPSE);
    clips.extend(corpse);
}

fn merge_complementary(
    main: &mut formats::motion::Motion,
    extra: &formats::motion::Motion,
    bones: usize,
) -> Result<(), CharacterError> {
    let mut merged = main.bones.clone();
    merged.extend(extra.bones.iter().cloned());
    merged.sort_by_key(|bone| bone.bone_index);
    if main.frame_count != extra.frame_count
        || main.timing != extra.timing
        || merged.len() != bones
        || merged
            .iter()
            .enumerate()
            .any(|(i, b)| b.bone_index as usize != i)
    {
        return Err(CharacterError::Invalid(
            "death clips must have matching timing and complementary bones",
        ));
    }
    main.bones = merged;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The corpse loop is kept only when it tracks the death clip's bones,
    /// joined with `cor1` where the death clip was joined with `ded1`.
    #[test]
    fn corpse_loop_follows_the_death_clip_or_is_dropped() {
        use formats::motion::{BoneTracks, Motion, Track};
        let bone = |index| BoneTracks {
            bone_index: index,
            rotation: std::array::from_fn(|_| Track {
                reference: 0,
                constant: 0.,
                samples: vec![],
            }),
            translation: std::array::from_fn(|_| Track {
                reference: 0,
                constant: 0.,
                samples: vec![],
            }),
            scale: std::array::from_fn(|_| Track {
                reference: 0,
                constant: 1.,
                samples: vec![],
            }),
        };
        let clip = |tag: &[u8; 4], bones: &[u32]| Motion {
            tag: *tag,
            frame_count: 4,
            timing: 0.5,
            record_offset: 0,
            header_word: 0,
            bones: bones.iter().map(|b| bone(*b)).collect(),
        };
        let tags = |clips: &[Motion]| clips.iter().map(|c| c.tag).collect::<Vec<_>>();
        // Full-rig death and corpse: kept.
        let mut clips = vec![clip(b"ded0", &[0, 1, 2]), clip(b"cor0", &[0, 1, 2])];
        select_corpse(&mut clips, 3, true);
        assert!(tags(&clips).contains(&CORPSE));
        // Not the rig's own death: dropped.
        let mut clips = vec![clip(b"ded0", &[0, 1, 2]), clip(b"cor0", &[0, 1, 2])];
        select_corpse(&mut clips, 3, false);
        assert!(!tags(&clips).contains(&CORPSE));
        // A corpse over other bones than the death clip: dropped.
        let mut clips = vec![clip(b"ded0", &[0, 1, 2]), clip(b"cor0", &[0, 1])];
        select_corpse(&mut clips, 3, true);
        assert!(!tags(&clips).contains(&CORPSE));
        // Two corpse loops: dropped.
        let mut clips = vec![
            clip(b"ded0", &[0, 1, 2]),
            clip(b"cor0", &[0, 1, 2]),
            clip(b"cor0", &[0, 1, 2]),
        ];
        select_corpse(&mut clips, 3, true);
        assert!(!tags(&clips).contains(&CORPSE));
        // A death joined with ded1: the corpse is joined with cor1.
        let mut clips = vec![
            clip(b"ded0", &[0, 1, 2]),
            clip(b"ded1", &[2]),
            clip(b"cor0", &[0, 1]),
            clip(b"cor1", &[2]),
        ];
        select_corpse(&mut clips, 3, true);
        let corpse = clips.iter().find(|c| c.tag == CORPSE).unwrap();
        assert_eq!(corpse.bones.len(), 3);
    }

    /// Owned contract: the monster bodies of the engine's table that hold
    /// a death clip `ded0` mostly hold the corpse loop `cor0` too, and an
    /// ordinary owned conversion keeps it (a version-2 cache). Prints the
    /// counts; a few rigs have none or one over other bones.
    #[test]
    fn owned_monster_bodies_with_ded0_hold_cor0() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let rows = crate::monster_models::table().unwrap();
        let mut seen = std::collections::BTreeSet::new();
        let (mut with_death, mut with_corpse, mut converted, mut kept) = (0, 0, 0, 0);
        for row in &rows {
            if row.model.is_none() || !seen.insert(row.source.clone()) {
                continue;
            }
            let Ok(bytes) = std::fs::read(root.join(&row.source)) else {
                continue;
            };
            let Ok(clips) = formats::motion::collect(&bytes) else {
                continue;
            };
            if !clips.iter().any(|c| c.tag == *b"ded0") {
                continue;
            }
            with_death += 1;
            if clips.iter().any(|c| c.tag == CORPSE) {
                with_corpse += 1;
                // Convert a sample of the plain owned rows.
                if converted < 24 && row.export == crate::monster_models::Export::Owned {
                    if let Ok(creature) =
                        row.export
                            .load_fitted(root, std::path::Path::new(&row.source), row.fit)
                    {
                        converted += 1;
                        if creature.has_corpse() {
                            kept += 1;
                            let bytes = creature.encode().unwrap();
                            assert_eq!(bytes[8..12], 2u32.to_le_bytes());
                            let back = Creature::decode(&bytes).unwrap();
                            assert!(back.has_corpse());
                            assert!(back.period(Motion::Corpse).unwrap() > 0.);
                        }
                    }
                }
            }
        }
        eprintln!(
            "cor0: {with_corpse} of {with_death} monster files with ded0; kept by {kept} of {converted} converted"
        );
        assert!(with_death > 0 && with_corpse * 2 > with_death);
        assert!(converted > 0 && kept * 2 > converted);
    }
    #[test]
    fn complementary_motion_preserves_tracks_and_rejects_overlap_or_timing_mismatch() {
        use formats::motion::{BoneTracks, Motion, Track};
        let bone = |index| BoneTracks {
            bone_index: index,
            rotation: std::array::from_fn(|_| Track {
                reference: 0,
                constant: 0.,
                samples: vec![],
            }),
            translation: std::array::from_fn(|_| Track {
                reference: 0,
                constant: 0.,
                samples: vec![],
            }),
            scale: std::array::from_fn(|_| Track {
                reference: 0,
                constant: 1.,
                samples: vec![],
            }),
        };
        let main = Motion {
            tag: *b"ded0",
            record_offset: 0,
            header_word: 0,
            frame_count: 27,
            timing: 0.5,
            bones: vec![bone(0), bone(2)].into(),
        };
        let extra = Motion {
            tag: *b"ded1",
            bones: vec![bone(1)].into(),
            ..main.clone()
        };
        let mut copy = main.clone();
        merge_complementary(&mut copy, &extra, 3).unwrap();
        assert_eq!(copy.bones, vec![bone(0), bone(1), bone(2)].into());
        let combined = merge_npc_layers(&[&main, &extra], 3).unwrap();
        assert_eq!(combined.bones, copy.bones);
        assert!(merge_npc_layers(&[&main, &main], 3).is_err());
        assert!(merge_npc_layers(&[&main], 3).is_err());
        for invalid in [
            Motion {
                frame_count: 26,
                ..extra.clone()
            },
            Motion {
                timing: 1.,
                ..extra.clone()
            },
            Motion {
                bones: vec![bone(2)].into(),
                ..extra.clone()
            },
        ] {
            let mut copy = main.clone();
            assert!(merge_complementary(&mut copy, &invalid, 3).is_err());
            assert_eq!(copy, main);
        }
    }
    /// re891: the owned clips carry their own rates, and the creature clock
    /// reads them: a rarab idles at half the old fixed 30 frames per second
    /// and its battle stance at 0.4 of it; its run and strike are timing 1.
    #[test]
    fn owned_creature_clip_rates_are_each_clips_own() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let rarab =
            Creature::load_owned_candidate(root, std::path::Path::new("ROM/172/69.DAT")).unwrap();
        for (motion, timing) in [
            (Motion::Idle, 0.5),
            (Motion::Move, 1.),
            (Motion::Strike, 1.),
            (Motion::Downed, 0.5),
        ] {
            assert_eq!(rarab.frames_per_tick(motion).unwrap(), timing * 0.5);
        }
        // The death clip reaches its last frame at tick 100, the client's.
        let ded = rarab.period(Motion::Downed).unwrap();
        assert_eq!(ded / rarab.frames_per_tick(Motion::Downed).unwrap(), 100.);
    }
    #[test]
    fn owned_moblin_attack_variant_is_its_own_strike_and_refused_elsewhere() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let moblin = std::path::Path::new("ROM/146/109.DAT");
        // The ordinary export refuses the moblin body (no at00 strike).
        assert!(Creature::load_owned_candidate(root, moblin).is_err());
        let creature = Creature::load_owned_attack_variant(root, moblin).unwrap();
        let strike = creature.clip(Motion::Strike).unwrap();
        let variant = creature
            .character
            .clips
            .iter()
            .find(|c| c.tag == *b"atm5")
            .unwrap();
        assert_eq!(strike.bones, variant.bones);
        assert_eq!(strike.frame_count, variant.frame_count);
        assert_eq!(creature.clip(Motion::Downed).unwrap().tag, *b"ded0");
        // A rig with its own at00 (the goblin body) is refused.
        assert!(
            Creature::load_owned_attack_variant(root, std::path::Path::new("ROM/155/103.DAT"))
                .is_err()
        );
    }
    #[test]
    fn layered_death_keeps_the_full_rig_track_and_refuses_anything_else() {
        use formats::motion::{BoneTracks, Motion as Clip, Track};
        let bone = |index| BoneTracks {
            bone_index: index,
            rotation: std::array::from_fn(|_| Track {
                reference: 0,
                constant: 0.,
                samples: vec![],
            }),
            translation: std::array::from_fn(|_| Track {
                reference: 0,
                constant: 0.,
                samples: vec![],
            }),
            scale: std::array::from_fn(|_| Track {
                reference: 0,
                constant: 1.,
                samples: vec![],
            }),
        };
        let clip = |tag: &[u8; 4], bones: &[u32], frames, timing| Clip {
            tag: *tag,
            record_offset: 0,
            header_word: 0,
            frame_count: frames,
            timing,
            bones: bones.iter().map(|b| bone(*b)).collect(),
        };
        let rig = [0, 1, 2, 3];
        let layer = [1, 3];
        let good = vec![
            clip(b"ded0", &rig, 68, 0.5),
            clip(b"ded1", &layer, 68, 0.5),
            clip(b"idl1", &layer, 31, 0.5),
            clip(b"run1", &layer, 17, 0.5),
        ];
        validate_layered_death(&good, 4).unwrap();
        let refused = |edit: &dyn Fn(&mut Vec<Clip>)| {
            let mut c = good.clone();
            edit(&mut c);
            assert!(validate_layered_death(&c, 4).is_err());
        };
        // Timing or frame count differ.
        refused(&|c| c[1].timing = 1.);
        refused(&|c| c[1].frame_count = 67);
        // A complementary ded0 (the ordinary rule's case) is not full.
        refused(&|c| c[0] = clip(b"ded0", &[0, 2], 68, 0.5));
        // ded1 over other bones than the rig's own idle/run layer.
        refused(&|c| c[1] = clip(b"ded1", &[0, 3], 68, 0.5));
        // ded1 over the whole rig is not an overlay.
        refused(&|c| c[1] = clip(b"ded1", &rig, 68, 0.5));
        // Missing or repeated clips.
        refused(&|c| {
            c.remove(1);
        });
        refused(&|c| {
            c.remove(3);
        });
        refused(&|c| c.push(clip(b"ded1", &layer, 68, 0.5)));
    }
    #[test]
    fn owned_khimaira_converts_only_through_the_layered_death_export() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let khimaira = std::path::Path::new("ROM/250/64.DAT");
        // Every earlier export refuses it.
        assert!(Creature::load_owned_candidate(root, khimaira).is_err());
        assert!(Creature::load_owned_with_defeat(root, khimaira, true).is_err());
        assert!(Creature::load_owned_hidden_defeat(root, khimaira).is_err());
        assert!(Creature::load_owned_attack_variant(root, khimaira).is_err());
        let creature = Creature::load_owned_layered_death(root, khimaira).unwrap();
        assert_eq!(
            creature.identity().unwrap(),
            world_core::toau_chapter_four::KHIMAIRA_MODEL
        );
        let bytes = std::fs::read(root.join(khimaira)).unwrap();
        let owned = formats::motion::collect(&bytes)
            .unwrap()
            .into_iter()
            .find(|c| c.tag == *b"ded0")
            .unwrap();
        let down = creature.clip(Motion::Downed).unwrap();
        assert_eq!(down.bones, owned.bones);
        assert_eq!(down.frame_count, owned.frame_count);
        assert_eq!(creature.character.skeleton.bones.len(), 115);
        // Rigs that convert ordinarily (Cerberus) or carry complementary
        // death clips are refused here.
        for other in ["ROM/250/62.DAT", "ROM/4/111.DAT"] {
            assert!(
                Creature::load_owned_layered_death(root, std::path::Path::new(other)).is_err(),
                "{other}"
            );
        }
    }
    #[test]
    fn owned_omega_and_ultima_rigs_are_the_bound_identities() {
        // 27P: monster models 1077 (`infe`, images `p_omega*`) and 1076
        // (`genu`, images `ultima*`), file id = 1300 + model id.
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        for (file, image, model) in [
            (
                "ROM3/9/83.DAT",
                &b"tim     p_omega0"[..],
                world_core::promathia_zones::OMEGA_MODEL,
            ),
            (
                "ROM3/9/82.DAT",
                b"tim     ultima01",
                world_core::promathia_zones::ULTIMA_MODEL,
            ),
        ] {
            let path = std::path::Path::new(file);
            let creature = Creature::load_owned_candidate(root, path).unwrap();
            assert_eq!(creature.identity().unwrap(), model, "{file}");
            assert!(creature.clip(Motion::Downed).is_ok(), "{file}");
            let bytes = std::fs::read(root.join(file)).unwrap();
            assert!(formats::texture::textures(&bytes)
                .unwrap()
                .iter()
                .any(|t| t.name[..] == *image));
        }
        // Model 1075 carries Ultima's images but no death clip.
        assert!(
            Creature::load_owned_candidate(root, std::path::Path::new("ROM3/9/81.DAT")).is_err()
        );
    }
    #[test]
    fn owned_worm_converts_only_through_the_stationary_export() {
        // Gate M1: worm model 424 (`mimi`) has idle/strike/death but no move.
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let worm = std::path::Path::new("ROM/5/64.DAT");
        assert!(Creature::load_owned_candidate(root, worm).is_err());
        let creature = Creature::load_owned_stationary(root, worm).unwrap();
        assert_eq!(creature.identity().unwrap(), 0x83e1505aeb3670ab);
        assert_eq!(
            creature.clip(Motion::Move).unwrap().bones.len(),
            creature.clip(Motion::Idle).unwrap().bones.len()
        );
        // A rig with its own run track is refused (the brown rabbit, model 268).
        assert!(
            Creature::load_owned_stationary(root, std::path::Path::new("ROM/172/69.DAT")).is_err()
        );
    }
    /// re767: the shadow's three-layer body converts only through the
    /// layered export (each slot its own three layers, all 99 bones), the
    /// elemental (no strike clip) only through the battle-stance export
    /// (Strike its own `btl0`), and the gigas files whose flaps are
    /// positions-only records through the ordinary export.
    #[test]
    fn owned_shadow_elemental_and_gigas_convert_through_their_exports() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let shadow = std::path::Path::new("ROM/6/32.DAT");
        assert!(Creature::load_owned_candidate(root, shadow).is_err());
        assert!(Creature::load_owned_battle_stance(root, shadow).is_err());
        let c = Creature::load_owned_layered(root, shadow).unwrap();
        assert_eq!(c.identity().unwrap(), 0x8fcc7ab1ca03179a);
        for motion in [Motion::Idle, Motion::Move, Motion::Strike, Motion::Downed] {
            assert_eq!(c.clip(motion).unwrap().bones.len(), 99, "{motion:?}");
        }
        assert_eq!(c.clip(Motion::Strike).unwrap().frame_count, 46);
        let elemental = std::path::Path::new("ROM/5/71.DAT");
        assert!(Creature::load_owned_candidate(root, elemental).is_err());
        assert!(Creature::load_owned_layered(root, elemental).is_err());
        let c = Creature::load_owned_battle_stance(root, elemental).unwrap();
        assert_eq!(c.identity().unwrap(), 0xa77eeb4ca329b475);
        assert_eq!(c.clip(Motion::Strike).unwrap().frame_count, 29);
        // The Air elemental's body clips track 14 of its 15 bones.
        assert!(
            Creature::load_owned_battle_stance(root, std::path::Path::new("ROM/5/73.DAT")).is_ok()
        );
        // A rig with its own strike is refused by both re767 exports (the
        // leech, model 277).
        let leech = std::path::Path::new("ROM/4/114.DAT");
        assert!(Creature::load_owned_battle_stance(root, leech).is_err());
        assert!(Creature::load_owned_layered(root, leech).is_err());
        assert!(Creature::load_owned_candidate(root, leech).is_ok());
        let gigas =
            Creature::load_owned_candidate(root, std::path::Path::new("ROM/7/55.DAT")).unwrap();
        assert_eq!(gigas.identity().unwrap(), 0x0dd3436070f13b67);
        assert_eq!(gigas.bone_count(), 69);
    }
    /// re778: the gnat (model 2012, `ROM/306/65.DAT`): its 4-bone `ded1`
    /// overlays the layer of its corpse overlay `cor1` while its `idl1`,
    /// `run1` are full-rig variants. Only the death-overlay export takes it,
    /// Downed is its full-rig `ded0`; the Khimaira (`ded1` over its `idl1`
    /// layer) stays the layered-death export's.
    #[test]
    fn owned_gnat_converts_through_the_death_overlay_export() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let root = std::path::Path::new(&root);
        let gnat = std::path::Path::new("ROM/306/65.DAT");
        assert!(Creature::load_owned_candidate(root, gnat).is_err());
        assert!(Creature::load_owned_layered_death(root, gnat).is_err());
        let c = Creature::load_owned_death_overlay(root, gnat).unwrap();
        assert_eq!(c.identity().unwrap(), 0x01b68d20552fd2a4);
        assert_eq!(c.bone_count(), 45);
        for motion in [Motion::Idle, Motion::Move, Motion::Strike, Motion::Downed] {
            assert_eq!(c.clip(motion).unwrap().bones.len(), 45, "{motion:?}");
        }
        assert_eq!(c.clip(Motion::Downed).unwrap().frame_count, 77);
        assert!(
            Creature::load_owned_death_overlay(root, std::path::Path::new("ROM/250/64.DAT"))
                .is_err()
        );
        // An ordinary rig (the leech) is refused.
        assert!(
            Creature::load_owned_death_overlay(root, std::path::Path::new("ROM/4/114.DAT"))
                .is_err()
        );
    }
    #[test]
    fn owned_bat_missing_motion_and_damaged_image_reject() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let mut creature = Creature::load_bat(std::path::Path::new(&root)).unwrap();
        let index = creature
            .character
            .clips
            .iter()
            .position(|c| c.tag == *b"at00")
            .unwrap();
        let clip = creature.character.clips.remove(index);
        assert!(creature.validate().is_err());
        creature.character.clips.push(clip);
        creature.validate().unwrap();
        creature.character.images[0].1.pixels.pop();
        assert!(creature.validate().is_err());
    }
    #[test]
    fn owned_bat_complete_rig_poses_all_frames_and_clamps_terminal_motions() {
        let Some(root) = owned_tests::reference() else {
            return;
        };
        let creature = Creature::load_bat(std::path::Path::new(&root)).unwrap();
        assert_eq!(creature.character.skeleton.bones.len(), 12);
        assert_eq!(creature.character.parts.len(), 1);
        let first = creature.mesh(Motion::Idle, 0.).unwrap();
        let surface = creature.surface().unwrap();
        assert_eq!(surface.images[1], creature.character.images[0].1);
        assert!(surface.vertices.iter().all(|v| {
            v.alpha_cutoff == 1. / 255. && v.alpha_mode == engine::surface::AlphaMode::OPAQUE
        }));
        assert_eq!(first.triangle_count(), 966);
        assert!(first.vertices.iter().all(|v| v.color == [1.; 3]));
        for motion in [Motion::Idle, Motion::Move, Motion::Strike, Motion::Downed] {
            let end = creature.period(motion).unwrap();
            let final_pose = creature.mesh(motion, end).unwrap();
            if motion.looping() {
                assert_eq!(
                    creature.mesh(motion, end + 0.5).unwrap(),
                    creature.mesh(motion, 0.5).unwrap()
                );
            } else {
                assert_eq!(creature.mesh(motion, end + 1000.).unwrap(), final_pose);
                assert_eq!(
                    creature.mesh(motion, -100.).unwrap(),
                    creature.mesh(motion, 0.).unwrap()
                );
            }
        }
        assert_ne!(first, creature.mesh(Motion::Idle, 12.).unwrap());
        assert!(creature.mesh(Motion::Idle, f32::NAN).is_err());
    }

    /// Owned contract: on any install both riders' mounts hold one each of
    /// the clips the rider's clips are kept in step with: still (read as
    /// the idle), walking, running, the back step and getting off.
    #[test]
    fn the_riders_mounts_hold_the_riders_clip_names() {
        let Some(root) = owned_tests::install() else {
            return;
        };
        for past in [false, true] {
            let mount = Creature::load_owned_mount(std::path::Path::new(&root), past).unwrap();
            assert!(mount.period(Motion::Idle).is_ok() && mount.period(Motion::Move).is_ok());
            for tag in [*b"wlk0", *b"mvb0", *b"ch10"] {
                assert!(
                    mount.tagged_period(tag).is_some_and(|p| p >= 1.)
                        && mount.tagged_frames_per_tick(tag).is_some(),
                    "past {past}: {}",
                    String::from_utf8_lossy(&tag)
                );
                assert!(mount.tagged_mesh(tag, 0., false).is_ok());
            }
            assert!(mount.tagged(*b"none").is_none());
            let bytes = crate::bundle::encode_mount(&mount).unwrap();
            let back = crate::bundle::decode_mount(&bytes).unwrap();
            assert!(MOUNT_EXTRA_CLIPS.iter().all(|t| back.tagged(*t).is_some()));
            assert!(crate::bundle::decode_creature(&bytes).is_err());
        }
    }
}
