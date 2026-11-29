//! Verify private bundled PCM through native output, without a DAT/BGW lookup.
fn main() -> Result<(), String> {
    let path = std::env::args()
        .nth(1)
        .ok_or("bundle_audio_check <bundle>")?;
    let bundle = asset_cache::bundle::ExplorationBundle::read(std::path::Path::new(&path))?;
    let music = bundle.music.ok_or("bundle has no music")?;
    println!(
        "bundled PCM: {} Hz, {} channels, {} frames, loop {:?}",
        music.rate,
        music.channels,
        music.samples.len() / music.channels as usize,
        music.loop_start
    );
    let playback = audio::playback::Playback::start(
        music,
        std::env::var("FFXI_AUDIO_DEVICE").unwrap_or_else(|_| "default".into()),
    )?;
    playback.set_active(true);
    std::thread::sleep(std::time::Duration::from_secs(2));
    if playback.failed() || playback.frames_written() < 512 {
        return Err("bundled PCM output failed".into());
    }
    println!(
        "native audio accepted {} bundled frames",
        playback.frames_written()
    );
    Ok(())
}
