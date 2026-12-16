"""Build Kikimeter expression assets: rest PNG + animated WebP per class and expression.

build.py <out dir> [--board board.png] [--only breed,...]
Each frame is placed with one transform per class: the rest frame's alpha bounding
box is mapped onto the bounding box of the current class icon, so the rest image
and every expression share the icon's framing.
"""
import argparse
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import numpy as np  # noqa: E402
from PIL import Image  # noqa: E402
import smiley  # noqa: E402

ROOT = Path(__file__).resolve().parent
GAME = Path(os.environ.get("KIKI_FACES_GAME_DIR", "."))
ICONS = Path(__file__).resolve().parents[2] / "apps/desktop/public/assets/kikimeter/classes"
SIZE = 64
FPS = 25  # Wakfu animations play at 25 fps; 50 frames = 2 s.
STEP = 2  # keep every other frame (12.5 fps) to halve the size
# expression id -> game animation
EXPRESSIONS = {
    "kill": "2_AnimGrosSourire",
    "hit": "2_AnimSueur",
    "healed": "2_AnimAmoureux",
    "heal_given": "2_AnimClinOeil",
    "berserk": "2_AnimEnrager",
    "berserk_idle": "2_AnimColere",
    "ko": "2_AnimPleure",
    "ko_idle": "2_AnimTriste",
}
REST = "2_AnimSourire"


def bbox(im):
    a = np.asarray(im)[..., 3]
    ys, xs = np.nonzero(a > 40)
    return xs.min(), ys.min(), xs.max() + 1, ys.max() + 1


def placer(rest, icon):
    """Return a function that maps a render frame into the icon's 64x64 framing."""
    rx0, ry0, rx1, ry1 = bbox(rest)
    ix0, iy0, ix1, iy1 = bbox(icon)
    s = min((ix1 - ix0) / (rx1 - rx0), (iy1 - iy0) / (ry1 - ry0))
    cx, cy = (ix0 + ix1) / 2, (iy0 + iy1) / 2
    rcx, rcy = (rx0 + rx1) / 2, (ry0 + ry1) / 2

    def place(frame):
        w, h = frame.size
        big = frame.resize((max(1, round(w * s)), max(1, round(h * s))), Image.LANCZOS)
        canvas = Image.new("RGBA", (SIZE, SIZE))
        canvas.paste(big, (round(cx - rcx * s), round(cy - rcy * s)), big)
        return canvas

    return place


def main():
    p = argparse.ArgumentParser()
    p.add_argument("out")
    p.add_argument("--board")
    p.add_argument("--only")
    a = p.parse_args()
    tints = json.loads((ROOT / "tints.json").read_text())
    out = Path(a.out)
    (out / "classes").mkdir(parents=True, exist_ok=True)
    only = {s for s in a.only.split(",")} if a.only else None
    board_rows = []
    for breed, t in tints.items():
        if only and breed not in only:
            continue
        code, slug = t["code"], t["slug"]
        kw = {"hair": t["hair"], "skin": t["skin"], "eyes": t.get("eyes")}
        icon = Image.open(ICONS / f"{slug}.png").convert("RGBA")
        rest = smiley.frames(code, REST, **kw)[0]
        place = placer(rest, icon)
        rest_img = place(rest)
        rest_img.save(out / "classes" / f"{slug}.png", optimize=True)
        edir = out / "expressions" / slug
        edir.mkdir(parents=True, exist_ok=True)
        row = [icon, rest_img]
        for eid, anim in EXPRESSIONS.items():
            frames = [place(f) for f in smiley.frames(code, anim, step=STEP, **kw)]
            frames[0].save(edir / f"{eid}.webp", save_all=True, append_images=frames[1:],
                           duration=round(1000 * STEP / FPS), loop=0, quality=80, method=6, lossless=False)
            row.append(frames[len(frames) // 3])
        board_rows.append(row)
        print(breed, slug, sum(f.stat().st_size for f in edir.iterdir()) + (out / "classes" / f"{slug}.png").stat().st_size)
    if a.board:
        cols = len(board_rows[0])
        b = Image.new("RGBA", (cols * SIZE * 2, len(board_rows) * SIZE * 2), (54, 56, 62, 255))
        for r, row in enumerate(board_rows):
            for c, im in enumerate(row):
                b.alpha_composite(im.resize((SIZE * 2, SIZE * 2), Image.LANCZOS), (c * SIZE * 2, r * SIZE * 2))
        b.save(a.board)


if __name__ == "__main__":
    main()
