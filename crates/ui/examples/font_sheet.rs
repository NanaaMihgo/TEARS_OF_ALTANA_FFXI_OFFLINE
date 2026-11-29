//! re872: a comparison sheet of the owned font as drawn now (Classic) and
//! sharp (Engine) at the HUD, log and menu sizes and HUD scales 100, 150 and
//! 200 %. re908: all three Text font choices (Classic (game), Classic
//! (smoothed), Engine (sharp): the outline font) and a HUD figure row.
//! Private outputs only (the sheet shows owned glyphs).
//!
//! `font_sheet <owned font.ui> <exclusive-output.ppm> [figures]`
//!
//! re910: `figures` draws only the HUD figure and damage-number sizes in the
//! outline font, upright (the default) beside the italic figure cut
//! (`ui::font::outline::use_italic_figures`), for the user's choice.
use ui::font::{Face, Style, TextMode};

const BG: [u8; 3] = [40, 46, 72];

struct Sheet {
    w: usize,
    h: usize,
    px: Vec<[u8; 3]>,
}

impl Sheet {
    fn text(&mut self, face: &Face, text: &str, x: f32, top: f32, size: f32, tint: [u8; 3]) {
        let s = face.scaled(size);
        let baseline = top + s.ascent();
        let mut pen = x;
        let mut prev = None;
        for c in text.chars() {
            pen += s.kern(prev, c);
            s.draw(c, pen, baseline, |px, py, cov, ink| {
                if px < 0 || py < 0 || px as usize >= self.w || py as usize >= self.h {
                    return;
                }
                let p = &mut self.px[py as usize * self.w + px as usize];
                let rgb = ink.on(tint);
                for k in 0..3 {
                    p[k] = (f32::from(p[k]) * (1. - cov) + f32::from(rgb[k]) * cov).round() as u8;
                }
            });
            pen += s.advance(c);
            prev = Some(c);
        }
    }
}

/// re910: upright (left) and italic (right) HUD figures and damage numbers
/// at the sizes the HUD and the numbers use.
fn figure_sheet(label: &Face, figure: &Face, out: &str) -> Result<(), String> {
    const W: usize = 1600;
    let rows: [(&str, f32, &str, [u8; 3]); 7] = [
        (
            "Modern HP 14",
            14.,
            "1226  52/64  48  1192",
            [255, 255, 255],
        ),
        (
            "Modern 16",
            16.,
            "Next 115/2000  1,234 gil",
            [255, 255, 255],
        ),
        ("Modern big 22", 22., "1226  999  1450", [255, 255, 255]),
        ("gauge 28", 28., "1226  1450  0123456789", [255, 255, 255]),
        ("damage 40", 40., "42  128  9", [255, 120, 110]),
        ("damage 56", 56., "42  1337", [255, 120, 110]),
        ("heal 56", 56., "30  250", [150, 255, 150]),
    ];
    let mut sheet = Sheet {
        w: W,
        h: 2000,
        px: vec![BG; W * 2000],
    };
    let mut y = 8.;
    ui::font::use_text_mode(TextMode::Game);
    sheet.text(
        label,
        "Upright (SemiBold, default)",
        160.,
        y,
        16.,
        [255, 214, 120],
    );
    sheet.text(
        label,
        "Italic (SemiBold Italic)",
        880.,
        y,
        16.,
        [255, 214, 120],
    );
    y += 28.;
    for (tag, size, text, tint) in rows {
        for scale in [1f32, 1.5] {
            ui::font::use_text_mode(TextMode::Game);
            sheet.text(
                label,
                &format!("{tag} x{scale}"),
                8.,
                y,
                14.,
                [150, 160, 190],
            );
            ui::font::use_text_mode(TextMode::Outline);
            for (italic, x) in [(false, 160.), (true, 880.)] {
                ui::font::outline::use_italic_figures(italic);
                sheet.text(figure, text, x, y, size * scale, tint);
            }
            ui::font::outline::use_italic_figures(false);
            y += (size * scale * 1.3).ceil() + 6.;
        }
    }
    let h = (y.ceil() as usize).min(sheet.h);
    let mut ppm = format!("P6\n{W} {h}\n255\n").into_bytes();
    for p in &sheet.px[..W * h] {
        ppm.extend_from_slice(p);
    }
    std::fs::write(out, ppm).map_err(|e| e.to_string())
}

fn main() -> Result<(), String> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let (cache, out, figures) = match a.as_slice() {
        [cache, out] => (cache, out, false),
        [cache, out, f] if f == "figures" => (cache, out, true),
        _ => return Err("font_sheet <owned font.ui> <exclusive-output.ppm> [figures]".into()),
    };
    if std::path::Path::new(out).exists() {
        return Err("output exists".into());
    }
    let face = Face::from_bytes(std::fs::read(cache).map_err(|e| e.to_string())?)?;
    if !face.is_owned() {
        return Err("not an owned font cache".into());
    }
    let name = face.styled(Style::Name);
    let figure = face.styled(Style::Figure);
    let label = face.clone();
    if figures {
        return figure_sheet(&label, &figure, out);
    }
    let rows: [(&str, &Face, f32, &str); 7] = [
        (
            "HUD 14",
            &face,
            14.,
            "Aldric  Lv.75 WAR/NIN  HP 1342  MP 0  TP 1000",
        ),
        (
            "log 16",
            &face,
            16.,
            "The Orcish Fodder hits Aldric for 42 points of damage.",
        ),
        (
            "log 16",
            &face,
            16.,
            "[Sando] Aldric : \u{E027}Do you need help?\u{E028} \u{E01F}+5 1,234 gil!",
        ),
        (
            "menu 20",
            &face,
            20.,
            "Select Character  Equipment  Magic  Config",
        ),
        ("name 14", &name, 14., "Aldric  Trion the Brave  Mad Sheep"),
        ("HUD 14", &name, 14., "1226  Next 115/2000  [WAR75/NIN37]"),
        ("figure 28", &figure, 28., "1226  1450  999  0123456789"),
    ];
    let scales = [1f32, 1.5, 2.];
    let mut sheet = Sheet {
        w: 2200,
        h: 4200,
        px: vec![BG; 2200 * 4200],
    };
    let mut y = 8.;
    for (mode, title) in [
        (
            TextMode::Game,
            "Classic (game) - the owned bitmap, sharp in its pixel look (x1 = native)",
        ),
        (
            TextMode::Smoothed,
            "Classic (smoothed) - the owned font traced and rebuilt (re872)",
        ),
        (
            TextMode::Outline,
            "Engine (sharp) - the outline font at the screen's size (re908)",
        ),
    ] {
        ui::font::use_engine_font(false);
        sheet.text(&label, title, 8., y, 16., [255, 214, 120]);
        y += 24.;
        for scale in scales {
            for (tag, f, size, text) in rows {
                ui::font::use_engine_font(false);
                sheet.text(
                    &label,
                    &format!("{tag} x{scale}"),
                    8.,
                    y,
                    16.,
                    [150, 160, 190],
                );
                ui::font::use_text_mode(mode);
                sheet.text(f, text, 150., y, size * scale, [255, 255, 255]);
                y += (size * scale * 1.3).ceil() + 4.;
            }
            y += 6.;
        }
        y += 10.;
    }
    let mut ppm = format!("P6\n{} {}\n255\n", sheet.w, y.ceil() as usize).into_bytes();
    for p in &sheet.px[..sheet.w * (y.ceil() as usize).min(sheet.h)] {
        ppm.extend_from_slice(p);
    }
    std::fs::write(out, ppm).map_err(|e| e.to_string())
}
