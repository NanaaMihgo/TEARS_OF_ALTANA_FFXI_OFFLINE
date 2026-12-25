//! Gate S4a offscreen proof of the engine's item → model table on the eight
//! original-clip bodies, read from a version-6 avatar registry: each outfit
//! is dressed through the body's wardrobe (`original_outfit`) and drawn
//! idle front and back and engaged (weapons drawn), with one contact sheet
//! per outfit (columns: bodies; rows: views). The bare outfit must keep the
//! body exactly; a drawn main weapon must show while engaged.
//!
//! `preview_wardrobe <owned-root> <avatars.registry> <new-output-directory>`
//!
//! `preview_wardrobe --s4c <owned-root> <avatars.registry> <new-output>`
//! draws the Gate S4c engine-authored items the same way (later artifact
//! sets, Field gear, Terminal weapons, katana tiers).
//!
//! `preview_wardrobe --review <owned-root> <avatars.registry> <new-output>`
//! renders the two list/viewer conflicts (Mythril Claws main 124 or 125,
//! Knight's Sword 252 or 269 on Mithra) beside the same ordinal on the
//! other bodies, for the recorded visual choice.
//!
//! `preview_wardrobe --gear <owned-root> <avatars.registry> <new-output>`
//! dresses every body in every piece of gear outside the item table
//! (`world_core::kept_gear` with the pieces monsters drop, and
//! `world_core::expansion_gear`), one at a time and in full sets that mix
//! them, and fails if any does not dress. `gear.tsv` counts what each body
//! shows and what its wardrobe lacks (all of it in a registry baked before
//! the gear; those pieces must leave the body as it was).
//! `sheet-<slot>-<n>.png` draws every model once, on the bodies in turn;
//! `sheets.tsv` names the cells.
//!
//! `preview_wardrobe --dual <owned-root> <avatars.registry> <new-output>`
//! draws a one-handed weapon in each hand on every body (`dual-<pair>.png`;
//! columns: bodies; rows: stance, run, cast, three steps of a main and of an
//! off-hand swing, three of the draw), measures how far each weapon is from
//! its hand (`dual.tsv`, metres) and fails when one leaves it.
//!
//! `preview_wardrobe --candidates <owned-root> <avatars.registry> <spec.tsv>
//! <new-output>` (research, Gate S4c) renders candidate ordinals from the
//! owned files (observed, not the closed manifest; never registered). Spec
//! rows `case<TAB>slot<TAB>bodies<TAB>models`: slot 1-8, bodies `all` or
//! comma-separated body keys, models comma-separated ordinals or `a-b`
//! ranges. One sheet per case: with one body a 10-column grid of models,
//! otherwise rows = models and columns = bodies; armor drawn front idle,
//! weapons as an engaged close-up, each cell also written full size
//! (`cell-<case>-<body>-<model>.png`). `index.tsv` lists every cell. Unreachable
//! models are blank cells.
use asset_cache::{
    avatar,
    character::{AnimatedCharacter, Locomotion},
    original_armory::{Armament, Stance},
    original_outfit::{self, Equipped, Outfit},
    proof_output::Output,
};
use glam::Vec3;
use renderer::{mesh::MeshRenderer, offscreen::OffscreenFrame, Headless};
use std::{
    fmt::Write,
    path::{Path, PathBuf},
    sync::Arc,
};
use world_core::{
    appearance::{Appearance, BodyKey},
    artifact_chains::{self, Chain, Piece},
    inventory::Item,
    melee_skills::Skill,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
/// A review case: a body and the weapon models it draws.
type Case<'a> = (BodyKey, &'a [(u8, u16)]);
const CELL: u32 = 256;

fn artifact(chain: Chain) -> Equipped {
    let mut items: Equipped = [None; 8];
    for step in artifact_chains::tables()
        .iter()
        .filter(|s| s.chain == chain)
    {
        let i = match step.piece {
            Piece::Head => 0,
            Piece::Body => 1,
            Piece::Hands => 2,
            Piece::Legs => 3,
            Piece::Feet => 4,
            Piece::Weapon => 5,
        };
        items[i] = Some(step.item);
    }
    items
}

fn outfits() -> Vec<(&'static str, Equipped)> {
    use Item::*;
    vec![
        ("bare", [None; 8]),
        (
            "starter-bronze-onion-sword",
            [
                Some(BronzeCap),
                Some(BronzeHarness),
                Some(BronzeMittens),
                Some(BronzeSubligar),
                Some(BronzeLeggings),
                Some(OnionSword),
                None,
                None,
            ],
        ),
        ("af-warrior", artifact(Chain::Warrior)),
        ("af-monk", artifact(Chain::Monk)),
        ("af-white-mage", artifact(Chain::WhiteMage)),
        ("af-black-mage", artifact(Chain::BlackMage)),
        ("af-red-mage", artifact(Chain::RedMage)),
        ("af-thief", artifact(Chain::Thief)),
        (
            "mythril-knights-sword-targe",
            [
                Some(MythrilSallet),
                Some(MythrilBreastplate),
                Some(MythrilGauntlets),
                Some(MythrilCuisses),
                Some(MythrilLeggings),
                Some(KnightsSword),
                Some(Targe),
                None,
            ],
        ),
        (
            "leather-knife-shortbow",
            [
                Some(LeatherBandana),
                Some(LeatherVest),
                Some(LeatherGloves),
                Some(LeatherTrousers),
                Some(LeatherHighboots),
                Some(BronzeKnife),
                None,
                Some(Shortbow),
            ],
        ),
        (
            "wool-ash-staff-crossbow",
            [
                Some(WoolHat),
                Some(WoolRobe),
                Some(WoolCuffs),
                Some(WoolSlops),
                Some(ChestnutSabots),
                Some(AshStaff),
                None,
                Some(LightCrossbow),
            ],
        ),
        (
            "padded-iron-cesti",
            [
                Some(PaddedCap),
                Some(PaddedArmor),
                Some(IronMittens),
                Some(IronSubligar),
                Some(Leggings),
                Some(Cesti),
                None,
                None,
            ],
        ),
    ]
}

