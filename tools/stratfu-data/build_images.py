#!/usr/bin/env python3
"""Copy the monster portraits and dungeon icons the dungeon catalog points to.

    uv run --with pillow python -I tools/stratfu-data/build_images.py \
        <webroot extracted from app.asar> <dungeon-catalog.json> apps/desktop/public/data/stratfu/img

Each image is resized to 128 px max and saved as WebP under the same relative
path (`/155/womewo/boss.png` -> `img/155/womewo/boss.webp`). The windows load
`img/<path without extension>.webp`.
"""

import json
import os
import sys

from PIL import Image


def main(webroot, catalog_path, out_dir):
    with open(catalog_path, encoding="utf-8") as catalog_file:
        catalog = json.load(catalog_file)
    paths = set()
    for dungeon in catalog["dungeons"]:
        paths.add(dungeon["icon"])
        for monster in dungeon["monsters"]:
            paths.add(monster["portrait"])
    written = missing = 0
    for rel in sorted(paths):
        src = os.path.join(webroot, rel.lstrip("/"))
        if not os.path.exists(src):
            missing += 1
            continue
        dst = os.path.join(out_dir, os.path.splitext(rel.lstrip("/"))[0] + ".webp")
        os.makedirs(os.path.dirname(dst), exist_ok=True)
        image = Image.open(src).convert("RGBA")
        image.thumbnail((128, 128))
        image.save(dst, "WEBP", quality=80, method=4)
        written += 1
    print(f"{written} images written, {missing} missing")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
