"""Generate the CardLift app logo (transparent PNG + Windows ICO).

Design language: Minimalist transparent brand mark — "Ghost Frame Lift".
- Zero outer box, zero arrows, zero plastic.
- Back wireframe card: clean muted slate-blue rounded outline anchored lower-left,
  representing the original card slot in Wallet.
- Front lifted card: sleek matte charcoal-black solid card (#181D27) with a
  crisp sky-blue corner accent (#2A8EF8) and minimalist white chip pill,
  gliding cleanly up-right out of the wireframe via a razor-sharp negative-space gap.

Usage (from the project root):
    python assets/generate_logo.py

Requires Pillow. Outputs:
    assets/logo.png                 (512x512 RGBA, transparent)
    assets/icon-128.png             (128x128 RGBA, transparent)
    assets/cardlift.ico             (multi-size Windows icon)
"""

import os

from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.abspath(__file__))
DESIGN = 1024
SS = 2                 # 2x supersampling for razor-sharp flat edges
CANVAS = DESIGN * SS

CHARCOAL = (24, 29, 39, 255)
SLATE_RIM = (72, 86, 108, 255)
BLUE = (42, 142, 248, 255)
WHITE = (248, 251, 255, 255)


def s(v):
    return int(round(v * SS))


def rounded_mask(size, radius):
    mask = Image.new("L", size, 0)
    ImageDraw.Draw(mask).rounded_rectangle(
        [0, 0, size[0] - 1, size[1] - 1],
        radius=radius,
        fill=255,
    )
    return mask


def build_logo():
    img = Image.new("RGBA", (CANVAS, CANVAS), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    cw, ch, cr = s(640), s(426), s(74)

    # 1. Back wireframe card (lower-left): clean rounded outline in muted sky-slate.
    bx0, by0 = s(88), s(446)
    d.rounded_rectangle(
        [bx0, by0, bx0 + cw, by0 + ch],
        radius=cr,
        outline=(118, 152, 192, 225),
        width=s(26),
    )

    # 2. Front lifted solid charcoal card (upper-right) with clean transparent cutout halo.
    fx0, fy0 = s(292), s(156)
    gap = s(28)
    cut = Image.new("L", (CANVAS, CANVAS), 255)
    ImageDraw.Draw(cut).rounded_rectangle(
        [fx0 - gap, fy0 - gap, fx0 + cw + gap, fy0 + ch + gap],
        radius=cr + gap // 2,
        fill=0,
    )
    img.putalpha(
        Image.composite(img.getchannel("A"), Image.new("L", (CANVAS, CANVAS), 0), cut)
    )

    # Draw solid charcoal card on its own masked layer so the blue corner clips cleanly.
    card = Image.new("RGBA", (cw, ch), CHARCOAL)
    cd = ImageDraw.Draw(card)
    cd.polygon([(cw - s(230), 0), (cw, 0), (cw, s(230))], fill=BLUE)
    cd.rounded_rectangle([s(74), s(156), s(194), s(242)], radius=s(24), fill=WHITE)
    cd.rounded_rectangle([0, 0, cw - 1, ch - 1], radius=cr, outline=SLATE_RIM, width=s(10))
    card.putalpha(rounded_mask((cw, ch), cr))
    img.alpha_composite(card, (fx0, fy0))

    return img.resize((512, 512), Image.LANCZOS)


def main():
    logo = build_logo()
    logo.save(os.path.join(ROOT, "logo.png"))
    logo.resize((128, 128), Image.LANCZOS).save(os.path.join(ROOT, "icon-128.png"))
    ico_sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    logo.save(os.path.join(ROOT, "cardlift.ico"), sizes=ico_sizes)
    print("Wrote assets/logo.png, assets/icon-128.png, assets/cardlift.ico")


if __name__ == "__main__":
    main()