/// Gate S4c: every newly mapped item (engine-authored), on the eight bodies.
fn s4c_outfits() -> Vec<(&'static str, Equipped)> {
    use Item::*;
    vec![
        (
            "af-paladin",
            [
                Some(GallantCoronet),
                Some(GallantSurcoat),
                Some(GallantGauntlets),
                Some(GallantBreeches),
                Some(GallantLeggings),
                Some(GallantSword),
                Some(TerminalShield),
                None,
            ],
        ),
        (
            "af-dark-knight",
            [
                Some(ChaosBurgeonet),
                Some(ChaosCuirass),
                Some(ChaosGauntlets),
                Some(ChaosFlanchard),
                Some(ChaosSollerets),
                Some(RavenScythe),
                None,
                None,
            ],
        ),
        (
            "af-beastmaster",
            [
                Some(BeastHelm),
                Some(BeastJackcoat),
                Some(BeastGloves),
                Some(BeastTrousers),
                Some(BeastGaiters),
                Some(BarbaroiAxe),
                Some(LeatherShield),
                None,
            ],
        ),
        (
            "af-bard",
            [
                Some(ChoralRoundlet),
                Some(ChoralJstcorps),
                Some(ChoralCuffs),
                Some(ChoralCannions),
                Some(ChoralSlippers),
                Some(PaperKnife),
                Some(Hoplon),
                None,
            ],
        ),
        (
            "af-ranger",
            [
                Some(HuntersBeret),
                Some(HuntersJerkin),
                Some(HuntersBracers),
                Some(HuntersBraccae),
                Some(HuntersSocks),
                Some(TerminalAxe),
                None,
                Some(SnipingBow),
            ],
        ),
        (
            "af-samurai",
            [
                Some(MyochinKabuto),
                Some(MyochinDomaru),
                Some(MyochinKote),
                Some(MyochinHaidate),
                Some(MyochinSuneAte),
                Some(Magoroku),
                None,
                None,
            ],
        ),
        (
            "af-ninja",
            [
                Some(NinjaHatsuburi),
                Some(NinjaChainmail),
                Some(NinjaTekko),
                Some(NinjaHakama),
                Some(NinjaKyahan),
                Some(Yoshimitsu),
                None,
                None,
            ],
        ),
        (
            "af-dragoon",
            [
                Some(DrachenArmet),
                Some(DrachenMail),
                Some(DrachenGloves),
                Some(DrachenBrais),
                Some(DrachenGreaves),
                Some(Peregrine),
                None,
                None,
            ],
        ),
        (
            "af-summoner",
            [
                Some(EvokersHorn),
                Some(EvokersDoublet),
                Some(EvokersBracers),
                Some(EvokersSpats),
                Some(EvokersPigaches),
                Some(KukulcanStaff),
                None,
                None,
            ],
        ),
        (
            "af-blue-mage",
            [
                Some(MagusKeffiyeh),
                Some(MagusJubbah),
                Some(MagusBazubands),
                Some(MagusShalwar),
                Some(MagusCharuqs),
                Some(ImmortalsScimitar),
                None,
                None,
            ],
        ),
        (
            "af-corsair",
            [
                Some(CorsairsTricorne),
                Some(CorsairsFrac),
                Some(CorsairsGants),
                Some(CorsairsCulottes),
                Some(CorsairsBottes),
                Some(TerminalSword),
                None,
                Some(TrumpGun),
            ],
        ),
        (
            "af-puppetmaster",
            [
                Some(PuppetryTaj),
                Some(PuppetryTobe),
                Some(PuppetryDastanas),
                Some(PuppetryChuridars),
                Some(PuppetryBabouches),
                Some(InfernoClaws),
                None,
                None,
            ],
        ),
        (
            "af-dancer",
            [
                Some(DancersTiara),
                Some(DancersCasaque),
                Some(DancersBangles),
                Some(DancersTights),
                Some(DancersToeShoes),
                Some(TerminalDagger),
                None,
                Some(WarHoop),
            ],
        ),
        (
            "af-scholar",
            [
                Some(ScholarsMortarboard),
                Some(ScholarsGown),
                Some(ScholarsBracers),
                Some(ScholarsPants),
                Some(ScholarsLoafers),
                Some(TerminalStaff),
                None,
                None,
            ],
        ),
        (
            "field-65",
            [
                Some(FieldCap65),
                Some(FieldCoat65),
                Some(FieldGloves65),
                Some(FieldTrousers65),
                Some(FieldBoots65),
                Some(TerminalGreatsword),
                None,
                Some(TerminalCrossbow),
            ],
        ),
        (
            "field-75",
            [
                Some(FieldCap75),
                Some(FieldCoat75),
                Some(FieldGloves75),
                Some(FieldTrousers75),
                Some(FieldBoots75),
                Some(TerminalGreatAxe),
                None,
                Some(TerminalGun),
            ],
        ),
        (
            "terminal-cesti-bow",
            [
                None,
                None,
                None,
                None,
                None,
                Some(TerminalCesti),
                None,
                Some(TerminalBow),
            ],
        ),
        (
            "terminal-scythe-returning",
            [
                None,
                None,
                None,
                None,
                None,
                Some(TerminalScythe),
                None,
                Some(TerminalReturning),
            ],
        ),
        (
            "terminal-polearm",
            [
                None,
                None,
                None,
                None,
                None,
                Some(TerminalPolearm),
                None,
                None,
            ],
        ),
        (
            "terminal-club",
            [None, None, None, None, None, Some(TerminalClub), None, None],
        ),
        (
            "katana-initiate",
            [
                None,
                None,
                None,
                None,
                None,
                Some(InitiateKatana),
                None,
                None,
            ],
        ),
        (
            "great-katana-initiate",
            [
                None,
                None,
                None,
                None,
                None,
                Some(InitiateGreatKatana),
                None,
                None,
            ],
        ),
        (
            "katana-scout",
            [None, None, None, None, None, Some(ScoutKatana), None, None],
        ),
        (
            "great-katana-scout",
            [
                None,
                None,
                None,
                None,
                None,
                Some(ScoutGreatKatana),
                None,
                None,
            ],
        ),
        (
            "katana-adept",
            [None, None, None, None, None, Some(AdeptKatana), None, None],
        ),
        (
            "great-katana-adept",
            [
                None,
                None,
                None,
                None,
                None,
                Some(AdeptGreatKatana),
                None,
                None,
            ],
        ),
        (
            "katana-veteran",
            [
                None,
                None,
                None,
                None,
                None,
                Some(VeteranKatana),
                None,
                None,
            ],
        ),
        (
            "great-katana-veteran",
            [
                None,
                None,
                None,
                None,
                None,
                Some(VeteranGreatKatana),
                None,
                None,
            ],
        ),
        (
            "katana-master",
            [None, None, None, None, None, Some(MasterKatana), None, None],
        ),
        (
            "great-katana-master",
            [
                None,
                None,
                None,
                None,
                None,
                Some(MasterGreatKatana),
                None,
                None,
            ],
        ),
    ]
}

