"""Render Wakfu Smiley_<breed><sex>.anm animations to RGBA frames.

Usage as a module: frames(code, anim, hair=None, skin=None) -> list[PIL.Image]
`code` is breed*10+sex as a string ("201"). Colours are RGB multipliers applied
to the hair parts (Cheveux, CheveuxSourcile) and skin parts (CranePeau,
TeinteCrane, Bouche*Peau).
"""
import os
import sys
from pathlib import Path

sys.path.insert(0, os.environ["WAKFU_MOD_DIR"])
import wakfu_mod as w  # noqa: E402
from PIL import Image  # noqa: E402

SM = Path(os.environ.get("KIKI_FACES_GAME_DIR", ".")) / "sm"
SCALE = 2.3
BOX = (int(-34 * SCALE / 2) - 4, int(-68 * SCALE / 2) - 4, int(36 * SCALE / 2) + 5, int(2 * SCALE / 2) + 5)

_orig = w.Anm.collect
_TINT = {"hair": None, "skin": None, "eyes": None}
HAIR_PARTS = ("Cheveux", "CheveuxSourcile")
SKIN_PARTS = ("CranePeau", "TeinteCrane", "Bouche01Peau", "Bouche02Peau")
EYE_PARTS = tuple(f"Pupille{i:02d}" for i in range(1, 12))


def _mul(xf, rgb):
    a, b, c, d, tx, ty, col = xf
    m = (rgb[0], rgb[1], rgb[2], 1.0)
    return (a, b, c, d, tx, ty, tuple(col[k] * m[k] for k in range(4)))


def _collect(self, sid, frame, xf, out, host=None, depth=0):
    main = host if host is not None else self
    named = getattr(main, "named", {})
    if sid is not None:
        if _TINT["hair"] and sid in {named.get(p) for p in HAIR_PARTS}:
            xf = _mul(xf, _TINT["hair"])
        elif _TINT["skin"] and sid in {named.get(p) for p in SKIN_PARTS}:
            xf = _mul(xf, _TINT["skin"])
        elif _TINT["eyes"] and sid in {named.get(p) for p in EYE_PARTS}:
            xf = _mul(xf, _TINT["eyes"])
    return _orig(self, sid, frame, xf, out, host, depth)


w.Anm.collect = _collect
_cache = {}


def _load(code):
    if code not in _cache:
        host = w.Anm((SM / f"Smiley_{code}.anm").read_bytes())
        at = Image.open(SM / "Atlas" / f"Smiley_{code}_0.png").convert("RGBA")
        _cache[code] = (host, at)
    if "Commun" not in _cache:
        _cache["Commun"] = (
            w.Anm((SM / "Smiley_Commun.anm").read_bytes()),
            Image.open(SM / "Atlas" / "Smiley_Commun_0.png").convert("RGBA"),
        )
    return _cache[code], _cache["Commun"]


def anims(code):
    (host, _), (commun, _) = _load(code)
    return [n for n, _ in host.anims] + [n for n, _ in commun.anims]


def frames(code, anim, hair=None, skin=None, eyes=None, step=1):
    (host, at_h), (commun, at_c) = _load(code)
    _TINT["hair"], _TINT["skin"], _TINT["eyes"] = hair, skin, eyes
    ats = {id(host): at_h, id(commun): at_c}
    if any(n == anim for n, _ in commun.anims):
        anm, hostarg = commun, host
    else:
        anm, hostarg = host, None
    sid = anm.named[anim]
    out = []
    for f in range(0, anm.frame_count(sid), step):
        parts = []
        anm.collect(sid, f, w.IDENTITY, parts, hostarg)
        out.append(w.draw(w._quads(parts, SCALE), ats, BOX))
    return out
