#!/usr/bin/env python3
"""Render the Tears of Altana Offline wordmark as a transparent PNG.

    python3 scripts/make-logo.py Cinzel.ttf docs/public/logo.png

An original wordmark: a faceted teardrop over the title in Cinzel, gold with
a dark rim so it reads on light and dark backgrounds. Cinzel (SIL Open Font
License 1.1) is not in this repository: pass the variable font file from
https://github.com/google/fonts/tree/main/ofl/cinzel. Needs Pillow.
"""
import sys
from PIL import Image, ImageDraw, ImageFilter, ImageFont

FONT, OUT = sys.argv[1], sys.argv[2]
S = 4                      # supersampling factor
W, H = 1280, 400           # final size
GOLD_TOP, GOLD_BOTTOM = (247, 222, 150), (176, 122, 40)
RIM = (38, 26, 12)
CRYSTAL_TOP, CRYSTAL_BOTTOM = (190, 232, 255), (60, 120, 200)


def font(size, weight):
    f = ImageFont.truetype(FONT, size * S)
    f.set_variation_by_name(weight)
    return f


def gradient(size, top, bottom):
    w, h = size
    g = Image.new('RGBA', (1, h))
    for y in range(h):
        t = y / max(1, h - 1)
        g.putpixel((0, y), tuple(int(a + (b - a) * t) for a, b in zip(top, bottom)) + (255,))
    return g.resize((w, h))


def text_mask(text, f, spacing=0):
    """A mask of `text`, letter-spaced by `spacing` (in final pixels)."""
    widths = [f.getbbox(c)[2] - f.getbbox(c)[0] if c != ' ' else f.getlength(' ') for c in text]
    advance = [f.getlength(c) for c in text]
    total = int(sum(advance) + spacing * S * (len(text) - 1))
    asc, desc = f.getmetrics()
    mask = Image.new('L', (total + 8 * S, asc + desc + 8 * S), 0)
    d = ImageDraw.Draw(mask)
    x = 4 * S
    for c, a in zip(text, advance):
        d.text((x, 4 * S), c, font=f, fill=255)
        x += a + spacing * S
    return mask.crop(mask.getbbox())


def paste_gilded(canvas, mask, xy, top, bottom, rim_px):
    """Paste a gradient-filled mask with a dark rim and a soft shadow."""
    rim = mask.filter(ImageFilter.MaxFilter(2 * rim_px * S + 1))
    shadow = rim.filter(ImageFilter.GaussianBlur(3 * S))
    x, y = xy
    shade = Image.new('RGBA', mask.size, (0, 0, 0, 110))
    canvas.paste(shade, (x, y + 2 * S), shadow)
    canvas.paste(Image.new('RGBA', mask.size, RIM + (255,)), (x, y), rim)
    canvas.paste(gradient(mask.size, top, bottom), (x, y), mask)


def teardrop(size):
    """A faceted teardrop mask (point up), and its facet lines."""
    w, h = size
    m = Image.new('L', size, 0)
    d = ImageDraw.Draw(m)
    r = w // 2
    cx, cy = w // 2, h - r
    d.ellipse((cx - r, cy - r, cx + r, cy + r), fill=255)
    d.polygon([(cx, 0), (cx - int(r * 0.97), cy - int(r * 0.25)), (cx + int(r * 0.97), cy - int(r * 0.25))], fill=255)
    lines = Image.new('L', size, 0)
    dl = ImageDraw.Draw(lines)
    lw = max(1, S * 2)
    mid = (cx, cy - int(r * 0.15))
    for p in [(cx, 0), (cx - r, cy), (cx + r, cy), (cx - int(r * 0.6), cy + int(r * 0.8)), (cx + int(r * 0.6), cy + int(r * 0.8))]:
        dl.line([mid, p], fill=255, width=lw)
    return m, lines


canvas = Image.new('RGBA', (W * S, H * S), (0, 0, 0, 0))

# Emblem.
drop_w, drop_h = 70 * S, 104 * S
drop, facets = teardrop((drop_w, drop_h))
dx, dy = (W * S - drop_w) // 2, 18 * S
paste_gilded(canvas, drop, (dx, dy), CRYSTAL_TOP, CRYSTAL_BOTTOM, 3)
canvas.paste(Image.new('RGBA', drop.size, (255, 255, 255, 120)), (dx, dy),
             Image.composite(facets, Image.new('L', drop.size, 0), drop))

# Title.
title = text_mask('TEARS OF ALTANA', font(118, 'Bold'), spacing=4)
tx, ty = (W * S - title.width) // 2, 140 * S
paste_gilded(canvas, title, (tx, ty), GOLD_TOP, GOLD_BOTTOM, 3)

# Subtitle with rules either side.
sub = text_mask('OFFLINE', font(44, 'Regular'), spacing=22)
sx, sy = (W * S - sub.width) // 2, ty + title.height + 34 * S
paste_gilded(canvas, sub, (sx, sy), GOLD_TOP, GOLD_BOTTOM, 2)
rule_y = sy + sub.height // 2
for x0, x1 in ((tx + 10 * S, sx - 34 * S), (sx + sub.width + 34 * S, tx + title.width - 10 * S)):
    rule = Image.new('L', (x1 - x0, 4 * S), 255)
    paste_gilded(canvas, rule, (x0, rule_y - 2 * S), GOLD_TOP, GOLD_BOTTOM, 1)

canvas = canvas.crop(canvas.getbbox())
out = canvas.resize((canvas.width // S, canvas.height // S), Image.LANCZOS)
pad = 12
final = Image.new('RGBA', (out.width + 2 * pad, out.height + 2 * pad), (0, 0, 0, 0))
final.paste(out, (pad, pad), out)
final.save(OUT, optimize=True)
print(OUT, final.size)
