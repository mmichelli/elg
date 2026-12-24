#!/usr/bin/env python3
"""Draws the landscapes behind the coloured sections as SVG, so they stay
sharp on a screen of any width:  python3 web/scenery.py

Each is 3840 by 672 and shown at one size, centred: a wider screen sees more
of it, not a bigger one.  The scenery is along the bottom, and nothing is
drawn where the sky is one colour: the section's own background shows there.
Trees are drawn a few times and placed many times, which keeps the files small."""
import os
import random

W, H = 3840, 672
MID = W / 2
OUT = os.path.join(os.path.dirname(__file__), "..", "site", "img")


def svg(name, body, defs=""):
    text = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}">'
            f'<defs>{defs}</defs>{body}</svg>\n')
    with open(os.path.join(OUT, f"bg-{name}.svg"), "w") as f:
        f.write(text)
    print(f"bg-{name}.svg  {len(text) / 1024:.1f} kB")


def n(x):
    return f"{x:.1f}".rstrip("0").rstrip(".")


def points(pts):
    return " ".join(f"{n(x)},{n(y)}" for x, y in pts)


def place(kind, x, base, scale=1.0):
    return f'<use href="#{kind}" transform="translate({n(x)} {n(base)}) scale({scale:.3f})"/>'


# --- night: two rows of spruce against a dark sky ---------------------------

def spruce(r, h):
    """A spruce standing on 0,0: tiers that widen downwards, each with a drooping tip."""
    w = h * r.uniform(0.44, 0.56)
    tiers = max(4, int(h / 16))
    left = [(0, -h)]
    for k in range(1, tiers + 1):
        y = -h + h * k / tiers
        half = w / 2 * (k / tiers) ** 0.85 * r.uniform(0.88, 1.08)
        left.append((-half, y))
        if k < tiers:
            left.append((-half * 0.52, y - h / tiers * 0.28))
    return left + [(-x, y) for x, y in reversed(left[1:])]


def treeline(r, kinds, colour, base, small, tall, step):
    """Trees are lowest in the middle, where the text is, and taller to either side."""
    out, x = [], -20.0
    while x < W + 20:
        edge = min(1.0, abs(x - MID) / 800)
        h = (small + (tall - small) * edge ** 1.6) * r.uniform(0.72, 1.18)
        out.append(place(r.choice(kinds), x, base, h / 100))
        x += step * r.uniform(0.55, 1.35)
    return f'<g fill="{colour}">{"".join(out)}</g>'


def night():
    r = random.Random(7)
    kinds = [f"s{i}" for i in range(6)]
    defs = ('<linearGradient id="haze" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2A4469" stop-opacity="0"/>'
            '<stop offset="1" stop-color="#2A4469" stop-opacity=".75"/></linearGradient>'
            + "".join(f'<polygon id="{k}" points="{points(spruce(r, 100))}"/>' for k in kinds))
    body = (f'<rect y="330" width="{W}" height="290" fill="url(#haze)"/>'
            + treeline(r, kinds, "#2B4467", 628, 46, 120, 30)
            + treeline(r, kinds, "#172B4D", 640, 52, 150, 44)
            + f'<rect y="632" width="{W}" height="40" fill="#172B4D"/>')
    svg("night", body, defs)


# --- fjord: hills either side of still water, at sunset ---------------------

def ridge(x0, x1, base, heights):
    """A ridge from x0 to x1 through the given heights, as smooth curves."""
    xs = [x0 + (x1 - x0) * i / (len(heights) - 1) for i in range(len(heights))]
    pts = [(x, base - h) for x, h in zip(xs, heights)]
    d = f"M{n(x0)},{n(base)}L{n(pts[0][0])},{n(pts[0][1])}"
    for (ax, ay), (bx, by) in zip(pts, pts[1:]):
        mid = (ax + bx) / 2
        d += f"C{n(mid)},{n(ay)} {n(mid)},{n(by)} {n(bx)},{n(by)}"
    return d + f"L{n(x1)},{n(base)}Z"


def fjord():
    r = random.Random(3)
    shore = 546

    def shores(colour, reach, inner, low, high):
        """Hills on both sides that sink into the water `reach` from the middle."""
        far = [r.uniform(low, high) for _ in range(9)]
        left = ridge(-40, MID - reach, shore, far + inner + [0])
        far = [r.uniform(low, high) for _ in range(9)]
        right = ridge(MID + reach, W + 40, shore, [0] + inner[::-1] + far)
        return f'<path fill="{colour}" d="{left}"/><path fill="{colour}" d="{right}"/>'

    land = (shores("#8197AD", 230, [92, 70, 50, 26, 10], 50, 110)
            + shores("#4D6885", 110, [74, 88, 56, 40, 18], 40, 96)
            + shores("#132646", 40, [66, 52, 58, 40, 22, 8], 60, 104))
    defs = ('<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">'
            + "".join(f'<stop offset="{o}" stop-color="{c}"/>' for o, c in [
                (0, "#163460"), (.37, "#2F4D75"), (.64, "#526E92"), (.77, "#85899A"),
                (.86, "#B39F9A"), (.92, "#CCA899"), (.96, "#DFAF94"), (1, "#F4B294")])
            + '</linearGradient>'
            '<linearGradient id="water" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#7E8CA2"/>'
            '<stop offset="1" stop-color="#3D5878"/></linearGradient>'
            '<radialGradient id="glow" cx=".5" cy="0" r=".5" gradientTransform="matrix(1 0 0 2 0 0)">'
            '<stop offset="0" stop-color="#F4B294"/><stop offset=".35" stop-color="#C9A69A" stop-opacity=".8"/>'
            '<stop offset="1" stop-color="#7E8CA2" stop-opacity="0"/></radialGradient>'
            '<linearGradient id="deep" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#1B3252" stop-opacity="0"/>'
            '<stop offset="1" stop-color="#1B3252" stop-opacity=".7"/></linearGradient>'
            f'<g id="land">{land}</g>')
    body = (f'<rect width="{W}" height="{shore}" fill="url(#sky)"/>'
            f'<rect y="{shore}" width="{W}" height="{H - shore}" fill="url(#water)"/>'
            f'<rect x="{n(MID - 400)}" y="{shore}" width="800" height="{H - shore}" fill="url(#glow)"/>'
            # The hills again, upside down and fainter, for the still water.
            f'<use href="#land" opacity=".5" transform="translate(0 {2 * shore}) scale(1 -1)"/>'
            f'<rect y="{shore}" width="{W}" height="{H - shore}" fill="url(#deep)"/>'
            '<use href="#land"/>'
            f'<rect y="{shore - 1}" width="{W}" height="2" fill="#132646" opacity=".35"/>')
    svg("fjord", body, defs)


# --- the warm band: low hills in the band's own colour, a shade apart -------

def slopes(name, seed, far, near):
    r = random.Random(seed)
    body = (f'<path fill="{far}" d="{ridge(-40, W + 40, H, [r.uniform(70, 150) for _ in range(15)])}"/>'
            f'<path fill="{near}" d="{ridge(-40, W + 40, H, [r.uniform(24, 84) for _ in range(21)])}"/>')
    svg(name, body)


if __name__ == "__main__":
    night()
    fjord()
    slopes("birch", 11, "#E4CB9C", "#DCC08C")
    slopes("birch-dusk", 5, "#2E231A", "#35291E")
