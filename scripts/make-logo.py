#!/usr/bin/env python3
"""Render the Tears of Altana Offline wordmark as a transparent PNG.

    python3 scripts/make-logo.py Cinzel.ttf docs/public/logo.png

An original wordmark: a tall faceted crystal over the title in Cinzel, gold
with a dark rim so it reads on light and dark backgrounds. Cinzel (SIL Open Font
License 1.1) is not in this repository: pass the variable font file from
https://github.com/google/fonts/tree/main/ofl/cinzel. Needs Pillow.
"""
import sys
from PIL import Image, ImageDraw, ImageFilter, ImageFont

FONT, OUT = sys.argv[1], sys.argv[2]
S = 4                      # supersampling factor
W, H = 1280, 560           # canvas before cropping
GOLD_TOP, GOLD_BOTTOM = (247, 222, 150), (176, 122, 40)
RIM = (38, 26, 12)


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


def crystal(width, height):
    """A tall faceted crystal, widest near the top and tapering to a long
    lower point, with a soft blue glow. Returns an RGBA image whose glow
    margin is `width` on every side.
    """
    w, h = width, height
    pad = int(w * 1.2)
    img = Image.new('RGBA', (w + 2 * pad, h + 2 * pad), (0, 0, 0, 0))
    cx, oy = pad + w / 2, pad

    def at(x, y):                 # x in half-widths from the axis, y in 0..1 of the height
        return (round(cx + x * w / 2), round(oy + y * h))

    # Outer silhouette and the edges of the bright centre face, top to bottom.
    outer = [(0.00, 0.00), (1.00, 0.17), (0.86, 0.45), (0.52, 0.80), (0.00, 1.00)]
    inner = [(0.00, 0.03), (0.34, 0.19), (0.30, 0.46), (0.18, 0.80), (0.00, 0.97)]
    shades = {   # (left side, centre, right side) per band, darker toward the bottom
        0: ((150, 200, 245), (242, 251, 255), (190, 226, 252)),
        1: ((96, 152, 224), (216, 240, 255), (150, 204, 248)),
        2: ((74, 128, 208), (186, 226, 254), (124, 182, 238)),
        3: ((52, 98, 184), (140, 196, 246), (88, 146, 220)),
    }
    body = Image.new('RGBA', img.size, (0, 0, 0, 0))
    d = ImageDraw.Draw(body)
    for band in range(4):
        (ox0, oy0), (ox1, oy1) = outer[band], outer[band + 1]
        (ix0, iy0), (ix1, iy1) = inner[band], inner[band + 1]
        left, centre, right = shades[band]
        d.polygon([at(-ox0, oy0), at(-ix0, iy0), at(-ix1, iy1), at(-ox1, oy1)], fill=left + (255,))
        d.polygon([at(-ix0, iy0), at(ix0, iy0), at(ix1, iy1), at(-ix1, iy1)], fill=centre + (255,))
        d.polygon([at(ix0, iy0), at(ox0, oy0), at(ox1, oy1), at(ix1, iy1)], fill=right + (255,))
    # The bottom point closes the centre face.
    d.polygon([at(-inner[4][0], inner[4][1]), at(0, 1.0), at(inner[4][0], inner[4][1])], fill=shades[3][1] + (255,))
    lw = max(1, S)
    # Facet edges: band seams across the faces, and the face boundaries.
    for (ox, oy_), (ix, iy) in zip(outer[1:4], inner[1:4]):
        d.line([at(-ox, oy_), at(-ix, iy), at(ix, iy), at(ox, oy_)], fill=(255, 255, 255, 150), width=lw)
    for sign in (-1, 1):
        d.line([at(sign * x, y) for x, y in inner], fill=(255, 255, 255, 190), width=lw)
    # A few diagonal cuts, as in a cut stone.
    for a, b in (((-0.86, 0.45), (-0.30, 0.30)), ((0.30, 0.46), (0.70, 0.62)), ((-0.18, 0.80), (-0.60, 0.68))):
        d.line([at(*a), at(*b)], fill=(255, 255, 255, 90), width=lw)
    # White sheen down the centre.
    sheen = Image.new('L', img.size, 0)
    ImageDraw.Draw(sheen).polygon([at(-0.10, 0.10), at(0.04, 0.10), at(0.00, 0.70), at(-0.10, 0.70)], fill=170)
    body.paste(Image.new('RGBA', img.size, (255, 255, 255, 255)), (0, 0), sheen.filter(ImageFilter.GaussianBlur(S * 3)))
    # Bright outline.
    d.line([at(x, y) for x, y in outer] + [at(-x, y) for x, y in reversed(outer)], fill=(232, 246, 255, 255),
           width=max(1, int(S * 1.5)), joint='curve')
    # Glow: the silhouette widened and blurred, pale blue.
    mask = body.getchannel('A')
    halo = mask.filter(ImageFilter.MaxFilter(2 * (S * 12) + 1)).filter(ImageFilter.GaussianBlur(S * 22))
    img.paste(Image.new('RGBA', img.size, (70, 130, 255, 255)), (0, 0), halo.point(lambda v: min(255, int(v * 1.1))))
    inner_glow = mask.filter(ImageFilter.MaxFilter(2 * (S * 3) + 1)).filter(ImageFilter.GaussianBlur(S * 6))
    glow_layer = Image.new('RGBA', img.size, (0, 0, 0, 0))
    glow_layer.paste(Image.new('RGBA', img.size, (170, 215, 255, 255)), (0, 0), inner_glow)
    img.alpha_composite(glow_layer)
    img.alpha_composite(body)
    return img


canvas = Image.new('RGBA', (W * S, H * S), (0, 0, 0, 0))

# Emblem: the crystal, centred above the title.
gem = crystal(60 * S, 200 * S)
canvas.alpha_composite(gem, ((W * S - gem.width) // 2, 0))
gem_bottom = gem.height - int(60 * S * 1.2)   # the crystal's point, above its glow margin

# Title.
title = text_mask('TEARS OF ALTANA', font(118, 'Bold'), spacing=4)
tx, ty = (W * S - title.width) // 2, gem_bottom + 18 * S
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
