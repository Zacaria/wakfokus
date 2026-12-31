"""Pick the sex matching our icon and fit hair/skin tints against the game's emote icon."""

import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import numpy as np
import smiley
from PIL import Image

ROOT = Path(__file__).resolve().parent
GAME = Path(os.environ.get("KIKI_FACES_GAME_DIR", "."))
ICONS = Path(__file__).resolve().parents[2] / "apps/desktop/public/assets/kikimeter/classes"
EMO = GAME / "emo/icons/emoteIcons/Players"
# game breed id -> slug
SLUGS = {
    1: "feca",
    2: "osamodas",
    3: "enutrof",
    4: "sram",
    5: "xelor",
    6: "ecaflip",
    7: "eniripsa",
    8: "iop",
    9: "cra",
    10: "sadida",
    11: "sacrieur",
    12: "pandawa",
    13: "roublard",
    14: "zobal",
    15: "ouginak",
    16: "steamer",
    18: "eliotrope",
    19: "huppermage",
    20: "bellaphone",
}
OLD_ICON = {15: "ouginak", 16: "steamer", 18: "eliotrope", 19: "huppermage"}


def crop(im):
    a = np.asarray(im)[..., 3]
    ys, xs = np.nonzero(a > 40)
    return im.crop((xs.min(), ys.min(), xs.max() + 1, ys.max() + 1))


def arr(im, size):
    return np.asarray(crop(im).resize(size, Image.LANCZOS)).astype(np.float32) / 255


def icon_distance(a, b, size=(48, 48)):
    x, y = arr(a, size), arr(b, size)
    w = np.minimum(x[..., 3:], y[..., 3:])
    return float(((x[..., :3] - y[..., :3]) ** 2 * w).sum() / max(w.sum(), 1) + ((x[..., 3] - y[..., 3]) ** 2).mean())


def mask(code, parts_key):
    base = smiley.frames(code, "2_AnimSourire")[0]
    dark = smiley.frames(code, "2_AnimSourire", **{parts_key: (0.0, 0.0, 0.0)})[0]
    b, d = np.asarray(base).astype(int), np.asarray(dark).astype(int)
    m = (np.abs(b[..., :3] - d[..., :3]).sum(-1) > 30) & (b[..., 3] > 200)
    return base, m


def fit_tint(code, ref, key):
    base, m = mask(code, key)
    if m.sum() < 10:
        return None
    # Bring the reference into render space through the alpha bounding boxes.
    a = np.asarray(base)[..., 3]
    ys, xs = np.nonzero(a > 40)
    box = (xs.min(), ys.min(), xs.max() + 1, ys.max() + 1)
    r = crop(ref).resize((box[2] - box[0], box[3] - box[1]), Image.LANCZOS)
    canvas = Image.new("RGBA", base.size)
    canvas.paste(r, box[:2])
    R = np.asarray(canvas).astype(np.float32)
    B = np.asarray(base).astype(np.float32)
    sel = m & (R[..., 3] > 200)
    # Ignore outlines: keep render pixels that are reasonably bright.
    if key != "eyes":
        sel &= B[..., :3].mean(-1) > 90
    if sel.sum() < 10:
        return None
    ratio = R[sel][:, :3] / np.maximum(B[sel][:, :3], 1)
    return [round(float(v), 3) for v in np.clip(np.median(ratio, axis=0), 0.05, 2.5)]


out = {}
for breed, slug in SLUGS.items():
    icon = Image.open(ICONS / f"{OLD_ICON.get(breed, slug)}.png").convert("RGBA")
    if breed == 20:
        sex, ref = 1, icon  # the Bellaphone icon is already rendered from Smiley_201
    else:
        d = {s: icon_distance(icon, Image.open(EMO / f"{breed:02d}{s}.tga").convert("RGBA")) for s in (0, 1)}
        sex = min(d, key=d.get)
        ref = Image.open(EMO / f"{breed:02d}{sex}.tga").convert("RGBA").resize((128, 128), Image.LANCZOS)
    code = f"{breed}{sex}"
    out[breed] = {
        "slug": slug,
        "code": code,
        "hair": fit_tint(code, ref, "hair"),
        "skin": fit_tint(code, ref, "skin"),
        "eyes": fit_tint(code, ref, "eyes"),
    }
    print(breed, out[breed])
(ROOT / "tints.json").write_text(json.dumps(out, indent=1))