/// The eight original-clip bodies of a registry: the four bodies and the
/// four presentations.
fn bodies(registry: &avatar::Registry) -> Result<Vec<(BodyKey, Arc<AnimatedCharacter>)>> {
    let mut out = Vec::new();
    for body in BodyKey::ALL {
        let character = match registry.presentation(body) {
            Some(p) => p,
            None => registry.character(match body {
                BodyKey::TarutaruMale => Appearance::TarutaruMale,
                BodyKey::TarutaruFemale => Appearance::TarutaruFemale,
                BodyKey::Mithra => Appearance::Mithra,
                _ => Appearance::Galka,
            })?,
        };
        out.push((body, character));
    }
    Ok(out)
}

struct Views {
    frames: Vec<OffscreenFrame>,
    body_pixels: usize,
    weapon_pixels: usize,
}

/// Draw one pose of `c` with its weapons; also the body without them (none
/// for a body without weapons).
fn view(
    gpu: &Headless,
    c: &AnimatedCharacter,
    local: &asset_cache::character::LocalPose,
    armament: Armament,
    weapons: &[(u8, u16)],
    direction: Vec3,
) -> Result<(OffscreenFrame, Option<OffscreenFrame>)> {
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut scene = MeshRenderer::new(&gpu.device, format);
    let body = c.armed_mesh_from_local(local, None, armament)?;
    let mut actor = MeshRenderer::new(&gpu.device, format);
    actor.upload_dynamic(&gpu.device, &gpu.queue, &body);
    actor.attach_surface(&gpu.device, &gpu.queue, &body, &c.surface()?)?;
    let mut prop = MeshRenderer::new(&gpu.device, format);
    let mut bounds = body.bounds().ok_or("Empty body")?;
    if !weapons.is_empty() {
        let mesh = c.armed_weapons(local, None, armament, weapons)?;
        prop.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
        prop.attach_surface(
            &gpu.device,
            &gpu.queue,
            &mesh,
            &c.armed_weapon_surface(weapons)?,
        )?;
        for v in mesh.vertices.iter().filter(|v| v.position != [0.; 3]) {
            bounds.extend(v.position);
        }
    }
    let center = Vec3::from(bounds.center());
    let radius = 0.5 * Vec3::from(bounds.size()).length();
    let fov = std::f32::consts::FRAC_PI_4;
    let eye = center + direction.normalize() * (radius / (fov * 0.5).sin() * 1.05);
    let vp = renderer::perspective(fov, 1., radius * 0.01, radius * 8.)
        * glam::Mat4::look_at_rh(eye, center, Vec3::Y);
    let mut render = |actors: &mut [&mut MeshRenderer]| {
        scene.render_offscreen_with_actors(
            &gpu.device,
            &gpu.queue,
            (vp, eye),
            (CELL * 2, CELL * 2),
            actors,
            None,
        )
    };
    let without = render(&mut [&mut actor]);
    if weapons.is_empty() {
        return Ok((without, None));
    }
    Ok((render(&mut [&mut actor, &mut prop]), Some(without)))
}

/// Draw `c` (dressed) idle front, idle back and engaged front.
fn draw(gpu: &Headless, c: &AnimatedCharacter, weapons: &[(u8, u16)]) -> Result<Views> {
    let armory = c.armory().ok_or("Body lacks an armory")?;
    let armament = if weapons.is_empty() {
        Armament::UNARMED
    } else {
        armory.armament(weapons).ok_or("Weapons lack a bank")?
    };
    let idle = c.period(Locomotion::Idle)? * 0.3;
    let battle = c.battle_ticks(armament)? * 0.25;
    let mut frames = Vec::new();
    let mut body_pixels = 0;
    let mut weapon_pixels = 0;
    for (stance, direction) in [
        (Stance::Sheathed, Vec3::new(0.35, 0.2, 1.)),
        (Stance::Sheathed, Vec3::new(-0.35, 0.2, -1.)),
        (Stance::Engaged, Vec3::new(0.6, 0.2, 1.)),
    ] {
        let local = c.sample_armed(Locomotion::Idle, idle, armament, stance, battle)?;
        let (frame, without) = view(gpu, c, &local, armament, weapons, direction)?;
        body_pixels = body_pixels.max(without.as_ref().unwrap_or(&frame).non_background_count());
        if let (Some(without), Stance::Engaged) = (&without, stance) {
            let changed = frame
                .pixels
                .as_chunks::<4>()
                .0
                .iter()
                .zip(without.pixels.as_chunks::<4>().0)
                .filter(|(a, b)| a != b)
                .count();
            weapon_pixels = weapon_pixels.max(changed);
        }
        frames.push(frame);
    }
    Ok(Views {
        frames,
        body_pixels,
        weapon_pixels,
    })
}

/// The weapons alone, engaged, framed on their own extent (review).
fn closeup(gpu: &Headless, c: &AnimatedCharacter, weapons: &[(u8, u16)]) -> Result<OffscreenFrame> {
    let armory = c.armory().ok_or("Body lacks an armory")?;
    let armament = armory.armament(weapons).ok_or("Weapons lack a bank")?;
    let idle = c.period(Locomotion::Idle)? * 0.3;
    let battle = c.battle_ticks(armament)? * 0.25;
    let local = c.sample_armed(Locomotion::Idle, idle, armament, Stance::Engaged, battle)?;
    let mesh = c.armed_weapons(&local, None, armament, weapons)?;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut scene = MeshRenderer::new(&gpu.device, format);
    let mut prop = MeshRenderer::new(&gpu.device, format);
    prop.upload_dynamic(&gpu.device, &gpu.queue, &mesh);
    prop.attach_surface(
        &gpu.device,
        &gpu.queue,
        &mesh,
        &c.armed_weapon_surface(weapons)?,
    )?;
    let bounds = mesh.bounds().ok_or("Empty weapon")?;
    let center = Vec3::from(bounds.center());
    let radius = 0.5 * Vec3::from(bounds.size()).length();
    let fov = std::f32::consts::FRAC_PI_4;
    let eye = center + Vec3::new(0.5, 0.3, 1.).normalize() * (radius / (fov * 0.5).sin() * 1.05);
    let vp = renderer::perspective(fov, 1., radius * 0.01, radius * 8.)
        * glam::Mat4::look_at_rh(eye, center, Vec3::Y);
    Ok(scene.render_offscreen_with_actors(
        &gpu.device,
        &gpu.queue,
        (vp, eye),
        (CELL * 2, CELL * 2),
        &mut [&mut prop],
        None,
    ))
}

