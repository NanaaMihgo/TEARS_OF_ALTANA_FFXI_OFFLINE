//! Private, read-only probe (re923): a zone file's B1 indexed images.
//!
//! `b1_survey <zone.DAT>...`
//!
//! Per B1 record: name, size, the extra word, and the palette alpha bytes
//! the indices actually use (distinct values, the share of texels at or
//! under 0x08 and at or over 0x80). Nothing is written.
use std::collections::BTreeMap;

fn main() -> Result<(), String> {
    for path in std::env::args().skip(1) {
        let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
        let images = formats::texture::indexed::collect_b1(&bytes).map_err(|e| e.to_string())?;
        println!("{path}: {} B1 images", images.len());
        for (offset, _, image) in images {
            let palette = image.palette();
            let mut alphas: BTreeMap<u8, usize> = BTreeMap::new();
            for i in image.indices() {
                *alphas.entry(palette[*i as usize][3]).or_default() += 1;
            }
            let n = image.indices().len() as f64;
            let low: usize = alphas.range(..=8).map(|(_, c)| c).sum();
            let high: usize = alphas.range(0x80..).map(|(_, c)| c).sum();
            println!(
                "  {offset:#x} {:?} {}x{} extra {:?}: alpha values {} ({:?}..{:?}), <=8 {:.2}, >=0x80 {:.2}",
                String::from_utf8_lossy(&image.name),
                image.width,
                image.height,
                image.extra_word,
                alphas.len(),
                alphas.keys().next(),
                alphas.keys().last(),
                low as f64 / n,
                high as f64 / n
            );
        }
    }
    Ok(())
}
