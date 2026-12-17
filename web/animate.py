#!/usr/bin/env python3
"""Turns the drawn frames of a scene into the looping pictures on the site.

    python3 web/animate.py FRAMES_DIR

Each extra frame is the same drawing with one small thing changed.  Only what
changed, inside the named box, is taken from it, so the rest holds still.
Needs Pillow, numpy and scipy.  Visitors who ask for less motion get the still.
"""
import os
import sys

import numpy as np
from PIL import Image, ImageFilter
from scipy import ndimage

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "site", "img")
SIZE = (1200, 896)
PEN = (390, 470, 790, 770)  # the close-up the pen frames were drawn from


def load(folder, name):
    return Image.open(os.path.join(folder, name + ".png")).convert("RGB").resize(SIZE, Image.LANCZOS)


def patch(base, frame, box):
    """What differs between two drawings inside box, as (picture, soft mask)."""
    diff = np.abs(np.asarray(base, int) - np.asarray(frame, int)).max(axis=2) > 26
    inside = np.zeros_like(diff)
    inside[box[1]:box[3], box[0]:box[2]] = True
    diff = ndimage.binary_opening(diff & inside, iterations=1)
    diff = ndimage.binary_fill_holes(ndimage.binary_dilation(diff, iterations=5)) & inside
    return frame, Image.fromarray((diff * 255).astype("uint8")).filter(ImageFilter.GaussianBlur(1.5))


def put(base, *patches):
    out = base.copy()
    for picture, mask in patches:
        out.paste(picture, (0, 0), mask)
    return out


def save(name, when, film):
    """film: (picture, milliseconds) in order, for ever."""
    path = os.path.join(OUT, f"{name}-{when}-moving.webp")
    frames, times = zip(*film)
    frames[0].save(path, save_all=True, append_images=frames[1:], duration=times, loop=0,
                   quality=82, method=6, minimize_size=False, allow_mixed=True)
    print(f"{os.path.basename(path)}  {os.path.getsize(path) // 1024} KB  {sum(times) / 1000:.1f} s")


def home(folder, when):
    """He ticks the last box and writes who settled it and when, as the app does."""
    base = load(folder, f"desk-{when}")
    before = load(folder, f"home-{when}")
    shut = patch(before, load(folder, f"home-{when}-blink"), (630, 300, 780, 375))
    size = (PEN[2] - PEN[0], PEN[3] - PEN[1])
    steps = []
    for n in range(7):
        close = Image.open(os.path.join(folder, f"pen-{when}-{n}.png")).convert("RGB").resize(size, Image.LANCZOS)
        whole = base.copy()
        whole.paste(close, PEN[:2])
        steps.append(put(base, patch(base, whole, PEN)))
    _, box, tick, li, lina, time, done = steps
    fade = [(Image.blend(done, base, x), 70) for x in (.25, .5, .75)]
    save("cabin", when, [(base, 1500), (put(base, shut), 130), (base, 700), (box, 350), (tick, 750), (li, 260), (lina, 420),
                         (time, 420), (done, 1900), (put(done, shut), 130), (done, 2600)] + fade)
    base.save(os.path.join(OUT, f"cabin-{when}.webp"), quality=86)


def call(folder):
    """The faces in the video call: the fox talks, an ear flops, two blink."""
    small = (560, 418)
    beats = {"fox": [900, 160, 140, 180, 120, 240, 1500, 160, 160, 200], "hare": [2600, 420, 1900, 260],
             "owl": [3300, 160, 900, 160], "elg": [2100, 150, 2900, 150]}
    for who, times in beats.items():
        base = load(folder, f"tile-{who}")
        other = put(base, patch(base, load(folder, f"tile-{who}-b"), (0, 0) + SIZE))
        still, moved = (x.resize(small, Image.LANCZOS) for x in (base, other))
        still.save(os.path.join(OUT, f"call-{who}.webp"), quality=86)
        save("call", who, [(moved if n % 2 else still, ms) for n, ms in enumerate(times)])


def languages(folder, when):
    """The puffin and the robin talk, sometimes at once."""
    both = load(folder, f"languages-{when}")
    puffin = patch(both, load(folder, f"languages-{when}-a"), (80, 590, 330, 830))
    robin = patch(both, load(folder, f"languages-{when}-b"), (900, 590, 1190, 830))
    left, right, quiet = put(both, robin), put(both, puffin), put(both, puffin, robin)
    save("scene-languages", when, [(left, 420), (quiet, 140), (left, 520), (quiet, 320), (right, 380), (quiet, 140), (right, 560),
                                   (quiet, 260), (left, 300), (both, 700), (right, 240), (both, 620), (quiet, 1100)])


def private(folder, when):
    """The magpie tries to see."""
    base = load(folder, f"private-{when}")
    tilt = patch(base, load(folder, f"private-{when}-tap"), (250, 290, 430, 460))
    shut = patch(base, load(folder, f"private-{when}-blink"), (590, 270, 780, 370))
    save("scene-private", when, [(base, 1500), (put(base, tilt), 900), (base, 260), (put(base, tilt), 1300), (base, 1400), (put(base, shut), 140), (base, 1700)])


def assistant(folder, when):
    """The squirrel swishes its tail."""
    base = load(folder, f"assistant-{when}")
    swish = patch(base, load(folder, f"assistant-{when}-tail"), (130, 540, 375, 800))
    shut = patch(base, load(folder, f"assistant-{when}-blink"), (640, 290, 790, 370))
    save("scene-assistant", when, [(base, 1700), (put(base, swish), 260), (base, 260), (put(base, swish), 260), (base, 1900), (put(base, shut), 140), (base, 1500)])


if __name__ == "__main__":
    call(sys.argv[1])
    for scene in (home, languages, private, assistant):
        for when in ("day", "evening"):
            scene(sys.argv[1], when)
