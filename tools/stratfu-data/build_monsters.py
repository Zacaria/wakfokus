#!/usr/bin/env python3
"""Build WakFocus's compact monster table from Stratf'Overlay's data files.

Stratf'Overlay (MIT, by IttleDew, reused with the author's agreement) ships its
monster sheets inside the Windows build (`resources/app.asar`, folder
`webroot/data/`). Extract that folder, then run:

    python3 -I tools/stratfu-data/build_monsters.py <webroot/data> apps/desktop/public/data/stratfu/monsters.json

Only monsters that appear in a dungeon (`monster_hp.json` → `donjons`) are kept,
with the fields the Monstres window shows.
"""

import glob
import json
import os
import sys


def compact_spell(spell):
    damage = [
        {
            "element": d.get("resistanceElement") or d.get("element"),
            "base": d.get("base", d.get("value", 0)),
            "slope": d.get("slope", 0),
        }
        for d in spell.get("damage", [])
    ]
    rng = spell.get("range") or {}
    return {
        "name": spell.get("name", ""),
        "pa": (spell.get("costs") or {}).get("pa", 0),
        "range": [rng.get("min", 0), rng.get("max", 0)],
        "damage": damage,
        "effects": spell.get("effects", []),
    }


def compact_monster(sheet):
    stats = sheet["stats"]
    return {
        "name": sheet["name"],
        "level": [sheet["level"]["min"], sheet["level"]["max"]],
        "hp": [stats["hp"]["base"], stats["hp"].get("perLevel", 0)],
        "armor": stats.get("armor", 0),
        "pa": stats.get("pa", 0),
        "pm": stats.get("pm", 0),
        "mastery": stats.get("mastery", {}),
        "resistances": {
            r["element"]: [r["base"], r.get("slope", 0)] for r in stats.get("resistances", [])
        },
        "spells": [compact_spell(s) for s in sheet.get("spells", []) if s.get("damage")],
    }


def main(data_dir, out_path):
    hp = json.load(open(os.path.join(data_dir, "monster_hp.json"), encoding="utf-8"))
    dungeons = {}
    wanted = set()
    for page, entries in hp["donjons"].items():
        ids = sorted({int(e[0]) for e in entries})
        dungeons[page.strip("/")] = ids
        wanted.update(ids)

    monsters = {}
    for chunk in sorted(glob.glob(os.path.join(data_dir, "monster_sheets", "chunk-*.json"))):
        for sheet in json.load(open(chunk, encoding="utf-8"))["monsters"]:
            if sheet["id"] in wanted:
                monsters[str(sheet["id"])] = compact_monster(sheet)

    missing = sorted(wanted - {int(k) for k in monsters})
    out = {
        "source": "Stratf'Overlay 0.3.5 (MIT, IttleDew) — data/monster_sheets, data/monster_hp.json",
        "generatedAt": hp.get("generatedAt") or json.load(
            open(os.path.join(data_dir, "monster_sheets", "index.json"), encoding="utf-8")
        ).get("generatedAt"),
        "dungeons": dungeons,
        "monsters": monsters,
    }
    os.makedirs(os.path.dirname(out_path), exist_ok=True)
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(out, f, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
    print(f"{len(monsters)} monsters, {len(dungeons)} dungeons, missing sheets: {missing}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
