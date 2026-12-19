#!/usr/bin/env python3
"""Draws the picture a shared link shows, one per page and language.

    python3 web/share.py

The headline comes from META in build.py, the scene from site/img.  Needs
Pillow, fonttools and brotli.  Bump ?v= on og:image in build.py afterwards,
or chat apps keep showing the old picture.
"""
import io
import os

from fontTools.ttLib import TTFont
from PIL import Image, ImageDraw, ImageFont

from build import META, ROOT

INK, GROUND, MUTED = "#18233A", "#F5F6F3", "#5A6577"
WIDE, HIGH, TEXT = 1200, 630, 500  # the words get the left part
# how far into the scene the picture starts, so what it is about stays in view
FROM = {"summaries": .10, "agenda": .08, "assistant": .14, "uses": .10, "ethics": .10, "faq": .13, "answers": .13, "download": .10, "notes": .17, "private": .08, "languages": .03}
PLAIN = {"summaries": "scene-how-day", "answers": "scene-faq-day", "credits": "cabin-day", "terms": "cabin-day", "home": "cabin-day"}


def font(name, size):
    f = TTFont(os.path.join(ROOT, "fonts", name))
    f.flavor = None
    out = io.BytesIO()
    f.save(out)
    out.seek(0)
    return ImageFont.truetype(out, size)


def wrap(draw, text, face, width):
    lines = [""]
    for word in text.split():
        longer = (lines[-1] + " " + word).strip()
        if draw.textlength(longer, font=face) <= width:
            lines[-1] = longer
        else:
            lines.append(word)
    return lines


def picture(lang, page, headline):
    im = Image.new("RGB", (WIDE, HIGH), GROUND)
    draw = ImageDraw.Draw(im)
    scene = Image.open(os.path.join(ROOT, "img", PLAIN.get(page, f"scene-{page}-day") + ".webp")).convert("RGB")
    w = round(scene.width * HIGH / scene.height)
    scene = scene.resize((w, HIGH), Image.LANCZOS)
    left = min(w - (WIDE - TEXT), round(w * FROM.get(page, .17)))
    im.paste(scene.crop((left, 0, left + WIDE - TEXT, HIGH)), (TEXT, 0))
    for size in range(68, 40, -2):
        face = font("space-grotesk-700.woff2", size)
        lines = wrap(draw, headline, face, TEXT - 95)
        if len(lines) * size * 1.08 <= 380 and all(draw.textlength(l, font=face) <= TEXT - 95 for l in lines):
            break
    y = 64
    for line in lines:
        draw.text((54, y), line, font=face, fill=INK)
        y += round(size * 1.08)
    mark = Image.open(os.path.join(ROOT, "..", "packaging", "icons", "elg-256.png")).convert("RGBA").resize((72, 72), Image.LANCZOS)
    im.paste(mark, (54, HIGH - 128), mark)
    draw.text((144, HIGH - 131), "Elg", font=font("space-grotesk-700.woff2", 38), fill=INK)
    draw.text((144, HIGH - 86), "elg.michelli.no", font=font("inter-400.woff2", 24), fill=MUTED)
    im.save(os.path.join(ROOT, "img", "share", f"{page}-{lang}.jpg"), quality=86, optimize=True, progressive=True)


if __name__ == "__main__":
    for lang, pages in META.items():
        for page, (_, _, headline) in pages.items():
            picture(lang, page, headline)
