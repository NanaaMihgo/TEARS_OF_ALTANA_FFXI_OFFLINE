//! The owned footstep sounds (`asset_cache::footsteps`): bake and check.
//!
//! `footsteps bake <NEW file>` (reads `FFXI_DATA_DIR`), `footsteps check <file>`,
//! `footsteps show <file> AREA BODY FEET`: the sound of each kind of ground.
use asset_cache::footsteps as fs;
use std::path::Path;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let steps = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["bake", out] => {
            let root = std::env::var_os("FFXI_DATA_DIR").ok_or("FFXI_DATA_DIR is not set")?;
            let steps = fs::bake(Path::new(&root), 1..300)?;
            fs::write(Path::new(out), &steps)?;
            steps
        }
        ["check", path] => fs::read(Path::new(path))?,
        ["show", path, area, body, feet] => {
            let steps = fs::read(Path::new(path))?;
            let number = |s: &str| s.parse::<u16>().map_err(|e| format!("{s}: {e}"));
            show(&steps, number(area)?, number(body)? as u8, number(feet)?);
            steps
        }
        _ => {
            return Err(
                "footsteps bake <NEW file> | check <file> | show <file> AREA BODY FEET".into(),
            )
        }
    };
    println!(
        "PASS footsteps: {} areas, {} sounds, {} sets, {} shoes",
        steps.areas(),
        steps.waves.len(),
        steps.sets.len(),
        steps.shoes.len()
    );
    Ok(())
}

fn show(steps: &fs::Footsteps, area: u16, body: u8, feet: u16) {
    let worn = steps.shoes.get(&(body, feet));
    println!("body {body} feet {feet}: shoe and size {worn:?}");
    let Some(&(shoe, size)) = worn else {
        return;
    };
    for ground in 1..=15 {
        for wet in [false, true] {
            let step = fs::Step {
                ground,
                shoe,
                size,
                wet,
            };
            let Some(wave) = steps.wave(area, step) else {
                continue;
            };
            match steps.pcm(wave) {
                Ok(pcm) => println!(
                    "ground {ground}{}: sound {wave}, {} channels, {} Hz, {:.2} s, peak {}",
                    if wet { " wet" } else { "" },
                    pcm.channels,
                    pcm.rate,
                    pcm.samples.len() as f32 / pcm.rate as f32 / f32::from(pcm.channels),
                    (pcm.samples.iter().map(|s| s.unsigned_abs()).max()).unwrap_or(0)
                ),
                Err(e) => println!("ground {ground}: sound {wave}: {e}"),
            }
        }
    }
}
