"""Generate three-row, per-sex Kikimeter head sheets from the local game files."""

import argparse
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import numpy as np
import smiley
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[1]
ASSETS = REPO / "apps/desktop/public/assets/kikimeter"
ICONS = ASSETS / "classes"
MANIFEST = REPO / "apps/desktop/src/lib/kikimeter-heads.json"
GAME = Path(os.environ.get("KIKI_FACES_GAME_DIR", "."))
SIZE = 64
STEP = 2
FPS = 25
REST = "2_AnimSourire"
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


def bbox(im):
    ys, xs = np.nonzero(np.asarray(im)[..., 3] > 40)
    return xs.min(), ys.min(), xs.max() + 1, ys.max() + 1


def placer(rest, icon):
    rx0, ry0, rx1, ry1 = bbox(rest)
    ix0, iy0, ix1, iy1 = bbox(icon)
    s = min((ix1 - ix0) / (rx1 - rx0), (iy1 - iy0) / (ry1 - ry0))
    cx, cy = (ix0 + ix1) / 2, (iy0 + iy1) / 2
    rcx, rcy = (rx0 + rx1) / 2, (ry0 + ry1) / 2

    def place(frame):
        w, h = frame.size
        big = frame.resize((max(1, round(w * s)), max(1, round(h * s))), Image.Resampling.LANCZOS)
        canvas = Image.new("RGBA", (SIZE, SIZE))
        canvas.paste(big, (round(cx - rcx * s), round(cy - rcy * s)), big)
        return canvas

    return place


def render(code, anim, eyes, step=STEP):
    kw = {"eyes": eyes, "step": step}
    normal = smiley.frames(code, anim, **kw)
    hair = smiley.frames(code, anim, hair=(0, 0, 0), **kw)
    skin = smiley.frames(code, anim, skin=(0, 0, 0), **kw)
    return list(zip(normal, hair, skin))


def masks(triple):
    normal, hair, skin = (np.asarray(x).astype(np.int16) for x in triple)
    # Detect even faint/antialiased contributions, choosing the strongest part
    # where a pixel includes both; non-tinted foreground occludes these naturally.
    dh = np.abs(normal[..., :3] - hair[..., :3]).sum(axis=2)
    ds = np.abs(normal[..., :3] - skin[..., :3]).sum(axis=2)
    visible = normal[..., 3] > 0
    return (dh > 2) & (dh >= ds) & visible, (ds > 2) & (ds > dh) & visible


def luminance(rgb):
    return rgb[..., 0] * 0.2126 + rgb[..., 1] * 0.7152 + rgb[..., 2] * 0.0722


def refs(triple):
    rgb = np.asarray(triple[0])[..., :3].astype(float)
    lum = luminance(rgb)
    result = []
    for mask in masks(triple):
        if not mask.any():
            result.append((255.0, np.ones(3)))
            continue
        mean = rgb[mask].mean(axis=0)
        chroma = np.maximum(mean / max(1.0, float(luminance(mean))), 0.01)
        result.append((max(1.0, float(np.percentile(lum[mask], 95))), chroma))
    return result


def colours(triple, tinted, references):
    rgb = np.asarray(triple[0])[..., :3].astype(float)
    tinted = np.asarray(tinted)[..., :3].astype(float)
    lum = luminance(rgb)
    result = []
    for mask, (ref, chroma) in zip(masks(triple), references):
        select = mask & (lum > 1) & (rgb.min(axis=2) > 1)
        if not select.any():
            result.append(None)
            continue
        shade = np.clip(rgb[select] / (ref * chroma), 1 / 255, 1)
        c = np.clip(np.median(tinted[select] / shade, axis=0), 0, 255).round().astype(int)
        result.append("#{:02x}{:02x}{:02x}".format(*c))
    return result


def layers(triple, references, place, effect_tinted=None):
    rgba = np.asarray(triple[0]).copy()
    ms = list(masks(triple))
    base = rgba.copy()
    if effect_tinted is not None:
        _, chroma = references[1]
        relative = rgba[..., :3].astype(float) / chroma
        # Strong red effects cannot get brighter than a dark user-selected red
        # channel under multiplication. Keep those pixels in their game tint.
        effect = ms[1] & (relative[..., 0] > relative[..., 1] * 1.25) & (relative[..., 0] > 30)
        base[effect] = np.asarray(effect_tinted)[effect]
        ms[1] &= ~effect
    base[..., 3][ms[0] | ms[1]] = 0
    rows = [place(Image.fromarray(base))]
    for mask, (ref, chroma) in zip(ms, references):
        shade = np.clip(rgba[..., :3].astype(float) / (ref * chroma) * 255, 0, 255).round().astype(np.uint8)
        out = np.zeros_like(rgba)
        out[..., :3] = shade
        out[..., 3] = np.where(mask, rgba[..., 3], 0)
        rows.append(place(Image.fromarray(out)))
    return rows


def composite(rows, hair, skin):
    out = rows[0].copy()
    for layer, colour in zip(rows[1:], (hair, skin)):
        if colour is None:
            continue
        a = np.array(layer)
        c = np.array([int(colour[i : i + 2], 16) for i in (1, 3, 5)])
        a[..., :3] = np.round(a[..., :3].astype(float) * c / 255).astype(np.uint8)
        out.alpha_composite(Image.fromarray(a))
    return out