/// A static mesh framed on its own extent (research).
fn static_view(
    gpu: &Headless,
    mesh: &engine::mesh::MeshData,
    surface: &engine::surface::MeshSurface,
) -> Result<OffscreenFrame> {
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut scene = MeshRenderer::new(&gpu.device, format);
    let mut prop = MeshRenderer::new(&gpu.device, format);
    prop.upload_dynamic(&gpu.device, &gpu.queue, mesh);
    prop.attach_surface(&gpu.device, &gpu.queue, mesh, surface)?;
    let bounds = mesh.bounds().ok_or("Empty model")?;
    let center = Vec3::from(bounds.center());
    let radius = 0.5 * Vec3::from(bounds.size()).length();
    let fov = std::f32::consts::FRAC_PI_4;
    let eye = center + Vec3::new(0.5, 0.3, 1.).normalize() * (radius / (fov * 0.5).sin() * 1.05);
    let vp = renderer::perspective(fov, 1., radius * 0.01, radius * 8.)
        * glam::Mat4::look_at_rh(eye, center, Vec3::Y);
    Ok(scene.render_offscreen_with_actors(
        &gpu.device,
        &gpu.queue,
        (vp, eye),
        (CELL * 2, CELL * 2),
        &mut [&mut prop],
        None,
    ))
}

/// A sheet of half-size cells: `columns` per row, in order.
fn sheet(cells: &[&OffscreenFrame], columns: u32) -> OffscreenFrame {
    let rows = (cells.len() as u32).div_ceil(columns);
    let (width, height) = (columns * CELL, rows * CELL);
    let mut pixels = vec![32u8; (width * height * 4) as usize];
    for (i, frame) in cells.iter().enumerate() {
        let (cx, cy) = ((i as u32 % columns) * CELL, (i as u32 / columns) * CELL);
        for y in 0..CELL {
            for x in 0..CELL {
                let p = frame.pixel(x * frame.width / CELL, y * frame.height / CELL);
                let at = (((cy + y) * width + cx + x) * 4) as usize;
                pixels[at..at + 4].copy_from_slice(&p);
            }
        }
    }
    OffscreenFrame {
        width,
        height,
        bytes_per_row: width * 4,
        pixels,
    }
}

