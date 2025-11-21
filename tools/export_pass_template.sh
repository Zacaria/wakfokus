#!/usr/bin/env bash
set -euo pipefail

output="${1:-/tmp/wakfocus-pass-template.pgm}"
config_path="${HOME}/Library/Application Support/WakFocus/config.json"

if [[ ! -f "${config_path}" ]]; then
  echo "Config not found at ${config_path}" >&2
  exit 1
fi

python3 - <<'PY' "${config_path}" "${output}"
import json
import sys
from pathlib import Path

config_path = Path(sys.argv[1])
out_path = Path(sys.argv[2])

cfg = json.loads(config_path.read_text())
tpl = cfg.get("detection", {}).get("pass_template")
if not tpl:
    sys.exit("pass_template missing in config; re-save calibration to populate it")

width, height, data = tpl.get("width"), tpl.get("height"), tpl.get("data", [])
if not isinstance(width, int) or not isinstance(height, int) or width * height != len(data):
    sys.exit("pass_template data is malformed")

out_path.parent.mkdir(parents=True, exist_ok=True)
with out_path.open("w") as f:
    f.write("P2\n")
    f.write(f"{width} {height}\n")
    f.write("255\n")
    for i, val in enumerate(data):
        f.write(f"{int(val)} ")
        if (i + 1) % width == 0:
            f.write("\n")

print(out_path)
PY
