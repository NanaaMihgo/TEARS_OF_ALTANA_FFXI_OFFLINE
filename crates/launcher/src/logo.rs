//! The project logo (docs/logo.png, built into the launcher), the window
//! icon cut from its crystal, and PNG writing for `--screenshot`.
use eframe::egui;
use std::path::Path;

const PNG: &[u8] = include_bytes!("../../../docs/logo.png");
pub const WIDTH: u32 = 1152;
pub const HEIGHT: u32 = 462;

/// The logo as straight RGBA.
pub fn rgba() -> (u32, u32, Vec<u8>) {
    decode(PNG).expect("docs/logo.png decodes")
}

fn decode(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("PNG too large")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(info.buffer_size());
    let pixels = (info.width * info.height) as usize;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect(),
        png::ColorType::GrayscaleAlpha => buf
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[0], p[0], p[1]])
            .collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return Err("indexed PNG after EXPAND".into()),
    };
    if rgba.len() != pixels * 4 {
        return Err("PNG size mismatch".into());
    }
    Ok((info.width, info.height, rgba))
}

pub fn texture(ctx: &egui::Context) -> egui::TextureHandle {
    let (w, h, rgba) = rgba();
    ctx.load_texture(
        "logo",
        egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba),
        egui::TextureOptions::LINEAR,
    )
}

/// A square window icon: the logo's crystal (its non-transparent pixels in
/// the upper middle), centred on a transparent square.
pub fn icon() -> egui::IconData {
    let (w, h, rgba) = rgba();
    let (w, h) = (w as usize, h as usize);
    let (x0, x1, y1) = (w * 2 / 5, w * 3 / 5, h * 5 / 8);
    let (mut minx, mut miny, mut maxx, mut maxy) = (usize::MAX, usize::MAX, 0, 0);
    for y in 0..y1 {
        for x in x0..x1 {
            if rgba[(y * w + x) * 4 + 3] > 24 {
                minx = minx.min(x);
                miny = miny.min(y);
                maxx = maxx.max(x);
                maxy = maxy.max(y);
            }
        }
    }
    if minx > maxx {
        return egui::IconData::default();
    }
    let side = (maxx - minx).max(maxy - miny) + 9;
    let (ox, oy) = (
        (side - (maxx - minx + 1)) / 2,
        (side - (maxy - miny + 1)) / 2,
    );
    let mut out = vec![0u8; side * side * 4];
    for y in miny..=maxy {
        for x in minx..=maxx {
            let s = (y * w + x) * 4;
            let d = ((y - miny + oy) * side + (x - minx + ox)) * 4;
            out[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
        }
    }
    egui::IconData {
        rgba: out,
        width: side as u32,
        height: side as u32,
    }
}

/// Writes a screenshot as a PNG.
pub fn write_png(path: &Path, image: &egui::ColorImage) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let [w, h] = image.size;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    let bytes: Vec<u8> = image
        .pixels
        .iter()
        .flat_map(|c| c.to_srgba_unmultiplied())
        .collect();
    writer.write_image_data(&bytes).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logo_and_icon() {
        let (w, h, rgba) = rgba();
        assert_eq!((w, h), (WIDTH, HEIGHT));
        assert_eq!(rgba.len(), (w * h * 4) as usize);
        let icon = icon();
        assert_eq!(icon.width, icon.height);
        assert!(icon.width > 64 && icon.width < 400, "{}", icon.width);
        assert!(icon.rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
    }

    #[test]
    fn png_round_trip() {
        let dir = crate::testdir::TestDir::new("png");
        let mut image = egui::ColorImage::filled([3, 2], egui::Color32::from_rgb(10, 20, 30));
        image.pixels[1] = egui::Color32::from_rgba_unmultiplied(200, 100, 50, 255);
        let path = dir.path().join("x.png");
        write_png(&path, &image).unwrap();
        let (w, h, rgba) = decode(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!((w, h), (3, 2));
        assert_eq!(&rgba[..8], &[10, 20, 30, 255, 200, 100, 50, 255]);
    }
}