fn proof(
    owned: &Path,
    registry: &avatar::Registry,
    target: &Path,
    outfits: Vec<(&'static str, Equipped)>,
) -> Result<()> {
    let allowed = target.parent().ok_or("Output needs a parent")?;
    let output = Output::create(target, allowed, owned)?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    let bodies = bodies(registry)?;
    let mut observations =
        "outfit\tbody\tarmor\tweapons\tparts\tbody_pixels\tweapon_pixels\n".to_owned();
    for (name, items) in outfits {
        let mut cells = Vec::new();
        for (body, base) in &bodies {
            let wardrobe = registry
                .wardrobe(*body)
                .ok_or("Registry lacks a wardrobe (needs version 6)")?;
            let outfit = original_outfit::outfit(*body, &items);
            let dressed = wardrobe
                .dress(base, &outfit)
                .map_err(|e| format!("{body:?} {name}: {e}"))?;
            if name == "bare" {
                if outfit != Outfit::default()
                    || dressed.surface()? != base.surface()?
                    || dressed.mesh(Locomotion::Idle, 0.)? != base.mesh(Locomotion::Idle, 0.)?
                {
                    return Err(format!("{body:?}: the bare outfit changed the body").into());
                }
            } else if outfit.armor.iter().any(|m| *m != 0)
                && dressed.surface()? == base.surface()?
            {
                return Err(format!("{body:?} {name}: armor not composed").into());
            }
            let views = draw(&gpu, &dressed, &outfit.weapons)
                .map_err(|e| format!("{body:?} {name}: {e}"))?;
            let main = outfit.weapons.iter().any(|(s, _)| *s == 6);
            if main && views.weapon_pixels < 30 {
                return Err(format!("{body:?} {name}: drawn main weapon not visible").into());
            }
            writeln!(
                observations,
                "{name}\t{body:?}\t{:?}\t{:?}\t{}\t{}\t{}",
                outfit.armor,
                outfit.weapons,
                dressed.parts_len(),
                views.body_pixels,
                views.weapon_pixels
            )
            .unwrap();
            output.write(
                &format!(
                    "{name}-{}-front.png",
                    world_core::item_models::body_key(*body)
                ),
                &views.frames[0].png_bytes(),
            )?;
            cells.push(views.frames);
        }
        // Rows: front, back, engaged; columns: the eight bodies.
        let mut ordered = Vec::new();
        for view in 0..3 {
            for frames in &cells {
                ordered.push(&frames[view]);
            }
        }
        output.write(
            &format!("sheet-{name}.png"),
            &sheet(&ordered, 8).png_bytes(),
        )?;
    }
    output.write("observations.tsv", observations.as_bytes())?;
    output.verify()?;
    println!("PASS wardrobe proof: {}", output.path().display());
    Ok(())
}

fn review(owned: &Path, registry: &avatar::Registry, target: &Path) -> Result<()> {
    let allowed = target.parent().ok_or("Output needs a parent")?;
    let output = Output::create(target, allowed, owned)?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    let bodies = bodies(registry)?;
    let cases: [(&str, &[Case]); 2] = [
        (
            "mythril-claws",
            &[
                (BodyKey::Mithra, &[(6, 124), (7, 124)]),
                (BodyKey::Mithra, &[(6, 125)]),
                (BodyKey::HumeMale, &[(6, 124), (7, 124)]),
                (BodyKey::Galka, &[(6, 124), (7, 124)]),
                (BodyKey::TarutaruMale, &[(6, 124), (7, 124)]),
            ],
        ),
        (
            "knights-sword",
            &[
                (BodyKey::Mithra, &[(6, 252)]),
                (BodyKey::Mithra, &[(6, 269)]),
                (BodyKey::HumeMale, &[(6, 252)]),
                (BodyKey::Galka, &[(6, 252)]),
                (BodyKey::ElvaanMale, &[(6, 252)]),
            ],
        ),
    ];
    let mut notes = "case\tbody\tweapons\tweapon_pixels\n".to_owned();
    for (name, rows) in cases {
        let mut frames = Vec::new();
        for (body, weapons) in rows {
            let (_, base) = bodies.iter().find(|(b, _)| b == body).ok_or("body")?;
            let wardrobe = registry
                .wardrobe(*body)
                .ok_or("Registry lacks a wardrobe")?;
            let outfit = Outfit {
                armor: [0; 5],
                weapons: weapons.to_vec(),
            };
            let dressed = wardrobe.dress(base, &outfit)?;
            let views = draw(&gpu, &dressed, weapons)?;
            writeln!(
                notes,
                "{name}\t{body:?}\t{weapons:?}\t{}",
                views.weapon_pixels
            )
            .unwrap();
            let tag = weapons
                .iter()
                .map(|(s, m)| format!("{s}-{m}"))
                .collect::<Vec<_>>()
                .join("_");
            output.write(
                &format!(
                    "{name}-{}-{tag}-engaged.png",
                    world_core::item_models::body_key(*body)
                ),
                &views.frames[2].png_bytes(),
            )?;
            let mut views = views.frames;
            views.push(closeup(&gpu, &dressed, weapons)?);
            frames.push(views);
        }
        let ordered: Vec<_> = frames
            .iter()
            .map(|f| &f[2])
            .chain(frames.iter().map(|f| &f[3]))
            .collect();
        output.write(
            &format!("review-{name}.png"),
            &sheet(&ordered, frames.len() as u32).png_bytes(),
        )?;
    }
    output.write("review.tsv", notes.as_bytes())?;
    output.verify()?;
    println!("PASS wardrobe review renders: {}", output.path().display());
    Ok(())
}

/// Every item of the gear outside the item table.
fn gear_items() -> Vec<Item> {
    world_core::kept_gear::rows()
        .iter()
        .map(|r| r.item)
        .chain(world_core::expansion_gear::rows().iter().map(|r| r.item))
        .collect()
}

/// The size of a drawn body, to tell a mesh thrown across the room.
fn extent(c: &AnimatedCharacter) -> Result<f32> {
    let bounds = c
        .mesh(Locomotion::Idle, 0.)?
        .bounds()
        .ok_or("Empty body mesh")?;
    Ok(Vec3::from(bounds.size()).length())
}

fn gear(owned: &Path, registry: &avatar::Registry, target: &Path) -> Result<()> {
    let allowed = target.parent().ok_or("Output needs a parent")?;
    let output = Output::create(target, allowed, owned)?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    let bodies = bodies(registry)?;
    let items = gear_items();
    let drawn = world_core::item_models::DRAWN;
    let mut failures = Vec::new();
    let mut counts =
        "body\tpieces shown\tpieces lacking\tmodels shown\tmodels lacking\tmixed sets\n".to_owned();
    for (body, base) in &bodies {
        let wardrobe = registry
            .wardrobe(*body)
            .ok_or("Registry lacks a wardrobe")?;
        let (bare, height) = (base.surface()?, extent(base)?);
        let (mut shown, mut lacking) = (0, 0);
        let mut models = [std::collections::BTreeSet::new(), Default::default()];
        let mut done = std::collections::HashSet::new();
        let mut by_slot: [Vec<Item>; 8] = Default::default();
        for item in &items {
            for (i, slot) in drawn.into_iter().enumerate() {
                let mut worn: Equipped = [None; 8];
                worn[i] = Some(*item);
                let outfit = original_outfit::outfit(*body, &worn);
                let wanted: Vec<(u8, u16)> = (1..=5)
                    .zip(outfit.armor)
                    .chain(outfit.weapons.iter().copied())
                    .filter(|(_, m)| *m != 0)
                    .collect();
                if wanted.is_empty() {
                    continue;
                }
                by_slot[i].push(*item);
                let held = wanted.iter().all(|(s, m)| wardrobe.holds(*s, *m));
                *(if held { &mut shown } else { &mut lacking }) += 1;
                models[usize::from(!held)].extend(wanted.iter().copied());
                if !done.insert(outfit.clone()) {
                    continue;
                }
                let proven = (|| -> Result<()> {
                    let dressed = wardrobe.dress(base, &outfit)?;
                    let armored = outfit.armor != [0; 5];
                    if extent(&dressed)? > height * 1.8 {
                        return Err("it reaches far out of the body".into());
                    }
                    let armory = dressed.armory().ok_or("no armory")?;
                    if held && armored && dressed.surface()? == bare {
                        return Err("the body did not change".into());
                    }
                    if !held && !armored && dressed.surface()? != bare {
                        return Err("a missing weapon changed the body".into());
                    }
                    let armed = armory.armament(&outfit.weapons).is_some();
                    if held && !outfit.weapons.is_empty() && !armed {
                        return Err("the weapon has no battle bank".into());
                    }
                    Ok(())
                })();
                if let Err(e) = proven {
                    failures.push(format!("{body:?} {item:?} {slot:?}: {e}"));
                }
            }
        }
        // Full sets: every piece of a slot in turn, each slot's row stepped
        // on its own, so the pieces of one set differ from the next one's.
        let sets = 3 * by_slot.iter().map(Vec::len).max().unwrap_or(0);
        for n in 0..sets {
            let mut worn: Equipped = [None; 8];
            for (i, row) in by_slot.iter().enumerate().filter(|(_, r)| !r.is_empty()) {
                worn[i] = Some(row[(n * (2 * i + 1) + n / row.len()) % row.len()]);
            }
            let outfit = original_outfit::outfit(*body, &worn);
            if let Err(e) = wardrobe.dress(base, &outfit) {
                failures.push(format!("{body:?} set {outfit:?}: {e}"));
            }
        }
        writeln!(
            counts,
            "{body:?}\t{shown}\t{lacking}\t{}\t{}\t{sets}",
            models[0].len(),
            models[1].len()
        )
        .unwrap();
    }
    print!("{counts}");
    output.write("gear.tsv", counts.as_bytes())?;
    let mut index = "sheet\tcell\tbody\tslot\tmodel\n".to_owned();
    for slot in 1..=8u8 {
        let models: Vec<u16> = original_outfit::gear_candidates()
            .into_iter()
            .filter(|(s, _)| *s == slot)
            .map(|(_, m)| m)
            .collect();
        let mut cells = Vec::new();
        for (n, model) in models.iter().enumerate() {
            // The bodies in turn, from the first that holds the model.
            let holder = (0..bodies.len())
                .map(|k| &bodies[(n + k) % bodies.len()])
                .find(|(b, _)| registry.wardrobe(*b).is_some_and(|w| w.holds(slot, *model)));
            let Some((body, base)) = holder else {
                continue;
            };
            let wardrobe = registry
                .wardrobe(*body)
                .ok_or("Registry lacks a wardrobe")?;
            let frame = (|| -> Result<OffscreenFrame> {
                let mut outfit = Outfit::default();
                if slot <= 5 {
                    outfit.armor[usize::from(slot) - 1] = *model;
                    return Ok(draw(&gpu, &wardrobe.dress(base, &outfit)?, &[])?
                        .frames
                        .swap_remove(0));
                }
                if slot == 8 {
                    // A stowed ranged model is parked: its own bind space.
                    let key = [(slot, *model)];
                    let research =
                        original_outfit::Wardrobe::research(owned, *body, base, &key, &wardrobe)?;
                    let (mesh, surface) =
                        research.research_static(slot, *model, base.bone_count())?;
                    return static_view(&gpu, &mesh, &surface);
                }
                // The off hand holds a weapon only beside a main one: its own
                // pair (a shield has none).
                if slot == 7 && wardrobe.holds(6, *model) {
                    outfit.weapons.push((6, *model));
                }
                outfit.weapons.push((slot, *model));
                let dressed = wardrobe.dress(base, &outfit)?;
                let mut views = draw(&gpu, &dressed, &outfit.weapons)?;
                if views.weapon_pixels < 30 {
                    return Err("the drawn weapon does not show".into());
                }
                Ok(views.frames.swap_remove(2))
            })();
            match frame {
                Ok(frame) => cells.push((*body, *model, frame)),
                Err(e) => failures.push(format!("{body:?} slot {slot} model {model}: {e}")),
            }
        }
        for (k, page) in cells.chunks(48).enumerate() {
            let name = format!("sheet-{slot}-{k}.png");
            for (at, (body, model, _)) in page.iter().enumerate() {
                writeln!(index, "{name}\t{at}\t{body:?}\t{slot}\t{model}").unwrap();
            }
            let frames: Vec<_> = page.iter().map(|(_, _, f)| f).collect();
            output.write(&name, &sheet(&frames, 8).png_bytes())?;
        }
    }
    output.write("sheets.tsv", index.as_bytes())?;
    output.verify()?;
    for failure in &failures {
        println!("FAIL {failure}");
    }
    if !failures.is_empty() {
        return Err(format!("{} pieces of gear do not dress", failures.len()).into());
    }
    println!(
        "PASS every piece of gear dresses: {}",
        output.path().display()
    );
    Ok(())
}

fn parse_models(text: &str) -> Result<Vec<u16>> {
    let mut out = Vec::new();
    for part in text.split(',') {
        match part.split_once('-') {
            Some((a, b)) => out.extend(a.parse::<u16>()?..=b.parse::<u16>()?),
            None => out.push(part.parse()?),
        }
    }
    Ok(out)
}

fn candidates(owned: &Path, registry: &avatar::Registry, spec: &Path, target: &Path) -> Result<()> {
    let allowed = target.parent().ok_or("Output needs a parent")?;
    let output = Output::create(target, allowed, owned)?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    let bodies = bodies(registry)?;
    let blank = OffscreenFrame {
        width: CELL,
        height: CELL,
        bytes_per_row: CELL * 4,
        pixels: vec![0; (CELL * CELL * 4) as usize],
    };
    let mut index = "case\tcell\tbody\tslot\tmodel\tstatus\n".to_owned();
    let text = std::fs::read_to_string(spec)?;
    for line in text
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let f: Vec<_> = line.split('\t').collect();
        let [case, slot, keys, models] = f[..] else {
            return Err(format!("Bad spec row {line}").into());
        };
        let slot: u8 = slot.parse()?;
        let models = parse_models(models)?;
        let chosen: Vec<&(BodyKey, Arc<AnimatedCharacter>)> = if keys == "all" {
            bodies.iter().collect()
        } else {
            keys.split(',')
                .map(|k| {
                    bodies
                        .iter()
                        .find(|(b, _)| world_core::item_models::body_key(*b) == k)
                        .ok_or(format!("Unknown body {k}"))
                })
                .collect::<std::result::Result<_, _>>()?
        };
        let mut frames: Vec<(usize, usize, OffscreenFrame)> = Vec::new();
        for (column, (body, base)) in chosen.iter().enumerate() {
            let reach = original_outfit::Wardrobe::reachable(owned, *body, slot)?;
            let wanted: Vec<_> = models.iter().filter(|m| reach.contains(m)).collect();
            let borrowed = registry
                .wardrobe(*body)
                .ok_or("Registry lacks a wardrobe")?;
            let list: Vec<(u8, u16)> = wanted.iter().map(|m| (slot, **m)).collect();
            let research =
                original_outfit::Wardrobe::research(owned, *body, base, &list, &borrowed)?;
            for (row, model) in models.iter().enumerate() {
                let key = world_core::item_models::body_key(*body);
                let mut status = "drawn".to_owned();
                let frame = if !reach.contains(model) {
                    status = "unreachable".into();
                    None
                } else if slot <= 5 {
                    let mut outfit = Outfit::default();
                    outfit.armor[usize::from(slot) - 1] = *model;
                    match research.dress(base, &outfit) {
                        Ok(d) => Some(draw(&gpu, &d, &[])?.frames.swap_remove(0)),
                        Err(e) => {
                            status = format!("error:{e}");
                            None
                        }
                    }
                } else if slot == 8 {
                    // A stowed ranged model is parked; draw it in its own
                    // bind space.
                    match research.research_static(slot, *model, base.bone_count()) {
                        Ok((mesh, surface)) => Some(static_view(&gpu, &mesh, &surface)?),
                        Err(e) => {
                            status = format!("error:{e}");
                            None
                        }
                    }
                } else {
                    let weapons = [(slot, *model)];
                    let outfit = Outfit {
                        armor: [0; 5],
                        weapons: weapons.to_vec(),
                    };
                    match research
                        .dress(base, &outfit)
                        .map_err(|e| e.to_string())
                        .and_then(|d| closeup(&gpu, &d, &weapons).map_err(|e| e.to_string()))
                    {
                        Ok(frame) => Some(frame),
                        Err(e) => {
                            status = format!("error:{e}");
                            None
                        }
                    }
                };
                if slot >= 6 && status == "drawn" {
                    if let Ok(Some(info)) = research.weapon_info(slot, *model) {
                        status = format!(
                            "drawn:class={}:variant={}:shield={}:ranged={}",
                            info[3], info[4], info[5], info[14]
                        );
                    }
                }
                let cell = if chosen.len() == 1 {
                    row
                } else {
                    row * chosen.len() + column
                };
                writeln!(index, "{case}\t{cell}\t{key}\t{slot}\t{model}\t{status}").unwrap();
                if let Some(frame) = frame {
                    output.write(
                        &format!("cell-{case}-{key}-{model}.png"),
                        &frame.png_bytes(),
                    )?;
                    frames.push((cell, 0, frame));
                }
            }
        }
        let total = models.len() * chosen.len();
        let columns = if chosen.len() == 1 {
            10
        } else {
            chosen.len() as u32
        };
        let mut ordered: Vec<&OffscreenFrame> = vec![&blank; total];
        for (cell, _, frame) in &frames {
            ordered[*cell] = frame;
        }
        output.write(
            &format!("cand-{case}.png"),
            &sheet(&ordered, columns).png_bytes(),
        )?;
    }
    output.write("index.tsv", index.as_bytes())?;
    output.verify()?;
    println!(
        "PASS candidate renders (research): {}",
        output.path().display()
    );
    Ok(())
}

