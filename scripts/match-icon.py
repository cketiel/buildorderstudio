"""Turns an image of a unit into a command icon that matches the game's set.

The game's command icons are grey renders on a transparent background,
128 x 128. This script takes any image with a transparent background (a
tinted wireframe, a render), keeps its brightness (the brightest channel, so
a green or red tint does not darken it), crops it to the unit, fits it in
128 x 128 with a 4 px margin, and gives it the same tones as a few reference
icons (histogram matching), so it does not look flatter or brighter than the
icons around it in the atlas.

Usage:
    python scripts/match-icon.py <image> <output.png> <reference icons...>

Example (the Lurker, see docs/ICONS.md):
    python scripts/match-icon.py lurker.webp assets/icons/extra/cmdicons.103-lurker.png \
        <cmdicons>/cmdicons.37-*.png <cmdicons>/cmdicons.38-*.png ...

It is a development tool: it needs Pillow, which Build Order Studio itself does not use.
"""

import bisect
import sys

from PIL import Image

SIZE, MARGIN = 128, 4


def main(src: str, dst: str, refs: list[str]) -> None:
    # Reference tones: the opaque pixels of the reference icons.
    pool = sorted(p[0] for f in refs for p in Image.open(f).convert("RGBA").get_flattened_data() if p[3] > 128)
    if not pool:
        sys.exit("No reference pixels: give some game icons as references.")

    im = Image.open(src).convert("RGBA")
    im = im.crop(im.getbbox())
    k = (SIZE - 2 * MARGIN) / max(im.size)
    im = im.resize((round(im.width * k), round(im.height * k)), Image.LANCZOS)
    pixels = list(im.get_flattened_data())
    lum = [max(p[:3]) for p in pixels]
    alpha = [p[3] for p in pixels]
    opaque = sorted(v for v, a in zip(lum, alpha) if a > 128)

    # Each tone takes the reference tone at the same rank.
    def match(v: int) -> int:
        rank = bisect.bisect_left(opaque, v) / max(1, len(opaque) - 1)
        return pool[min(len(pool) - 1, int(rank * (len(pool) - 1)))]

    lut = [match(v) for v in range(256)]
    out = Image.new("RGBA", im.size)
    out.putdata([(lut[v], lut[v], lut[v], a) for v, a in zip(lum, alpha)])
    canvas = Image.new("RGBA", (SIZE, SIZE), (0, 0, 0, 0))
    canvas.paste(out, ((SIZE - out.width) // 2, (SIZE - out.height) // 2), out)
    canvas.save(dst)
    print(f"Saved {dst}")


if __name__ == "__main__":
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2], sys.argv[3:])