def make_board(rows, path):
    width = max(len(row[1]) for row in rows) * 128 + 180
    board = Image.new("RGB", (width, len(rows) * 128 + 30), (54, 56, 62))
    draw = ImageDraw.Draw(board)
    for r, (label, images) in enumerate(rows):
        y = 30 + r * 128
        draw.text((4, y + 50), label, fill="white")
        for c, im in enumerate(images):
            board.paste(
                im.resize((128, 128), Image.Resampling.NEAREST),
                (180 + c * 128, y),
                im.resize((128, 128), Image.Resampling.NEAREST),
            )
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    board.save(path)


def main():
    p = argparse.ArgumentParser()
    p.add_argument("out", nargs="?", default=str(ASSETS))
    p.add_argument("--board")
    p.add_argument("--tint-board")
    p.add_argument("--only")
    p.add_argument("--manifest", default=str(MANIFEST))
    a = p.parse_args()
    tints = json.loads((ROOT / "tints.json").read_text())
    only = set(a.only.split(",")) if a.only else set(tints)
    manifest, board, tint_board = {}, [], []
    for breed in sorted(tints, key=int):
        if breed not in only:
            continue
        t = tints[breed]
        slug, default = t["slug"], t["code"][-1]
        codes = {}
        for suffix in ("0", "1"):
            code = breed + suffix
            if not (GAME / "sm" / f"Smiley_{code}.anm").exists():
                print(f"MISSING {code}; using {breed + str(1 - int(suffix))}", flush=True)
                code = breed + str(1 - int(suffix))
            if not (GAME / "sm" / f"Smiley_{code}.anm").exists():
                raise FileNotFoundError(f"No sex available for {breed}")
            codes[suffix] = code
        icon = Image.open(ICONS / f"{slug}.png").convert("RGBA")
        old = smiley.frames(codes[default], REST, hair=t["hair"], skin=t["skin"], eyes=t.get("eyes"))[0]
        place = placer(old, icon)
        defrest = render(codes[default], REST, t.get("eyes"))[0]
        default_colours = colours(defrest, old, refs(defrest))
        # A bald default sex can have a haired counterpart. Preserve that
        # counterpart's original hair rather than hiding its shading layer.
        if default_colours[0] is None:
            other = codes[str(1 - int(default))]
            other_rest = render(other, REST, t.get("eyes"))[0]
            default_colours[0] = colours(other_rest, other_rest[0], refs(other_rest))[0]
        # Classes with no skin part still require a usable manifest colour.
        default_colours[1] = default_colours[1] or "#ffffff"
        entry = {
            "slug": slug,
            "default_sex": "male" if default == "0" else "female",
            "hair": default_colours[0],
            "skin": default_colours[1],
            "frames": {},
        }
        for sex, name, short in [("0", "male", "m"), ("1", "female", "f")]:
            code = codes[sex]
            rest = render(code, REST, t.get("eyes"))[0]
            reference = refs(rest)
            counts, previews, tinted = {}, [], []
            for eid, anim in [("rest", REST), *EXPRESSIONS.items()]:
                frames = [rest] if eid == "rest" else render(code, anim, t.get("eyes"))
                effects = (
                    smiley.frames(code, anim, hair=t["hair"], skin=t["skin"], eyes=t.get("eyes"), step=STEP)
                    if eid == "healed"
                    else [None] * len(frames)
                )
                counts[eid] = len(frames)
                sheet = Image.new("RGBA", (SIZE * len(frames), SIZE * 3))
                for i, frame in enumerate(frames):
                    rows = layers(frame, reference, place, effects[i])
                    for row, image in enumerate(rows):
                        sheet.paste(image, (i * SIZE, row * SIZE))
                    # The blush is transient (frame 4), not at the temporal midpoint.
                    preview_index = min(4, len(frames) - 1) if eid == "healed" else len(frames) // 2
                    if i == preview_index:
                        previews.append(composite(rows, *default_colours))
                        tinted.append(composite(rows, "#3a7bd5", "#8d5524"))
                dest = Path(a.out) / "heads" / slug / short / f"{eid}.webp"
                dest.parent.mkdir(parents=True, exist_ok=True)
                sheet.save(dest, "WEBP", lossless=True, method=6, exact=True)
            entry["frames"][name] = counts
            # Compare both sexes to their own old-style tinted rest.
            old_sex = smiley.frames(code, REST, hair=t["hair"], skin=t["skin"], eyes=t.get("eyes"))[0]
            board.append((f"{breed} {slug} {name}", [icon, place(old_sex), *previews]))
            if breed in ("8", "9", "20"):
                tint_board.append((f"{breed} {slug} {name}", tinted))
            print(breed, slug, name, counts, flush=True)
        manifest[breed] = entry
    manifest_path = Path(a.manifest)
    if a.only and manifest_path.exists():
        previous = json.loads(manifest_path.read_text())
        previous.update(manifest)
        manifest = {k: previous[k] for k in sorted(previous, key=int)}
    manifest_path.parent.mkdir(parents=True, exist_ok=True)
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n")
    if a.board:
        make_board(board, a.board)
    if a.tint_board:
        make_board(tint_board, a.tint_board)


if __name__ == "__main__":
    main()