/// The pairs of a Main and a Sub weapon the dual wield check draws.
const PAIRS: [(&str, [Skill; 2]); 5] = [
    ("sword-sword", [Skill::Sword, Skill::Sword]),
    ("sword-dagger", [Skill::Sword, Skill::Dagger]),
    ("katana-katana", [Skill::Katana, Skill::Katana]),
    ("axe-axe", [Skill::Axe, Skill::Axe]),
    ("club-dagger", [Skill::Club, Skill::Dagger]),
];

/// How far a drawn weapon may be from its hand (metres, the nearest point of
/// its mesh to the hand's point): a held grip is within a few centimetres.
const HELD: f32 = 0.15;

/// `--dual`: a one-handed weapon in each hand on every body, in the stance,
/// through a main and an off-hand swing and halfway through the draw. Both
/// weapons must be in their hands in the stance, while moving and through
/// every swing, cast, damage, guard and parry pose. A wardrobe without the two
/// hands' motion is refused.
fn dual(owned: &Path, registry: &avatar::Registry, target: &Path) -> Result<()> {
    use asset_cache::{character::LocalPose, original_states::Reaction, pc_geometry};
    let allowed = target.parent().ok_or("Output needs a parent")?;
    let output = Output::create(target, allowed, owned)?;
    let gpu = Headless::new().ok_or("GPU unavailable")?;
    let bodies = bodies(registry)?;
    let tables = pc_geometry::Tables::open(owned)?;
    let mut failures = Vec::new();
    let mut table =
        "pair\tbody\tpose\tright min\tright max\tleft min\tleft max\tlowest\n".to_owned();
    for (name, skills) in PAIRS {
        let mut columns: Vec<Vec<OffscreenFrame>> = Vec::new();
        for (body, base) in &bodies {
            let race = formats::pc_tables::LookRace::ALL
                .into_iter()
                .find(|r| *r as u16 == *body as u16)
                .ok_or("body without a race")?;
            let geometry = pc_geometry::Body::load_default(owned, &tables, race)?;
            let wardrobe = registry
                .wardrobe(*body)
                .ok_or("Registry lacks a wardrobe")?;
            // Two different items where the gear has them.
            let find = |skill: Skill, slot: usize, last: bool| -> Option<Item> {
                let mut items = gear_items().into_iter().filter(|i| {
                    world_core::kept_gear::family(*i) == Some(skill)
                        && world_core::dual_wield::offhand_weapon(*i)
                        && {
                            let mut worn: Equipped = [None; 8];
                            worn[slot] = Some(*i);
                            let look = original_outfit::outfit(*body, &worn);
                            !look.weapons.is_empty()
                                && look.weapons.iter().all(|(s, m)| wardrobe.holds(*s, *m))
                        }
                });
                if last {
                    items.next_back()
                } else {
                    items.next()
                }
            };
            let mut worn: Equipped = [None; 8];
            worn[5] = Some(find(skills[0], 5, false).ok_or("no Main item")?);
            worn[6] = Some(find(skills[1], 6, true).ok_or("no Sub item")?);
            let outfit = original_outfit::outfit(*body, &worn);
            let weapons = outfit.weapons.clone();
            let c = wardrobe.dress(base, &outfit)?;
            let armory = c.armory().ok_or("Body lacks an armory")?;
            let armament = armory.armament(&weapons).ok_or("Weapons lack a bank")?;
            if armament.class != Armament::DUAL {
                return Err(format!("{body:?} {name}: no dual wield motion").into());
            }
            let bank = armory.bank(armament.class).ok_or("no bank")?;
            // Per pose: the least distance of each weapon's mesh to its
            // hand's point, and the Sub weapon's lowest vertex.
            let measure = |local: &LocalPose| -> Result<[f32; 3]> {
                let bones = c.original_bone_frames(local, None, Some(armament))?;
                let mut out = [f32::MAX; 3];
                for (side, point) in [
                    formats::skeleton::point::RIGHT_HAND,
                    formats::skeleton::point::LEFT_HAND,
                ]
                .into_iter()
                .enumerate()
                {
                    let hand = asset_cache::character::actor_frame()
                        .transform_point3(geometry.point(&bones, point)?);
                    let mesh = c.armed_weapons(local, None, armament, &weapons[side..=side])?;
                    let at = |i: u32| Vec3::from(mesh.vertices[i as usize].position);
                    for corners in mesh.indices.as_chunks::<3>().0 {
                        let [a, b, c] = corners.map(at);
                        // Along the edges: a haft has vertices at its ends.
                        for (a, b) in [(a, b), (b, c), (c, a)] {
                            let edge = b - a;
                            let t = (hand - a).dot(edge) / edge.length_squared().max(1e-12);
                            let near = a + edge * t.clamp(0., 1.);
                            out[side] = out[side].min(near.distance(hand));
                        }
                        if side == 1 {
                            out[2] = out[2].min(a.y.min(b.y).min(c.y));
                        }
                    }
                }
                Ok(out)
            };
            let battle = c.battle_ticks(armament)?;
            let engaged = |state, t: f32| {
                c.sample_armed(state, t, armament, Stance::Engaged, t.rem_euclid(battle))
            };
            let stance = engaged(Locomotion::Idle, 0.)?;
            let mut poses: Vec<(String, bool, Vec<LocalPose>)> = Vec::new();
            for (pose, state) in [
                ("stance", Locomotion::Idle),
                ("walk", Locomotion::Walk),
                ("run", Locomotion::Run),
            ] {
                let samples = (0..24).map(|i| engaged(state, i as f32 * 4.));
                poses.push((
                    pose.into(),
                    true,
                    samples.collect::<std::result::Result<_, _>>()?,
                ));
            }
            for (hand, bit, count) in [
                ("main", 0, bank.swings().len()),
                ("off", Armament::OFF_HAND, bank.off_swings().len()),
            ] {
                for swing in 0..count as u8 {
                    let swing = swing | bit;
                    let ticks = c.strike_ticks(Some(armament.with_swing(swing)))?;
                    let samples = (0..32).map(|i| {
                        c.strike_layers(&stance, armament, &[(swing, ticks * i as f32 / 32., 1.)])
                    });
                    poses.push((
                        format!("{hand} swing {}", swing & !bit),
                        true,
                        samples.collect::<std::result::Result<_, _>>()?,
                    ));
                }
            }
            for reaction in Reaction::ALL {
                for front in [true, false] {
                    if c.has_reaction(reaction, front, Some(armament.class)) {
                        poses.push((
                            format!("{reaction:?} {}", if front { "front" } else { "back" }),
                            true,
                            vec![c.held(
                                c.reaction_target(
                                    &stance,
                                    reaction,
                                    front,
                                    Some(armament.class),
                                    0.,
                                )?,
                                armament,
                            )?],
                        ));
                    }
                }
            }
            // The act of a cast, held as the viewer holds it.
            let act = asset_cache::original_states::Act::Cast;
            let casts = (0..8).map(|i| {
                let pose = c.sample_act(&stance, Locomotion::Idle, act, 0, i as f32 * 5.)?;
                c.held(pose, armament)
            });
            poses.push((
                "cast".into(),
                true,
                casts.collect::<std::result::Result<_, _>>()?,
            ));
            // The weapons end in the hands after the draw and out of them
            // after the stow.
            let step = |draw: bool, share: f32| -> Result<LocalPose> {
                let t = c.stance_ticks(armament, draw).ok_or("no draw")? * share;
                let stance = if draw {
                    Stance::Drawing(t)
                } else {
                    Stance::Stowing(t)
                };
                Ok(c.sample_armed(Locomotion::Idle, 0., armament, stance, 0.)?)
            };
            poses.push(("draw end".into(), true, vec![step(true, 1.)?]));
            poses.push(("stow end".into(), false, vec![step(false, 1.)?]));
            for (pose, held, samples) in &poses {
                let mut range = [(f32::MAX, f32::MIN); 3];
                for local in samples {
                    for (r, v) in range.iter_mut().zip(measure(local)?) {
                        *r = (r.0.min(v), r.1.max(v));
                    }
                }
                let [right, left, low] = range;
                writeln!(
                    table,
                    "{name}\t{body:?}\t{pose}\t{:.3}\t{:.3}\t{:.3}\t{:.3}\t{:.3}",
                    right.0, right.1, left.0, left.1, low.0
                )?;
                if *held && right.1.max(left.1) > HELD {
                    failures.push(format!("{body:?} {name} {pose}: a weapon left its hand"));
                }
                if !held && right.0.min(left.0) < HELD {
                    failures.push(format!("{body:?} {name} {pose}: a weapon stayed in hand"));
                }
            }
            let swing = |bit: u8, share: f32| {
                let ticks = c.strike_ticks(Some(armament.with_swing(bit)))?;
                c.strike_layers(&stance, armament, &[(bit, ticks * share, 1.)])
            };
            let cast = c.sample_act(&stance, Locomotion::Idle, act, 0, 20.)?;
            let mut shown = vec![
                stance.clone(),
                engaged(Locomotion::Run, 8.)?,
                c.held(cast, armament)?,
            ];
            for bit in [0, Armament::OFF_HAND] {
                for share in [0.2, 0.35, 0.5] {
                    shown.push(swing(bit, share)?);
                }
            }
            for share in [0.25, 0.55, 0.8] {
                shown.push(step(true, share)?);
            }
            columns.push(
                shown
                    .iter()
                    .map(|local| {
                        let direction = Vec3::new(0.35, 0.2, 1.);
                        Ok(view(&gpu, &c, local, armament, &weapons, direction)?.0)
                    })
                    .collect::<Result<_>>()?,
            );
        }
        // Rows: stance, run, cast, three of each hand's swing, three of the draw.
        let rows = columns[0].len();
        let ordered: Vec<_> = (0..rows)
            .flat_map(|row| columns.iter().map(move |c| &c[row]))
            .collect();
        output.write(
            &format!("dual-{name}.png"),
            &sheet(&ordered, columns.len() as u32).png_bytes(),
        )?;
    }
    output.write("dual.tsv", table.as_bytes())?;
    output.verify()?;
    if !failures.is_empty() {
        return Err(failures.join("\n").into());
    }
    println!("PASS dual wield: {}", output.path().display());
    Ok(())
}

