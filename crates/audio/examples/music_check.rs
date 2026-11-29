//! Private owned-file verification/export; never embeds music in the repository.
use std::io::Write;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let input = args
        .next()
        .ok_or("music_check <BGW> <output WAV | --play>")?;
    let output = args.next().ok_or("missing output")?;
    let music = formats::bgw::decode(&std::fs::read(input)?)?;
    println!(
        "{} Hz, {} channels, {} frames",
        music.rate,
        music.channels,
        music.samples.len() / music.channels as usize
    );
    if output == "--play" {
        let playback = audio::playback::Playback::start(
            music,
            std::env::var("FFXI_AUDIO_DEVICE").unwrap_or_else(|_| "default".into()),
        )?;
        playback.set_active(true);
        std::thread::sleep(std::time::Duration::from_secs(2));
        if playback.failed() || playback.frames_written() < 512 {
            return Err("native PCM write failed".into());
        }
        println!("native audio accepted {} frames", playback.frames_written());
    } else {
        let size = u32::try_from(music.samples.len() * 2)?;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(output)?;
        f.write_all(b"RIFF")?;
        f.write_all(&(36 + size).to_le_bytes())?;
        f.write_all(b"WAVEfmt ")?;
        f.write_all(&16u32.to_le_bytes())?;
        f.write_all(&1u16.to_le_bytes())?;
        f.write_all(&music.channels.to_le_bytes())?;
        f.write_all(&music.rate.to_le_bytes())?;
        f.write_all(&(music.rate * music.channels as u32 * 2).to_le_bytes())?;
        f.write_all(&(music.channels * 2).to_le_bytes())?;
        f.write_all(&16u16.to_le_bytes())?;
        f.write_all(b"data")?;
        f.write_all(&size.to_le_bytes())?;
        let bytes: Vec<u8> = music.samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        f.write_all(&bytes)?;
    }
    Ok(())
}