fn main() -> Result<()> {
    let mut args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "--candidates") {
        if args.len() != 5 {
            return Err(
                "preview_wardrobe --candidates <owned-root> <avatars.registry> <spec.tsv> <new-output>"
                    .into(),
            );
        }
        let owned = PathBuf::from(&args[1]);
        let registry = avatar::Registry::read(&PathBuf::from(&args[2]))?;
        return candidates(
            &owned,
            &registry,
            &PathBuf::from(&args[3]),
            &PathBuf::from(&args[4]),
        );
    }
    let reviewing = args.first().is_some_and(|a| a == "--review");
    if reviewing {
        args.remove(0);
    }
    let dropped = args.first().is_some_and(|a| a == "--gear");
    if dropped {
        args.remove(0);
    }
    let paired = args.first().is_some_and(|a| a == "--dual");
    if paired {
        args.remove(0);
    }
    let s4c = args.first().is_some_and(|a| a == "--s4c");
    if s4c {
        args.remove(0);
    }
    if args.len() != 3 {
        return Err(
            "preview_wardrobe [--review|--s4c|--gear|--dual] <owned-root> <avatars.registry> <new-output>"
                .into(),
        );
    }
    let owned = PathBuf::from(&args[0]);
    let started = std::time::Instant::now();
    let registry = avatar::Registry::read(&PathBuf::from(&args[1]))?;
    println!("registry read in {} ms", started.elapsed().as_millis());
    let target = PathBuf::from(&args[2]);
    if paired {
        dual(&owned, &registry, &target)
    } else if dropped {
        gear(&owned, &registry, &target)
    } else if reviewing {
        review(&owned, &registry, &target)
    } else if s4c {
        proof(&owned, &registry, &target, s4c_outfits())
    } else {
        proof(&owned, &registry, &target, outfits())
    }
}
